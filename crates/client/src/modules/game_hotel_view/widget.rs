use ahash::AHashMap;
use ui::layout::Node;

use super::config::property;
use super::kit::Kit;
use super::live::{Live, Outbox, Reply, Request, named};
use super::portraits::{SOUTH_EAST, Seat, Who, body};
use super::promos::Promo;
use crate::imaging::likeness::Cut;

const AVATAR_IMAGE: &str = "avatar_image";
const CONTAINER: &str = "widgetcontainer";
const AVATAR: &str = "avatarimage";
const PORTRAIT_SIZE: (i32, i32) = (90, 130);

pub const FIXED: [&str; 15] = [
    AVATAR,
    "expiringcatalogpage",
    "expiringcatalogpagesmall",
    "communitygoal",
    "catalogpromo",
    "achievementcompetition_hall_of_fame",
    "achievementcompetition_prizes",
    "dailyquest",
    "nextlimitedrarecountdown",
    "habbomoderationpromo",
    "habbotalentspromo",
    "habbowaypromo",
    "safetyquizpromo",
    "generic",
    CONTAINER,
];

pub struct ContainerWidget {
    slot: usize,
    scheduling: String,
    widgets: AHashMap<String, Option<Box<dyn Live>>>,
    current: Option<String>,
    pending: Option<String>,
    size: (i32, i32),
}

impl ContainerWidget {
    fn switch(&mut self, kit: &mut Kit, code: String, out: &mut Outbox) {
        self.current = None;
        if code.is_empty() {
            return;
        }
        let slot = self.slot;
        let content = self.widgets.entry(code.clone()).or_insert_with(|| {
            let name = property(kit.variables, &format!("landing.view.{code}.widget"));
            Promo::named(&name).and_then(|promo| promo.build(kit, slot, &code, out))
        });
        if let Some(content) = content {
            content.refresh(out);
            content.prepare(kit, out);
            let rect = content.node().rect;
            self.size = (rect.w, rect.h);
            self.current = Some(code);
        }
    }

    fn current(&self) -> Option<&dyn Live> {
        self.current.as_ref().and_then(|code| self.widgets.get(code)).and_then(Option::as_deref)
    }

    fn current_mut(&mut self) -> Option<&mut Box<dyn Live>> {
        let code = self.current.as_ref()?;
        self.widgets.get_mut(code).and_then(Option::as_mut)
    }
}

pub enum Built {
    Pending,
    Failed,
    Ready(Box<dyn Live>),
}

pub enum Widget {
    Content { promo: Promo, slot: usize, code: String, built: Built },
    Container(ContainerWidget),
    Avatar(Box<Seat>),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Change {
    None,
    Redrawn,
    Replaced,
}

impl Widget {
    pub fn create(name: &str, slot: usize, code: String, scheduling: String) -> Option<Self> {
        Some(match name {
            CONTAINER => {
                Self::Container(ContainerWidget { slot, scheduling, widgets: AHashMap::new(), current: None, pending: None, size: (0, 0) })
            }
            AVATAR => Self::Avatar(Box::new(Seat::new(AVATAR_IMAGE.into(), Who::Me, body(SOUTH_EAST), Cut::Whole))),
            _ => Self::Content { promo: Promo::named(name)?, slot, code, built: Built::Pending },
        })
    }

    pub fn refresh(&mut self, out: &mut Outbox) {
        match self {
            Self::Content { built: Built::Ready(content), .. } => content.refresh(out),
            Self::Container(c) => out.push(Request::TimingCode(c.scheduling.clone())),
            _ => {}
        }
    }

    pub fn receive(&mut self, reply: &Reply, out: &mut Outbox) {
        match self {
            Self::Content { built: Built::Ready(content), .. } => content.receive(reply, out),
            Self::Container(c) => {
                if let Reply::TimingCode { scheduling, code } = reply
                    && *scheduling == c.scheduling
                {
                    c.pending = Some(code.clone());
                }
                c.widgets.values_mut().flatten().for_each(|content| content.receive(reply, out));
            }
            _ => {}
        }
    }

    pub fn prepare(&mut self, kit: &mut Kit, out: &mut Outbox) -> Change {
        match self {
            Self::Content { promo, slot, code, built: built @ Built::Pending } => {
                *built = promo.build(kit, *slot, code, out).map_or(Built::Failed, |mut content| {
                    content.refresh(out);
                    content.prepare(kit, out);
                    Built::Ready(content)
                });
                return Change::Replaced;
            }
            Self::Container(c) => {
                if let Some(code) = c.pending.take() {
                    c.switch(kit, code, out);
                    return Change::Replaced;
                }
            }
            _ => {}
        }
        if self.content_mut().is_some_and(|content| content.prepare(kit, out)) { Change::Redrawn } else { Change::None }
    }

    pub fn content(&self) -> Option<&dyn Live> {
        match self {
            Self::Content { built: Built::Ready(content), .. } => Some(&**content),
            Self::Container(c) => c.current(),
            _ => None,
        }
    }

    fn content_mut(&mut self) -> Option<&mut Box<dyn Live>> {
        match self {
            Self::Content { built: Built::Ready(content), .. } => Some(content),
            Self::Container(c) => c.current_mut(),
            _ => None,
        }
    }

    pub fn click(&mut self, path: &[String], out: &mut Outbox) {
        if let Some(content) = self.content_mut().filter(|content| named(path, &content.node().name)) {
            content.click(path, out);
        }
    }

    pub fn hover(&mut self, path: &[String]) {
        if let Some(content) = self.content_mut() {
            content.hover(path);
        }
    }

    pub fn seats(&mut self) -> &mut [Seat] {
        match self {
            Self::Avatar(seat) => std::slice::from_mut(&mut **seat),
            _ => self.content_mut().filter(|content| content.node().visible).map_or(&mut [], |content| content.seats()),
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
            Self::Avatar(_) => {
                let mut node = layouts.avatar.root.clone();
                node.kind = "bitmap".into();
                node.name = AVATAR_IMAGE.into();
                (node.rect.w, node.rect.h) = PORTRAIT_SIZE;
                Some(node)
            }
        }
    }
}
