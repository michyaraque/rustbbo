use super::number::NumberInput;
use super::slider::{Converter, SliderBar};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DelayMode {
    Standard,
    Precise,
}

impl DelayMode {
    pub fn asset(self) -> &'static str {
        match self {
            Self::Standard => "delay_standard",
            Self::Precise => "delay_precise",
        }
    }
}

const STANDARD_MAX: i32 = 120;
const PRECISE_MAX: i32 = 1200;
const PRECISE_PULSE: i32 = 50;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Delay {
    pub mode: DelayMode,
    pub standard: SliderBar,
    pub precise: SliderBar,
    pub number: NumberInput,
}

impl Default for Delay {
    fn default() -> Self {
        let pulses = Converter::Pulses;
        let mut d = Self {
            mode: DelayMode::Standard,
            standard: SliderBar::new(0, STANDARD_MAX, 1),
            precise: SliderBar::new(0, PRECISE_MAX, 1),
            number: NumberInput::new(0, 0, STANDARD_MAX, 40, pulses.precision(), pulses.ends_with_five()),
        };
        d.update_mode();
        d
    }
}

impl Delay {
    pub fn active(&self) -> &SliderBar {
        match self.mode {
            DelayMode::Standard => &self.standard,
            DelayMode::Precise => &self.precise,
        }
    }

    fn active_mut(&mut self) -> &mut SliderBar {
        match self.mode {
            DelayMode::Standard => &mut self.standard,
            DelayMode::Precise => &mut self.precise,
        }
    }

    pub fn encoded(&self) -> i32 {
        match self.mode {
            DelayMode::Precise => -(self.precise.value * PRECISE_PULSE),
            DelayMode::Standard => self.standard.value,
        }
    }

    pub fn set_encoded(&mut self, e: i32) {
        self.standard.set(0);
        self.precise.set(0);
        if e < 0 {
            self.mode = DelayMode::Precise;
            self.precise.set(e.abs() / PRECISE_PULSE);
        } else {
            self.mode = DelayMode::Standard;
            self.standard.set(e);
        }
        self.update_mode();
    }

    pub fn set_mode(&mut self, mode: DelayMode) {
        self.mode = mode;
        self.update_mode();
    }

    fn update_mode(&mut self) {
        let (max, converter) = match self.mode {
            DelayMode::Precise => (PRECISE_MAX, Converter::SecondsTwentieth),
            DelayMode::Standard => (STANDARD_MAX, Converter::Pulses),
        };
        self.number.set_validation(0, max, converter.precision(), converter.ends_with_five());
        self.number.set_value(self.active().value);
    }

    pub fn slider_changed(&mut self) {
        self.number.set_value(self.active().value);
    }

    pub fn typed(&mut self, text: &str) {
        if let Some(v) = self.number.edit(text) {
            self.active_mut().set(v);
        }
    }

    pub fn active_mut_bar(&mut self) -> &mut SliderBar {
        self.active_mut()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn delay_encodes_precise_mode_as_negative_milliseconds() {
        let mut d = Delay::default();
        d.set_encoded(-150);
        assert_eq!((d.mode, d.precise.value, d.number.text.as_str()), (DelayMode::Precise, 3, "0.15"));
        assert_eq!(d.encoded(), -150);
        d.set_encoded(7);
        assert_eq!((d.mode, d.standard.value, d.number.text.as_str()), (DelayMode::Standard, 7, "3.5"));
        d.typed("10");
        assert_eq!(d.encoded(), 20);
    }
}
