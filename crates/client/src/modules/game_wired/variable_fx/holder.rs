use std::rc::Rc;

use ahash::AHashMap;

use super::assets::FxAssets;
use super::logic::{HolderLogic, LogicConfigs};
use super::stack::{Controller, Stack};
use super::visual::VisualConfigs;

pub const STACK_LAYER: i32 = 0;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Entity {
    Furni(i32),
    Unit(i32),
}

impl Entity {
    pub fn of(user: bool, id: i32) -> Self {
        if user { Self::Unit(id) } else { Self::Furni(id) }
    }

    pub fn is_user(self) -> bool {
        matches!(self, Self::Unit(_))
    }

    pub fn tag(self) -> (char, i32) {
        match self {
            Self::Furni(id) => ('f', id),
            Self::Unit(id) => ('u', id),
        }
    }
}

#[derive(Default)]
pub struct Configs {
    pub logic: LogicConfigs,
    pub visual: VisualConfigs,
}

#[derive(Debug, Default)]
pub struct Texture {
    pub current: Option<(String, render::TexRect)>,
    pub pending: Option<String>,
    pub version: Option<(u32, u32)>,
}

#[derive(Default)]
pub struct Holder {
    pub logic: HolderLogic,
    controller: Controller,
    pub stack: Stack,
    pub textures: AHashMap<u64, Texture>,
}

impl Holder {
    pub fn tick(&mut self, configs: &Configs, assets: Option<&Rc<FxAssets>>, next_id: &mut u64, now: f64) {
        self.logic.update_publication(now, &configs.logic);
        let Some(assets) = assets else { return };
        let model = self.logic.published().cloned();
        let changed = self.controller.reconcile(model.as_deref(), &configs.visual, assets, &mut self.stack, STACK_LAYER, next_id, now);
        if changed {
            self.stack.update(now);
        } else if !(self.stack.is_empty() && !self.stack.is_shown()) && !(self.stack.is_idle_invisible() && !self.stack.is_shown()) {
            self.stack.animate(now);
        }
    }

    pub fn is_finished(&self) -> bool {
        self.logic.is_empty() && self.stack.is_empty()
    }
}
