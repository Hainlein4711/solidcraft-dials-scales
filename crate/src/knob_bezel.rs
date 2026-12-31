use serde_json::{Value, json};

use crate::common::{
    NO_BODY, OVERRUN, PlanError, Step, block_step, choice, cylinder_step, field,
    finish_sketch_step, integer, number, round, xy_sketch_step,
};

#[derive(Debug, Clone, PartialEq)]
pub struct KnobRequest {
    pub diameter_mm: f64,
    pub height_mm: f64,
    pub skirt_diameter_mm: f64,
    pub skirt_height_mm: f64,
    pub shaft_diameter_mm: f64,
    pub shaft_depth_mm: f64,
    pub flute_count: u32,
    pub pointer_style: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct BezelRequest {
    pub window_width_mm: f64,
    pub window_height_mm: f64,
    pub frame_width_mm: f64,
    pub depth_mm: f64,
    pub corner_radius_mm: f64,
    pub hole_diameter_mm: f64,
}

pub fn knob_request(params: &Value) -> Result<KnobRequest, PlanError> {
    let diameter_mm = number(params, "diameter_mm", 28.0, (12.0, 80.0))?;
    let height_mm = number(params, "height_mm", 20.0, (10.0, 45.0))?;
    let skirt_diameter_mm = number(params, "skirt_diameter_mm", 34.0, (0.0, 90.0))?;
    let skirt_height_mm = number(params, "skirt_height_mm", 4.0, (2.0, 10.0))?;
    let shaft_diameter_mm = number(params, "shaft_diameter_mm", 6.2, (3.0, 16.0))?;
    let shaft_depth_mm = number(params, "shaft_depth_mm", 14.0, (5.0, 35.0))?;
    let flute_count = integer(params, "flute_count", 16, (0, 32))?;
    let pointer_style = choice(params, "pointer_style", "rib", &["rib", "notch", "none"])?;

    if shaft_diameter_mm >= diameter_mm - 4.0 {
        return Err(field(
            "shaft_diameter_mm",
            "shaft bore must leave at least 2 mm wall around the knob",
        ));
    }
    if shaft_depth_mm > height_mm - 2.5 {
        return Err(field(
            "shaft_depth_mm",
            "shaft bore must leave at least 2.5 mm solid top cap",
        ));
    }

    Ok(KnobRequest {
        diameter_mm,
        height_mm,
        skirt_diameter_mm,
        skirt_height_mm,
        shaft_diameter_mm,
        shaft_depth_mm,
        flute_count,
        pointer_style,
    })
}

pub fn knob_steps(r: &KnobRequest, x0: f64) -> Vec<Step> {
    let outer = r.skirt_diameter_mm.max(r.diameter_mm);
    let cx = x0 + outer / 2.0;
    let cy = outer / 2.0;

    let mut steps = vec![cylinder_step(
        0,
        true,
        "Control Knob",
        [cx, cy, 0.0],
        r.diameter_mm,
        r.height_mm,
        "new",
    )];

    if r.skirt_diameter_mm > r.diameter_mm + 1.0 {
        steps.push(cylinder_step(
            0,
            false,
            "",
            [cx, cy, 0.0],
            r.skirt_diameter_mm,
            r.skirt_height_mm,
            "join",
        ));
    }

    if r.flute_count > 0 {
        let rad = r.diameter_mm / 2.0;
        let flute_d = (r.diameter_mm * 0.09).clamp(1.6, 3.6);
        let z0 = if r.skirt_diameter_mm > r.diameter_mm + 1.0 {
            r.skirt_height_mm
        } else {
            0.0
        };
        let fh = (r.height_mm - z0) + OVERRUN;
        for i in 0..r.flute_count {
            let ang = (2.0 * std::f64::consts::PI * f64::from(i)) / f64::from(r.flute_count);
            let fx = cx + rad * ang.cos();
            let fy = cy + rad * ang.sin();
            steps.push(cylinder_step(0, false, "", [fx, fy, z0], flute_d, fh, "cut"));
        }
    }

    match r.pointer_style.as_str() {
        "rib" => {
            steps.push(block_step(
                0,
                false,
                "",
                [cx - 1.2, cy + 2.0, r.height_mm - 0.2],
                [cx + 1.2, cy + r.diameter_mm * 0.44, r.height_mm + 1.5],
                "join",
            ));
        }
        "notch" => {
            steps.push(block_step(
                0,
                false,
                "",
                [cx - 1.2, cy + 2.0, r.height_mm - 1.5],
                [cx + 1.2, cy + r.diameter_mm * 0.48, r.height_mm + OVERRUN],
                "cut",
            ));
        }
        _ => {}
    }

    steps.push(cylinder_step(
        0,
        false,
        "",
        [cx, cy, -OVERRUN],
        r.shaft_diameter_mm,
        r.shaft_depth_mm + OVERRUN,
        "cut",
    ));

    steps
}

pub fn bezel_request(params: &Value) -> Result<BezelRequest, PlanError> {
    let window_width_mm = number(params, "window_width_mm", 68.0, (24.0, 160.0))?;
    let window_height_mm = number(params, "window_height_mm", 42.0, (16.0, 120.0))?;
    let frame_width_mm = number(params, "frame_width_mm", 12.0, (6.0, 25.0))?;
    let depth_mm = number(params, "depth_mm", 8.0, (3.0, 20.0))?;
    let corner_radius_mm = number(params, "corner_radius_mm", 5.0, (2.0, 16.0))?;
    let hole_diameter_mm = number(params, "hole_diameter_mm", 3.2, (0.0, 8.0))?;

    let ow = window_width_mm + 2.0 * frame_width_mm;
    let oh = window_height_mm + 2.0 * frame_width_mm;
    if corner_radius_mm >= ow.min(oh) * 0.45 {
        return Err(field(
            "corner_radius_mm",
            "corner radius is too large for the bezel frame",
        ));
    }

    Ok(BezelRequest {
        window_width_mm,
        window_height_mm,
        frame_width_mm,
        depth_mm,
        corner_radius_mm,
        hole_diameter_mm,
    })
}

pub fn bezel_steps(r: &BezelRequest, x0: f64) -> Vec<Step> {
    let ow = r.window_width_mm + 2.0 * r.frame_width_mm;
    let oh = r.window_height_mm + 2.0 * r.frame_width_mm;
    let mut steps = vec![
        xy_sketch_step([x0, 0.0, 0.0]),
        Step {
            command: "sketch.rectangle.rounded",
            params: json!({
                "p0": [0.0, 0.0],
                "p1": [round(ow), round(oh)],
                "radius": round(r.corner_radius_mm),
            }),
            part: NO_BODY,
            creates: false,
        },
        finish_sketch_step(),
        Step {
            command: "solid.extrude",
            params: json!({
                "sketch": "$sketch:0",
                "distance": round(r.depth_mm),
                "operation": "new",
                "body_name": "Meter Bezel",
            }),
            part: 0,
            creates: true,
        },
        // Viewing window cut
        block_step(
            0,
            false,
            "",
            [x0 + r.frame_width_mm, r.frame_width_mm, -OVERRUN],
            [
                x0 + r.frame_width_mm + r.window_width_mm,
                r.frame_width_mm + r.window_height_mm,
                r.depth_mm + OVERRUN,
            ],
            "cut",
        ),
        // Rear stepped recess
        block_step(
            0,
            false,
            "",
            [
                x0 + r.frame_width_mm * 0.55,
                r.frame_width_mm * 0.55,
                -OVERRUN,
            ],
            [
                x0 + ow - r.frame_width_mm * 0.55,
                oh - r.frame_width_mm * 0.55,
                r.depth_mm * 0.45,
            ],
            "cut",
        ),
    ];

    if r.hole_diameter_mm > 0.0 {
        let off = r.frame_width_mm * 0.45;
        for (hx, hy) in [
            (x0 + off, off),
            (x0 + ow - off, off),
            (x0 + off, oh - off),
            (x0 + ow - off, oh - off),
        ] {
            steps.push(cylinder_step(
                0,
                false,
                "",
                [hx, hy, -OVERRUN],
                r.hole_diameter_mm,
                r.depth_mm + 2.0 * OVERRUN,
                "cut",
            ));
        }
    }

    steps
}

pub fn knob_reply(r: &KnobRequest, name: &str) -> Value {
    json!({
        "body": name,
        "diameter_mm": round(r.diameter_mm),
        "height_mm": round(r.height_mm),
        "flute_count": r.flute_count,
    })
}

pub fn bezel_reply(r: &BezelRequest, name: &str) -> Value {
    json!({
        "body": name,
        "window_width_mm": round(r.window_width_mm),
        "window_height_mm": round(r.window_height_mm),
        "depth_mm": round(r.depth_mm),
    })
}
