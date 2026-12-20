use super::easing::ease_out_bounce;

pub fn flight_ms(dx: f32, dy: f32, base_ms: f32) -> f32 {
    let distance = (dx * dx + dy * dy).sqrt().max(1.0);
    (base_ms - (1.0 / distance * 100.0 * base_ms * 0.5).abs()).max(0.0)
}

pub fn jump(delta: (f32, f32), height: f32, jumps: f32, t: f32) -> (f32, f32) {
    (delta.0 * t, -height * (t * std::f32::consts::PI * jumps).sin().abs() + delta.1 * t)
}

pub fn drop_bounce(height: f32, t: f32) -> f32 {
    -height + ease_out_bounce(f64::from(t)) as f32 * height
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn far_flights_take_longer_and_never_go_negative() {
        assert!(flight_ms(400.0, 300.0, 500.0) > flight_ms(30.0, 40.0, 500.0));
        assert_eq!(flight_ms(500.0, 0.0, 500.0), 450.0);
        assert_eq!(flight_ms(10.0, 0.0, 500.0), 0.0);
    }

    #[test]
    fn jump_arcs_up_and_lands_on_the_target() {
        let (x, y) = jump((200.0, 100.0), 100.0, 1.0, 0.5);
        assert_eq!(x, 100.0);
        assert!((y - (50.0 - 100.0)).abs() < 1e-3);
        let (x, y) = jump((200.0, 100.0), 100.0, 1.0, 1.0);
        assert!((x - 200.0).abs() < 1e-3 && (y - 100.0).abs() < 1e-3);
    }

    #[test]
    fn bounce_starts_raised_and_settles() {
        assert_eq!(drop_bounce(12.0, 0.0), -12.0);
        assert!(drop_bounce(12.0, 1.0).abs() < 0.05);
    }
}
