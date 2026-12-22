use crate::direction::Direction360;
use crate::location::Location;
use crate::math::fast_square_root;
use crate::stage::HumanRef;
use proto::messages::games::{SnowballData, Trajectory};

const THROW_VELOCITY: i64 = 2000;
const INITIAL_HEIGHT: i64 = 3000;
const LONG_LOB_TIME_FACTOR: f64 = 2.0 / 1.414 / THROW_VELOCITY as f64;
const SHORT_LOB_TIME_FACTOR: f64 = 2.236 / 2.0 / THROW_VELOCITY as f64;
const QUICK_THROW_RANGE: i64 = 20_000;
const SHORT_LOB_RANGE: i64 = 60_000;
const LONG_LOB_RANGE: i64 = 100_000;
const QUICK_THROW_CUTOFF: i64 = 42_000;
const AIM_PRECISION: i64 = 200;
const QUICK_THROW_HEIGHT_SCALE: i64 = 10;
const SHORT_LOB_HEIGHT_SCALE: i64 = 25;
const LONG_LOB_HEIGHT_SCALE: i64 = 50;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Snowball {
    pub id: i32,
    pub location: Location,
    pub direction: Direction360,
    pub trajectory: Trajectory,
    pub time_to_live: i64,
    pub(crate) planar_velocity: i64,
    pub(crate) parabola_offset: i64,
    pub(crate) thrower: Option<HumanRef>,
    pub(crate) thrower_id: i32,
    pub(crate) active: bool,
}

impl Snowball {
    pub(crate) const RADIUS: i64 = 400;

    pub(crate) fn from_data(data: &SnowballData, thrower: Option<HumanRef>) -> Self {
        Self {
            id: data.id,
            location: Location { x: data.x.into(), y: data.y.into(), z: data.z.into() },
            direction: Direction360::new(data.direction),
            trajectory: Trajectory(data.trajectory),
            time_to_live: data.time_to_live.into(),
            planar_velocity: data.planar_velocity.into(),
            parabola_offset: data.parabola_offset.into(),
            thrower,
            thrower_id: if thrower.is_some() { data.thrower } else { -1 },
            active: true,
        }
    }

    pub(crate) fn thrown(id: i32, from: Location, target: Location, trajectory: Trajectory, thrower: HumanRef, thrower_id: i32) -> Self {
        let (x, y) = ((target.x - from.x) / AIM_PRECISION, (target.y - from.y) / AIM_PRECISION);
        let distance = fast_square_root(x * x + y * y) * AIM_PRECISION;
        let trajectory = resolved(trajectory, distance);
        let (time_to_live, planar_velocity) = flight(trajectory, distance);
        Self {
            id,
            location: Location { z: INITIAL_HEIGHT, ..from },
            direction: Direction360::from_components(x, y).normalized(),
            trajectory,
            time_to_live,
            planar_velocity,
            parabola_offset: time_to_live / 2,
            thrower: Some(thrower),
            thrower_id,
            active: true,
        }
    }

    pub(crate) fn advance(&mut self) {
        self.time_to_live -= 1;
        let (x, y) = self.direction.base_vector();
        let time = self.time_to_live - self.parabola_offset;
        let arc = self.parabola_offset.saturating_mul(self.parabola_offset).saturating_sub(time.saturating_mul(time));
        let height = |scale: i64| arc.saturating_mul(scale).saturating_add(INITIAL_HEIGHT);
        let z = match self.trajectory {
            Trajectory::QUICK_THROW => height(QUICK_THROW_HEIGHT_SCALE).min(INITIAL_HEIGHT),
            Trajectory::SHORT_LOB => height(SHORT_LOB_HEIGHT_SCALE),
            _ => height(LONG_LOB_HEIGHT_SCALE),
        };
        self.location =
            Location { x: self.location.x + x * self.planar_velocity / 255, y: self.location.y + y * self.planar_velocity / 255, z };
    }

    pub(crate) fn hits(&self, center: Location, radius: i64, height: i64) -> bool {
        self.location.z < height && center.is_within(self.location, radius + Self::RADIUS)
    }

    pub(crate) fn variables(&self) -> [i64; 10] {
        [
            self.id.into(),
            self.location.x,
            self.location.y,
            self.location.z,
            self.direction.degrees().into(),
            self.trajectory.0.into(),
            self.time_to_live,
            self.thrower_id.into(),
            self.parabola_offset,
            self.planar_velocity,
        ]
    }
}

fn resolved(trajectory: Trajectory, distance: i64) -> Trajectory {
    match trajectory {
        Trajectory::DEFAULT if distance <= QUICK_THROW_CUTOFF => Trajectory::QUICK_THROW,
        Trajectory::DEFAULT if distance <= SHORT_LOB_RANGE => Trajectory::SHORT_LOB,
        Trajectory::DEFAULT => Trajectory::LONG_LOB,
        chosen => chosen,
    }
}

fn flight(trajectory: Trajectory, distance: i64) -> (i64, i64) {
    let lob = |range: i64, factor: f64| {
        let distance = distance.min(range);
        let time = (distance as f64 * factor) as i64;
        (time, if time == 0 { 0 } else { distance / time })
    };
    match trajectory {
        Trajectory::QUICK_THROW => (QUICK_THROW_RANGE / THROW_VELOCITY, THROW_VELOCITY),
        Trajectory::SHORT_LOB => lob(SHORT_LOB_RANGE, SHORT_LOB_TIME_FACTOR),
        Trajectory::LONG_LOB => lob(LONG_LOB_RANGE, LONG_LOB_TIME_FACTOR),
        _ => (0, 0),
    }
}
