use proto::messages::{CinematicEasing, CinematicMove, RoomObjectRef};
use ui::animation::easing::{Easing, lerp};

const FOLLOW_RATE: f64 = 6.0;
const FOLLOW_MIN_SPEED: f64 = 60.0;
const MIN_MOVE_MS: i32 = 100;
const PERCENT: f64 = 100.0;
const MIN_PERCENT: i32 = 1;

pub trait Stage {
    fn scale(&self) -> f64;
    fn set_scale(&mut self, scale: f64);
    fn focus(&self) -> [f64; 2];
    fn set_focus(&mut self, focus: [f64; 2]);
    fn point(&self, location: [f64; 3]) -> Option<[f64; 2]>;
    fn middle(&mut self, object: RoomObjectRef) -> Option<[f64; 2]>;
    fn body(&mut self, object: RoomObjectRef) -> Option<[f64; 2]>;
}

#[derive(Debug, Clone, Copy, PartialEq)]
struct Zoom {
    from: f64,
    to: f64,
    duration_ms: f64,
    elapsed_ms: f64,
}

#[derive(Debug, Clone, Copy, PartialEq)]
struct Travel {
    from: [f64; 2],
    location: [f64; 3],
    target: RoomObjectRef,
    offset: Option<[f64; 2]>,
    duration_ms: f64,
    elapsed_ms: f64,
    easing: Easing,
}

#[derive(Debug, Clone, Copy, PartialEq)]
struct Tremor {
    duration_ms: f64,
    elapsed_ms: f64,
    strength: f64,
}

#[derive(Debug, Clone, Copy, PartialEq, Default)]
enum Motion {
    #[default]
    Still,
    Travel(Travel),
    Follow(RoomObjectRef),
}

#[derive(Debug, Default)]
pub struct Camera {
    zoom: Option<Zoom>,
    motion: Motion,
    tremor: Option<Tremor>,
}

fn easing(easing: CinematicEasing) -> Easing {
    match easing {
        CinematicEasing::Linear => Easing::Linear,
        CinematicEasing::EaseIn => Easing::EaseIn,
        CinematicEasing::EaseOut => Easing::EaseOut,
        CinematicEasing::EaseInOut => Easing::EaseInOut,
    }
}

pub fn percent(value: i32) -> f64 {
    f64::from(value.max(MIN_PERCENT)) / PERCENT
}

impl Camera {
    pub fn is_zooming(&self) -> bool {
        self.zoom.is_some()
    }

    pub fn stop_zoom(&mut self) {
        self.zoom = None;
    }

    pub fn rest(&mut self) {
        self.motion = Motion::Still;
        self.tremor = None;
    }

    pub fn zoom(&mut self, stage: &mut impl Stage, to: f64, duration_ms: i32) {
        if duration_ms <= 0 {
            self.zoom = None;
            stage.set_scale(to);
        } else {
            self.zoom = Some(Zoom { from: stage.scale(), to, duration_ms: f64::from(duration_ms), elapsed_ms: 0.0 });
        }
    }

    pub fn travel(&mut self, stage: &impl Stage, order: &CinematicMove) {
        self.motion = Motion::Travel(Travel {
            from: stage.focus(),
            location: order.location,
            target: order.target,
            offset: None,
            duration_ms: f64::from(order.duration_ms.max(MIN_MOVE_MS)),
            elapsed_ms: 0.0,
            easing: easing(order.easing),
        });
    }

    pub fn follow(&mut self, target: RoomObjectRef) {
        self.motion = Motion::Follow(target);
    }

    pub fn tremble(&mut self, duration_ms: i32, strength: i32) {
        let tremor = Tremor { duration_ms: f64::from(duration_ms), elapsed_ms: 0.0, strength: f64::from(strength) };
        self.tremor = Some(tremor).filter(|t| t.duration_ms > 0.0);
    }

    pub fn advance(&mut self, stage: &mut impl Stage, dt_ms: f64) -> [f64; 2] {
        self.advance_zoom(stage, dt_ms);
        self.advance_motion(stage, dt_ms);
        self.advance_tremor(stage.scale(), dt_ms)
    }

    fn advance_zoom(&mut self, stage: &mut impl Stage, dt_ms: f64) {
        let Some(zoom) = &mut self.zoom else { return };
        zoom.elapsed_ms += dt_ms;
        let t = (zoom.elapsed_ms / zoom.duration_ms).min(1.0);
        stage.set_scale(lerp(zoom.from.ln(), zoom.to.ln(), t).exp());
        if t >= 1.0 {
            self.zoom = None;
        }
    }

