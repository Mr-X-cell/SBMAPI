use std::sync::Mutex;
use std::collections::HashMap;

// --- C-Compatible Data Structures ---

#[repr(C)]
pub struct Vector2 {
    pub x: f64,
    pub y: f64,
}

#[repr(C)]
pub struct RailResult {
    pub is_active: f64,      // 1.0 if locked/active, 0.0 if free
    pub target_x: f64,       // Snapped X position
    pub target_y: f64,       // Snapped Y position
    pub target_vx: f64,      // New X velocity
    pub target_vy: f64,      // New Y velocity
    pub spin_deduction: f64, // Spin cost to deduct on lock frame
    pub is_launched: f64,    // 1.0 on ejection/launch frame
}

#[derive(Clone, Copy, Debug)]
struct BladeRailState {
    is_on_rail: bool,
    speed: f64,
    direction: f64,
    current_angle: f64,
    spin_charged: bool,
}

lazy_static::lazy_static! {
    static ref BLADE_STATES: Mutex<HashMap<u64, BladeRailState>> = Mutex::new(HashMap::new());
}

// ==========================================================
// 1. TRIGONOMETRY & ANGLE HELPERS
// ==========================================================

#[no_mangle]
pub extern "C" fn math_hypot(x: f64, y: f64) -> f64 {
    x.hypot(y)
}

#[no_mangle]
pub extern "C" fn math_atan2(y: f64, x: f64) -> f64 {
    y.atan2(x)
}

#[no_mangle]
pub extern "C" fn math_cos(rad: f64) -> f64 {
    rad.cos()
}

#[no_mangle]
pub extern "C" fn math_sin(rad: f64) -> f64 {
    rad.sin()
}

#[no_mangle]
pub extern "C" fn math_deg_to_rad(deg: f64) -> f64 {
    deg.to_radians()
}

#[no_mangle]
pub extern "C" fn math_rad_to_deg(rad: f64) -> f64 {
    rad.to_degrees()
}

#[no_mangle]
pub extern "C" fn math_angle_wrap(deg: f64) -> f64 {
    deg.rem_euclid(360.0)
}

/// Shortest angular distance between two angles in degrees (accounting for 360 wrap)
#[no_mangle]
pub extern "C" fn math_angle_diff(a: f64, b: f64) -> f64 {
    let diff = (a - b + 180.0).rem_euclid(360.0) - 180.0;
    if diff < -180.0 { diff + 360.0 } else { diff }
}

// ==========================================================
// 2. VECTOR2 ALGEBRA
// ==========================================================

#[no_mangle]
pub extern "C" fn math_vec_len(x: f64, y: f64) -> f64 {
    x.hypot(y)
}

#[no_mangle]
pub extern "C" fn math_vec_normalize(x: f64, y: f64) -> Vector2 {
    let len = x.hypot(y).max(0.00001);
    Vector2 { x: x / len, y: y / len }
}

#[no_mangle]
pub extern "C" fn math_vec_dot(x1: f64, y1: f64, x2: f64, y2: f64) -> f64 {
    x1 * x2 + y1 * y2
}

#[no_mangle]
pub extern "C" fn math_vec_cross(x1: f64, y1: f64, x2: f64, y2: f64) -> f64 {
    x1 * y2 - y1 * x2
}

#[no_mangle]
pub extern "C" fn math_vec_rotate(x: f64, y: f64, rad: f64) -> Vector2 {
    let cos_t = rad.cos();
    let sin_t = rad.sin();
    Vector2 {
        x: x * cos_t - y * sin_t,
        y: x * sin_t + y * cos_t,
    }
}

/// Reflects a velocity vector (vx, vy) off a surface normal (nx, ny)
#[no_mangle]
pub extern "C" fn math_vec_reflect(vx: f64, vy: f64, nx: f64, ny: f64) -> Vector2 {
    let dot = vx * nx + vy * ny;
    Vector2 {
        x: vx - 2.0 * dot * nx,
        y: vy - 2.0 * dot * ny,
    }
}

// ==========================================================
// 3. UTILITY & GEOMETRY
// ==========================================================

#[no_mangle]
pub extern "C" fn math_lerp(a: f64, b: f64, t: f64) -> f64 {
    a + (b - a) * t.clamp(0.0, 1.0)
}

#[no_mangle]
pub extern "C" fn math_clamp(val: f64, min: f64, max: f64) -> f64 {
    val.clamp(min, max)
}

/// Checks if a point (px, py) is inside a circular sector
#[no_mangle]
pub extern "C" fn math_point_in_sector(
    px: f64, py: f64, cx: f64, cy: f64, 
    r_min: f64, r_max: f64, start_deg: f64, end_deg: f64
) -> f64 {
    let dx = px - cx;
    let dy = py - cy;
    let dist = dx.hypot(dy);

    if dist < r_min || dist > r_max { return 0.0; }

    let deg = dy.atan2(dx).to_degrees().rem_euclid(360.0);
    let in_s1 = deg >= start_deg && deg <= end_deg;
    
    if in_s1 { 1.0 } else { 0.0 }
}

