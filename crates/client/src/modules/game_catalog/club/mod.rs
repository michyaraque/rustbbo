mod dialogs;
mod gifts;
mod offers;

use std::sync::Arc;

use assets::gamedata::{Gamedata, color_index};
use proto::messages::{ClubGiftInfo, ClubOffer, ClubOffers, GetClubGift, GetClubOffers, SelectClubGift};
use proto::wire::Reader;
use render::Quad;
use ui::window::Window;

use self::dialogs::{Answer, BuyDialog, GIFT_IMAGE, SelectDialog, classify};
use self::gifts::GiftIcons;
use self::offers::{BuyPage, OfferClick};
use super::product::furni_of;
use crate::content::UiContent;
use crate::engine::browser;
use crate::engine::text::TextCache;
use crate::host::{Ctx, Event, Frame};
use crate::imaging::furni_image::FurniImages;
use crate::session::activity_points::CurrencyIcons;
use crate::session::wallet::not_enough;
use crate::windows::WindowPainter;
use crate::windows::dialog::Dialog;
use crate::windows::html_texts::HtmlTexts;

pub const PACKETS: [&str; 2] = ["ClubOffers", "ClubGiftInfo"];
const CLUB_WEB_PAGE: &str = "link.format.club";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum PageKind {
    Buy(BuyPage),
    Gifts,
}

impl PageKind {
    fn of(layout: &str) -> Option<Self> {
        match layout {
            "club_buy" => Some(Self::Buy(BuyPage::Club)),
            "vip_buy" => Some(Self::Buy(BuyPage::Vip)),
            "loyalty_vip_buy" => Some(Self::Buy(BuyPage::Loyalty)),
            "club_gifts" => Some(Self::Gifts),
            _ => None,
        }
    }
}

pub struct Writer<'a> {
    pub ui: &'a UiContent,
    pub cache: &'a mut TextCache,
    pub gamedata: &'a Arc<Gamedata>,
}

