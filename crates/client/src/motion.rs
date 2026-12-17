pub const JUMP_HEIGHT: f32 = 100.0;
pub const JUMP_OVERSHOOT_X: f32 = 20.0;
pub const BOUNCE_MS: f32 = 400.0;
pub const BOUNCE_HEIGHT: f32 = 12.0;
pub const BOUNCE_DELAY_MS: f32 = 8.0;
const FLIGHT_MS: f32 = 500.0;

pub fn flight_ms(dx: f32, dy: f32) -> f32 {
    let distance = (dx * dx + dy * dy).sqrt().max(1.0);
    (FLIGHT_MS - (1.0 / distance * 100.0 * FLIGHT_MS * 0.5).abs()).max(0.0)
}

pub fn jump(delta: (f32, f32), height: f32, jumps: f32, t: f32) -> (f32, f32) {
    (delta.0 * t, -height * (t * std::f32::consts::PI * jumps).sin().abs() + delta.1 * t)
}

pub fn bounce_offset(t: f32) -> f32 {
    let k = 7.5625;
    if t < 0.364 {
        k * t * t
    } else if t < 0.727 {
        let t = t - 0.545;
        k * t * t + 0.75
    } else if t < 0.909 {
        let t = t - 0.9091;
        k * t * t + 0.9375
    } else {
        let t = t - 0.955;
        k * t * t + 0.984375
    }
}

pub fn drop_bounce(height: f32, t: f32) -> f32 {
    -height + bounce_offset(t) * height
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn far_flights_take_longer_and_never_go_negative() {
        assert!(flight_ms(400.0, 300.0) > flight_ms(30.0, 40.0));
        assert_eq!(flight_ms(500.0, 0.0), 450.0);
        assert_eq!(flight_ms(10.0, 0.0), 0.0);
    }

    #[test]
    fn jump_arcs_up_and_lands_on_the_target() {
        let (x, y) = jump((200.0, 100.0), JUMP_HEIGHT, 1.0, 0.5);
        assert_eq!(x, 100.0);
        assert!((y - (50.0 - JUMP_HEIGHT)).abs() < 1e-3);
        let (x, y) = jump((200.0, 100.0), JUMP_HEIGHT, 1.0, 1.0);
        assert!((x - 200.0).abs() < 1e-3 && (y - 100.0).abs() < 1e-3);
    }

    #[test]
    fn bounce_starts_raised_and_settles() {
        assert_eq!(drop_bounce(BOUNCE_HEIGHT, 0.0), -BOUNCE_HEIGHT);
        assert!(drop_bounce(BOUNCE_HEIGHT, 1.0).abs() < 0.05);
    }
}
