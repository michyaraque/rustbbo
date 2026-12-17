use crate::wire::{Reader, WireResult, Writer};

pub type FxExtra = Vec<(String, String)>;

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct VariableFxConfig {
    pub config_id: i32,
    pub is_user_fx: bool,
    pub show_mode: i32,
    pub show_on_change_mask: i32,
    pub show_on_mouse_hover: bool,
    pub show_duration: i32,
    pub category_id: i32,
    pub style_id: i32,
    pub color_id: i32,
    pub width_id: i32,
    pub renderer_id: i32,
    pub default_min_value: i64,
    pub default_max_value: i64,
    pub extra: FxExtra,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct VariableFxStatus {
    pub status_key: String,
    pub is_initialize: bool,
    pub is_user_entity: bool,
    pub entity_id: i32,
    pub value: i64,
    pub override_range: Option<(i64, i64)>,
    pub extra: FxExtra,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct VariableFxStatusRemoval {
    pub config_id: i32,
    pub variable_id: String,
    pub is_user_entity: bool,
    pub entity_id: i32,
}

pub fn fx_extra<'a>(extra: &'a [(String, String)], key: &str) -> Option<&'a str> {
    extra.iter().find(|(k, _)| k == key).map(|(_, v)| v.trim())
}

fn js_int(text: &str) -> i32 {
    let text = text.trim();
    if text.is_empty() {
        return 0;
    }
    match text.parse::<f64>() {
        Ok(v) if v.is_finite() => (v.trunc() as i64) as i32,
        _ => 0,
    }
}

fn read_extra(r: &mut Reader) -> WireResult<FxExtra> {
    let n = r.int()?.max(0);
    let mut out: FxExtra = Vec::with_capacity((n as usize).min(r.remaining() / 4));
    for _ in 0..n {
        let (key, value) = (r.string()?, r.string()?);
        if !out.iter().any(|(k, _)| *k == key) {
            out.push((key, value));
        }
    }
    Ok(out)
}

fn write_extra(w: &mut Writer, extra: &[(String, String)]) {
    w.int(extra.len() as i32);
    for (k, v) in extra {
        w.str(k).str(v);
    }
}

impl VariableFxConfig {
    fn parse(r: &mut Reader) -> WireResult<Self> {
        Ok(Self {
            config_id: r.int()?,
            is_user_fx: r.bool()?,
            show_mode: r.int()?,
            show_on_change_mask: r.int()?,
            show_on_mouse_hover: r.bool()?,
            show_duration: r.int()?,
            category_id: r.int()?,
            style_id: r.int()?,
            color_id: r.int()?,
            width_id: r.int()?,
            renderer_id: r.int()?,
            default_min_value: r.long()?,
            default_max_value: r.long()?,
            extra: read_extra(r)?,
        })
    }

    pub fn write(&self, w: &mut Writer) {
        w.int(self.config_id).bool(self.is_user_fx).int(self.show_mode).int(self.show_on_change_mask);
        w.bool(self.show_on_mouse_hover).int(self.show_duration).int(self.category_id).int(self.style_id);
        w.int(self.color_id).int(self.width_id).int(self.renderer_id).long(self.default_min_value).long(self.default_max_value);
        write_extra(w, &self.extra);
    }
}

impl VariableFxStatus {
    pub fn config_id(&self) -> i32 {
        js_int(self.status_key.split('|').next().unwrap_or(""))
    }

    pub fn variable_id(&self) -> &str {
        self.status_key.split_once('|').map_or("", |(_, v)| v)
    }

    pub fn write(&self, w: &mut Writer) {
        w.str(&self.status_key).bool(self.is_initialize).bool(self.is_user_entity).int(self.entity_id).long(self.value);
        w.bool(self.override_range.is_some());
        if let Some((min, max)) = self.override_range {
            w.long(min).long(max);
        }
        write_extra(w, &self.extra);
    }
}

impl VariableFxStatusRemoval {
    pub fn from_key(key: &str) -> Self {
        let first = key.find('|');
        let last = key.rfind('|');
        let (Some(first), Some(last)) = (first, last) else {
            return Self { config_id: js_int(key), variable_id: String::new(), is_user_entity: false, entity_id: js_int(key) };
        };
        let middle = key[..last].rfind('|').unwrap_or(0);
        Self {
            config_id: js_int(&key[..first]),
            variable_id: key.get(first + 1..middle).unwrap_or("").to_string(),
            is_user_entity: key.get(middle + 1..last) == Some("u"),
            entity_id: js_int(&key[last + 1..]),
        }
    }

    pub fn key(&self) -> String {
        let kind = if self.is_user_entity { "u" } else { "f" };
        format!("{}|{}|{kind}|{}", self.config_id, self.variable_id, self.entity_id)
    }
}

pub fn parse_variable_fx_configs(r: &mut Reader) -> WireResult<Vec<VariableFxConfig>> {
    (0..r.int()?.max(0)).map(|_| VariableFxConfig::parse(r)).collect()
}

