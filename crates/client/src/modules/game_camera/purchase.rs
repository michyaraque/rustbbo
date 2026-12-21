use assets::fetch::{Fetcher, Http};
use assets::gamedata::{Gamedata, Variables};
use assets::image::{Rgba, decode_png};
use bytes::Bytes;
use proto::messages::{CameraPublishStatus, CompetitionStatus, InitCamera};
use render::{DrawList, Quad};
use ui::html::StyleSheet;
use ui::layout::{Node, localize};
use ui::window::Window;

use super::finder::Env;
use super::pixels::{filled, scaled};
use crate::content::UiContent;
use crate::content::localization::fill;
use crate::engine::assets::AssetStore;
use crate::engine::text::TextCache;
use crate::host::Frame;
use crate::imaging::canvas::Canvas;
use crate::windows::rich_html::RichText;
use crate::windows::{WindowPainter, autosize};

const LIST: &str = "contentlist";
const CONTENT: &str = "_CONTENT";
const IMAGE: &str = "product_image";
const STATUS: &str = "status_info";
const BUY: &str = "buy_button";
const PUBLISH: &str = "publish_button";
const COMPETITION: &str = "competition_button";
const DISCLAIMER: &str = "spending_disclaimer";
const RULES: &str = "competition_info";
const RULES_LINK: &str = "#ffffff";
const COMPETITION_MIN_Y: i32 = 10;
const ICON_SIZE: f32 = 120.0;
const LOADERS: usize = 1;
const SECONDS_PER_MINUTE: i32 = 60;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Click {
    Close,
    Buy,
    Publish,
    Compete,
    Disclaimer,
    Inventory,
    PublishedPage,
}

