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
        let mut n = Self {
            text: String::new(),
            value: 0,
            width,
            min: 0,
            max: 0,
            precision: 0,
            ends_with_five: false,
            notation: Notation::Decimal,
            invalid: None,
            tooltip: None,
        };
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

    pub fn range(&self) -> (String, String) {
        (self.display(self.min), self.display(self.max))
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
}
