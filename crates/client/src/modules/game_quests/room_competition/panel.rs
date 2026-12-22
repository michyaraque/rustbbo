use assets::gamedata::Gamedata;
use proto::messages::CompetitionEntrySubmitResult;
use ui::param::{ALIGN_CENTER, INPUT_PROCESSOR};
use ui::window::Window;

use super::required::{GRID, RequiredFurnis};
use super::texts::{Mode, Texts};
use crate::host::{Boot, Frame, State};
use crate::windows::{WindowPainter, autosize, text_height};

const VIEW: &str = "room_competition";
const INDENT_LEFT: i32 = 270;
const INDENT_RIGHT: i32 = 200;
const INDENT_TOP: i32 = 4;
const INFO_GAP: i32 = 5;
const CAPTION: &str = "caption_txt";
const BUTTON_INFO: &str = "button_info_txt";
const FAREWELL: &str = "dont_show_again_container";
const NORMAL: &str = "normal_container";
pub const INFO_REGION: &str = "info_region";
pub const BUTTON: &str = "action_button";
pub const CLOSE_REGION: &str = "close_region";
pub const FORGET_REGION: &str = "dont_show_again_region";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InfoLink {
    None,
    Ignored,
    Talents,
    HotelView,
    Catalog,
}

pub struct Panel {
    pub window: Window,
    pub info: InfoLink,
    required: RequiredFurnis,
    desktop: (i32, i32),
    unsettled: bool,
}

impl Panel {
    pub fn open(state: &mut State) -> Option<Self> {
        let mut window = Window::new(state.instantiate(VIEW)?);
        if let Some(label) = window.node_mut(BUTTON_INFO) {
            label.params &= !ALIGN_CENTER;
        }
        let desktop = state.screen.size();
        Some(Self { window, info: InfoLink::None, required: RequiredFurnis::default(), desktop, unsettled: true })
    }

    pub fn refresh(&mut self, state: &mut State, boot: &Boot, texts: &Texts) {
        for (part, name) in [("caption", CAPTION), ("info", "info_txt"), ("button", BUTTON), ("buttoninfo", BUTTON_INFO)] {
            let text = texts.part(part);
            if let Some(node) = self.window.node_mut(name) {
                node.visible = text.is_some();
                if let Some(text) = text {
                    node.set_caption(&text);
                }
            }
        }
        self.place_info(state, boot);
        self.window.show(BUTTON, true);
        self.window.show("vote_image", texts.mode == Mode::Vote);
        self.window.show("submit_image", texts.mode == Mode::Submit);
        self.window.show(GRID, false);
        self.window.show(FAREWELL, false);
        self.window.show(NORMAL, true);
        self.window.visible = true;
        self.desktop = state.screen.size();
        self.window.origin = (INDENT_LEFT, INDENT_TOP);
        let height = self.window.root.rect.h;
        self.window.root.resize(self.desktop.0 - INDENT_LEFT - INDENT_RIGHT, height);
        state.ui.activate(self.window.id());
        self.unsettled = true;
    }

    fn place_info(&mut self, state: &mut State, boot: &Boot) {
        let Some(caption) = self.window.root.find(CAPTION) else { return };
        let y = caption.rect.y + text_height(&boot.content.ui, &mut state.text, caption) + INFO_GAP;
        if let Some(region) = self.window.node_mut(INFO_REGION) {
            region.rect.y = y;
        }
    }

    pub fn link_info(&mut self, link: InfoLink) {
        self.info = link;
        let Some(region) = self.window.node_mut(INFO_REGION) else { return };
        if link == InfoLink::None {
            region.kind = "container".into();
            region.params &= !INPUT_PROCESSOR;
        } else {
            region.kind = "region".into();
            region.params |= INPUT_PROCESSOR;
        }
    }

    pub fn show_button(&mut self, visible: bool) {
        self.window.show(BUTTON, visible);
    }

    pub fn show_button_info(&mut self, visible: bool) {
        self.window.show(BUTTON_INFO, visible);
    }

    pub fn require(&mut self, result: &CompetitionEntrySubmitResult) {
        if let Some(grid) = self.window.node_mut(GRID) {
            self.required.fill(grid, result);
            grid.visible = true;
        }
    }

    pub fn say_farewell(&mut self, text: String) {
        self.window.caption("dont_show_info_txt", text);
        self.window.show(FAREWELL, true);
        self.window.show(NORMAL, false);
        self.unsettled = true;
    }

    pub fn draw(&mut self, state: &mut State, gamedata: &Gamedata, frame: &mut Frame) {
        let Some(boot) = state.boot.clone() else { return };
        let desktop = state.screen.size();
        if std::mem::replace(&mut self.desktop, desktop) != desktop {
            self.place_info(state, &boot);
        }
        let ui = &boot.content.ui;
        if std::mem::take(&mut self.unsettled) {
            autosize(&mut self.window, ui, &mut state.text);
        }
        let requires = self.window.root.find(GRID).is_some_and(|grid| grid.visible);
        let bitmaps = if requires {
            self.required.draw(&mut state.assets, gamedata);
            self.required.bitmaps()
        } else {
            Vec::new()
        };
        WindowPainter::new(ui, &mut state.assets, &mut state.text, &mut frame.overlay)
            .with_bitmaps(&bitmaps)
            .window(&mut self.window, &mut state.ui);
    }
}
