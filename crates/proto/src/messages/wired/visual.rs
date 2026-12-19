use crate::wire::{Reader, WireError, WireResult, Writer};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct WiredTransparency {
    pub transparency: i32,
    pub allow_click_through: bool,
    pub easing: i32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct WiredHighlight {
    pub highlight_type: i32,
    pub strength: i32,
    pub color: i32,
    pub animation: i32,
    pub easing: i32,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct WiredTransparencyUpdate {
    pub targets: Vec<i32>,
    pub transparency: WiredTransparency,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct WiredHighlightUpdate {
    pub targets: Vec<i32>,
    pub highlight: WiredHighlight,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct WiredVisualizationState {
    pub transparencies: Vec<(i32, WiredTransparency)>,
    pub highlights: Vec<(i32, WiredHighlight)>,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct WiredEnvironment {
    pub has_click_user_wired: bool,
    pub enabled_achievements: Vec<String>,
    pub ui_inputs: Vec<String>,
    pub safety_warning: bool,
}

fn strict_count(r: &mut Reader) -> WireResult<usize> {
    let n = r.int()?;
    usize::try_from(n).map_err(|_| WireError::BadLength(i64::from(n)))
}

fn strict_list<T>(r: &mut Reader, mut item: impl FnMut(&mut Reader) -> WireResult<T>) -> WireResult<Vec<T>> {
    let n = strict_count(r)?;
    let mut out = Vec::with_capacity(n.min(r.remaining() / 4));
    for _ in 0..n {
        out.push(item(r)?);
    }
    Ok(out)
}

impl WiredTransparency {
    fn parse(r: &mut Reader) -> WireResult<Self> {
        Ok(Self { transparency: r.int()?, allow_click_through: r.bool()?, easing: r.int()? })
    }

    fn write(&self, w: &mut Writer) {
        w.int(self.transparency).bool(self.allow_click_through).int(self.easing);
    }
}

impl WiredHighlight {
    fn parse(r: &mut Reader) -> WireResult<Self> {
        Ok(Self { highlight_type: r.int()?, strength: r.int()?, color: r.int()?, animation: r.int()?, easing: r.int()? })
    }

    fn write(&self, w: &mut Writer) {
        w.int(self.highlight_type).int(self.strength).int(self.color).int(self.animation).int(self.easing);
    }
}

pub fn parse_wired_transparency(r: &mut Reader) -> WireResult<WiredTransparencyUpdate> {
    let targets = strict_list(r, |r| r.int())?;
    Ok(WiredTransparencyUpdate { targets, transparency: WiredTransparency::parse(r)? })
}

pub fn parse_wired_highlight(r: &mut Reader) -> WireResult<WiredHighlightUpdate> {
    let targets = strict_list(r, |r| r.int())?;
    Ok(WiredHighlightUpdate { targets, highlight: WiredHighlight::parse(r)? })
}

pub fn parse_wired_visualization_state(r: &mut Reader) -> WireResult<WiredVisualizationState> {
    let transparencies = strict_list(r, |r| Ok((r.int()?, WiredTransparency::parse(r)?)))?;
    let highlights = strict_list(r, |r| Ok((r.int()?, WiredHighlight::parse(r)?)))?;
    Ok(WiredVisualizationState { transparencies, highlights })
}

pub fn parse_wired_environment(r: &mut Reader) -> WireResult<WiredEnvironment> {
    let has_click_user_wired = r.bool()?;
    let mut enabled_achievements = Vec::new();
    if r.remaining() > 0 {
        for _ in 0..r.int()?.max(0) {
            enabled_achievements.push(r.string()?);
        }
    }
    let ui_inputs = super::strings(r)?;
    let safety_warning = r.remaining() > 0 && r.bool()?;
    Ok(WiredEnvironment { has_click_user_wired, enabled_achievements, ui_inputs, safety_warning })
}

impl WiredTransparencyUpdate {
    pub fn write(&self, w: &mut Writer) {
        super::write_ints(w, &self.targets);
        self.transparency.write(w);
    }
}

impl WiredHighlightUpdate {
    pub fn write(&self, w: &mut Writer) {
        super::write_ints(w, &self.targets);
        self.highlight.write(w);
    }
}

impl WiredVisualizationState {
    pub fn write(&self, w: &mut Writer) {
        w.int(self.transparencies.len() as i32);
        for (id, t) in &self.transparencies {
            w.int(*id);
            t.write(w);
        }
        w.int(self.highlights.len() as i32);
        for (id, h) in &self.highlights {
            w.int(*id);
            h.write(w);
        }
    }
}

impl WiredEnvironment {
    pub fn write(&self, w: &mut Writer) {
        w.bool(self.has_click_user_wired);
        super::write_strings(w, &self.enabled_achievements);
        super::write_strings(w, &self.ui_inputs);
        w.bool(self.safety_warning);
    }
}
