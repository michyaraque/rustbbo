use std::cmp::Ordering;

use ahash::AHashMap;
use proto::messages::{WiredVariable, WiredVariablesDiffs};

pub const TYPE_CUSTOM: i32 = 0;
pub const TYPE_INTERNAL: i32 = 1;
pub const TYPE_DYNAMIC: i32 = 3;

pub const TARGET_FURNI: i32 = 0;
pub const TARGET_USER: i32 = 1;
pub const TARGET_GLOBAL: i32 = -10;
pub const TARGET_CONTEXT: i32 = -20;

const AVAILABILITY_PERMANENT: i32 = 10;
const AVAILABILITY_PERMANENT_SHARED: i32 = 11;
const AVAILABILITY_REFERENCE: i32 = 20;

pub const NO_VARIABLE_ID: &str = "n";

const INT_MAX: i32 = i32::MAX;
const INT_MIN: i32 = i32::MIN;
const HIDDEN: &str = "Hidden";

const REQUEST_OFFSET_MS: f64 = 800.0;
const INVALIDATE_REQUEST_OFFSET_MS: f64 = 4000.0;

pub fn is_persisted(v: &WiredVariable) -> bool {
    matches!(v.availability, AVAILABILITY_PERMANENT | AVAILABILITY_PERMANENT_SHARED | AVAILABILITY_REFERENCE)
}

pub fn has_text_connector(v: &WiredVariable) -> bool {
    v.text_connector.is_some()
}

pub fn compare(a: &WiredVariable, b: &WiredVariable) -> Ordering {
    let (ai, bi) = (a.variable_type == TYPE_INTERNAL, b.variable_type == TYPE_INTERNAL);
    match (ai, bi) {
        (true, false) => Ordering::Greater,
        (false, true) => Ordering::Less,
        (true, true) => {
            let (x, y) = (js_number(&a.id), js_number(&b.id));
            if x > y {
                Ordering::Less
            } else if x == y {
                Ordering::Equal
            } else {
                Ordering::Greater
            }
        }
        (false, false) => locale_compare(&a.name, &b.name),
    }
}

const PUNCTUATION_ORDER: &str = "_-,;:!?.'\"()[]{}@*/\\&#%`^+<=>|~$";

fn primary(c: char) -> (u8, u32) {
    if c.is_whitespace() {
        return (0, c as u32);
    }
    if let Some(i) = PUNCTUATION_ORDER.find(c) {
        return (1, i as u32);
    }
    if c.is_ascii_digit() {
        return (2, c as u32);
    }
    (3, c.to_lowercase().next().unwrap_or(c) as u32)
}

pub fn locale_compare(a: &str, b: &str) -> Ordering {
    a.chars()
        .map(primary)
        .cmp(b.chars().map(primary))
        .then_with(|| a.chars().map(|c| c.is_uppercase()).cmp(b.chars().map(|c| c.is_uppercase())))
        .then_with(|| a.cmp(b))
}

fn js_number(s: &str) -> f64 {
    s.trim().parse().unwrap_or(f64::NAN)
}

pub fn sort(variables: &mut [WiredVariable]) {
    variables.sort_by(compare);
}

pub fn packed_text(v: &WiredVariable, value: i32) -> Option<String> {
    v.text_connector.as_ref()?;
    if v.variable_type == TYPE_INTERNAL && value >= 0 {
        if v.name == "@position" && value <= 65535 {
            return Some(format!("x: {}, y: {}", value >> 8, value & 255));
        }
        if v.name == "@occupation" && value <= 16_777_215 {
            return Some(format!("x: {}, y: {}, r: {}", value >> 16, (value >> 8) & 255, value & 255));
        }
    } else if v.variable_type == TYPE_DYNAMIC && (0..=16_777_215).contains(&value) {
        if v.name == "~recolorable_furni.color.rgb" {
            return Some(format!("#{value:06X}"));
        }
        if v.name == "~recolorable_furni.color.hsl" {
            return Some(format!("hsl({},{},{})", value >> 16, (value >> 8) & 255, value & 255));
        }
    }
    None
}

pub fn connected_text(v: &WiredVariable, value: i32) -> Option<String> {
    let connector = v.text_connector.as_ref()?;
    packed_text(v, value)
        .or_else(|| connector.values.iter().find(|(k, _)| *k == value).map(|(_, t)| t.clone()))
        .or_else(|| connector.fallback.clone())
}