/// Calculates a point along a Cubic Bezier Curve (p0 -> p1 -> p2 -> p3) at progress t (0.0 to 1.0)
#[no_mangle]
pub extern "C" fn math_bezier_cubic(
    p0x: f64, p0y: f64, p1x: f64, p1y: f64, 
    p2x: f64, p2y: f64, p3x: f64, p3y: f64, t: f64
) -> Vector2 {
    let u = 1.0 - t.clamp(0.0, 1.0);
    let tt = t * t;
    let uu = u * u;
    let uuu = uu * u;
    let ttt = tt * t;

    let x = uuu * p0x + 3.0 * uu * t * p1x + 3.0 * u * tt * p2x + ttt * p3x;
    let y = uuu * p0y + 3.0 * uu * t * p1y + 3.0 * u * tt * p2y + ttt * p3y;

    Vector2 { x, y }
}

// ==========================================================
// 4. FAST NATIVE X-RAIL CALCULATION
// ==========================================================

#[no_mangle]
pub extern "C" fn calculate_xtreme_dash_native(
    id: f64, bx: f64, by: f64, cx: f64, cy: f64, arena_size: f64,
    hsp: f64, vsp: f64, radius_mult: f64, s1_start: f64, s1_end: f64,
    s2_start: f64, s2_end: f64, direction: f64, spin_cost: f64
) -> RailResult {
    let mut res = RailResult {
        is_active: 0.0, target_x: 0.0, target_y: 0.0,
        target_vx: 0.0, target_vy: 0.0, spin_deduction: 0.0, is_launched: 0.0,
    };

    if id <= 0.0 { return res; }
    let key = id as u64;

    let r_rail = arena_size * radius_mult;
    let dx = bx - cx;
    let dy = by - cy;
    let dist = dx.hypot(dy);
    let theta = dy.atan2(dx);
    let deg = theta.to_degrees().rem_euclid(360.0);

    let is_in_sector = (deg >= s1_start && deg <= s1_end) 
        || (s2_start != s2_end && deg >= s2_start && deg <= s2_end);

    let mut states = BLADE_STATES.lock().unwrap();
    let state = states.entry(key).or_insert(BladeRailState {
        is_on_rail: false, speed: 0.0, direction, current_angle: 0.0, spin_charged: false,
    });

    // Entry Phase
    if !state.is_on_rail {
        let incoming_v = hsp.hypot(vsp);
        if dist > r_rail * 0.94 && dist < r_rail * 1.06 && is_in_sector && incoming_v >= 11.0 {
            state.is_on_rail = true;
            state.current_angle = theta;
            state.speed = incoming_v * 1.25;
            
            if !state.spin_charged && spin_cost > 0.0 {
                res.spin_deduction = spin_cost;
                state.spin_charged = true;
            }
        }
    }

    // Active Phase
    if state.is_on_rail {
        state.current_angle += state.direction * (state.speed / r_rail);
        state.speed = (state.speed + 0.28).min(26.0);

        res.is_active = 1.0;
        res.target_x = cx + r_rail * state.current_angle.cos();
        res.target_y = cy + r_rail * state.current_angle.sin();
        res.target_vx = -state.current_angle.sin() * state.direction * state.speed;
        res.target_vy = state.current_angle.cos() * state.direction * state.speed;

        // Ejection Phase
        let cur_deg = state.current_angle.to_degrees().rem_euclid(360.0);
        let still_in_sector = (cur_deg >= s1_start && cur_deg <= s1_end) 
            || (s2_start != s2_end && cur_deg >= s2_start && cur_deg <= s2_end);

        if !still_in_sector {
            state.is_on_rail = false;
            state.spin_charged = false;

            let tangent_x = -state.current_angle.sin() * state.direction;
            let tangent_y = state.current_angle.cos() * state.direction;
            let inward_x = -state.current_angle.cos();
            let inward_y = -state.current_angle.sin();

            let launch_x = tangent_x * 0.6 + inward_x * 0.8;
            let launch_y = tangent_y * 0.6 + inward_y * 0.8;
            let len = launch_x.hypot(launch_y).max(0.001);

            res.target_vx = (launch_x / len) * state.speed * 1.6;
            res.target_vy = (launch_y / len) * state.speed * 1.6;
            res.is_launched = 1.0;
        }
    }

    res
}

#[no_mangle]
#[allow(non_snake_case)]
pub extern "system" fn DllMain(_: *mut std::ffi::c_void, _: u32, _: *mut std::ffi::c_void) -> i32 {
    1 // Immediate return to avoid Loader Lock
}