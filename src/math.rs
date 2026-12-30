// Vector math on world positions and the segment against box test, shared by the bullets, the tracers and the
// headshots. Linked to: guns (flight, firing, quirks, headshot), bullets.

pub fn add(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [a[0] + b[0], a[1] + b[1], a[2] + b[2]]
}

pub fn sub(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

pub fn scale(a: [f64; 3], by: f64) -> [f64; 3] {
    [a[0] * by, a[1] * by, a[2] * by]
}

pub fn cross(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}

pub fn length(a: [f64; 3]) -> f64 {
    (a[0] * a[0] + a[1] * a[1] + a[2] * a[2]).sqrt()
}

pub fn distance(a: [f64; 3], b: [f64; 3]) -> f64 {
    length(sub(b, a))
}

// A vector too short to have a direction is returned unchanged.
pub fn normalize(v: [f64; 3]) -> [f64; 3] {
    let size = length(v);
    if size < 1e-9 {
        return v;
    }
    [v[0] / size, v[1] / size, v[2] / size]
}

// Where (0 to 1) the segment `from` -> `to` first enters the box grown by `margin`, if it does.
pub fn box_entry(from: [f64; 3], to: [f64; 3], corners: [[f64; 3]; 2], margin: f64) -> Option<f64> {
    let (mut enter, mut exit) = (0.0_f64, 1.0_f64);
    for axis in 0..3 {
        let low = corners[0][axis] - margin;
        let high = corners[1][axis] + margin;
        let step = to[axis] - from[axis];
        if step.abs() < 1e-12 {
            if from[axis] < low || from[axis] > high {
                return None;
            }
            continue;
        }
        let (a, b) = ((low - from[axis]) / step, (high - from[axis]) / step);
        enter = enter.max(a.min(b));
        exit = exit.min(a.max(b));
    }
    (enter <= exit).then_some(enter)
}
