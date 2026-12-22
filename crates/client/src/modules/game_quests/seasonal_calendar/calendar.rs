use assets::gamedata::Gamedata;
use proto::messages::{QuestData, SeasonalCalendarDailyOffer};
use ui::layout::Node;
use ui::window::Window;

use super::arrow::Arrow;
use super::days::{Days, Step};
use super::promo::{PREVIEW, Promo};
use super::strip::{Motion, Strip, day_at};
use super::teaser::Teaser;
use crate::host::{Boot, Frame, State};
use crate::modules::game_quests::locale::Locale;
use crate::windows::{WindowPainter, autosize};

const VIEW: &str = "seasonal_calendar";
const CONTAINER: &str = "calendar_cont";
const MASKS: [(&str, &str); 2] = [("stripe_mask_left", "stripe_mask_L"), ("stripe_mask_right", "stripe_mask_R")];
const BACK: (&str, [&str; 3]) = ("button_left", ["arrow_back_inactive", "arrow_back_active", "arrow_back_hilite"]);
const FORWARD: (&str, [&str; 3]) = ("button_right", ["arrow_next_inactive", "arrow_next_active", "arrow_next_hilite"]);
const MAXIMUM: &str = "seasonalQuestCalendar.maximum.entities";

pub struct Calendar {
    pub window: Window,
    pub promo: Promo,
    pub teaser: Teaser,
    days: Days,
    strip: Strip,
    back: Arrow,
    forward: Arrow,
    unsettled: bool,
    uncentred: bool,
}

fn gallery(locale: &Locale) -> String {
    format!("${{image.library.url}}{}_quest_calendar/", locale.seasonal_prefix())
}

fn show_picture(node: &mut Node, asset: &str) {
    node.kind = "static_bitmap".into();
    node.vars.insert("asset_uri".into(), asset.into());
}

impl Calendar {
    pub fn open(state: &mut State) -> Option<Self> {
        let mut window = Window::new(state.instantiate(VIEW)?);
        let boot = state.boot.as_ref()?;
        let locale = Locale::new(&boot.gamedata);
        window.root.set_caption(&locale.key(&format!("quests.{}.title", locale.seasonal_prefix())));
        let gallery = gallery(&locale);
        let mut promo = Promo::default();
        promo.prepare(&mut window, boot);
        let teaser = Teaser::new(&mut window, &boot.gamedata.texts, &gallery);
        let container = window.node_mut(CONTAINER)?;
        let [back, forward] = [BACK, FORWARD].map(|(button, images)| Arrow::new(container, button, images));
        let mut strip = Strip::new(container, gallery)?;
        for (name, asset) in MASKS.into_iter().chain([BACK, FORWARD].map(|(name, images)| (name, images[0]))) {
            if let Some(node) = strip.overlay_mut(name) {
                show_picture(node, asset);
            }
        }
        Some(Self { window, promo, teaser, days: Days::default(), strip, back, forward, unsettled: true, uncentred: true })
    }

    pub fn receive(&mut self, quests: Vec<QuestData>, gamedata: &Gamedata) {
        let first = self.days.current() == 0;
        self.days.receive(quests, gamedata.variables.get(MAXIMUM).and_then(|maximum| maximum.trim().parse().ok()));
        if first {
            self.update_arrows();
        }
        self.strip.refresh(&self.days);
        self.teaser.refresh(&mut self.window, &gamedata.texts, self.days.current());
        self.unsettled = true;
    }

    pub fn receive_offer(&mut self, boot: &Boot, offer: &SeasonalCalendarDailyOffer) {
        self.promo.receive(&mut self.window, boot, offer);
        self.unsettled = true;
    }

    fn update_arrows(&mut self) {
        let reach = self.days.reach();
        self.back.set_active(reach.back);
        self.forward.set_active(reach.forward);
        self.paint_arrows();
    }

    fn paint_arrows(&mut self) {
        for arrow in [&self.back, &self.forward] {
            if let Some(node) = self.strip.overlay_mut(arrow.button) {
                arrow.apply(node);
            }
            if let Some(container) = self.window.node_mut(CONTAINER) {
                arrow.apply(container);
            }
        }
    }

    pub fn press(&mut self, path: &[String]) {
        for arrow in [&mut self.back, &mut self.forward] {
            if path.iter().any(|name| name == arrow.button) {
                arrow.press();
            }
        }
        self.paint_arrows();
    }

    pub fn release(&mut self) {
        self.back.release();
        self.forward.release();
        self.paint_arrows();
    }

    pub fn hover(&mut self, path: &[String]) {
        for arrow in [&mut self.back, &mut self.forward] {
            arrow.hover(path.iter().any(|name| name == arrow.button));
        }
        self.paint_arrows();
        self.strip.hover(day_at(path));
    }

    pub fn quest_at(&self, path: &[String]) -> Option<&QuestData> {
        self.days.quest(day_at(path)?)
    }

    pub fn update(&mut self, state: &mut State, elapsed_ms: f64) {
        let Some(boot) = state.boot.clone() else { return };
        let url = |name: &str| boot.content.ui.url(name);
        let motion = self.strip.advance(&mut self.days, elapsed_ms, &mut state.assets, &url);
        if let (Motion::Slid(distance), Some(container)) = (motion, self.window.node_mut(CONTAINER)) {
            self.strip.slide(container, distance);
        }
        let mut moved = motion == Motion::Landed;
        for (arrow, step) in [(&self.back, Step::Back), (&self.forward, Step::Forward)] {
            if arrow.is_held() {
                moved |= self.strip.hold(&mut self.days, step, &mut state.assets, &url);
            }
        }
        if moved {
            self.update_arrows();
        }
        self.unsettled |= self.promo.show_balance(&mut self.window, state);
        if let Some(container) = self.window.node_mut(CONTAINER) {
            self.strip.flash(container, &self.days);
        }
    }

    pub fn draw(&mut self, state: &mut State, frame: &mut Frame) {
        let Some(boot) = state.boot.clone() else { return };
        let ui = &boot.content.ui;
        if self.strip.is_stale()
            && let Some(container) = self.window.node_mut(CONTAINER)
        {
            self.strip.rebuild(container, &self.days, &Locale::new(&boot.gamedata));
            self.unsettled = true;
        }
        if std::mem::take(&mut self.unsettled) {
            autosize(&mut self.window, ui, &mut state.text);
        }
        if std::mem::take(&mut self.uncentred) {
            self.window.center(state.screen.size());
        }
        self.promo.draw(state, &self.window);
        WindowPainter::new(ui, &mut state.assets, &mut state.text, &mut frame.overlay)
            .with_bitmaps(&[(PREVIEW, self.promo.quads())])
            .window(&mut self.window, &mut state.ui);
    }
}
