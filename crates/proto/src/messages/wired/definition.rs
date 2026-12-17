use super::{InputSources, QuantifierType, Specifics, WiredContext, WiredKind, ints, list, strings, write_ints, write_strings};
use crate::wire::{Reader, WireResult, Writer};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WiredDefinition {
    pub furni_limit: i32,
    pub stuff_ids: Vec<i32>,
    pub stuff_ids2: Vec<i32>,
    pub stuff_type_id: i32,
    pub id: i32,
    pub string_param: String,
    pub int_params: Vec<i32>,
    pub variable_ids: Vec<String>,
    pub furni_sources: Vec<i32>,
    pub user_sources: Vec<i32>,
    pub code: i32,
    pub specifics: Specifics,
    pub advanced_mode: bool,
    pub input_sources: InputSources,
    pub allow_wall_furni: bool,
    pub context: WiredContext,
    pub default_int_params: Vec<i32>,
}

pub fn parse_wired_definition(r: &mut Reader, kind: WiredKind) -> WireResult<WiredDefinition> {
    let furni_limit = r.int()?;
    let (stuff_ids, stuff_ids2) = (ints(r)?, ints(r)?);
    let (stuff_type_id, id, string_param) = (r.int()?, r.int()?, r.string()?);
    let (int_params, variable_ids, furni_sources, user_sources) = (ints(r)?, strings(r)?, ints(r)?, ints(r)?);
    let code = r.int()?;
    let mut specifics = match kind {
        WiredKind::Trigger => Specifics::Trigger,
        WiredKind::Action => Specifics::Action { delay_in_pulses: r.int()? },
        WiredKind::Condition => Specifics::Condition { quantifier_code: r.int()?, quantifier_type: QuantifierType::None, invert: false },
        WiredKind::Addon => Specifics::Addon,
        WiredKind::Selector => Specifics::Selector { filter: r.bool()?, invert: r.bool()? },
        WiredKind::Variable => Specifics::Variable,
    };
    let (advanced_mode, input_sources, allow_wall_furni) = (r.bool()?, InputSources::parse(r)?, r.bool()?);
    if let Specifics::Condition { quantifier_type, invert, .. } = &mut specifics {
        *quantifier_type = QuantifierType::from_byte(r.byte()?);
        *invert = r.bool()?;
    }
    let context = WiredContext::parse(r)?;
    let default_int_params = ints(r)?;
    Ok(WiredDefinition {
        furni_limit,
        stuff_ids,
        stuff_ids2,
        stuff_type_id,
        id,
        string_param,
        int_params,
        variable_ids,
        furni_sources,
        user_sources,
        code,
        specifics,
        advanced_mode,
        input_sources,
        allow_wall_furni,
        context,
        default_int_params,
    })
}

impl WiredDefinition {
    pub fn kind(&self) -> WiredKind {
        self.specifics.kind()
    }

    pub fn write(&self, w: &mut Writer) {
        w.int(self.furni_limit);
        write_ints(w, &self.stuff_ids);
        write_ints(w, &self.stuff_ids2);
        w.int(self.stuff_type_id).int(self.id).str(&self.string_param);
        write_ints(w, &self.int_params);
        write_strings(w, &self.variable_ids);
        write_ints(w, &self.furni_sources);
        write_ints(w, &self.user_sources);
        w.int(self.code);
        match self.specifics {
            Specifics::Action { delay_in_pulses } => {
                w.int(delay_in_pulses);
            }
            Specifics::Condition { quantifier_code, .. } => {
                w.int(quantifier_code);
            }
            Specifics::Selector { filter, invert } => {
                w.bool(filter).bool(invert);
            }
            Specifics::Trigger | Specifics::Addon | Specifics::Variable => {}
        }
        w.bool(self.advanced_mode);
        self.input_sources.write(w);
        w.bool(self.allow_wall_furni);
        if let Specifics::Condition { quantifier_type, invert, .. } = self.specifics {
            w.byte(quantifier_type.byte()).bool(invert);
        }
        self.context.write(w);
        write_ints(w, &self.default_int_params);
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UpdateExtra {
    None,
    Delay(i32),
    Quantifier(i32),
    Selector { filter: bool, invert: bool },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WiredUpdate {
    pub id: i32,
    pub int_params: Vec<i32>,
    pub variable_ids: Vec<String>,
    pub string_param: String,
    pub stuff_ids: Vec<i32>,
    pub stuff_ids2: Vec<i32>,
    pub extra: UpdateExtra,
    pub furni_sources: Vec<i32>,
    pub user_sources: Vec<i32>,
}

impl WiredUpdate {
    pub fn write(&self, w: &mut Writer) {
        w.int(self.id);
        write_ints(w, &self.int_params);
        w.str(&self.string_param);
        write_ints(w, &self.stuff_ids);
        match self.extra {
            UpdateExtra::None => {}
            UpdateExtra::Delay(v) | UpdateExtra::Quantifier(v) => {
                w.int(v);
            }
            UpdateExtra::Selector { filter, invert } => {
                w.bool(filter).bool(invert);
            }
        }
        write_ints(w, &self.furni_sources);
        write_ints(w, &self.user_sources);
        write_strings(w, &self.variable_ids);
        write_ints(w, &self.stuff_ids2);
    }
}

pub fn parse_wired_update(r: &mut Reader, kind: WiredKind) -> WireResult<WiredUpdate> {
    let id = r.int()?;
    let (int_params, string_param, stuff_ids) = (ints(r)?, r.string()?, ints(r)?);
    let extra = match kind {
        WiredKind::Action => UpdateExtra::Delay(r.int()?),
        WiredKind::Condition => UpdateExtra::Quantifier(r.int()?),
        WiredKind::Selector => UpdateExtra::Selector { filter: r.bool()?, invert: r.bool()? },
        WiredKind::Trigger | WiredKind::Addon | WiredKind::Variable => UpdateExtra::None,
    };
    let (furni_sources, user_sources, variable_ids, stuff_ids2) = (ints(r)?, ints(r)?, strings(r)?, ints(r)?);
    Ok(WiredUpdate { id, int_params, variable_ids, string_param, stuff_ids, stuff_ids2, extra, furni_sources, user_sources })
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WiredValidationError {
    pub localization_key: String,
    pub parameters: Vec<(String, String)>,
}

pub fn parse_wired_validation_error(r: &mut Reader) -> WireResult<WiredValidationError> {
    let localization_key = r.string()?;
    let parameters = list(r, |r| Ok((r.string()?, r.string()?)))?;
    Ok(WiredValidationError { localization_key, parameters })
}

impl WiredValidationError {
    pub fn write(&self, w: &mut Writer) {
        w.str(&self.localization_key).int(self.parameters.len() as i32);
        for (k, v) in &self.parameters {
            w.str(k).str(v);
        }
    }
}
