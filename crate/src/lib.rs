#![cfg_attr(not(target_arch = "wasm32"), allow(dead_code))]

#[allow(dead_code)]
mod common;
mod dials;
mod knob_bezel;

#[cfg(target_arch = "wasm32")]
mod component {
    wit_bindgen::generate!({ path: "wit", world: "command-dialog-plugin" });

    use craft::plugin::types::{FieldFailure, PluginError};
    use craft::plugin::{commands, forms, storage, user_storage};
    use exports::craft::plugin::dialog_provider;
    use exports::craft::plugin::entry::Guest;
    use serde_json::{Value, json};

    use crate::common::{self, PlanError, Step};
    use crate::{dials, knob_bezel};

    struct Plugin;

    impl Guest for Plugin {
        fn execute(entry: String, params: String) -> Result<String, PluginError> {
            let params: Value =
                serde_json::from_str(&params).map_err(|e| invalid("params", e.to_string()))?;
            common::object(&params).map_err(from_plan)?;
            let result = match entry.as_str() {
                "dial-scale" => run_dial_scale(&params),
                "control-knob" => run_control_knob(&params),
                "linear-scale" => run_linear_scale(&params),
                "meter-bezel" => run_meter_bezel(&params),
                "edit-last" => run_edit_last(false),
                "replace-last" => run_edit_last(true),
                other => Err(invalid("entry", format!("unknown entry: {other}"))),
            };
            if result.is_ok() && !matches!(entry.as_str(), "edit-last" | "replace-last") {
                let _ = commands::run("view.fit", "{}");
                if !is_preview() {
                    let saved = json!({ "entry": entry, "params": params });
                    let _ = storage::put_blob(
                        "last_run.json",
                        saved.to_string().as_bytes(),
                        false,
                        false,
                    );
                    if let Some(th) = params.get("tick_height_mm").and_then(Value::as_f64) {
                        let _ = user_storage::set("tick_height_mm", &json!(th).to_string());
                    }
                }
            }
            result
        }
    }

    impl dialog_provider::Guest for Plugin {
        fn update_fields(entry: String, values: String) -> Result<String, PluginError> {
            let parsed: Value =
                serde_json::from_str(&values).map_err(|e| invalid("values", e.to_string()))?;
            let saved_th = user_storage::get("tick_height_mm")
                .ok()
                .flatten()
                .and_then(|s| serde_json::from_str::<Value>(&s).ok())
                .and_then(|v| v.as_f64());
            Ok(dials::dialog_patches(&entry, &parsed, saved_th).to_string())
        }
    }

    fn is_preview() -> bool {
        commands::run("plugin.preview", "{}")
            .ok()
            .and_then(|s| serde_json::from_str::<Value>(&s).ok())
            .and_then(|v| v.get("preview")?.as_bool())
            .unwrap_or(false)
    }

    /// Reopens the last dialog. With `replace` SolidCraft also takes back the step that made the
    /// part. It does so only while that step is the newest one, so later work is never lost.
    fn run_edit_last(replace: bool) -> Result<String, PluginError> {
        let Ok(bytes) = storage::get_blob(None, "last_run.json", 0, 1_048_576) else {
            return Err(invalid(
                "edit-last",
                "no previous dial or scale found in this design yet: create one first",
            ));
        };
        if bytes.is_empty() {
            return Err(invalid(
                "edit-last",
                "no previous dial or scale found in this design yet: create one first",
            ));
        }
        let text = String::from_utf8(bytes)
            .map_err(|e| invalid("edit-last", format!("invalid stored UTF-8: {e}")))?;
        let saved: Value = serde_json::from_str(&text)
            .map_err(|e| invalid("edit-last", format!("invalid stored JSON: {e}")))?;
        let entry = saved
            .get("entry")
            .and_then(Value::as_str)
            .filter(|s| !s.is_empty())
            .ok_or_else(|| invalid("edit-last", "stored run has no entry name"))?;
        let params = saved.get("params").cloned().unwrap_or_else(|| json!({}));
        if replace && is_preview() {
            return Ok(json!({"opened": false, "entry": entry}).to_string());
        }
        match forms::open(entry, &params.to_string()) {
            Ok(()) if replace => {
                commands::run("plugin.undo_own", "{}")?;
                Ok(json!({"opened": true, "replaces": true, "entry": entry, "params": params}).to_string())
            }
            Ok(()) => Ok(json!({"opened": true, "entry": entry, "params": params}).to_string()),
            Err(_) => Ok(json!({
                "opened": false,
                "entry": entry,
                "params": params,
                "note": "Run Edit Last Dial interactively in SolidCraft to reopen the pre-filled dialog."
            })
            .to_string()),
        }
    }

