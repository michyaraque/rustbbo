use super::number::NumberInput;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Converter {
    Integer,
    Hundredth,
    Pulses,
    Seconds5,
    Milliseconds50,
    SecondsTwentieth,
    CountOrUnlimited(i32),
}

impl Converter {
    pub fn to_string(self, v: i32) -> String {
        match self {
            Self::Integer => v.to_string(),
            Self::CountOrUnlimited(unlimited) if v == unlimited => "\u{221E}".to_string(),
            Self::CountOrUnlimited(_) => v.to_string(),
            Self::Hundredth => format!("{:.2}", v as f64 / 100.0),
            Self::Pulses => {
                let t = v.div_euclid(2);
                if v % 2 == 0 { t.to_string() } else { format!("{t}.5") }
            }
            Self::Seconds5 => (v * 5).to_string(),
            Self::Milliseconds50 => (v * 50).to_string(),
            Self::SecondsTwentieth => {
                let t = v * 50;
                let (r, a) = (t / 1000, t % 1000);
                if a == 0 {
                    return r.to_string();
                }
                let s = if a % 100 == 0 { (a / 100).to_string() } else { format!("{}{}", if a < 100 { "0" } else { "" }, a as f64 / 10.0) };
                format!("{r}.{s}")
            }
        }
    }

    pub fn precision(self) -> i32 {
        match self {
            Self::Integer | Self::CountOrUnlimited(_) => 0,
            Self::Hundredth => 2,
            Self::Pulses => 1,
            Self::Seconds5 => 0,
            Self::Milliseconds50 => -1,
            Self::SecondsTwentieth => 2,
        }
    }

    pub fn ends_with_five(self) -> bool {
        !matches!(self, Self::Integer | Self::Hundredth | Self::CountOrUnlimited(_))
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SliderBar {
    pub min: i32,
    pub max: i32,
    pub step: i32,
    pub value: i32,
}

impl SliderBar {
    pub fn new(min: i32, max: i32, step: i32) -> Self {
        Self { min, max, step, value: 0 }
    }

    pub fn set(&mut self, v: i32) {
        self.value = v.max(self.min).min(self.max);
    }

    pub fn left(&mut self) {
        if self.step != 0 {
            self.set(self.value - self.step);
        }
    }

    pub fn right(&mut self) {
        if self.step != 0 {
            self.set(self.value + self.step);
        }
    }

    pub fn position(&self, reference_width: i32) -> i32 {
        (reference_width as f64 * ((self.value - self.min) as f64 / (self.max - self.min) as f64)).trunc() as i32
    }

    pub fn drag_to(&mut self, x: i32, reference_width: i32) {
        if self.step == 0 || reference_width <= 0 {
            return;
        }
        let a = x as f64 / reference_width as f64 * (self.max - self.min) as f64 + self.min as f64;
        let s = (a / self.step as f64).round() as i32 * self.step;
        self.set(s);
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SliderSection {
    pub key: String,
    pub param: String,
    pub converter: Converter,
    pub bar: SliderBar,
    pub number: Option<NumberInput>,
}

impl SliderSection {
    pub fn new(key: &str, param: &str, converter: Converter, min: i32, max: i32, step: i32, number: bool) -> Self {
        let number = number.then(|| NumberInput::new(0, min, max, 40, converter.precision(), converter.ends_with_five()));
        Self { key: key.into(), param: param.into(), converter, bar: SliderBar::new(min, max, step), number }
    }

    pub fn value(&self) -> i32 {
        self.bar.value
    }

    pub fn set_value(&mut self, v: i32) {
        self.bar.set(v);
        if let Some(n) = self.number.as_mut() {
            n.set_value(self.bar.value);
        }
    }

    pub fn slider_changed(&mut self) {
        if let Some(n) = self.number.as_mut() {
            n.set_value(self.bar.value);
        }
    }

    pub fn typed(&mut self, text: &str) {
        if let Some(v) = self.number.as_mut().and_then(|n| n.edit(text)) {
            self.bar.set(v);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn converters_format_like_the_reference() {
        assert_eq!(Converter::Pulses.to_string(3), "1.5");
        assert_eq!(Converter::Hundredth.to_string(150), "1.50");
        assert_eq!(Converter::Pulses.to_string(4), "2");
        assert_eq!(Converter::Seconds5.to_string(7), "35");
        assert_eq!(Converter::Milliseconds50.to_string(3), "150");
        assert_eq!(Converter::SecondsTwentieth.to_string(20), "1");
        assert_eq!(Converter::SecondsTwentieth.to_string(21), "1.05");
        assert_eq!(Converter::SecondsTwentieth.to_string(22), "1.1");
    }

    #[test]
    fn slider_positions_and_drags_in_steps() {
        let mut s = SliderBar::new(1, 121, 1);
        s.set(61);
        assert_eq!(s.position(100), 50);
        s.drag_to(25, 100);
        assert_eq!(s.value, 31);
        s.set(500);
        assert_eq!(s.value, 121);
        s.right();
        assert_eq!(s.value, 121);
        s.left();
        assert_eq!(s.value, 120);
    }
}
