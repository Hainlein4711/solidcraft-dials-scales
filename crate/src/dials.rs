use serde_json::{Value, json};

use crate::common::{
    NO_BODY, OVERRUN, PlanError, Step, block_step, choice, cylinder_step, field,
    finish_sketch_step, integer, number, round, string_opt, xy_sketch_step,
};

#[derive(Debug, Clone, PartialEq)]
pub struct DialScaleRequest {
    pub outer_diameter_mm: f64,
    pub bore_diameter_mm: f64,
    pub thickness_mm: f64,
    pub sweep_deg: f64,
    pub major_ticks: u32,
    pub minor_per_major: u32,
    pub tick_height_mm: f64,
    pub tick_style: String,
    pub label: String,
    pub font: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct LinearScaleRequest {
    pub length_mm: f64,
    pub width_mm: f64,
    pub thickness_mm: f64,
    pub major_divisions: u32,
    pub subdivisions: u32,
    pub tick_height_mm: f64,
    pub label: String,
    pub font: String,
    pub mounting_holes_mm: f64,
}

/// `text` in the picked font; without one SolidCraft uses its own.
fn lettering(font: &str, mut text: Value) -> Value {
    if !font.trim().is_empty() {
        text["font"] = json!(font.trim());
    }
    text
}

pub fn dial_request(params: &Value) -> Result<DialScaleRequest, PlanError> {
    let outer_diameter_mm = number(params, "outer_diameter_mm", 64.0, (24.0, 180.0))?;
    let bore_diameter_mm = number(params, "bore_diameter_mm", 10.0, (0.0, 40.0))?;
    let thickness_mm = number(params, "thickness_mm", 3.0, (1.5, 10.0))?;
    let sweep_deg = number(params, "sweep_deg", 270.0, (90.0, 360.0))?;
    let major_ticks = integer(params, "major_ticks", 11, (3, 24))?;
    let minor_per_major = integer(params, "minor_per_major", 1, (0, 4))?;
    let tick_height_mm = number(params, "tick_height_mm", 0.8, (0.4, 2.5))?;
    let tick_style = choice(params, "tick_style", "raised", &["raised", "recessed"])?;
    let label = string_opt(params, "label", "GAIN", 16)?;
    let font = string_opt(params, "font", "", 128)?;

    if bore_diameter_mm >= outer_diameter_mm - 12.0 {
        return Err(field(
            "bore_diameter_mm",
            "center bore leaves too little radial room for graduation ticks",
        ));
    }
    if tick_style == "recessed" && tick_height_mm >= thickness_mm - 0.8 {
        return Err(field(
            "tick_height_mm",
            "recessed tick depth must leave at least 0.8 mm plate thickness",
        ));
    }

    Ok(DialScaleRequest {
        outer_diameter_mm,
        bore_diameter_mm,
        thickness_mm,
        sweep_deg,
        major_ticks,
        minor_per_major,
        tick_height_mm,
        tick_style,
        label,
        font,
    })
}

pub fn dial_steps(r: &DialScaleRequest, x0: f64) -> Vec<Step> {
    let rad = r.outer_diameter_mm / 2.0;
    let cx = x0 + rad;
    let cy = rad;
    let mut steps = vec![cylinder_step(
        0,
        true,
        "Dial Scale",
        [cx, cy, 0.0],
        r.outer_diameter_mm,
        r.thickness_mm,
        "new",
    )];

    if r.bore_diameter_mm > 0.0 {
        steps.push(cylinder_step(
            0,
            false,
            "",
            [cx, cy, -OVERRUN],
            r.bore_diameter_mm,
            r.thickness_mm + 2.0 * OVERRUN,
            "cut",
        ));
    }

    let z_sketch = if r.tick_style == "recessed" {
        r.thickness_mm - r.tick_height_mm
    } else {
        r.thickness_mm
    };
    let extrude_op = if r.tick_style == "recessed" {
        "cut"
    } else {
        "join"
    };
    let extrude_dist = if r.tick_style == "recessed" {
        r.tick_height_mm + OVERRUN
    } else {
        r.tick_height_mm
    };

    steps.push(xy_sketch_step([cx, cy, z_sketch]));

    let r_outer = (rad - 2.0).max(6.0);
    let major_len = (rad * 0.22).clamp(3.5, 9.0);
    let minor_len = major_len * 0.55;
    let major_w = 1.4_f64;
    let minor_w = 0.8_f64;

    let total_intervals = (r.major_ticks - 1) * (r.minor_per_major + 1);
    let start_deg = 90.0 + r.sweep_deg / 2.0;
    let step_deg = if total_intervals > 0 {
        r.sweep_deg / f64::from(total_intervals)
    } else {
        0.0
    };

    for idx in 0..=total_intervals {
        if r.sweep_deg >= 359.9 && idx == total_intervals {
            continue;
        }
        let is_major = idx % (r.minor_per_major + 1) == 0;
        let len = if is_major { major_len } else { minor_len };
        let half_w = (if is_major { major_w } else { minor_w }) / 2.0;
        let r_in = (r_outer - len).max(r.bore_diameter_mm / 2.0 + 1.5);
        let ang = (start_deg - f64::from(idx) * step_deg).to_radians();
        let (ca, sa) = (ang.cos(), ang.sin());
        let (nx, ny) = (-sa * half_w, ca * half_w);
        let p0 = [round(r_in * ca - nx), round(r_in * sa - ny)];
        let p1 = [round(r_outer * ca - nx), round(r_outer * sa - ny)];
        let p2 = [round(r_outer * ca + nx), round(r_outer * sa + ny)];
        let p3 = [round(r_in * ca + nx), round(r_in * sa + ny)];
        steps.push(Step {
            command: "sketch.line",
            params: json!({ "points": [p0, p1, p2, p3], "closed": true }),
            part: NO_BODY,
            creates: false,
        });
    }

    steps.push(finish_sketch_step());
    steps.push(Step {
        command: "solid.extrude",
        params: json!({
            "sketch": "$sketch:0",
            "distance": round(extrude_dist),
            "operation": extrude_op,
        }),
        part: 0,
        creates: false,
    });

    if !r.label.trim().is_empty() {
        let label_y = -(rad * 0.45).max(r.bore_diameter_mm / 2.0 + 4.5);
        let font_h = (rad * 0.18).clamp(3.5, 9.0);
        steps.extend([
            xy_sketch_step([cx, cy, r.thickness_mm]),
            Step {
                command: "sketch.text",
                params: lettering(&r.font, json!({
                    "text": r.label.trim(),
                    "at": [0.0, round(label_y)],
                    "align": "center",
                    "vertical_align": "middle",
                    "height": round(font_h),
                })),
                part: NO_BODY,
                creates: false,
            },
            finish_sketch_step(),
            Step {
                command: "solid.extrude",
                params: json!({
                    "sketch": "$sketch:1",
                    "distance": round(r.tick_height_mm),
                    "operation": "join",
                }),
                part: 0,
                creates: false,
            },
        ]);
    }

    steps
}

pub fn linear_request(params: &Value) -> Result<LinearScaleRequest, PlanError> {
    let length_mm = number(params, "length_mm", 120.0, (40.0, 300.0))?;
    let width_mm = number(params, "width_mm", 26.0, (14.0, 60.0))?;
    let thickness_mm = number(params, "thickness_mm", 3.0, (1.5, 8.0))?;
    let major_divisions = integer(params, "major_divisions", 10, (2, 20))?;
    let subdivisions = integer(params, "subdivisions", 2, (1, 4))?;
    let tick_height_mm = number(params, "tick_height_mm", 0.8, (0.4, 2.0))?;
    let label = string_opt(params, "label", "MM", 12)?;
    let font = string_opt(params, "font", "", 128)?;
    let mounting_holes_mm = number(params, "mounting_holes_mm", 3.2, (0.0, 8.0))?;

    Ok(LinearScaleRequest {
        length_mm,
        width_mm,
        thickness_mm,
        major_divisions,
        subdivisions,
        tick_height_mm,
        label,
        font,
        mounting_holes_mm,
    })
}

/// Plate left free at each end of the graduation, for the mounting holes.
const LINEAR_MARGIN: f64 = 12.0;

fn linear_span(r: &LinearScaleRequest) -> f64 {
    (r.length_mm - 2.0 * LINEAR_MARGIN).max(16.0)
}

pub fn linear_steps(r: &LinearScaleRequest, x0: f64) -> Vec<Step> {
    let mut steps = vec![block_step(
        0,
        true,
        "Linear Scale",
        [x0, 0.0, 0.0],
        [x0 + r.length_mm, r.width_mm, r.thickness_mm],
        "new",
    )];

    let margin_x = LINEAR_MARGIN;
    let span = linear_span(r);
    let total_ticks = r.major_divisions * r.subdivisions;
    let y_top = r.width_mm - 1.5;
    let major_len = (r.width_mm * 0.34).clamp(4.0, 10.0);
    let minor_len = major_len * 0.55;

    for i in 0..=total_ticks {
        let is_major = i % r.subdivisions == 0;
        let len = if is_major { major_len } else { minor_len };
        let w = if is_major { 1.2 } else { 0.7 };
        let tx = x0 + margin_x + span * (f64::from(i) / f64::from(total_ticks));
        steps.push(block_step(
            0,
            false,
            "",
            [tx - w / 2.0, y_top - len, r.thickness_mm - 0.1],
            [tx + w / 2.0, y_top, r.thickness_mm + r.tick_height_mm],
            "join",
        ));
    }

    if r.mounting_holes_mm > 0.0 {
        for hx in [x0 + 6.0, x0 + r.length_mm - 6.0] {
            steps.push(cylinder_step(
                0,
                false,
                "",
                [hx, r.width_mm / 2.0, -OVERRUN],
                r.mounting_holes_mm,
                r.thickness_mm + 2.0 * OVERRUN,
                "cut",
            ));
        }
    }

    if !r.label.trim().is_empty() {
        steps.extend([
            xy_sketch_step([x0, 0.0, r.thickness_mm]),
            Step {
                command: "sketch.text",
                params: lettering(&r.font, json!({
                    "text": r.label.trim(),
                    "at": [round(r.length_mm / 2.0), round(r.width_mm * 0.28)],
                    "align": "center",
                    "vertical_align": "middle",
                    "height": round((r.width_mm * 0.22).clamp(3.5, 8.0)),
                })),
                part: NO_BODY,
                creates: false,
            },
            finish_sketch_step(),
            Step {
                command: "solid.extrude",
                params: json!({
                    "sketch": "$sketch:0",
                    "distance": round(r.tick_height_mm),
                    "operation": "join",
                }),
                part: 0,
                creates: false,
            },
        ]);
    }

    steps
}

pub fn dial_reply(r: &DialScaleRequest, name: &str) -> Value {
    json!({
        "body": name,
        "outer_diameter_mm": round(r.outer_diameter_mm),
        "major_ticks": r.major_ticks,
        "sweep_deg": round(r.sweep_deg),
    })
}

pub fn linear_reply(r: &LinearScaleRequest, name: &str) -> Value {
    json!({
        "body": name,
        "length_mm": round(r.length_mm),
        "major_divisions": r.major_divisions,
    })
}

pub fn dialog_patches(entry: &str, values: &Value, saved_tick_h: Option<f64>) -> Value {
    let mut patched = values.clone();
    if patched.get("tick_height_mm").is_none()
        && let Some(h) = saved_tick_h
        && let Some(obj) = patched.as_object_mut()
    {
        obj.insert("tick_height_mm".into(), json!(h));
    }

    let mut out = match entry {
        "dial-scale" => {
            let Ok(r) = dial_request(&patched) else {
                return json!({});
            };
            let intervals = (r.major_ticks - 1) * (r.minor_per_major + 1);
            let step_deg = r.sweep_deg / intervals.max(1) as f64;
            let scale_r = r.outer_diameter_mm * 0.42;
            let arc_pitch = scale_r * step_deg.to_radians();
            json!({
                "sweep_deg": {
                    "hint": format!(
                        "Step: {:.2}° | Arc pitch: {:.2} mm ({} total ticks)",
                        step_deg, arc_pitch, intervals + 1
                    )
                }
            })
        }
        "linear-scale" => {
            let Ok(r) = linear_request(&patched) else {
                return json!({});
            };
            let intervals = r.major_divisions * r.subdivisions;
            let pitch = linear_span(&r) / intervals.max(1) as f64;
            json!({
                "major_divisions": {
                    "hint": format!(
                        "Tick pitch: {:.2} mm ({} ticks)",
                        pitch, intervals + 1
                    )
                }
            })
        }
        _ => json!({}),
    };

    if let Some(h) = saved_tick_h
        && (0.4..=2.5).contains(&h)
        && let Some(obj) = out.as_object_mut()
    {
        obj.insert("tick_height_mm".into(), json!({ "default": h }));
    }
    out
}