pub fn classify(path: &[String]) -> Option<Click> {
    path.iter().rev().find_map(|name| match name.as_str() {
        "header_button_close" | "cancel_button" => Some(Click::Close),
        BUY => Some(Click::Buy),
        PUBLISH => Some(Click::Publish),
        COMPETITION => Some(Click::Compete),
        DISCLAIMER => Some(Click::Disclaimer),
        "inventory_link" => Some(Click::Inventory),
        "publish_link" => Some(Click::PublishedPage),
        _ => None,
    })
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Sections {
    pub competition: bool,
    pub disclaimer: bool,
    pub publishing: bool,
}

impl Sections {
    pub fn configured(variables: &Variables) -> Self {
        Self {
            competition: variables.boolean("camera.competition.enabled"),
            disclaimer: variables.boolean("disclaimer.credit_spending.enabled"),
            publishing: variables.boolean("camera.photo.publishing.enabled"),
        }
    }

    fn hidden(self) -> impl Iterator<Item = &'static str> {
        [(self.competition, "competition_wrapper"), (self.disclaimer, "disclaimer"), (self.publishing, "publish_wrapper")]
            .into_iter()
            .filter_map(|(shown, name)| (!shown).then_some(name))
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Phase {
    LoadingImage,
    Ready,
    Waiting,
    Failed,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Request {
    Purchase,
    Publish,
    Compete,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Allowed {
    buy: bool,
    publish: bool,
    compete: bool,
}

#[derive(Debug, Clone, PartialEq)]
struct Progress {
    phase: Phase,
    accepted: bool,
    ask_again: bool,
    submitted: bool,
    publish_locked: bool,
    publish_at_ms: Option<f64>,
    purchases: u32,
    extra_data_id: Option<String>,
}

impl Progress {
    fn new(disclaimer: bool) -> Self {
        Self {
            phase: Phase::LoadingImage,
            accepted: !disclaimer,
            ask_again: disclaimer,
            submitted: false,
            publish_locked: false,
            publish_at_ms: None,
            purchases: 0,
            extra_data_id: None,
        }
    }

    fn allowed(&self) -> Allowed {
        let ready = self.phase == Phase::Ready;
        Allowed { buy: ready && self.accepted, publish: ready && !self.publish_locked, compete: ready && !self.submitted }
    }

    fn start(&mut self, request: Request) {
        self.phase = Phase::Waiting;
        match request {
            Request::Purchase => self.accepted &= !self.ask_again,
            Request::Publish => self.publish_locked = true,
            Request::Compete => self.submitted = true,
        }
    }

    fn wait(&mut self, seconds: i32, now_ms: f64) {
        self.publish_at_ms = Some(now_ms + f64::from(seconds) * 1000.0);
    }

    fn tick(&mut self, now_ms: f64) -> bool {
        let due = self.publish_at_ms.is_some_and(|at| now_ms >= at);
        if due {
            self.publish_at_ms = None;
            self.publish_locked = false;
        }
        due
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Loading {
    Loaded,
    Failed,
}

pub struct PurchaseDialog {
    pub window: Window,
    rules: Option<RichText>,
    progress: Progress,
    loader: Option<Fetcher<Rgba>>,
}

fn decode(bytes: Bytes) -> Result<Rgba, String> {
    decode_png(&bytes).map_err(|e| e.to_string())
}

fn text(gamedata: &Gamedata, key: &str) -> String {
    gamedata.texts.get(key).map_or_else(|| key.to_string(), |value| localize(&value, |k| gamedata.texts.get(k)))
}

impl PurchaseDialog {
    pub fn new(template: &Node, sections: Sections, prices: Option<InitCamera>, screen: (i32, i32), ui: &UiContent, cache: &mut TextCache) -> Self {
        let mut window = Window::new(template.clone());
        if let Some(list) = window.node_mut(LIST) {
            list.children.retain(|child| !sections.hidden().any(|name| *child.name == *name));
        }
        let mut dialog = Self { window, rules: None, progress: Progress::new(sections.disclaimer), loader: None };
        dialog.set_rules(ui, cache);
        dialog.set_prices(prices);
        dialog.refresh_buttons();
        dialog.arrange(ui, cache);
        dialog.window.center(screen);
        dialog
    }

    fn set_prices(&mut self, prices: Option<InitCamera>) {
        let InitCamera { credit_price, ducket_price, publish_ducket_price } = prices.unwrap_or(UNKNOWN_PRICES);
        self.window.caption("purchase_credit_cost_text", credit_price.to_string());
        self.window.caption("publish_ducket_cost_text", publish_ducket_price.to_string());
        if ducket_price > 0 {
            self.window.caption("purchase_ducket_cost_text", ducket_price.to_string());
        } else {
            self.window.show("purchase_ducket_cost_text", false);
            self.window.show("ducket_icon", false);
        }
    }

    fn set_rules(&mut self, ui: &UiContent, cache: &mut TextCache) {
        let Some(node) = self.window.node_mut(RULES) else { return };
        let mut sheet = StyleSheet::default();
        sheet.set("a:link", vec![("textDecoration".into(), "underline".into()), ("color".into(), RULES_LINK.into())]);
        let html = std::mem::take(&mut node.caption);
        let rules = RichText::new(ui, cache, node, &html, Some(&sheet), Some(f64::from(node.rect.w)));
        node.rect.h = rules.height();
        self.rules = Some(rules);
    }

    pub fn rules_link(&self, x: i32, y: i32) -> Option<&str> {
        let at = self.window.rect_of(RULES)?;
        self.rules.as_ref()?.link_at(x - at.x, y - at.y)
    }

    fn arrange(&mut self, ui: &UiContent, cache: &mut TextCache) {
        autosize(&mut self.window, ui, cache);
        let Some(content) = self.window.root.find_tag(CONTENT) else { return };
        let Some(list) = content.find(LIST) else { return };
        let [_, _, _, bottom] = self.window.root.margins;
        let height = content.rect.y + list.rect.y + list.extent + bottom;
        let width = self.window.root.rect.w;
        self.window.root.resize(width, height);
        self.window.arrange();
    }

    fn refresh_buttons(&mut self) {
        let allowed = self.progress.allowed();
        self.window.enable(BUY, allowed.buy);
        self.window.enable(PUBLISH, allowed.publish);
        self.window.enable(COMPETITION, allowed.compete);
        self.window.select(DISCLAIMER, self.progress.accepted);
    }

    fn enter(&mut self, phase: Phase) {
        self.progress.phase = phase;
        self.refresh_buttons();
    }

    pub fn accepts(&self, request: Request) -> bool {
        let allowed = self.progress.allowed();
        match request {
            Request::Purchase => allowed.buy,
            Request::Publish => allowed.publish,
            Request::Compete => allowed.compete,
        }
    }

    pub fn begin(&mut self, request: Request, gamedata: &Gamedata, ui: &UiContent, cache: &mut TextCache) {
        self.progress.start(request);
        if let Some(cancel) = self.window.node_mut("cancel_button") {
            cancel.set_caption(&text(gamedata, "generic.close"));
        }
        self.window.caption(STATUS, text(gamedata, "camera.purchase.pleasewait"));
        self.refresh_buttons();
        self.arrange(ui, cache);
    }

    pub fn toggle_disclaimer(&mut self) {
        self.progress.accepted = !self.progress.accepted;
        self.refresh_buttons();
    }

    pub fn extra_data_id(&self) -> &str {
        self.progress.extra_data_id.as_deref().unwrap_or_default()
    }

    pub fn load(&mut self, http: &Http, url: &str) {
        let mut loader = Fetcher::new(http.clone(), LOADERS);
        loader.request(url, url, decode);
        self.loader = Some(loader);
    }

    pub fn poll(&mut self, canvas: &mut Canvas, gamedata: &Gamedata, env: &mut Env, ui: &UiContent) -> Option<Loading> {
        if self.progress.tick(env.now_ms) {
            self.refresh_buttons();
        }
        let done = self.loader.as_mut()?.poll()?;
        self.loader = None;
        match done.result {
            Ok(image) => {
                let (width, height) = self.image_size();
                canvas.show(env.assets, scaled(&image, width, height));
                self.window.caption(STATUS, text(gamedata, "camera.confirm_phase.info"));
                self.enter(Phase::Ready);
                self.arrange(ui, env.text);
                Some(Loading::Loaded)
            }
            Err(e) => {
                log::warn!("rendered photo: {e}");
                self.fail(canvas, env.assets);
                self.arrange(ui, env.text);
                Some(Loading::Failed)
            }
        }
    }

    fn image_size(&self) -> (u32, u32) {
        self.window.root.find(IMAGE).map_or((1, 1), |n| (n.rect.w.max(1) as u32, n.rect.h.max(1) as u32))
    }

    pub fn fail(&mut self, canvas: &mut Canvas, assets: &mut AssetStore) {
        let (width, height) = self.image_size();
        canvas.show(assets, filled(width, height, 0));
        self.window.caption(STATUS, "");
        self.enter(Phase::Failed);
    }

    pub fn purchased(&mut self, gamedata: &Gamedata, ui: &UiContent, cache: &mut TextCache) {
        self.progress.purchases += 1;
        self.window.caption(STATUS, text(gamedata, "camera.purchase.successful"));
        if let Some(buy) = self.window.node_mut(BUY) {
            buy.set_caption(&text(gamedata, "camera.buy.another.button.text"));
        }
        self.window.show("inventory_link_area", true);
        self.window.caption("purchase_count", self.progress.purchases.to_string());
        self.enter(Phase::Ready);
        self.arrange(ui, cache);
    }

    pub fn icon(&self, canvas: &mut Canvas, assets: &mut AssetStore) -> Option<((i32, i32), Quad)> {
        let at = self.window.rect_of(IMAGE)?;
        let quad = canvas.quad(assets)?;
        Some(((at.x, at.y), quad.scaled(ICON_SIZE, ICON_SIZE)))
    }

    pub fn publish_status(
        &mut self,
        status: &CameraPublishStatus,
        gamedata: &Gamedata,
        now_ms: f64,
        ui: &UiContent,
        cache: &mut TextCache,
    ) -> Option<String> {
        let mut refused = None;
        match status {
            CameraPublishStatus::Published { extra_data_id } => {
                self.progress.extra_data_id.clone_from(extra_data_id);
                self.progress.publish_at_ms = None;
                let published = text(gamedata, "camera.publish.successful");
                self.window.caption(STATUS, published.as_str());
                self.window.caption("publish_explanation", published);
                self.window.caption("publish_detailed_explanation", text(gamedata, "camera.publish.success.short.info"));
                self.window.show(PUBLISH, false);
                self.window.show("publish_price_area", false);
                self.window.show("publish_link_area", true);
            }
            CameraPublishStatus::Wait { seconds } => {
                let minutes = seconds / SECONDS_PER_MINUTE + 1;
                refused = Some(fill(&text(gamedata, "camera.publish.wait"), "minutes", &minutes.to_string()));
                self.window.caption(STATUS, "");
                self.progress.wait(*seconds, now_ms);
            }
        }
        self.enter(Phase::Ready);
        self.arrange(ui, cache);
        refused
    }

    pub fn has_competition(&self) -> bool {
        self.window.root.find("competition_wrapper").is_some()
    }

    pub fn competition_status(&mut self, status: &CompetitionStatus, gamedata: &Gamedata, ui: &UiContent, cache: &mut TextCache) {
        let (shown, info) = match status {
            CompetitionStatus::Submitted => (Some("camera.competition.submitted.status"), Some("camera.competition.submitted.info")),
            CompetitionStatus::Rejected { reason } if reason == CompetitionStatus::TOO_MANY_SUBMITS => {
                (Some("generic.failed"), Some("camera.competition.limit.info"))
            }
            CompetitionStatus::Rejected { reason } if reason == CompetitionStatus::EMAIL_NOT_VERIFIED => {
                self.progress.submitted = false;
                (Some("generic.failed"), None)
            }
            CompetitionStatus::Rejected { .. } => (None, None),
        };
        for (name, key) in [(STATUS, shown), ("competition_name", info)] {
            if let Some(key) = key {
                self.window.caption(name, text(gamedata, key));
            }
        }
        self.enter(Phase::Ready);
        self.arrange(ui, cache);
        if let Some(button) = self.window.node_mut(COMPETITION) {
            button.rect.y = button.rect.y.max(COMPETITION_MIN_Y);
        }
    }

    pub fn draw(&mut self, canvas: &mut Canvas, ui: &UiContent, env: &mut Env, frame: &mut Frame) {
        let image: Vec<Quad> = match self.progress.phase {
            Phase::LoadingImage => Vec::new(),
            _ => canvas.quad(env.assets).into_iter().collect(),
        };
        let mut rules = DrawList::default();
        if let (Some(text), Some(at)) = (self.rules.as_ref(), self.window.rect_of(RULES)) {
            text.draw(env.text, &mut rules, at.x, at.y);
        }
        let bitmaps: [(&str, &[Quad]); 1] = [(IMAGE, &image)];
        let mut painter = WindowPainter::new(ui, env.assets, env.text, &mut frame.overlay).with_bitmaps(&bitmaps).with_content(&rules.quads);
        painter.window(&mut self.window, env.ui);
    }
}

pub const UNKNOWN_PRICES: InitCamera = InitCamera { credit_price: 999, ducket_price: 999, publish_ducket_price: 999 };

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn requests_need_the_loaded_photo_and_the_accepted_disclaimer() {
        let mut progress = Progress::new(true);
        progress.phase = Phase::Ready;
        assert_eq!(progress.allowed(), Allowed { buy: false, publish: true, compete: true });
        progress.accepted = true;
        assert!(progress.allowed().buy);
        progress.start(Request::Purchase);
        assert_eq!(progress.allowed(), Allowed { buy: false, publish: false, compete: false });
        progress.phase = Phase::Ready;
        assert!(!progress.allowed().buy, "every purchase asks for the disclaimer again");
    }

    #[test]
    fn publishing_waits_for_the_server_delay() {
        let mut progress = Progress::new(false);
        progress.start(Request::Publish);
        progress.phase = Phase::Ready;
        progress.wait(3, 1000.0);
        assert!(!progress.tick(3999.0) && !progress.allowed().publish);
        assert!(progress.tick(4000.0) && progress.allowed().publish);
        assert!(!progress.tick(5000.0));
    }

    #[test]
    fn hidden_sections_follow_the_configuration() {
        let variables = Variables::parse("camera.photo.publishing.enabled=true\ndisclaimer.credit_spending.enabled=false\n");
        let hidden: Vec<&str> = Sections::configured(&variables).hidden().collect();
        assert_eq!(hidden, ["competition_wrapper", "disclaimer"]);
    }
}