pub fn parse_variable_fx_configs_removed(r: &mut Reader) -> WireResult<Vec<i32>> {
    (0..r.int()?.max(0)).map(|_| r.int()).collect()
}

pub fn parse_variable_fx_status(r: &mut Reader) -> WireResult<Vec<VariableFxStatus>> {
    let force_initialize = r.bool()?;
    let n = r.int()?.max(0);
    let mut out = Vec::with_capacity((n as usize).min(r.remaining() / 4));
    for _ in 0..n {
        let status_key = r.string()?;
        let is_initialize = r.bool()? || force_initialize;
        let is_user_entity = r.bool()?;
        let entity_id = r.int()?;
        let value = r.long()?;
        let override_range = if r.bool()? { Some((r.long()?, r.long()?)) } else { None };
        out.push(VariableFxStatus { status_key, is_initialize, is_user_entity, entity_id, value, override_range, extra: read_extra(r)? });
    }
    Ok(out)
}

pub fn parse_variable_fx_status_removed(r: &mut Reader) -> WireResult<Vec<VariableFxStatusRemoval>> {
    (0..r.int()?.max(0)).map(|_| Ok(VariableFxStatusRemoval::from_key(&r.string()?))).collect()
}

pub fn write_variable_fx_configs(w: &mut Writer, configs: &[VariableFxConfig]) {
    w.int(configs.len() as i32);
    for c in configs {
        c.write(w);
    }
}

pub fn write_variable_fx_status(w: &mut Writer, force_initialize: bool, statuses: &[VariableFxStatus]) {
    w.bool(force_initialize).int(statuses.len() as i32);
    for s in statuses {
        s.write(w);
    }
}

pub fn write_variable_fx_status_removed(w: &mut Writer, removals: &[VariableFxStatusRemoval]) {
    w.int(removals.len() as i32);
    for r in removals {
        w.str(&r.key());
    }
}

pub fn write_variable_fx_configs_removed(w: &mut Writer, ids: &[i32]) {
    super::write_ints(w, ids);
}

#[cfg(test)]
mod tests {
    use super::*;

    fn body(f: impl FnOnce(&mut Writer)) -> Vec<u8> {
        let mut out = Vec::new();
        let mut w = Writer::begin(&mut out, 0);
        f(&mut w);
        w.finish();
        out[6..].to_vec()
    }

    fn config() -> VariableFxConfig {
        VariableFxConfig {
            config_id: 7,
            is_user_fx: true,
            show_mode: 1,
            show_on_change_mask: 6,
            show_on_mouse_hover: true,
            show_duration: 2500,
            category_id: 1,
            style_id: 2,
            color_id: 4,
            width_id: 3,
            renderer_id: 3,
            default_min_value: -5,
            default_max_value: 1 << 40,
            extra: vec![("icon".into(), "food".into()), ("segments".into(), "8".into())],
        }
    }

    #[test]
    fn configs_round_trip() {
        let bytes = body(|w| write_variable_fx_configs(w, &[config()]));
        assert_eq!(parse_variable_fx_configs(&mut Reader::new(&bytes)).unwrap(), vec![config()]);
    }

    #[test]
    fn duplicate_extra_keys_keep_the_first_value() {
        let bytes = body(|w| {
            w.int(2).str("icon").str("gold").str("icon").str("gems");
        });
        assert_eq!(read_extra(&mut Reader::new(&bytes)).unwrap(), vec![("icon".to_string(), "gold".to_string())]);
    }

    #[test]
    fn status_forced_initialize_and_override_range() {
        let status = VariableFxStatus {
            status_key: "7|@hp|x".into(),
            is_initialize: false,
            is_user_entity: false,
            entity_id: 41,
            value: 12,
            override_range: Some((2, 30)),
            extra: vec![("current_level".into(), "3".into())],
        };
        let bytes = body(|w| write_variable_fx_status(w, true, std::slice::from_ref(&status)));
        let parsed = parse_variable_fx_status(&mut Reader::new(&bytes)).unwrap();
        assert!(parsed[0].is_initialize);
        assert_eq!((parsed[0].config_id(), parsed[0].variable_id()), (7, "@hp|x"));
        assert_eq!(parsed[0].override_range, Some((2, 30)));
    }

    #[test]
    fn removal_keys_split_from_both_ends() {
        let removal = VariableFxStatusRemoval::from_key("12|@a|b|u|9");
        assert_eq!(removal, VariableFxStatusRemoval { config_id: 12, variable_id: "@a|b".into(), is_user_entity: true, entity_id: 9 });
        let bytes = body(|w| write_variable_fx_status_removed(w, std::slice::from_ref(&removal)));
        assert_eq!(parse_variable_fx_status_removed(&mut Reader::new(&bytes)).unwrap(), vec![removal]);
        let ids = body(|w| write_variable_fx_configs_removed(w, &[3, 4]));
        assert_eq!(parse_variable_fx_configs_removed(&mut Reader::new(&ids)).unwrap(), vec![3, 4]);
    }
}
