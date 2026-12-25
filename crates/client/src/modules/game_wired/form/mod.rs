mod blocks;
mod caption;
mod choices;
mod control;
mod sections;

use self::blocks::PickButtons;
use super::style::{Metrics, StyleKind};

pub use self::blocks::{
    Advanced, AssetButton, Block, Detached, DetachedId, HeaderButton, HeaderOption, List, Padded, PaddedFrame, Section, Text, TextMode,
    TextWidth, TitleSource, ToggleAsset, collapsible, keyed, section,
};
pub use self::caption::Caption;
pub use self::choices::{Checks, Dropdown, DropdownOption, DropdownWidth, OptionSearch, Pick, Radio, RadioItem};
pub use self::control::{Avatar, Control};
pub use self::sections::delay_mode_options;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct ControlId(pub usize);

impl ControlId {
    pub fn avatar_slot(self) -> String {
        format!("wired_{}_avatar", self.0)
    }
}

#[derive(Debug, Default)]
pub struct Form {
    pub style: StyleKind,
    pub blocks: Vec<Block>,
    pub controls: Vec<Control>,
    pub detached: Vec<Detached>,
    pub picks: PickButtons,
    hidden: Vec<ControlId>,
    disabled: Vec<ControlId>,
}

impl Form {
    pub fn styled(style: StyleKind) -> Self {
        Self { style, ..Self::default() }
    }

    pub fn metrics(&self) -> &'static Metrics {
        self.style.metrics()
    }

    pub fn add(&mut self, control: Control) -> ControlId {
        self.controls.push(control);
        ControlId(self.controls.len() - 1)
    }

    pub fn detach(&mut self, title: Caption, width: i32, blocks: Vec<Block>) -> DetachedId {
        self.detached.push(Detached { title, blocks, width, visible: false, recentered: false });
        DetachedId(self.detached.len() - 1)
    }

    pub fn recenter_detached(&mut self, id: DetachedId) {
        if let Some(d) = self.detached.get_mut(id.0) {
            d.recentered = true;
        }
    }

    pub fn is_detached_visible(&self, id: DetachedId) -> bool {
        self.detached.get(id.0).is_some_and(|d| d.visible)
    }

    pub fn show_detached(&mut self, id: DetachedId, visible: bool) {
        if let Some(d) = self.detached.get_mut(id.0) {
            d.visible = visible;
        }
    }

    pub fn set_visible(&mut self, id: ControlId, visible: bool) {
        self.hidden.retain(|h| *h != id);
        if !visible {
            self.hidden.push(id);
        }
    }

    pub fn set_section_disabled(&mut self, id: ControlId, disabled: bool) {
        self.disabled.retain(|h| *h != id);
        if disabled {
            self.disabled.push(id);
        }
    }

    fn primary(block: &Block) -> Option<ControlId> {
        match block {
            Block::Control(id) => Some(*id),
            Block::Section(s) => match (&s.left, s.child.as_ref()) {
                _ if s.key.is_some() => s.key,
                (Some(HeaderOption::Number(id)), _) => Some(*id),
                (_, Block::Control(id)) => Some(*id),
                _ => None,
            },
            Block::Center(child) | Block::Bordered(child) | Block::Right(child) => Self::primary(child),
            Block::Padded(padded) => Self::primary(&padded.child),
            Block::Text(t) => t.key,
            Block::List(l) => l.key,
            _ => None,
        }
    }

    pub fn is_hidden(&self, block: &Block) -> bool {
        Self::primary(block).is_some_and(|id| self.hidden.contains(&id))
    }

    pub fn is_disabled(&self, block: &Block) -> bool {
        Self::primary(block).is_some_and(|id| self.disabled.contains(&id))
    }

    pub fn enabled_controls(&self) -> Vec<ControlId> {
        let mut out = Vec::new();
        let detached = self.detached.iter().filter(|d| d.visible).flat_map(|d| &d.blocks);
        for block in self.blocks.iter().chain(detached) {
            self.collect_enabled(block, &mut out);
        }
        out
    }

    fn collect_enabled(&self, block: &Block, out: &mut Vec<ControlId>) {
        if self.is_hidden(block) || self.is_disabled(block) {
            return;
        }
        let is_open = |id: ControlId| !self.source_types(id).is_some_and(|types| types.disabled);
        match block {
            Block::Header { sources, .. } => out.extend(sources.filter(|&id| is_open(id))),
            Block::Section(s) => {
                for o in s.left.iter().chain(&s.right) {
                    let (HeaderOption::Number(id)
                    | HeaderOption::DelayMode(id)
                    | HeaderOption::Expand(id)
                    | HeaderOption::SourceType(id)
                    | HeaderOption::Fill(id)
                    | HeaderOption::Link(id)) = o
                    else {
                        continue;
                    };
                    if is_open(*id) {
                        out.push(*id);
                    }
                }
                if s.expand.is_none_or(|id| self.expanded(id)) {
                    self.collect_enabled(&s.child, out);
                }
            }
            Block::List(l) if !l.disabled => {
                for item in &l.items {
                    self.collect_enabled(item, out);
                }
            }
            Block::Center(child) | Block::Bordered(child) | Block::Right(child) => self.collect_enabled(child, out),
            Block::Padded(padded) => self.collect_enabled(&padded.child, out),
            Block::Columns(sections) => sections.iter().for_each(|s| self.collect_enabled(s, out)),
            Block::Advanced(advanced) => {
                out.push(advanced.expand);
                if self.expanded(advanced.expand) {
                    advanced.items.iter().for_each(|b| self.collect_enabled(b, out));
                }
            }
            Block::Control(id) => {
                out.push(*id);
                if let Some(item) = self.radio(*id).and_then(|r| r.items.iter().find(|i| i.id == r.selected)) {
                    for extra in item.under.iter().chain(&item.beside) {
                        self.collect_enabled(extra, out);
                    }
                }
                if let Some(c) = self.checks(*id) {
                    for (i, (under, beside)) in c.under.iter().zip(&c.beside).enumerate() {
                        for b in under.iter().chain(beside).filter(|_| c.selected[i] && !c.disabled[i]) {
                            self.collect_enabled(b, out);
                        }
                    }
                }
            }
            _ => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn centered_controls_stay_enabled_and_visible() {
        let mut form = Form::default();
        let id = form.add(Control::Avatar(Avatar { figure: "hd-180-1".into() }));
        form.blocks.push(Block::Center(Box::new(Block::Control(id))));
        let block = form.blocks.first().unwrap();
        assert!(!form.is_hidden(block));
        assert!(!form.is_disabled(block));
        assert_eq!(form.enabled_controls(), vec![id]);
        assert_eq!(form.avatar(id).unwrap().figure, "hd-180-1");
    }
}
