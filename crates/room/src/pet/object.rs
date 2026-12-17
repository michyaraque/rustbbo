use super::figure::PetFigureData;

pub const POSTURE_DEFAULT: &str = "std";
const GESTURE_MS: f64 = 3000.0;

#[derive(Debug, Clone, Default)]
pub struct PetObject {
    pub direction: i32,
    pub posture: String,
    pub gesture: String,
    pub head_direction: Option<i32>,
    pub sleeping: bool,
    pub figure: PetFigureData,
    pub riding: bool,
    pub experience_timestamp: f64,
    pub gained_experience: i32,
    revision: u64,
    gesture_end: f64,
}

impl PetObject {
    pub fn new(figure: &str, direction: i32, riding: bool) -> Self {
        let mut pet = Self { direction, head_direction: Some(direction), ..Self::default() };
        pet.set_figure(figure, riding);
        pet
    }

    pub fn revision(&self) -> u64 {
        self.revision
    }

    fn touch(&mut self) {
        self.revision += 1;
    }

    pub fn set_posture(&mut self, posture: &str) {
        self.posture.clear();
        self.posture.push_str(posture);
        self.touch();
    }

    pub fn set_gesture(&mut self, gesture: &str, now_ms: f64) {
        self.gesture.clear();
        self.gesture.push_str(gesture);
        self.gesture_end = now_ms + GESTURE_MS;
        self.touch();
    }

    pub fn set_direction(&mut self, body: i32, head: i32) {
        self.direction = body;
        self.head_direction = Some(head);
        self.touch();
    }

    pub fn set_sleeping(&mut self, sleeping: bool) {
        self.sleeping = sleeping;
        self.touch();
    }

    pub fn set_figure(&mut self, figure: &str, riding: bool) {
        self.figure = PetFigureData::parse(figure);
        self.riding = riding;
        self.touch();
    }

    pub fn set_experience(&mut self, now_ms: f64, gained: i32) {
        self.experience_timestamp = now_ms;
        self.gained_experience = gained;
        self.touch();
    }

    pub fn update(&mut self, now_ms: f64) {
        if self.gesture_end > 0.0 && now_ms > self.gesture_end {
            self.gesture.clear();
            self.gesture_end = 0.0;
            self.touch();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn gestures_expire_after_three_seconds() {
        let mut pet = PetObject::new("0 1 ffffff", 90, false);
        pet.set_gesture("sml", 1000.0);
        let before = pet.revision();
        pet.update(3999.0);
        assert_eq!((pet.gesture.as_str(), pet.revision()), ("sml", before));
        pet.update(4001.0);
        assert_eq!(pet.gesture, "");
        assert!(pet.revision() > before);
        assert_eq!((pet.direction, pet.head_direction), (90, Some(90)));
    }
}
