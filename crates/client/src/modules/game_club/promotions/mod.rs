mod flash;
mod state;
mod views;

use framework::{Manifest, Module, ModuleDef};
use proto::messages::{GetClubExtendOffer, StartCampaign};
use proto::wire::Reader;
use ui::window::Window;

use self::flash::Flash;
use self::state::{Change, Promotions, Shown};
use crate::content::UiContent;
use crate::engine::extensions::{Extension, Extensions};
use crate::host::{Client, Ctx, Event, Frame, State};
use crate::session::activity_points::flag;
use crate::session::club::{ClubLevel, EXTENSION_PROMOTION};
use crate::windows::WindowPainter;
use crate::windows::dialog::named;

const QUEST_PROMOTION: &str = "citizenship.vip.quest.promotion.enabled";
const QUEST_CAMPAIGN: &str = "citizenship.vip.tutorial.quest.campaign.name";
const SLOT: usize = 10;
const MINUTES_PER_DAY: i32 = 1440;
const SECONDS_PER_MINUTE: f32 = 60.0;
const VIP_ICON: i32 = 14;
const DISCOUNT_TEXT: &str = "discount.bar.vip.expiring";
const TEXT_REGION: &str = "text_region";
const PROMO_TEXT: &str = "promo_text";
const SHINE: &str = "flashing_animation";
const SHINE_ASSET: &str = "extend_hilite_png";
const SHINE_WIDTH: i32 = 46;
const LINK_COLOR: &str = "0xffffff";
const LINK_HOVER_COLOR: &str = "0xbae1f9";
const MINIMIZED_HEIGHT: i32 = 33;
const LOG: [&str; 3] = ["DiscountPromo", "discount", "client.club.extend.discount.clicked"];

#[derive(Default)]
pub struct ClubPromotions {
    promotions: Promotions,
    discount: Option<Window>,
    expires_in: Option<f32>,
    flash: Flash,
    quests: Option<Quests>,
}

struct Quests {
    window: Window,
    height: i32,
    expanded: bool,
}

impl ModuleDef<Client> for ClubPromotions {
    const MANIFEST: Manifest = Manifest::new("game_club_promotions")
        .views(views::VIEWS)
        .describe("Club discount bar and club quests promotion under the purse")
        .deps(&["game_club"])
        .autoload(43)
        .layer(96)
        .packets(&["CitizenshipVipOfferPromoEnabled"]);
}

impl Quests {
    fn new(ui: &UiContent, state: &mut State) -> Self {
        let mut window = Window::new(ui.club.quests.root.clone());
        crate::windows::autosize(&mut window, ui, &mut state.text);
        window.anchored = true;
        let height = window.root.rect.h;
        Self { window, height, expanded: true }
    }

    fn toggle(&mut self) {
        self.expanded = !self.expanded;
        for name in ["content_itemlist", "promo_img"] {
            self.window.show(name, self.expanded);
        }
        self.window.root.rect.h = if self.expanded { self.height } else { MINIMIZED_HEIGHT };
        self.window.arrange();
    }
}

fn discount_window(ui: &UiContent, state: &mut State, text: &str) -> Window {
    let mut window = Window::new(ui.club.discount.root.clone());
    for name in [PROMO_TEXT, "promo_text_shadow"] {
        window.caption(name, text);
    }
    window.show(SHINE, false);
    if let Some(shine) = window.node_mut(SHINE) {
        for (key, value) in [("asset_uri", SHINE_ASSET), ("stretched_x", "false"), ("pivot_point", "top left")] {
            shine.vars.insert(key.into(), value.into());
        }
    }
    if let Some(icon) = window.node_mut("club_icon") {
        icon.style = VIP_ICON;
    }
    crate::windows::autosize(&mut window, ui, &mut state.text);
    window.anchored = true;
    window
}

fn enabled(ctx: &Ctx, key: &str) -> bool {
    ctx.state.boot.as_ref().is_some_and(|b| flag(&b.gamedata.variables, key))
}

fn paint(ui: &UiContent, state: &mut State, frame: &mut Frame, id: Extension, window: &mut Window) {
    state.extensions.attach_at(id, window.root.rect.h, SLOT);
    let Some(top) = state.extensions.top(id) else { return };
    window.origin = (Extensions::left(state.screen.width), top);
    WindowPainter::new(ui, &mut state.assets, &mut state.text, &mut frame.overlay).window(window, &mut state.ui);
}