    fn advance_motion(&mut self, stage: &mut impl Stage, dt_ms: f64) {
        match &mut self.motion {
            Motion::Still => {}
            Motion::Travel(travel) => {
                travel.elapsed_ms += dt_ms;
                let t = (travel.elapsed_ms / travel.duration_ms).min(1.0);
                if travel.offset.is_none() {
                    travel.offset = stage.middle(travel.target);
                }
                if let Some([x, y]) = stage.point(travel.location) {
                    let [dx, dy] = travel.offset.unwrap_or_default();
                    let eased = travel.easing.apply(t);
                    stage.set_focus([lerp(travel.from[0], x + dx, eased), lerp(travel.from[1], y + dy, eased)]);
                }
                if t >= 1.0 {
                    self.motion = Motion::Still;
                }
            }
            Motion::Follow(target) if dt_ms > 0.0 => {
                let Some([x, y]) = stage.body(*target) else {
                    self.motion = Motion::Still;
                    return;
                };
                let [fx, fy] = stage.focus();
                let distance = (x - fx).hypot(y - fy) * stage.scale();
                if distance > 0.0 {
                    let seconds = dt_ms / 1000.0;
                    let step = (1.0 - (-FOLLOW_RATE * seconds).exp()).max(FOLLOW_MIN_SPEED * seconds / distance).min(1.0);
                    stage.set_focus([lerp(fx, x, step), lerp(fy, y, step)]);
                }
            }
            Motion::Follow(_) => {}
        }
    }

    fn advance_tremor(&mut self, scale: f64, dt_ms: f64) -> [f64; 2] {
        let Some(tremor) = &mut self.tremor else { return [0.0, 0.0] };
        tremor.elapsed_ms += dt_ms;
        let left = (1.0 - tremor.elapsed_ms / tremor.duration_ms).max(0.0);
        let reach = tremor.strength * scale * left;
        let shift = [(tremor.elapsed_ms * 0.113).sin() * reach, (tremor.elapsed_ms * 0.157 + 1.3).sin() * reach];
        if left == 0.0 {
            self.tremor = None;
        }
        shift
    }
}

#[cfg(test)]
mod tests {
    use proto::messages::RoomObjectCategory;

    use super::*;

    const CHAIR: RoomObjectRef = RoomObjectRef { category: RoomObjectCategory::Furniture, id: 1 };

    struct Set {
        scale: f64,
        focus: [f64; 2],
        chair: Option<[f64; 2]>,
    }

    impl Stage for Set {
        fn scale(&self) -> f64 {
            self.scale
        }
        fn set_scale(&mut self, scale: f64) {
            self.scale = scale;
        }
        fn focus(&self) -> [f64; 2] {
            self.focus
        }
        fn set_focus(&mut self, focus: [f64; 2]) {
            self.focus = focus;
        }
        fn point(&self, location: [f64; 3]) -> Option<[f64; 2]> {
            Some([location[0] * 10.0, location[1] * 10.0])
        }
        fn middle(&mut self, _: RoomObjectRef) -> Option<[f64; 2]> {
            Some([0.0, -20.0])
        }
        fn body(&mut self, _: RoomObjectRef) -> Option<[f64; 2]> {
            self.chair
        }
    }

    fn stage() -> Set {
        Set { scale: 1.0, focus: [0.0, 0.0], chair: Some([300.0, 0.0]) }
    }

    #[test]
    fn zoom_moves_in_even_ratios() {
        let (mut camera, mut stage) = (Camera::default(), stage());
        camera.zoom(&mut stage, 4.0, 100);
        camera.advance(&mut stage, 50.0);
        assert!((stage.scale - 2.0).abs() < 1e-9);
        camera.advance(&mut stage, 50.0);
        assert!((stage.scale - 4.0).abs() < 1e-9 && !camera.is_zooming());
        camera.zoom(&mut stage, 1.0, -5);
        assert_eq!((stage.scale, camera.is_zooming()), (1.0, false));
        assert_eq!((percent(150), percent(0)), (1.5, 0.01));
    }

    #[test]
    fn travel_ends_centred_on_the_object_at_its_location() {
        let (mut camera, mut stage) = (Camera::default(), stage());
        let order = CinematicMove { duration_ms: 200, easing: CinematicEasing::EaseIn, location: [10.0, 4.0, 0.0], target: CHAIR };
        camera.travel(&stage, &order);
        camera.advance(&mut stage, 100.0);
        assert_eq!(stage.focus, [12.5, 2.5]);
        camera.advance(&mut stage, 100.0);
        assert_eq!((stage.focus, camera.motion), ([100.0, 20.0], Motion::Still));
    }

    #[test]
    fn following_closes_in_and_stops_when_the_object_leaves() {
        let (mut camera, mut stage) = (Camera::default(), stage());
        camera.follow(CHAIR);
        for _ in 0..200 {
            camera.advance(&mut stage, 16.0);
        }
        assert_eq!(stage.focus, [300.0, 0.0]);
        stage.chair = None;
        camera.advance(&mut stage, 16.0);
        assert_eq!(camera.motion, Motion::Still);
    }

    #[test]
    fn a_tremor_settles_to_nothing() {
        let (mut camera, mut stage) = (Camera::default(), stage());
        camera.tremble(100, 8);
        assert_ne!(camera.advance(&mut stage, 10.0), [0.0, 0.0]);
        assert_eq!(camera.advance(&mut stage, 90.0), [0.0, 0.0]);
        assert!(camera.tremor.is_none());
    }
}