pub fn value_with_string(v: &WiredVariable, value: i32) -> Option<String> {
    if !v.has_value {
        return None;
    }
    if value == INT_MAX || value == INT_MIN {
        return Some(HIDDEN.into());
    }
    Some(format!("{value}{}", connected_suffix(v, value)))
}

fn connected_suffix(v: &WiredVariable, value: i32) -> String {
    connected_text(v, value).map_or_else(String::new, |t| format!(" ({t})"))
}

pub fn int_from_string(text: &str, fallback: i32, radix_prefixes: bool) -> i32 {
    if radix_prefixes {
        if let Some(bits) = text.strip_prefix("0b") {
            return parse_int_prefix(bits, 2).unwrap_or(fallback);
        }
        if let Some(hex) = text.strip_prefix("0x") {
            return parse_int_prefix(hex, 16).unwrap_or(fallback);
        }
    }
    let n = js_to_number(text);
    if n.is_nan() { fallback } else { to_int32(n) }
}

fn parse_int_prefix(text: &str, radix: u32) -> Option<i32> {
    let text = text.trim_start();
    let (negative, digits) = match text.strip_prefix('-') {
        Some(rest) => (true, rest),
        None => (false, text.strip_prefix('+').unwrap_or(text)),
    };
    let end = digits.find(|c: char| !c.is_digit(radix)).unwrap_or(digits.len());
    if end == 0 {
        return None;
    }
    let value = digits[..end].chars().fold(0f64, |acc, c| acc * radix as f64 + c.to_digit(radix).unwrap_or(0) as f64);
    Some(if negative { -value } else { value } as i64 as i32)
}

fn js_to_number(text: &str) -> f64 {
    let t = text.trim();
    if t.is_empty() {
        return 0.0;
    }
    let (sign, body) = match t.strip_prefix('-') {
        Some(rest) => (-1.0, rest),
        None => (1.0, t.strip_prefix('+').unwrap_or(t)),
    };
    let radix = |prefix: [&str; 2], radix: u32| {
        prefix.iter().find_map(|p| body.strip_prefix(p)).map(|digits| {
            if sign < 0.0 || digits.is_empty() || !digits.chars().all(|c| c.is_digit(radix)) {
                f64::NAN
            } else {
                digits.chars().fold(0f64, |acc, c| acc * radix as f64 + c.to_digit(radix).unwrap_or(0) as f64)
            }
        })
    };
    if let Some(n) = radix(["0x", "0X"], 16).or_else(|| radix(["0b", "0B"], 2)).or_else(|| radix(["0o", "0O"], 8)) {
        return n;
    }
    if body == "Infinity" {
        return sign * f64::INFINITY;
    }
    let valid = body.chars().all(|c| c.is_ascii_digit() || matches!(c, '.' | 'e' | 'E' | '+' | '-')) && body != ".";
    if !valid {
        return f64::NAN;
    }
    body.parse::<f64>().map_or(f64::NAN, |n| sign * n)
}