impl Writer<'_> {
    fn text(&self, key: &str) -> String {
        self.gamedata.texts.get(key).unwrap_or_else(|| key.to_string())
    }

    fn icons(&self) -> CurrencyIcons {
        CurrencyIcons::new(self.gamedata.clone())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Request {
    Handled,
    Gift(ClubOffer),
}

#[derive(Default)]
pub struct ClubPages {
    page: Option<(PageKind, i32)>,
    offers: Vec<ClubOffer>,
    gifts: ClubGiftInfo,
    buying: Option<BuyDialog>,
    selecting: Option<SelectDialog>,
    pub html: HtmlTexts,
    pub icons: GiftIcons,
    images: FurniImages,
}

impl ClubPages {
    pub fn open(&mut self, ctx: &mut Ctx, layout: &str, page_id: i32, window: &mut Window) {
        self.html = HtmlTexts::default();
        self.offers.clear();
        self.page = PageKind::of(layout).map(|kind| (kind, page_id));
        match self.page {
            Some((PageKind::Buy(page), _)) => ctx.post(&GetClubOffers { source: page.source() }),
            Some((PageKind::Gifts, _)) => {
                ctx.post(&GetClubGift);
                self.refresh(ctx, window);
            }
            None => {}
        }
    }

    fn refresh(&mut self, ctx: &mut Ctx, window: &mut Window) {
        let (Some((kind, _)), Some(boot)) = (self.page, ctx.state.boot.as_ref()) else { return };
        let purse = &ctx.state.club.purse;
        let mut writer = Writer { ui: &boot.content.ui, cache: &mut ctx.state.text, gamedata: &boot.gamedata };
        match kind {
            PageKind::Buy(page) => offers::show(&mut writer, window, &mut self.html, page, purse, &self.offers),
            PageKind::Gifts => gifts::show(&writer, window, &self.gifts, purse),
        }
    }

    pub fn packet(&mut self, ctx: &mut Ctx, name: &str, r: &mut Reader) {
        match name {
            "ClubOffers" => {
                if let (Ok(received), Some(boot)) = (ClubOffers::parse(r), ctx.state.boot.as_ref()) {
                    self.offers = offers::listed(&boot.gamedata.variables, received.offers);
                }
            }
            _ => {
                if let Ok(info) = ClubGiftInfo::parse(r) {
                    self.gifts = info;
                }
            }
        }
    }

    pub fn received(&mut self, ctx: &mut Ctx, name: &str, window: &mut Window) -> bool {
        let shown = matches!((name, self.page), ("ClubOffers", Some((PageKind::Buy(_), _))) | ("ClubGiftInfo", Some((PageKind::Gifts, _))));
        if shown {
            self.refresh(ctx, window);
        }
        shown
    }

    pub fn click(&mut self, ctx: &mut Ctx, window: &Window, x: i32, y: i32) -> Option<Request> {
        let (kind, page_id) = self.page?;
        if let Some(link) = self.html.link_at(window, x, y) {
            ctx.emit(Event::ClientLink(link));
            return Some(Request::Handled);
        }
        let path = window.hit(x, y)?;
        match kind {
            PageKind::Buy(_) => self.click_offer(ctx, page_id, offers::classify(&path)?),
            PageKind::Gifts => {
                self.select_gift(ctx, gifts::gift_at(&path)?);
                Some(Request::Handled)
            }
        }
    }

    fn click_offer(&mut self, ctx: &mut Ctx, page_id: i32, click: OfferClick) -> Option<Request> {
        match click {
            OfferClick::ClubWebPage => {
                let url = ctx.state.boot.as_ref().and_then(|b| b.gamedata.variables.get(CLUB_WEB_PAGE)).unwrap_or_default();
                browser::open_page(ctx, &url);
            }
            OfferClick::Benefits => ctx.emit(Event::ShowClubBenefits),
            OfferClick::Buy(index) => {
                let offer = self.offers.get(index).filter(|offer| affordable(ctx, offer))?;
                let boot = ctx.state.boot.as_ref()?;
                let mut writer = Writer { ui: &boot.content.ui, cache: &mut ctx.state.text, gamedata: &boot.gamedata };
                self.buying = Some(BuyDialog::new(&mut writer, page_id, offer, &ctx.state.club.purse));
            }
            OfferClick::Gift(index) => return self.offers.get(index).filter(|offer| affordable(ctx, offer)).cloned().map(Request::Gift),
        }
        Some(Request::Handled)
    }

    fn select_gift(&mut self, ctx: &mut Ctx, index: usize) {
        let Some(offer) = self.gifts.offers.get(index) else { return };
        if !gifts::terms_of(&self.gifts, offer).is_some_and(|terms| gifts::selectable(terms, self.gifts.available)) {
            return;
        }
        let Some(boot) = ctx.state.boot.as_ref() else { return };
        let mut writer = Writer { ui: &boot.content.ui, cache: &mut ctx.state.text, gamedata: &boot.gamedata };
        self.selecting = Some(SelectDialog::new(&mut writer, offer.clone()));
    }

    fn dialogs(&mut self) -> impl Iterator<Item = &mut Dialog> {
        self.buying.iter_mut().map(|b| &mut b.dialog).chain(self.selecting.iter_mut().map(|s| &mut s.dialog))
    }

    pub fn has_overlays(&self) -> bool {
        self.buying.is_some() || self.selecting.is_some()
    }

    pub fn press(&mut self, ctx: &Ctx, x: i32, y: i32) -> bool {
        self.dialogs().any(|d| d.press(&ctx.state.ui, x, y))
    }

    pub fn release(&mut self) {
        self.dialogs().for_each(Dialog::release);
    }

    pub fn hover(&mut self, x: i32, y: i32) {
        for dialog in self.dialogs() {
            dialog.hover(x, y);
        }
    }

    pub fn click_overlay(&mut self, ctx: &mut Ctx, x: i32, y: i32, window: Option<&mut Window>) -> bool {
        if let Some(path) = self.selecting.as_ref().and_then(|s| s.dialog.clicked(&ctx.state.ui, x, y)) {
            match classify(&path) {
                Some(Answer::Confirm) => self.confirm_gift(ctx, window),
                Some(Answer::Cancel) => self.selecting = None,
                Some(Answer::Disclaimer) | None => {}
            }
            return true;
        }
        let Some(buying) = self.buying.as_mut() else { return false };
        let Some(path) = buying.dialog.clicked(&ctx.state.ui, x, y) else { return false };
        match classify(&path) {
            Some(Answer::Confirm) if buying.accepted() => {
                let (page_id, offer_id) = (buying.page_id, buying.offer_id);
                ctx.send("PurchaseFromCatalog", |w| {
                    w.int(page_id).int(offer_id).str("").int(1);
                });
                self.buying = None;
            }
            Some(Answer::Cancel) => self.buying = None,
            Some(Answer::Disclaimer) => buying.toggle_disclaimer(),
            Some(Answer::Confirm) | None => {}
        }
        true
    }

    fn confirm_gift(&mut self, ctx: &mut Ctx, window: Option<&mut Window>) {
        let Some(selected) = self.selecting.take_if(|s| !s.offer.localization.is_empty()) else { return };
        ctx.post(&SelectClubGift { product_code: selected.offer.localization });
        self.gifts.available -= 1;
        if let (Some(window), Some((PageKind::Gifts, _))) = (window, self.page) {
            self.refresh(ctx, window);
        }
    }

    pub fn prepare(&mut self, ctx: &mut Ctx, window: &Window) {
        let Some(boot) = ctx.state.boot.as_ref() else { return };
        let gifts: &[_] = if matches!(self.page, Some((PageKind::Gifts, _))) { &self.gifts.offers } else { &[] };
        self.icons.draw(&mut ctx.state.assets, &boot.gamedata, window, gifts);
    }

    pub fn draw_overlays(&mut self, ctx: &mut Ctx, frame: &mut Frame) {
        let Some(boot) = ctx.state.boot.clone() else { return };
        for dialog in self.dialogs() {
            dialog.place(ctx);
        }
        let state = &mut *ctx.state;
        if let Some(selecting) = self.selecting.as_mut() {
            selecting.image.clear();
            if let (Some(kind), Some(area)) = (furni_of(&boot.gamedata, &selecting.offer), selecting.dialog.window.rect_of(GIFT_IMAGE)) {
                let center = [(area.w / 2) as f32, (area.h / 2) as f32];
                let color = color_index(&kind.classname);
                self.images.icon(&mut state.assets, &boot.gamedata, &kind.classname, color, center, &mut selecting.image);
            }
            let slots: [(&str, &[Quad]); 1] = [(GIFT_IMAGE, &selecting.image)];
            WindowPainter::new(&boot.content.ui, &mut state.assets, &mut state.text, &mut frame.overlay)
                .with_bitmaps(&slots)
                .window(&mut selecting.dialog.window, &mut state.ui);
        }
        if let Some(buying) = self.buying.as_mut() {
            WindowPainter::new(&boot.content.ui, &mut state.assets, &mut state.text, &mut frame.overlay)
                .window(&mut buying.dialog.window, &mut state.ui);
        }
    }
}

fn affordable(ctx: &mut Ctx, offer: &ClubOffer) -> bool {
    let Some(balance) = ctx.state.wallet.missing_for(offer.credits, offer.points, offer.points_type) else { return true };
    if let Some(event) = ctx.state.boot.as_ref().and_then(|b| not_enough(&b.gamedata, &balance)) {
        ctx.emit(event);
    }
    false
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_club_layouts_open_club_pages() {
        assert_eq!(PageKind::of("vip_buy"), Some(PageKind::Buy(BuyPage::Vip)));
        assert_eq!(PageKind::of("club_gifts"), Some(PageKind::Gifts));
        assert_eq!(PageKind::of("default_3x3"), None);
    }
}
