use ahash::AHashMap;
use ui::layout::Node;

use super::config::property;
use super::generic::GenericWidget;
use super::kit::Kit;

pub const AVATAR_IMAGE: &str = "avatar_image";
const GENERIC: &str = "generic";
const CONTAINER: &str = "widgetcontainer";
const AVATAR: &str = "avatarimage";
const UNPORTED: [&str; 18] = [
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
    "bonusrare",
];

pub const FIXED: [&str; 3] = [AVATAR, GENERIC, CONTAINER];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Kind {
    Generic,
    Container,
    Avatar,
}

fn kind(name: &str) -> Option<Kind> {
    match name {
        GENERIC => Some(Kind::Generic),
        CONTAINER => Some(Kind::Container),
        AVATAR => Some(Kind::Avatar),
        _ if UNPORTED.contains(&name) => {
            log::info!("landing view: widget {name} is not ported yet");
            None
        }
        _ => None,
    }
}

fn build_generic(kit: &mut Kit, slot: usize, code: &str) -> Option<GenericWidget> {
    GenericWidget::build(kit, slot, code)
        .map_err(|element| log::info!("landing view: generic widget {code} uses the unported element {element}"))
        .ok()
}

pub struct ContainerWidget {
    slot: usize,
    scheduling: String,
    widgets: AHashMap<String, Option<GenericWidget>>,
    current: Option<String>,
    pending: Option<String>,
    size: (i32, i32),
}

impl ContainerWidget {
    fn prepare(&mut self, kit: &mut Kit) -> bool {
        let Some(code) = self.pending.take() else { return false };
        self.current = None;
        if !code.is_empty() {
            if !self.widgets.contains_key(&code) {
                let inner = match kind(&property(kit.variables, &format!("landing.view.{code}.widget"))) {
                    Some(Kind::Generic) => build_generic(kit, self.slot, &code),
                    _ => None,
                };
                self.widgets.insert(code.clone(), inner);
            }
            if let Some(Some(inner)) = self.widgets.get(&code) {
                self.size = (inner.node.rect.w, inner.node.rect.h);
                self.current = Some(code);
            }
        }
        true
    }

    fn current(&self) -> Option<&GenericWidget> {
        self.current.as_ref().and_then(|c| self.widgets.get(c)).and_then(Option::as_ref)
    }

    fn current_mut(&mut self) -> Option<&mut GenericWidget> {
        let code = self.current.as_ref()?;
        self.widgets.get_mut(code).and_then(Option::as_mut)
    }
}

pub enum Widget {
    Generic { slot: usize, code: String, built: Option<Option<Box<GenericWidget>>> },
    Container(ContainerWidget),
    Avatar { size: Option<(i32, i32)> },
}

impl Widget {
    pub fn create(name: &str, slot: usize, code: String, scheduling: String) -> Option<Self> {
        Some(match kind(name)? {
            Kind::Generic => Self::Generic { slot, code, built: None },
            Kind::Container => Self::Container(ContainerWidget {
                slot,
                scheduling,
                widgets: AHashMap::new(),
                current: None,
                pending: None,
                size: (0, 0),
            }),
            Kind::Avatar => Self::Avatar { size: None },
        })
    }

    pub fn scheduling(&self) -> Option<&str> {
        match self {
            Self::Container(c) => Some(&c.scheduling),
            _ => None,
        }
    }

    pub fn on_timing_code(&mut self, scheduling: &str, code: &str) {
        if let Self::Container(c) = self
            && c.scheduling == scheduling
        {
            c.pending = Some(code.to_string());
        }
    }

    pub fn prepare(&mut self, kit: &mut Kit) -> bool {
        match self {
            Self::Generic { slot, code, built } if built.is_none() => {
                *built = Some(build_generic(kit, *slot, code).map(Box::new));
                true
            }
            Self::Container(c) => c.prepare(kit),
            _ => false,
        }
    }

    fn generic_mut(&mut self) -> Option<&mut GenericWidget> {
        match self {
            Self::Generic { built: Some(Some(g)), .. } => Some(g),
            Self::Container(c) => c.current_mut(),
            _ => None,
        }
    }

    pub fn bitmap_uri(&self) -> Option<&str> {
        match self {
            Self::Generic { built: Some(Some(g)), .. } => g.bitmap_uri(),
            Self::Container(c) => c.current().and_then(GenericWidget::bitmap_uri),
            _ => None,
        }
    }

    pub fn fit_bitmap(&mut self, size: (i32, i32)) {
        if let Some(generic) = self.generic_mut() {
            generic.fit_bitmap(size);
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
            Self::Generic { built: Some(Some(g)), .. } => Some(g.node.clone()),
            Self::Generic { .. } => None,
            Self::Container(c) => {
                let mut node = layouts.container.root.clone();
                if c.size != (0, 0) {
                    node.rect.w = c.size.0;
                    node.rect.h = c.size.1;
                }
                node.children.extend(c.current().map(|g| g.node.clone()));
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
