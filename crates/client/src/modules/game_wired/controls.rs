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

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Invalid {
    Number,
    Range { min: Option<String>, max: Option<String> },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NumberInput {
    pub text: String,
    pub value: i32,
    pub width: i32,
    min: i32,
    max: i32,
    precision: i32,
    ends_with_five: bool,
    notation: Notation,
    pub invalid: Option<Invalid>,
    pub tooltip: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Notation {
    Decimal,
    Prefixed,
}

impl NumberInput {
    pub fn new(initial: i32, min: i32, max: i32, width: i32, precision: i32, ends_with_five: bool) -> Self {
        let mut n = Self { text: String::new(), value: 0, width, min: 0, max: 0, precision: 0, ends_with_five: false, notation: Notation::Decimal, invalid: None, tooltip: None };
        n.set_validation(min, max, precision, ends_with_five);
        n.set_value(initial);
        n
    }

    pub fn with_prefixed_notations(mut self) -> Self {
        self.notation = Notation::Prefixed;
        self
    }

    pub fn set_validation(&mut self, min: i32, max: i32, precision: i32, ends_with_five: bool) {
        self.ends_with_five = ends_with_five;
        self.min = if ends_with_five { min * 5 } else { min };
        self.max = if ends_with_five { max * 5 } else { max };
        self.precision = precision;
    }

    pub fn allows(&self, c: char) -> bool {
        c.is_ascii_digit()
            || (c == '-' && self.min < 0)
            || (self.precision > 0 && (c == ',' || c == '.'))
            || (self.notation == Notation::Prefixed && (c == 'x' || c.is_ascii_hexdigit()))
    }

    fn display(&self, v: i32) -> String {
        let mut t = v.to_string();
        if self.precision > 0 {
            let p = self.precision as usize;
            while t.len() < p + 1 {
                t.insert(0, '0');
            }
            let split = t.len() - p;
            t = format!("{}.{}", &t[..split], &t[split..]);
            while t.ends_with('0') {
                t.pop();
            }
            if t.ends_with('.') {
                t.pop();
            }
        }
        for _ in self.precision..0 {
            t.push('0');
        }
        t
    }

    pub fn set_value(&mut self, v: i32) {
        self.value = v;
        self.text = self.display(if self.ends_with_five { v * 5 } else { v });
        self.invalid = None;
    }

    fn parse(&self, e: &str) -> Option<i32> {
        if e.is_empty() || (e == "-" && self.min < 0) {
            return None;
        }
        let last = e.chars().last()?;
        if self.precision == 0 && self.ends_with_five && last != '0' && last != '5' {
            return None;
        }
        if self.notation == Notation::Prefixed {
            if let Some(bits) = e.strip_prefix("0b") {
                return prefix_number(bits, 2);
            }
            if let Some(hex) = e.strip_prefix("0x") {
                return prefix_number(hex, 16);
            }
        }
        let mut r = e.replacen(',', ".", 1);
        if self.precision > 0 {
            if r.ends_with('.') {
                r.pop();
            }
            if !decimal(&r) {
                return None;
            }
            for _ in 0..self.precision {
                match r.find('.') {
                    None => r.push('0'),
                    Some(o) => {
                        let mut chars: Vec<char> = r.chars().collect();
                        if o + 1 < chars.len() {
                            chars.swap(o, o + 1);
                        }
                        r = chars.into_iter().collect();
                        if r.ends_with('.') {
                            r.pop();
                        }
                    }
                }
            }
        } else if self.precision < 0 {
            for _ in self.precision..0 {
                if r == "0" || r == "-0" || r.is_empty() {
                    break;
                }
                if !r.ends_with('0') {
                    return None;
                }
                r.pop();
            }
        }
        if self.ends_with_five && !r.ends_with('0') && !r.ends_with('5') {
            return None;
        }
        integer(&r).then(|| r.parse::<i64>().ok().map(|v| v as i32)).flatten()
    }

    pub fn edit(&mut self, text: &str) -> Option<i32> {
        self.text = text.to_string();
        let Some(r) = self.parse(text) else {
            self.invalid = Some(Invalid::Number);
            return None;
        };
        if r < self.min || r > self.max {
            let min = (self.min != i32::MIN).then(|| self.display(self.min));
            let max = (self.max != i32::MAX).then(|| self.display(self.max));
            self.invalid = Some(if min.is_none() && max.is_none() { Invalid::Number } else { Invalid::Range { min, max } });
            return None;
        }
        self.invalid = None;
        self.value = if self.ends_with_five { r / 5 } else { r };
        Some(self.value)
    }
}

fn prefix_number(digits: &str, radix: u32) -> Option<i32> {
    let mut values = digits.chars().map_while(|c| c.to_digit(radix)).peekable();
    values.peek()?;
    Some(values.fold(0, |n: i32, d| n.wrapping_mul(radix as i32).wrapping_add(d as i32)))
}

fn integer(s: &str) -> bool {
    let digits = s.strip_prefix('-').unwrap_or(s);
    !digits.is_empty() && digits.bytes().all(|b| b.is_ascii_digit())
}

fn decimal(s: &str) -> bool {
    let body = s.strip_prefix('-').unwrap_or(s);
    match body.split_once('.') {
        Some((int, frac)) => int.bytes().all(|b| b.is_ascii_digit()) && !frac.is_empty() && frac.bytes().all(|b| b.is_ascii_digit()),
        None => !body.is_empty() && body.bytes().all(|b| b.is_ascii_digit()),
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

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TextInput {
    pub text: String,
    pub max_chars: usize,
    pub disabled: bool,
    pub placeholder: Option<String>,
    pub show_limit: bool,
    pub tooltip: Option<String>,
    pub restrict: Option<&'static str>,
    pub area: Option<i32>,
    pub width: Option<i32>,
    pub readonly: bool,
    pub max_lines: usize,
    pub filter: Option<ui::edit::TextFilter>,
}

impl TextInput {
    pub fn new(max_chars: usize) -> Self {
        Self {
            text: String::new(),
            max_chars,
            disabled: false,
            placeholder: None,
            show_limit: true,
            tooltip: None,
            restrict: None,
            area: None,
            width: None,
            readonly: false,
            max_lines: 0,
            filter: None,
        }
    }

    pub fn area_text(&self) -> String {
        self.text.replace("\n\r", "\n").replace('\r', "\n")
    }

    pub fn set_area(&mut self, text: &str) {
        self.set(&text.replace('\n', "\r"));
    }

    fn allows(&self, c: char) -> bool {
        self.restrict.is_none_or(|r| restricted(r, c))
    }

    pub fn set(&mut self, text: &str) {
        self.text = text.to_string();
    }

    pub fn type_text(&mut self, text: &str) {
        let filtered = self.filter.map_or_else(|| text.to_string(), |f| f.apply(text));
        let allowed = filtered.chars().filter(|&c| self.allows(c));
        let next: String = if self.max_chars > 0 { allowed.take(self.max_chars).collect() } else { allowed.collect() };
        let lines = |t: &str| 1 + t.chars().filter(|c| matches!(c, '\r' | '\n')).count();
        if self.max_lines > 0 && lines(&next) > self.max_lines && lines(&next) > lines(&self.text) {
            return;
        }
        self.text = next;
    }

    pub fn warn(&self) -> bool {
        let e = self.max_chars;
        if !self.show_limit || e <= 10 {
            return false;
        }
        let t = (e / 5).clamp(6, 30);
        self.text.chars().count() > e - t
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn prefixed_notations_read_hex_and_binary() {
        let mut n = NumberInput::new(0, i32::MIN, i32::MAX, 45, 0, false).with_prefixed_notations();
        assert_eq!((n.edit("0x1F"), n.edit("0b101"), n.edit("-7")), (Some(31), Some(5), Some(-7)));
        assert_eq!((n.edit("0x"), n.edit("1f")), (None, None));
        assert!(n.allows('x') && !NumberInput::new(0, 0, 9, 45, 0, false).allows('x'));
    }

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
    fn pulse_number_input_shows_half_seconds() {
        let mut n = NumberInput::new(0, 1, 120, 40, 1, true);
        n.set_value(3);
        assert_eq!(n.text, "1.5");
        n.set_value(4);
        assert_eq!(n.text, "2");
        assert_eq!(n.edit("2.5"), Some(5));
        assert_eq!(n.edit("2.3"), None);
        assert_eq!(n.invalid, Some(Invalid::Number));
        assert_eq!(n.edit("90"), None);
        assert_eq!(n.invalid, Some(Invalid::Range { min: Some("0.5".into()), max: Some("60".into()) }));
        assert_eq!(n.edit("60"), Some(120));
        assert!(n.invalid.is_none());
    }

    #[test]
    fn negative_precision_appends_zeros() {
        let mut n = NumberInput::new(0, 1, 10, 40, -1, true);
        n.set_value(3);
        assert_eq!(n.text, "150");
        assert_eq!(n.edit("200"), Some(4));
        assert_eq!(n.edit("201"), None);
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

    #[test]
    fn long_texts_warn_near_their_limit() {
        let mut t = TextInput::new(100);
        t.set(&"a".repeat(80));
        assert!(!t.warn());
        t.type_text(&"a".repeat(150));
        assert_eq!(t.text.len(), 100);
        assert!(t.warn());
    }
}

pub fn restricted(restrict: &str, c: char) -> bool {
    let chars: Vec<char> = restrict.chars().collect();
    let mut allowed = chars.first() == Some(&'^');
    let mut include = true;
    let mut i = 0;
    while i < chars.len() {
        let mut ch = chars[i];
        if ch == '^' {
            include = !include;
            i += 1;
            continue;
        }
        if ch == '\\' && i + 1 < chars.len() {
            i += 1;
            ch = chars[i];
        }
        let (low, high) = if i + 2 < chars.len() && chars[i + 1] == '-' {
            i += 2;
            (ch, chars[i])
        } else {
            (ch, ch)
        };
        if (low..=high).contains(&c) {
            allowed = include;
        }
        i += 1;
    }
    allowed
}

#[cfg(test)]
mod restrict_tests {
    use super::restricted;

    #[test]
    fn flash_restrict_supports_ranges_and_exclusions() {
        assert!(restricted("a-zA-Z0-9_", 'q') && restricted("a-zA-Z0-9_", '_'));
        assert!(!restricted("a-zA-Z0-9_", '-') && !restricted("a-zA-Z0-9_", ' '));
        assert!(restricted("^\t", 'x') && !restricted("^\t", '\t'));
    }
}
