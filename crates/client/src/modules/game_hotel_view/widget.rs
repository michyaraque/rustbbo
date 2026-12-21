use ahash::AHashMap;
use proto::messages::{BonusRareInfo, SecondsUntil};
use ui::layout::Node;

use super::config::property;
use super::content::{Content, ContentKind};
use super::kit::{Kit, Request};

pub const AVATAR_IMAGE: &str = "avatar_image";
const GENERIC: &str = "generic";
const CONTAINER: &str = "widgetcontainer";
const AVATAR: &str = "avatarimage";
const BONUS_RARE: &str = "bonusrare";
const UNPORTED: [&str; 17] = [
    "expiringcatalogpage",
    "expiringcatalogpagesmall",
    "communitygoal",
    "communitygoalvsmode",
    "communitygoalvsmodevote",
    "catalogpromo",
    "catalogpromosmall",
    "achievementcompetition_hall_of_fame",
    "achievementcompetition_prizes",
    "dailyquest",
    "nextlimitedrarecountdown",
    "habbomoderationpromo",
    "habbotalentspromo",
    "habbowaypromo",
    "roomhoppernetwork",
    "safetyquizpromo",
    "promoarticle",
];

pub const FIXED: [&str; 3] = [AVATAR, GENERIC, CONTAINER];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Kind {
    Content(ContentKind),
    Container,
    Avatar,
}

fn kind(name: &str) -> Option<Kind> {
    match name {
        GENERIC => Some(Kind::Content(ContentKind::Generic)),
        BONUS_RARE => Some(Kind::Content(ContentKind::BonusRare)),
        CONTAINER => Some(Kind::Container),
        AVATAR => Some(Kind::Avatar),
        _ if UNPORTED.contains(&name) => {
            log::info!("landing view: widget {name} is not ported yet");
            None
        }
        _ => None,
    }
}

pub struct ContainerWidget {
    slot: usize,
    scheduling: String,
    widgets: AHashMap<String, Option<Content>>,
    current: Option<String>,
    pending: Option<String>,
    size: (i32, i32),
}

impl ContainerWidget {
    fn switch(&mut self, kit: &mut Kit, code: String, requests: &mut Vec<Request>) {
        self.current = None;
        if code.is_empty() {
            return;
        }
        let slot = self.slot;
        let content = self.widgets.entry(code.clone()).or_insert_with(|| {
            match kind(&property(kit.variables, &format!("landing.view.{code}.widget"))) {
                Some(Kind::Content(kind)) => Content::build(kit, kind, slot, &code, requests),
                _ => None,
            }
        });
        if let Some(content) = content {
            content.refresh(requests);
            let rect = content.node().rect;
            self.size = (rect.w, rect.h);
            self.current = Some(code);
        }
    }

    fn prepare(&mut self, kit: &mut Kit, requests: &mut Vec<Request>) -> bool {
        let switched = self.pending.take().map(|code| self.switch(kit, code, requests)).is_some();
        self.current_mut().is_some_and(|content| content.prepare(kit)) || switched
    }

    fn current(&self) -> Option<&Content> {
        self.current.as_ref().and_then(|code| self.widgets.get(code)).and_then(Option::as_ref)
    }

    fn current_mut(&mut self) -> Option<&mut Content> {
        let code = self.current.as_ref()?;
        self.widgets.get_mut(code).and_then(Option::as_mut)
    }
}

pub enum Built {
    Pending,
    Failed,
    Ready(Content),
}

pub enum Widget {
    Content { kind: ContentKind, slot: usize, code: String, built: Built },
    Container(ContainerWidget),
    Avatar { size: Option<(i32, i32)> },
}

impl Widget {
    pub fn create(name: &str, slot: usize, code: String, scheduling: String) -> Option<Self> {
        Some(match kind(name)? {
            Kind::Content(kind) => Self::Content { kind, slot, code, built: Built::Pending },
            Kind::Container => {
                Self::Container(ContainerWidget { slot, scheduling, widgets: AHashMap::new(), current: None, pending: None, size: (0, 0) })
            }
            Kind::Avatar => Self::Avatar { size: None },
        })
    }

    pub fn refresh(&self, requests: &mut Vec<Request>) {
        match self {
            Self::Content { built: Built::Ready(content), .. } => content.refresh(requests),
            Self::Container(c) => requests.push(Request::TimingCode(c.scheduling.clone())),
            _ => {}
        }
    }

    pub fn on_timing_code(&mut self, scheduling: &str, code: &str) {
        if let Self::Container(c) = self
            && c.scheduling == scheduling
        {
            c.pending = Some(code.to_string());
        }
    }

    fn for_each_content(&mut self, apply: impl FnMut(&mut Content)) {
        match self {
            Self::Content { built: Built::Ready(content), .. } => std::iter::once(content).for_each(apply),
            Self::Container(c) => c.widgets.values_mut().flatten().for_each(apply),
            _ => {}
        }
    }

    pub fn on_seconds_until(&mut self, reply: &SecondsUntil, now: f64) {
        self.for_each_content(|content| content.on_seconds_until(reply, now));
    }

    pub fn on_bonus_rare(&mut self, info: &BonusRareInfo) {
        self.for_each_content(|content| content.on_bonus_rare(info));
    }

    pub fn prepare(&mut self, kit: &mut Kit, requests: &mut Vec<Request>) -> bool {
        match self {
            Self::Content { kind, slot, code, built: built @ Built::Pending } => {
                *built = Content::build(kit, *kind, *slot, code, requests).map_or(Built::Failed, |content| {
                    content.refresh(requests);
                    Built::Ready(content)
                });
                true
            }
            Self::Content { built: Built::Ready(content), .. } => content.prepare(kit),
            Self::Container(c) => c.prepare(kit, requests),
            _ => false,
        }
    }

    fn content(&self) -> Option<&Content> {
        match self {
            Self::Content { built: Built::Ready(content), .. } => Some(content),
            Self::Container(c) => c.current(),
            _ => None,
        }
    }

    pub fn bitmap_uri(&self) -> Option<&str> {
        self.content().and_then(Content::bitmap_uri)
    }

    pub fn fit_bitmap(&mut self, size: (i32, i32)) {
        match self {
            Self::Content { built: Built::Ready(content), .. } => content.fit_bitmap(size),
            Self::Container(c) => {
                if let Some(content) = c.current_mut() {
                    content.fit_bitmap(size);
                }
            }
            _ => {}
        }
    }

    pub fn set_avatar_size(&mut self, size: (i32, i32)) -> bool {
        match self {
            Self::Avatar { size: current } if *current != Some(size) => {
                *current = Some(size);
                true
            }
            _ => false,
        }
    }

    pub fn node(&self, kit: &Kit) -> Option<Node> {
        let layouts = kit.layouts();
        match self {
            Self::Content { .. } => self.content().map(|content| content.node().clone()),
            Self::Container(c) => {
                let mut node = layouts.container.root.clone();
                if c.size != (0, 0) {
                    node.rect.w = c.size.0;
                    node.rect.h = c.size.1;
                }
                node.children.extend(c.current().map(|content| content.node().clone()));
                Some(node)
            }
            Self::Avatar { size } => {
                let mut node = layouts.avatar.root.clone();
                node.kind = "bitmap".into();
                node.name = AVATAR_IMAGE.into();
                if let Some((w, h)) = *size {
                    node.rect.w = w;
                    node.rect.h = h;
                }
                Some(node)
            }
        }
    }
}