    fn run_steps(steps: &[Step], mut names: Vec<String>) -> Result<Vec<String>, PluginError> {
        let mut sketches: Vec<Value> = Vec::new();
        for step in steps {
            let mut call = step.params.clone();
            common::resolve_sketch_refs(&mut call, &sketches).map_err(from_plan)?;
            if !step.creates
                && let Some(target) = names.get(step.part)
            {
                call["targets"] = json!([target]);
            }
            let reply = commands::run(step.command, &call.to_string())?;
            if step.command == common::SKETCH_CREATE {
                let id = common::sketch_id(&parse(&reply)?)
                    .ok_or_else(|| invalid("reply", "sketch.create gave no sketch id"))?;
                sketches.push(id);
            }
            if step.creates
                && let Some(slot) = names.get_mut(step.part)
            {
                *slot = created(&reply, slot);
            }
        }
        Ok(names)
    }

    fn origin() -> Result<f64, PluginError> {
        let measure = parse(&commands::run("inspect.measure", "{}")?)?;
        Ok(common::origin_x(&measure))
    }

    fn first(names: &[String]) -> &str {
        names.first().map(String::as_str).unwrap_or_default()
    }

    fn run_dial_scale(params: &Value) -> Result<String, PluginError> {
        let r = dials::dial_request(params).map_err(from_plan)?;
        let x = origin()?;
        let names = run_steps(&dials::dial_steps(&r, x), vec!["Dial Scale".into()])?;
        Ok(dials::dial_reply(&r, first(&names)).to_string())
    }

    fn run_control_knob(params: &Value) -> Result<String, PluginError> {
        let r = knob_bezel::knob_request(params).map_err(from_plan)?;
        let x = origin()?;
        let names = run_steps(&knob_bezel::knob_steps(&r, x), vec!["Control Knob".into()])?;
        Ok(knob_bezel::knob_reply(&r, first(&names)).to_string())
    }

    fn run_linear_scale(params: &Value) -> Result<String, PluginError> {
        let r = dials::linear_request(params).map_err(from_plan)?;
        let x = origin()?;
        let names = run_steps(&dials::linear_steps(&r, x), vec!["Linear Scale".into()])?;
        Ok(dials::linear_reply(&r, first(&names)).to_string())
    }

    fn run_meter_bezel(params: &Value) -> Result<String, PluginError> {
        let r = knob_bezel::bezel_request(params).map_err(from_plan)?;
        let x = origin()?;
        let names = run_steps(&knob_bezel::bezel_steps(&r, x), vec!["Meter Bezel".into()])?;
        Ok(knob_bezel::bezel_reply(&r, first(&names)).to_string())
    }

    fn parse(reply: &str) -> Result<Value, PluginError> {
        serde_json::from_str(reply).map_err(|e| invalid("reply", e.to_string()))
    }

    fn created(reply: &str, default: &str) -> String {
        parse(reply)
            .ok()
            .and_then(|v| {
                v.get("created_bodies")
                    .and_then(Value::as_array)
                    .and_then(|a| a.first())
                    .and_then(Value::as_str)
                    .map(String::from)
            })
            .unwrap_or_else(|| default.to_string())
    }

