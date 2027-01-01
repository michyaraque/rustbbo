use ui::layout::Node;
use ui::window::{Caret, Window};

use super::draft::{Draft, FIELDS, Field};
use super::{NAME, logos};
use crate::assistant::texts::Texts;
use crate::assistant::{KeyNeed, Service};
use crate::host::State;
use crate::windows::lists;

const VIEW: &str = "assistant_choice";
const SERVICES: &str = "services";
const SERVICE_TEMPLATE: &str = "service_template";
const LOCAL_TITLE: &str = "local_title";
const MODELS: &str = "models";
const MODEL_TEMPLATE: &str = "model_template";
const MODELS_BACK: &str = "models_back";
pub const WITH_KEY: &str = "with_key";
pub const WITH_PROGRAM: &str = "with_program";
const SERVICE: &str = "service:";
const MODEL: &str = "model:";
const SERVICE_PITCH: i32 = 26;
const UNDER_A_TITLE: i32 = 21;
const KEY_TOP: i32 = 58;
const UNDER_THE_KEY: i32 = 58;
const MOST_ROWS: usize = 150;
const CONNECTING_TOP: i32 = 62;
const CHOOSING_TOP: i32 = 58;
const WAYS: i32 = 36;
const MODELS_BACK_HEIGHT: i32 = 182;
const MODELS_HEIGHT: i32 = 172;
const CHOSEN_WAY: u32 = 0xc3d8df;
const OTHER_WAY: u32 = 0xffffff;

fn caption(root: &mut Node, name: &str, text: &str) {
    if let Some(node) = root.find_mut(name) {
        node.caption = text.into();
    }
}

fn picture(root: &mut Node, name: &str, service: Service) {
    if let Some(node) = root.find_mut(name) {
        node.set_image(logos::asset(service));
    }
}

fn show(root: &mut Node, name: &str, is_shown: bool) {
    if let Some(node) = root.find_mut(name) {
        node.visible = is_shown;
    }
}

fn taken(root: &mut Node, parent: &str, name: &str) -> Option<Node> {
    let parent = root.find_mut(parent)?;
    let at = parent.children.iter().position(|child| &*child.name == name)?;
    Some(parent.children.remove(at))
}

pub fn service_of(path: &[String]) -> Option<Service> {
    path.iter().find_map(|name| Service::called(name.strip_prefix(SERVICE)?))
}

pub fn model_of(path: &[String]) -> Option<String> {
    path.iter().find_map(|name| name.strip_prefix(MODEL).map(str::to_owned))
}

pub struct Seen<'a> {
    pub texts: &'static Texts,
    pub draft: &'a Draft,
    pub models: Option<&'a [String]>,
    pub connected: Vec<Service>,
    pub status: String,
    pub has_own: bool,
    pub is_busy: bool,
}

pub struct ChoiceWindow {
    pub window: Window,
    model: Node,
}

impl ChoiceWindow {
    pub fn open(state: &mut State, texts: &'static Texts, scope: &str) -> Option<Self> {
        let boot = state.boot.clone()?;
        let captions = [
            (VIEW, texts.title),
            ("scope", scope),
            ("intro", texts.intro),
            ("cloud_title", texts.cloud),
            (LOCAL_TITLE, texts.local),
            ("address_label", texts.address),
            ("address_hint", "https://…/v1"),
            ("key_label", texts.key),
            ("get_key_label", texts.get_key),
            ("connect", texts.connect),
            ("disconnect", texts.disconnect),
            ("search_hint", texts.search),
            ("cost", texts.cost),
            ("use_general", texts.use_general),
            ("use_model", texts.use_model),
            ("program_note", texts.program_note),
        ]
        .map(|(name, text)| (name, text.to_owned()));
        let mut window = state.views.window(VIEW, &boot.content.ui, &boot.gamedata.texts, &mut state.text, &captions)?;
        let service = taken(&mut window.root, SERVICES, SERVICE_TEMPLATE)?;
        let mut model = taken(&mut window.root, MODELS_BACK, MODEL_TEMPLATE)?;
        (model.rect.x, model.rect.y) = (0, 0);
        let local = window.root.find(LOCAL_TITLE)?.rect.y + UNDER_A_TITLE;
        let list = window.root.find_mut(SERVICES)?;
        for (is_local, top) in [(false, service.rect.y), (true, local)] {
            let services = Service::ALL.into_iter().filter(|service| service.is_listed() && service.is_of_this_computer() == is_local);
            list.children.extend((0..).zip(services).map(|(index, own)| {
                let mut row = service.clone();
                row.name = format!("{SERVICE}{}", own.slug()).into();
                row.rect.y = top + index * SERVICE_PITCH;
                caption(&mut row, "service_name", own.name(texts));
                picture(&mut row, "service_logo", own);
                row
            }));
        }
        for (way, name) in [(WITH_KEY, texts.with_key), (WITH_PROGRAM, texts.with_program)] {
            if let Some(way) = window.root.find_mut(way) {
                caption(way, "way_name", name);
            }
        }
        window.center(state.screen.size());
        state.ui.activate(window.id());
        Some(Self { window, model })
    }