impl ClubPromotions {
    fn club_changed(&mut self, ctx: &mut Ctx) {
        if !enabled(ctx, EXTENSION_PROMOTION) {
            return;
        }
        if self.promotions.club_changed(&ctx.state.club.membership) == Change::Created {
            let Some(boot) = ctx.state.boot.clone() else { return };
            let text = boot.gamedata.texts.get(DISCOUNT_TEXT).unwrap_or_default();
            self.discount = Some(discount_window(&boot.content.ui, ctx.state, &text));
            self.flash = Flash::default();
            let minutes = ctx.state.club.membership.minutes_until_expiration(ctx.time());
            self.expires_in = (1..MINUTES_PER_DAY).contains(&minutes).then_some(minutes as f32 * SECONDS_PER_MINUTE);
        } else {
            self.discount = None;
            self.expires_in = None;
        }
        self.sync(ctx);
    }

    fn sync(&self, ctx: &mut Ctx) {
        let shown = self.promotions.shown();
        for (id, promotion) in [(Extension::ClubPromotion, Shown::Discount), (Extension::ClubQuests, Shown::Quests)] {
            if shown != Some(promotion) {
                ctx.state.extensions.detach(id);
            }
        }
    }

    fn shown_window(&mut self) -> Option<&mut Window> {
        match self.promotions.shown()? {
            Shown::Discount => self.discount.as_mut(),
            Shown::Quests => self.quests.as_mut().map(|q| &mut q.window),
        }
    }

    fn click(&mut self, ctx: &mut Ctx, x: i32, y: i32) {
        let Some(shown) = self.promotions.shown() else { return };
        let Some(window) = self.shown_window().filter(|w| w.accepts(&ctx.state.ui, x, y)) else { return };
        let Some(path) = window.hit(x, y) else { return };
        match shown {
            Shown::Discount if named(&path, TEXT_REGION) => {
                if ctx.state.club.membership.level() == ClubLevel::Vip {
                    let [category, kind, action] = LOG;
                    ctx.send("EventLog", |w| {
                        w.str(category).str(kind).str(action).str("").int(0);
                    });
                    ctx.post(&GetClubExtendOffer);
                }
            }
            Shown::Quests if named(&path, "quests_button") => {
                let campaign = ctx.state.boot.as_ref().and_then(|b| b.gamedata.variables.get(QUEST_CAMPAIGN)).unwrap_or_default();
                ctx.post(&StartCampaign { campaign });
                self.quests = None;
                self.promotions.quests_started();
                self.sync(ctx);
            }
            Shown::Quests if named(&path, "minimize_region") || named(&path, "maximize_region") => {
                if let Some(quests) = self.quests.as_mut() {
                    quests.toggle();
                }
            }
            Shown::Discount | Shown::Quests => {}
        }
    }
}

impl Module<Client> for ClubPromotions {
    fn packet(&mut self, ctx: &mut Ctx, _: &str, _: &mut Reader) {
        if !enabled(ctx, QUEST_PROMOTION) {
            return;
        }
        let Some(boot) = ctx.state.boot.clone() else { return };
        self.quests.get_or_insert_with(|| Quests::new(&boot.content.ui, ctx.state));
        self.promotions.quests_enabled();
        self.sync(ctx);
    }

    fn event(&mut self, ctx: &mut Ctx, event: &Event) {
        match *event {
            Event::ClubChanged => self.club_changed(ctx),
            Event::Click { x, y } => self.click(ctx, x as i32, y as i32),
            Event::Hover { x, y } => {
                let (x, y) = (x as i32, y as i32);
                let Some(window) = self.shown_window() else { return };
                window.hover(x, y, false);
                let over = window.rect_of(TEXT_REGION).is_some_and(|r| r.contains(x, y));
                if let Some(text) = window.node_mut(PROMO_TEXT) {
                    text.vars.insert("text_color".into(), if over { LINK_HOVER_COLOR } else { LINK_COLOR }.into());
                }
            }
            _ => {}
        }
    }

    fn update(&mut self, ctx: &mut Ctx, dt: f32) {
        let Some(window) = self.discount.as_mut() else { return };
        self.flash.advance(dt);
        let shine = self.flash.shine(window.root.rect.w, SHINE_WIDTH);
        let height = window.root.rect.h - 6;
        if let Some(node) = window.node_mut(SHINE) {
            node.visible = shine.is_some();
            if let Some(shine) = shine {
                node.rect = ui::skin::Rect::new(shine.x, 3, shine.width, height);
            }
        }
        if let Some(left) = self.expires_in.as_mut() {
            *left -= dt;
            if *left <= 0.0 {
                self.expires_in = None;
                self.discount = None;
                self.promotions.discount_expired();
                self.sync(ctx);
            }
        }
    }

    fn draw(&mut self, ctx: &mut Ctx, frame: &mut Frame) {
        let (Some(shown), Some(boot)) = (self.promotions.shown(), ctx.state.boot.clone()) else { return };
        let id = match shown {
            Shown::Discount => Extension::ClubPromotion,
            Shown::Quests => Extension::ClubQuests,
        };
        if let Some(window) = self.shown_window() {
            paint(&boot.content.ui, ctx.state, frame, id, window);
        }
    }
}
