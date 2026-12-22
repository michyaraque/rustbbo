use std::fmt::Write;

use super::active::Active;
use super::{Composer, Inputs};
use crate::actions::ActionId;
use crate::data::BodyPart;
use crate::figure::FigureEntry;
use crate::kind;
use crate::kind::PartKind;
use crate::param::Param;
use crate::pose::Pose;

#[derive(Clone, Copy)]
pub(super) enum Frames {
    Count(u32),
    Part(ActionId),
}

#[derive(Clone, Copy)]
pub(super) struct Container {
    pub(super) kind: PartKind,
    pub(super) id: Param,
    pub(super) flipped: PartKind,
    pub(super) tint: Option<u32>,
    pub(super) alpha: u8,
    pub(super) frames: Frames,
    pub(super) libs: (u16, u16),
}

const BODY: &str = "hh_human_body";
const ITEMS: &str = "hh_human_item";

impl Composer {
    pub(super) fn collect_figure_libs(&mut self, inputs: &Inputs, figure: &[FigureEntry], pose: Pose) {
        self.figure_libs.clear();
        for entry in figure {
            let Some((_, set)) = inputs.data.set(entry.kind, entry.set) else { continue };
            for part in &set.parts {
                for lib in inputs.map.libraries(part.kind, part.id) {
                    if !self.figure_libs.contains(&lib) {
                        self.figure_libs.push(lib);
                    }
                }
            }
        }
        if let Some(effect) = pose.effect {
            self.key.clear();
            let _ = write!(self.key, "{}", effect.id);
            for &lib in inputs.effect_map.libraries(&self.key) {
                if !self.figure_libs.contains(&lib) {
                    self.figure_libs.push(lib);
                }
            }
        }
        if let Some(dance) = pose.dance {
            self.key.clear();
            let _ = write!(self.key, "dance.{dance}");
            for &lib in inputs.effect_map.libraries(&self.key) {
                if !self.figure_libs.contains(&lib) {
                    self.figure_libs.push(lib);
                }
            }
        }
        for name in [BODY, ITEMS] {
            if let Some(lib) = inputs.map.find(name)
                && !self.figure_libs.contains(&lib)
            {
                self.figure_libs.push(lib);
            }
        }
    }

    pub(super) fn collect_parts(
        &mut self,
        inputs: &Inputs,
        figure: &[FigureEntry],
        part: BodyPart,
        dir: u8,
        action: Active,
        items: &[(PartKind, Param)],
    ) {
        let def = inputs.actions.def(action.action);
        self.containers.clear();
        self.figure_parts.clear();
        self.libs.clear();
        self.active_parts.clear();
        self.active_parts.extend_from_slice(inputs.actions.active_parts(&def.part_set));
        let anim = action.animation.filter(|_| def.animation).map(|r| inputs.effects.at(r));
        let count = anim.map_or(1, |a| a.frame_count(action.overriding.as_str()).max(1) as u32);
        if let Some(anim) = anim {
            let mut animated = false;
            anim.animated_body_parts(action.overriding.as_str(), |p| animated |= p == part);
            if animated {
                for d in self.dynamic.iter().filter(|d| d.part == part && d.geometry == self.geometry) {
                    self.active_parts.push(d.kind);
                }
            }
        }
        let frames = |kind: PartKind| {
            if inputs.animations.frames(&def.id, kind).is_some() { Frames::Part(action.action) } else { Frames::Count(count) }
        };
        inputs.geometry.items(self.geometry, part, dir, &self.dynamic, &mut self.items);
        for entry in figure {
            if items.iter().any(|(k, _)| *k == entry.kind) {
                continue;
            }
            let Some((settype, set)) = inputs.data.set(entry.kind, entry.set) else { continue };
            if !inputs.data.has_palette(settype.palette) {
                continue;
            }
            let lib_start = self.libs.len();
            for p in &set.parts {
                for lib in inputs.map.libraries(p.kind, p.id) {
                    if !self.libs[lib_start..].contains(&lib) {
                        self.libs.push(lib);
                    }
                }
            }
            let libs = (lib_start as u16, self.libs.len() as u16);
            self.hidden.extend_from_slice(&set.hidden);
            for p in set.parts.iter().filter(|p| self.items.contains(&p.kind)) {
                let tint = (p.color_index > 0 && p.kind != kind!("ey"))
                    .then(|| entry.colors.get(p.color_index as usize - 1))
                    .flatten()
                    .and_then(|&c| inputs.data.color(settype.palette, c));
                self.figure_parts.push(Container {
                    kind: p.kind,
                    id: Param::number(p.id),
                    flipped: inputs.actions.flipped(p.kind),
                    tint,
                    alpha: 255,
                    frames: frames(p.kind),
                    libs,
                });
            }
        }
        for i in 0..self.items.len() {
            let kind = self.items[i];
            let mut worn = self.figure_parts.iter().filter(|c| c.kind == kind).peekable();
            if let Some(&(_, base)) = items.iter().find(|(k, _)| *k == kind) {
                let tint = worn.last().and_then(|c| c.tint).filter(|_| kind != kind!("ey"));
                self.containers.push(Container { kind, id: base, flipped: kind, tint, alpha: 255, frames: frames(kind), libs: (0, 0) });
                continue;
            }
            if worn.peek().is_some() {
                if !self.hidden.contains(&kind) {
                    self.containers.extend(worn);
                }
                continue;
            }
            if !self.active_parts.contains(&kind) || inputs.geometry.body_part_of(self.geometry, kind, &self.dynamic) != Some(part) {
                continue;
            }
            let Some(static_id) = self.append_to_figure(inputs, kind) else { continue };
            let id = match static_id {
                Some(s) => Param::number(s),
                None if action.param.is_empty() => Param::new("1"),
                None => action.param,
            };
            let blend = anim.and_then(|a| a.add(kind)).map_or(1.0, |a| a.blend);
            let alpha = (blend.clamp(0.0, 1.0) * 255.0).round() as u8;
            self.containers.push(Container { kind, id, flipped: kind, tint: None, alpha, frames: frames(kind), libs: (0, 0) });
        }
    }
}