    pub fn fill(&mut self, seen: &Seen) {
        let (root, draft) = (&mut *self.window.root, seen.draft);
        let (service, texts) = (draft.service, seen.texts);
        for own in Service::ALL.into_iter().filter(|own| own.is_listed()) {
            if let Some(row) = root.find_mut(&format!("{SERVICE}{}", own.slug())) {
                show(row, "service_selected", own == service.entry());
                show(row, "service_on", seen.connected.iter().any(|known| known.entry() == own));
            }
        }
        let is_connected = seen.models.is_some();
        caption(root, "title", service.name(texts));
        picture(root, "logo", service);
        let state = match seen.models {
            Some(models) => texts.connected.replace("%count%", &models.len().to_string()),
            None if service.is_of_this_computer() => texts.not_open.to_owned(),
            None => texts.not_connected.to_owned(),
        };
        caption(root, "state", &state);
        caption(root, "status", &seen.status);
        caption(root, "key_hint", if service.key() == KeyNeed::Optional { texts.optional_key } else { "" });
        let (has_ways, is_program) = (service.entry() == Service::Anthropic, service == Service::ClaudeCode);
        let (has_address, has_key) = (service.asks_for_an_address(), service.key() != KeyNeed::Useless);
        for (name, is_shown) in [
            ("connecting", !is_connected),
            ("choosing", is_connected),
            ("disconnect", is_connected),
            ("address_row", has_address),
            ("ways", has_ways),
            ("program_note", is_program),
            ("key_row", has_key),
            ("get_key", service.key_page().is_some()),
            ("use_general", seen.has_own),
            ("use_model", is_connected && draft.model.is_some() && !seen.is_busy),
        ] {
            show(root, name, is_shown);
        }
        let key_top = if has_address { KEY_TOP } else { 0 };
        let button_top = if has_key { key_top + UNDER_THE_KEY } else { KEY_TOP };
        for (name, top) in [("key_row", key_top), ("get_key", button_top + 6), ("connect", button_top)] {
            if let Some(node) = root.find_mut(name) {
                node.rect.y = top;
            }
        }
        for (way, is_chosen) in [(WITH_KEY, !is_program), (WITH_PROGRAM, is_program)] {
            if let Some(back) = root.find_mut(way).and_then(|way| way.find_mut("way_back")) {
                back.color = Some(if is_chosen { CHOSEN_WAY } else { OTHER_WAY });
            }
        }
        let pushed = if has_ways { WAYS } else { 0 };
        for (name, top) in [("connecting", CONNECTING_TOP), ("choosing", CHOOSING_TOP)] {
            if let Some(node) = root.find_mut(name) {
                node.rect.y = top + pushed;
            }
        }
        for (name, height) in [(MODELS_BACK, MODELS_BACK_HEIGHT), (MODELS, MODELS_HEIGHT)] {
            if let Some(node) = root.find_mut(name).filter(|node| node.rect.h != height - pushed) {
                let width = node.rect.w;
                node.resize(width, height - pushed);
            }
        }
        self.list(draft, seen.models.unwrap_or_default());
        self.window.arrange();
    }

    fn list(&mut self, draft: &Draft, models: &[String]) {
        let row = |name: &str| {
            let mut row = self.model.clone();
            row.name = format!("{MODEL}{name}").into();
            caption(&mut row, "model_name", name);
            show(&mut row, "model_selected", draft.model.as_deref() == Some(name));
            row
        };
        let rows = draft.found(models).into_iter().take(MOST_ROWS).map(row).collect();
        if let Some(items) = lists::items_mut(&mut self.window.root, MODELS) {
            items.children = rows;
        }
    }

    pub fn back_to_top(&mut self) {
        if let Some(items) = lists::items_mut(&mut self.window.root, MODELS) {
            items.scroll = 0;
        }
    }

    pub fn write(&mut self, state: &State, draft: &Draft) {
        for field in FIELDS {
            let is_edited = state.focus.as_ref().is_some_and(|focus| focus.is(NAME, field.name()));
            let text = draft.text(field);
            self.window.write(&[field.name()], text, Caret::when(is_edited));
            self.window.show(field.hint(), text.is_empty() && !is_edited);
        }
    }

    pub fn field_at(path: &[String]) -> Option<Field> {
        FIELDS.into_iter().find(|field| path.iter().any(|name| name == field.name() || name == field.around()))
    }
}
