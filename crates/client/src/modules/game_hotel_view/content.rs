use proto::messages::{BonusRareInfo, SecondsUntil};
use ui::layout::Node;

use super::bonus_rare::BonusRare;
use super::generic::GenericWidget;
use super::kit::{Kit, Request};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ContentKind {
    Generic,
    BonusRare,
}

pub enum Content {
    Generic(Box<GenericWidget>),
    BonusRare(Box<BonusRare>),
}

impl Content {
    pub fn build(kit: &mut Kit, kind: ContentKind, slot: usize, code: &str, requests: &mut Vec<Request>) -> Option<Self> {
        match kind {
            ContentKind::Generic => GenericWidget::build(kit, slot, code)
                .map_err(|element| log::info!("landing view: generic widget {code} uses the unported element {element}"))
                .ok()
                .map(|generic| Self::Generic(Box::new(generic))),
            ContentKind::BonusRare => {
                requests.push(Request::BonusRare);
                Some(Self::BonusRare(Box::new(BonusRare::build(kit))))
            }
        }
    }

    pub fn node(&self) -> &Node {
        match self {
            Self::Generic(generic) => &generic.node,
            Self::BonusRare(promo) => &promo.node,
        }
    }

    pub fn refresh(&self, requests: &mut Vec<Request>) {
        match self {
            Self::Generic(generic) => generic.refresh(requests),
            Self::BonusRare(_) => requests.push(Request::BonusRare),
        }
    }

    pub fn prepare(&mut self, kit: &mut Kit) -> bool {
        match self {
            Self::Generic(generic) => generic.prepare(kit),
            Self::BonusRare(promo) => promo.prepare(kit),
        }
    }

    pub fn on_seconds_until(&mut self, reply: &SecondsUntil, now: f64) {
        if let Self::Generic(generic) = self {
            generic.on_seconds_until(reply, now);
        }
    }

    pub fn on_bonus_rare(&mut self, info: &BonusRareInfo) {
        if let Self::BonusRare(promo) = self {
            promo.on_info(info);
        }
    }

    pub fn bitmap_uri(&self) -> Option<&str> {
        match self {
            Self::Generic(generic) => generic.bitmap_uri(),
            Self::BonusRare(_) => None,
        }
    }

    pub fn fit_bitmap(&mut self, size: (i32, i32)) {
        if let Self::Generic(generic) = self {
            generic.fit_bitmap(size);
        }
    }
}
