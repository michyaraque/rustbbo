mod list;
mod views;

use crossbeam_channel::Receiver;
use framework::{Manifest, Module, ModuleDef};

use self::list::License;
use crate::host::{Client, Ctx, Event, Frame, State};
use crate::windows::dropdown::{DropPopup, populate};
use crate::windows::view_panel::{Layer, Panel, has, is_close};
use crate::windows::{WindowPainter, panel};

const VIEW: &str = "third_party_licenses";
const LINK: &str = "toolbar/third-party-licenses";
const LABEL: &str = "licenses_label";
const MENU: &str = "licenses_menu";
const TEXT: &str = "license_text";
const SCROLL: &str = "license_scroll";
const ITEMS_TAG: &str = "_ITEMLIST";
const TITLE_TEXT: (&str, &str) = ("memenu.settings.other.licenses", "Third-party licenses");
const SELECT_TEXT: (&str, &str) = ("memenu.settings.licenses.select", "Select a library");
const LOADING_TEXT: (&str, &str) = ("memenu.settings.licenses.loading", "Loading licenses...");
const EMPTY_TEXT: (&str, &str) = ("memenu.settings.licenses.empty", "No licenses available.");
const FAILED_TEXT: (&str, &str) = ("memenu.settings.licenses.load.failed", "Could not load licenses. Close this window and try again.");

struct View {
    panel: Panel,
    loading: Option<Receiver<Result<Vec<License>, String>>>,
    licenses: Vec<License>,
    popup: Option<DropPopup>,
}

#[derive(Default)]
pub struct Licenses {
    view: Option<View>,
}

impl ModuleDef<Client> for Licenses {
    const MANIFEST: Manifest = Manifest::new("client_toolbar_licenses")
        .views(views::VIEWS)
        .describe("Licenses of the libraries the client is made with")
        .deps(&["client_toolbar"])
        .autoload(43)
        .layer(113);
}

fn text(state: &State, (key, fallback): (&str, &str)) -> String {
    state.boot.as_ref().and_then(|boot| boot.gamedata.texts.get(key)).unwrap_or_else(|| fallback.to_owned())
}

impl View {
    fn open(ctx: &mut Ctx) -> Option<Self> {
        let mut panel = Panel::open(ctx, VIEW, Layer::Window)?.centred();
        panel.title(&text(ctx.state, TITLE_TEXT));
        panel.caption(LABEL, text(ctx.state, SELECT_TEXT));
        panel.caption(TEXT, text(ctx.state, LOADING_TEXT));
        let loading = list::load(ctx.state.assets.http.clone(), &ctx.state.settings.client_assets);
        Some(Self { panel, loading: Some(loading), licenses: Vec::new(), popup: None })
    }

    fn show(&mut self, text: &str) {
        self.panel.caption(TEXT, text);
        if let Some(list) = self.panel.window.node_mut(SCROLL) {
            list.scroll = 0;
            if let Some(items) = list.find_tag_mut(ITEMS_TAG) {
                items.scroll = 0;
            }
        }
    }

    fn select(&mut self, state: &State, index: usize) {
        if let Some(menu) = self.panel.window.node_mut(MENU) {
            ui::dropmenu::select(menu, index);
        }
        let shown = self.licenses.get(index).map_or_else(|| text(state, EMPTY_TEXT), |license| license.text.clone());
        self.show(&shown);
    }

    fn receive(&mut self, state: &State) {
        let Some(loaded) = self.loading.as_ref().and_then(|loading| loading.try_recv().ok()) else { return };
        self.loading = None;
        match loaded {
            Ok(licenses) => {
                self.licenses = licenses;
                populate(&mut self.panel.window, MENU, self.licenses.iter().map(|license| license.title.clone()).collect(), -1);
                self.select(state, 0);
            }
            Err(e) => {
                log::info!("licenses: {e}");
                self.show(&text(state, FAILED_TEXT));
            }
        }
    }

    fn popup_event(&mut self, state: &State, event: &Event) -> bool {
        let Some(popup) = self.popup.as_mut() else { return false };
        match *event {
            Event::Hover { x, y } => popup.window.hover(x as i32, y as i32, false),
            Event::Wheel { steps, x, y } => panel::wheel(&mut popup.window, steps, x as i32, y as i32),
            Event::Click { x, y } => {
                let picked = popup.picked(x as i32, y as i32);
                let inside = popup.window.contains(x as i32, y as i32);
                if picked.is_some() || !inside {
                    self.popup = None;
                }
                if let Some(index) = picked {
                    self.select(state, index);
                }
                return inside;
            }
            _ => return false,
        }
        true
    }
}

impl Module<Client> for Licenses {
    fn event(&mut self, ctx: &mut Ctx, event: &Event) {
        if matches!(event, Event::ClientLink(link) if link == LINK) {
            self.view = View::open(ctx);
            return;
        }
        let Some(view) = self.view.as_mut() else { return };
        if view.popup_event(ctx.state, event) {
            return;
        }
        let Some(path) = view.panel.clicked(&ctx.state.ui, event) else { return };
        if is_close(&path) {
            self.view = None;
        } else if has(&path, MENU)
            && !view.licenses.is_empty()
            && let Some(boot) = ctx.state.boot.clone()
        {
            let desktop = ctx.state.screen.size();
            view.popup = DropPopup::open(&boot.content.ui, &mut ctx.state.text, &view.panel.window, MENU, desktop);
        }
    }

    fn update(&mut self, ctx: &mut Ctx, _dt: f32) {
        if let Some(view) = self.view.as_mut() {
            view.receive(ctx.state);
        }
    }

    fn draw(&mut self, ctx: &mut Ctx, frame: &mut Frame) {
        let Some(view) = self.view.as_mut() else { return };
        view.panel.draw(ctx, frame, &[]);
        let state = &mut *ctx.state;
        if let (Some(popup), Some(boot)) = (view.popup.as_mut(), state.boot.as_ref()) {
            WindowPainter::new(&boot.content.ui, &mut state.assets, &mut state.text, &mut frame.overlay)
                .window(&mut popup.window, &mut state.ui);
        }
    }
}