    fn invalid(field: &str, reason: impl Into<String>) -> PluginError {
        PluginError::InvalidInput(FieldFailure {
            field: field.into(),
            reason: reason.into(),
        })
    }

    fn from_plan(err: PlanError) -> PluginError {
        match err {
            PlanError::Field { field, reason } => invalid(field, reason),
        }
    }

    export!(Plugin);
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use crate::{dials, knob_bezel};

    #[test]
    fn dial_scale_rejects_oversized_bore() {
        let err = dials::dial_request(&json!({"outer_diameter_mm": 30, "bore_diameter_mm": 22})).unwrap_err();
        assert!(format!("{err:?}").contains("bore_diameter_mm"));
    }

    #[test]
    fn dial_scale_generates_ticks_and_label() {
        let req = dials::dial_request(&json!({"major_ticks": 5, "minor_per_major": 1})).unwrap();
        let steps = dials::dial_steps(&req, 0.0);
        assert!(steps.len() > 10);
    }

    #[test]
    fn linear_scale_builds_ticks_holes_and_label() {
        let req = dials::linear_request(&json!({"major_divisions": 4, "subdivisions": 2})).unwrap();
        let steps = dials::linear_steps(&req, 0.0);
        assert!(steps.len() > 10);
    }

    #[test]
    fn control_knob_rejects_too_deep_shaft() {
        let err = knob_bezel::knob_request(&json!({"height_mm": 12, "shaft_depth_mm": 11})).unwrap_err();
        assert!(format!("{err:?}").contains("shaft_depth_mm"));
    }

    #[test]
    fn control_knob_includes_flutes_and_bore() {
        let req = knob_bezel::knob_request(&json!({"flute_count": 12})).unwrap();
        let steps = knob_bezel::knob_steps(&req, 0.0);
        // 1 main + 1 skirt + 12 flutes + 1 rib + 1 bore = 16
        assert_eq!(steps.len(), 16);
    }

    #[test]
    fn meter_bezel_builds_frame_window_and_holes() {
        let req = knob_bezel::bezel_request(&json!({})).unwrap();
        let steps = knob_bezel::bezel_steps(&req, 0.0);
        // 3 sketch + 1 extrude + 1 window cut + 1 rear recess + 4 holes = 10
        assert_eq!(steps.len(), 10);
    }

    fn text_step(steps: &[crate::common::Step]) -> &serde_json::Value {
        &steps.iter().find(|s| s.command == "sketch.text").unwrap().params
    }

    #[test]
    fn labels_use_the_picked_font_and_name_none_by_default() {
        let dial = |p| text_step(&dials::dial_steps(&dials::dial_request(&p).unwrap(), 0.0)).clone();
        let ruler = |p| text_step(&dials::linear_steps(&dials::linear_request(&p).unwrap(), 0.0)).clone();
        for make in [&dial as &dyn Fn(serde_json::Value) -> serde_json::Value, &ruler] {
            assert!(make(json!({})).get("font").is_none());
            assert!(make(json!({"font": " "})).get("font").is_none());
            assert_eq!(make(json!({"font": "Arial"}))["font"], "Arial");
        }
    }

    #[test]
    fn ruler_hint_gives_the_pitch_that_is_built() {
        // 120 mm less 12 mm at each end, over 20 intervals
        let patch = dials::dialog_patches("linear-scale", &json!({}), None);
        assert!(patch["major_divisions"]["hint"].as_str().unwrap().contains("4.80 mm"));
    }

    #[test]
    fn dialog_hook_reports_angular_step_and_arc_pitch() {
        let patch = dials::dialog_patches("dial-scale", &json!({}), Some(1.0));
        let hint = patch["sweep_deg"]["hint"].as_str().unwrap();
        assert!(hint.contains("Arc pitch:"));
        assert_eq!(patch["tick_height_mm"]["default"], 1.0);
    }
}