fn to_int32(n: f64) -> i32 {
    if !n.is_finite() {
        return 0;
    }
    let m = n.trunc().rem_euclid(4_294_967_296.0);
    (m as u32) as i32
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
enum Status {
    #[default]
    Idle,
    AwaitHash,
    AwaitDiffs,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Listener {
    Overview,
    Inspection,
    CreateBubble,
    Owners,
    Holder,
    HolderBubble,
    Editor,
    /// Whoever only wants the list to be up to date.
    Reader,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SyncRequest {
    Hash,
    Diffs(Vec<(String, i32)>),
}

#[derive(Debug, Default)]
pub struct Synchronizer {
    status: Status,
    last_request: Option<f64>,
    all_hash: i32,
    variables: Option<AHashMap<String, (WiredVariable, i32)>>,
    listeners: Vec<Listener>,
    sorted: Vec<WiredVariable>,
}

pub enum Answer<'a> {
    Now(&'a [WiredVariable]),
    Later(Option<SyncRequest>),
}

impl Synchronizer {
    pub fn get_all(&mut self, listener: Listener, refresh: bool, hash: i32, now: f64) -> Answer<'_> {
        if self.status != Status::Idle && self.last_request.is_none_or(|t| t < now - INVALIDATE_REQUEST_OFFSET_MS) {
            self.status = Status::Idle;
        }
        if self.status != Status::Idle {
            self.add(listener);
            return Answer::Later(None);
        }
        let recent = self.last_request.is_some_and(|t| t > now - REQUEST_OFFSET_MS);
        if recent || (!refresh && self.variables.is_some()) {
            return Answer::Now(&self.sorted);
        }
        self.last_request = Some(now);
        self.status = Status::AwaitHash;
        self.add(listener);
        if hash == 0 {
            return Answer::Later(Some(SyncRequest::Hash));
        }
        match self.on_hash(hash, now) {
            Ok(_) => Answer::Now(&self.sorted),
            Err(request) => Answer::Later(Some(request)),
        }
    }

    /// Whether nothing is on its way.
    pub fn is_settled(&self) -> bool {
        self.status == Status::Idle
    }

    pub fn variable(&self, id: &str) -> Option<&WiredVariable> {
        self.variables.as_ref()?.get(id).map(|(variable, _)| variable)
    }

    pub fn sorted(&self) -> &[WiredVariable] {
        &self.sorted
    }

    pub fn clear(&mut self) {
        *self = Self::default();
    }

    fn add(&mut self, listener: Listener) {
        if !self.listeners.contains(&listener) {
            self.listeners.push(listener);
        }
    }

    pub fn on_hash(&mut self, hash: i32, now: f64) -> Result<Vec<Listener>, SyncRequest> {
        if self.status != Status::AwaitHash {
            return Ok(Vec::new());
        }
        self.last_request = Some(now);
        if hash == self.all_hash {
            self.status = Status::Idle;
            return Ok(std::mem::take(&mut self.listeners));
        }
        self.all_hash = hash;
        self.status = Status::AwaitDiffs;
        let hashes = self.variables.as_ref().map(|m| m.iter().map(|(id, (_, h))| (id.clone(), *h)).collect()).unwrap_or_default();
        Err(SyncRequest::Diffs(hashes))
    }

    pub fn on_diffs(&mut self, diffs: WiredVariablesDiffs, now: f64) -> Vec<Listener> {
        if self.status != Status::AwaitDiffs {
            return Vec::new();
        }
        self.last_request = Some(now);
        self.all_hash = diffs.all_variables_hash;
        let map = self.variables.get_or_insert_with(AHashMap::default);
        for id in &diffs.removed {
            map.remove(id);
        }
        for (variable, hash) in diffs.added_or_updated {
            map.insert(variable.id.clone(), (variable, hash));
        }
        self.sorted = map.values().map(|(v, _)| v.clone()).collect();
        sort(&mut self.sorted);
        if !diffs.is_last_chunk {
            return Vec::new();
        }
        self.status = Status::Idle;
        std::mem::take(&mut self.listeners)
    }
}

pub fn send(ctx: &mut crate::host::Ctx, request: SyncRequest) {
    match request {
        SyncRequest::Hash => ctx.send("WiredGetAllVariablesHash", |_| {}),
        SyncRequest::Diffs(hashes) => ctx.send("WiredGetAllVariablesDiffs", |w| {
            proto::messages::write_variable_hashes(w, hashes.iter().map(|(id, h)| (id.as_str(), *h)));
        }),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use proto::messages::TextConnector;

    fn var(id: &str, name: &str, kind: i32) -> WiredVariable {
        WiredVariable { id: id.into(), name: name.into(), variable_type: kind, has_value: true, ..Default::default() }
    }

    #[test]
    fn internal_variables_sort_last_by_descending_id() {
        let mut list = vec![
            var("2", "@b", TYPE_INTERNAL),
            var("x", "zeta", TYPE_CUSTOM),
            var("9", "@a", TYPE_INTERNAL),
            var("y", "alpha", TYPE_CUSTOM),
        ];
        sort(&mut list);
        let names: Vec<&str> = list.iter().map(|v| v.name.as_str()).collect();
        assert_eq!(names, ["alpha", "zeta", "@a", "@b"]);
        assert_eq!(locale_compare("Beta", "alpha"), Ordering::Greater);
        assert_eq!(locale_compare("a_b", "a.b"), Ordering::Less);
        assert_eq!(locale_compare("a", "A"), Ordering::Less);
    }

    #[test]
    fn values_show_their_connected_text_and_hide_flash_limits() {
        let mut v = var("1", "@position", TYPE_INTERNAL);
        v.text_connector = Some(TextConnector { values: vec![], fallback: None });
        assert_eq!(value_with_string(&v, 0x0305).as_deref(), Some("773 (x: 3, y: 5)"));
        assert_eq!(value_with_string(&v, i32::MAX).as_deref(), Some("Hidden"));
        let mut c = var("2", "mood", TYPE_CUSTOM);
        c.text_connector = Some(TextConnector { values: vec![(1, "happy".into())], fallback: Some("other".into()) });
        assert_eq!(value_with_string(&c, 1).as_deref(), Some("1 (happy)"));
        assert_eq!(value_with_string(&c, 4).as_deref(), Some("4 (other)"));
        let mut rgb = var("3", "~recolorable_furni.color.rgb", TYPE_DYNAMIC);
        rgb.text_connector = Some(TextConnector::default());
        assert_eq!(packed_text(&rgb, 0xAB).as_deref(), Some("#0000AB"));
        assert_eq!(value_with_string(&var("4", "x", TYPE_CUSTOM), 7).as_deref(), Some("7"));
    }

    #[test]
    fn integers_parse_like_the_reference() {
        assert_eq!(int_from_string("42", -1, true), 42);
        assert_eq!(int_from_string(" 7 ", -1, true), 7);
        assert_eq!(int_from_string("0x1F", -1, true), 31);
        assert_eq!(int_from_string("0b101", -1, true), 5);
        assert_eq!(int_from_string("abc", -1, true), -1);
        assert_eq!(int_from_string("", -1, true), 0);
        assert_eq!(int_from_string("3.9", -1, true), 3);
        assert_eq!(int_from_string("4294967297", -1, true), 1);
    }

    #[test]
    fn a_known_hash_skips_the_hash_request() {
        let mut s = Synchronizer::default();
        let Answer::Later(Some(SyncRequest::Diffs(hashes))) = s.get_all(Listener::Editor, true, 5, 0.0) else { panic!() };
        assert!(hashes.is_empty());
        let diffs = WiredVariablesDiffs {
            all_variables_hash: 5,
            is_last_chunk: true,
            removed: vec![],
            added_or_updated: vec![(var("1", "a", 0), 3)],
        };
        assert_eq!(s.on_diffs(diffs, 10.0), vec![Listener::Editor]);
        assert!(matches!(s.get_all(Listener::Editor, true, 5, 5000.0), Answer::Now(list) if list.len() == 1));
    }

    #[test]
    fn synchronizer_asks_for_the_hash_then_only_the_diffs() {
        let mut s = Synchronizer::default();
        assert!(matches!(s.get_all(Listener::Overview, true, 0, 0.0), Answer::Later(Some(SyncRequest::Hash))));
        assert!(matches!(s.get_all(Listener::Inspection, true, 0, 10.0), Answer::Later(None)));
        let Err(SyncRequest::Diffs(hashes)) = s.on_hash(5, 20.0) else { panic!() };
        assert!(hashes.is_empty());
        let diffs = WiredVariablesDiffs {
            all_variables_hash: 5,
            is_last_chunk: true,
            removed: vec![],
            added_or_updated: vec![(var("1", "a", 0), 3)],
        };
        assert_eq!(s.on_diffs(diffs, 30.0), vec![Listener::Overview, Listener::Inspection]);
        assert!(matches!(s.get_all(Listener::Overview, true, 0, 100.0), Answer::Now(list) if list.len() == 1));
        assert!(matches!(s.get_all(Listener::Overview, true, 0, 2000.0), Answer::Later(Some(SyncRequest::Hash))));
        assert_eq!(s.on_hash(5, 2010.0), Ok(vec![Listener::Overview]));
        assert!(matches!(s.get_all(Listener::Overview, false, 0, 5000.0), Answer::Now(_)));
        assert!(matches!(s.get_all(Listener::Overview, true, 0, 5000.0), Answer::Later(Some(SyncRequest::Hash))));
        let Err(SyncRequest::Diffs(hashes)) = s.on_hash(6, 5010.0) else { panic!() };
        assert_eq!(hashes, vec![("1".to_string(), 3)]);
    }

    #[test]
    fn a_stuck_request_is_dropped_after_the_invalidate_offset() {
        let mut s = Synchronizer::default();
        let _ = s.get_all(Listener::Overview, true, 0, 0.0);
        assert!(matches!(s.get_all(Listener::Overview, true, 0, 4001.0), Answer::Later(Some(SyncRequest::Hash))));
    }
}
