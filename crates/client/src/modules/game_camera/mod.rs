mod effect_images;
mod effects;
mod finder;
mod lab;
mod photo_file;
mod picture;
mod pixels;
mod purchase;
mod slider;
mod slots;
pub mod thumbnail;
mod tracking;
mod views;

use std::rc::Rc;

use framework::{Manifest, Module, ModuleDef};
use proto::messages::{
    Achievement, CameraPublishStatus, CompetitionStatus, ConfigurationItemStates, InitCamera, PerkAllowances, PhotoCompetition,
    PublishPhoto, PurchasePhoto, RequestCameraConfiguration, parse_achievements,
};
use proto::wire::Reader;
use ui::window::Window;

use self::effect_images::EffectImages;
use self::finder::{Env, Mode, ViewFinder};
use self::lab::{Locks, PhotoLab};
use self::purchase::{Loading, PurchaseDialog, Request, Sections, UNKNOWN_PRICES};
use self::slider::Pressed;
use self::slots::{Photo, PhotoSlots, Stored};
use self::tracking::Tracked;
use crate::host::{Alert, AlertKind, Boot, CameraOrigin, Client, ConfirmAction, Ctx, Event, Flight, Frame, State, ToolbarIcon};
use crate::imaging::canvas::Canvas;
use crate::modules::game_sound::{Cue, SoundRequest};
use crate::scene::capture::Finder;
use crate::session::wallet::DUCKETS;

const NAME: &str = "game_camera";
pub const CAMERA_PERK: &str = "CAMERA";
const OPEN_LINK: &str = "camera/open";
const HELP_LINK: &str = "habbopages/camera";
const INVENTORY_LINK: &str = "inventory/open/furni";
const EFFECTS_ENABLED: &str = "camera.effects.enabled";
const AVAILABLE_EFFECTS: &str = "camera.available.effects";
const IMAGE_LIBRARY: &str = "image.library.url";
const PHOTO_URL_BASE: &str = "stories.image_url_base";
const EMAIL_VERIFICATION_URL: &str = "email.verification.url";
const URL_PREFIX: &str = "url.prefix";
const LEVEL_CAPTION: &str = "camera.effect.required.level";
const PHOTO_ACHIEVEMENT: &str = "ACH_CameraPhotoCount";
const ACHIEVEMENT_CATEGORIES: [&str; 2] = ["explore", "archive"];
const WHEEL_STEP: i32 = 21;
const ALERT_TITLE: &str = "${generic.alert.title}";
const RENDER_LIMIT: &str = "${camera.render.count.info}";
const TOO_MUCH: &str = "${camera.alert.too_much_stuff}";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Part {
    Finder,
    Lab,
    Dialog,
}

pub struct Camera {
    allowed: bool,
    blocked: bool,
    prices: Option<InitCamera>,
    achievements: Option<Vec<Achievement>>,
    slots: PhotoSlots,
    full_alert_shown: bool,
    images: EffectImages,
    finder: Option<ViewFinder>,
    lab: Option<PhotoLab>,
    dialog: Option<PurchaseDialog>,
    rendered: Canvas,
    drag: Option<(Part, i32, i32)>,
}

impl Default for Camera {
    fn default() -> Self {
        Self {
            allowed: false,
            blocked: false,
            prices: None,
            achievements: None,
            slots: PhotoSlots::default(),
            full_alert_shown: false,
            images: EffectImages::default(),
            finder: None,
            lab: None,
            dialog: None,
            rendered: Canvas::new("rendered"),
            drag: None,
        }
    }
}

impl ModuleDef<Client> for Camera {
    const MANIFEST: Manifest = Manifest::new(NAME)
        .views(views::VIEWS)
        .describe("Camera view finder, photo effects and photo purchase")
        .deps(&["game_room"])
        .autoload(52)
        .layer(152)
        .packets(&[
            "PerkAllowances",
            "ConfigurationItemStates",
            "InitCamera",
            "CameraStorageUrl",
            "CameraPurchaseOK",
            "CameraPublishStatus",
            "CompetitionStatus",
            "Achievements",
            "Achievement",
        ]);
}

fn alert(ctx: &mut Ctx, title: &str, summary: &str) {
    ctx.emit(Event::Alert(Alert { kind: AlertKind::Alert, title: title.into(), summary: summary.into() }));
}

fn env(state: &mut State, now_ms: f64) -> Env<'_> {
    Env { assets: &mut state.assets, text: &mut state.text, ui: &mut state.ui, now_ms }
}

fn below_normal_zoom(ctx: &Ctx) -> bool {
    ctx.state.screen.room_scale < 1.0
}

fn photo_level(achievements: &[Achievement]) -> i32 {
    let level = |category: &str| {
        let photos = achievements.iter().find(|a| a.category == category && a.badge_id.starts_with(PHOTO_ACHIEVEMENT))?;
        Some(if photos.final_level { photos.level } else { (photos.level - 1).max(0) })
    };
    ACHIEVEMENT_CATEGORIES.iter().filter_map(|category| level(category)).find(|&level| level > 0).unwrap_or_default()
}

impl Camera {
    fn level(&self) -> i32 {
        self.achievements.as_deref().map_or(0, photo_level)
    }

    fn enter_room(&mut self, ctx: &mut Ctx) {
        self.blocked = false;
        self.hide(ctx);
        self.drop_finder(ctx);
        self.slots.activate(0);
        if self.allowed {
            ctx.post(&RequestCameraConfiguration);
        }
        if self.achievements.is_none() {
            ctx.send("GetAchievements", |_| {});
        }
    }

    fn drop_finder(&mut self, ctx: &mut Ctx) {
        if let Some(mut finder) = self.finder.take() {
            finder.dispose(&mut ctx.state.assets);
        }
    }

    fn hide_finder(&mut self) {
        if let Some(finder) = self.finder.as_mut() {
            finder.window.visible = false;
        }
    }

    fn close_lab(&mut self, ctx: &mut Ctx) {
        self.dialog = None;
        if let Some(mut lab) = self.lab.take() {
            lab.dispose(&mut ctx.state.assets);
        }
    }

    fn hide(&mut self, ctx: &mut Ctx) {
        self.hide_finder();
        self.close_lab(ctx);
        self.drag = None;
    }

    fn toggle(&mut self, ctx: &mut Ctx, origin: CameraOrigin) {
        let Some(boot) = ctx.state.boot.clone() else { return };
        if ctx.state.room.is_none() {
            return;
        }
        if self.blocked {
            return alert(ctx, "${camera.interface.title}", "${camera.alert.disabled_in_room}");
        }
        if below_normal_zoom(ctx) {
            return alert(ctx, "${camera.zoom.missing.header}", "${camera.zoom.missing.body}");
        }
        if boot.gamedata.variables.boolean(EFFECTS_ENABLED) {
            let names = boot.gamedata.variables.get(AVAILABLE_EFFECTS).unwrap_or_default();
            let library = boot.gamedata.variables.get(IMAGE_LIBRARY).unwrap_or_default();
            self.images.preload(&ctx.state.assets.http, &library, effects::available(&names));
        }
        self.close_lab(ctx);
        let template = &boot.content.ui.camera.finder.root;
        let finder = self.finder.get_or_insert_with(|| ViewFinder::new(template, &self.slots));
        if finder.window.visible {
            finder.window.visible = false;
            return;
        }
        finder.open(&self.slots, &mut ctx.state.assets, ctx.state.screen.size());
        ctx.state.ui.activate(finder.window.id());
        tracking::log(ctx, Tracked::Opened(origin));
    }

    fn take_photo(&mut self, ctx: &mut Ctx) {
        let Some(finder) = self.finder.as_mut() else { return };
        if finder.mode == Mode::Preview {
            return finder.set_mode(Mode::Live);
        }
        if let Some(view) = finder.view() {
            ctx.emit(Event::Sound(SoundRequest::Play(Cue::CameraShutter)));
            ctx.state.capture.shoot(Finder::Camera, view);
        }
    }

    fn develop(&mut self, ctx: &mut Ctx) {
        let Some(shot) = ctx.state.capture.take_shot(Finder::Camera) else { return };
        let Some(finder) = self.finder.as_mut() else { return };
        let taken_ms = jiff::Timestamp::now().as_millisecond();
        let Some(picture) = picture::describe(&shot, ctx.state, taken_ms) else {
            return alert(ctx, ALERT_TITLE, TOO_MUCH);
        };
        let filled = self.slots.active();
        let stored = self.slots.store(Photo { image: Rc::new(shot.image), picture: Rc::new(picture) });
        finder.refresh_slot(&self.slots, filled, &mut ctx.state.assets);
        finder.mark_active(self.slots.active());
        finder.show_slots();
        finder.start_flash(ctx.time() * 1000.0);
        tracking::log(ctx, Tracked::PhotoTaken);
        if stored == Stored::Full && !std::mem::replace(&mut self.full_alert_shown, true) {
            alert(ctx, "${camera.full.header}", "${camera.full.body}");
        }
    }

    fn edit(&mut self, ctx: &mut Ctx) {
        self.hide_finder();
        let (Some(photo), Some(boot)) = (self.slots.current().cloned(), ctx.state.boot.clone()) else { return };
        let (screen, now_ms) = (ctx.state.screen.size(), ctx.time() * 1000.0);
        let lab = PhotoLab::new(&boot.content.ui, photo, &mut env(ctx.state, now_ms), screen);
        ctx.state.ui.activate(lab.window.id());
        self.lab = Some(lab);
        if !boot.gamedata.variables.boolean(EFFECTS_ENABLED) {
            self.open_purchase(ctx, &boot);
        }
    }

    fn build_lab(&mut self, ctx: &mut Ctx) {
        let level = self.level();
        let (Some(lab), Some(boot)) = (self.lab.as_mut(), ctx.state.boot.as_ref()) else { return };
        if lab.is_built() || !self.images.finished() {
            return;
        }
        let names = boot.gamedata.variables.get(AVAILABLE_EFFECTS).unwrap_or_default();
        let texts = &boot.gamedata.texts;
        let caption = texts.get(LEVEL_CAPTION).unwrap_or_else(|| LEVEL_CAPTION.into());
        let template = &boot.content.ui.camera.filter_button.root;
        let locks = Locks { level, caption: &caption };
        lab.build(template, effects::available(&names), &self.images, locks, |key| texts.get(key), &mut ctx.state.assets);
    }

    fn open_purchase(&mut self, ctx: &mut Ctx, boot: &Boot) {
        self.dialog = None;
        let effects_enabled = boot.gamedata.variables.boolean(EFFECTS_ENABLED);
        if ctx.state.me.as_ref().is_some_and(|me| me.account_safety_locked) {
            alert(ctx, ALERT_TITLE, "${notifications.text.safety_locked}");
            if !effects_enabled {
                self.close_lab(ctx);
            }
            return;
        }
        let Some(lab) = self.lab.as_mut() else { return };
        lab.window.visible = false;
        let ui = &boot.content.ui;
        let sections = Sections::configured(&boot.gamedata.variables);
        let screen = ctx.state.screen.size();
        let mut dialog = PurchaseDialog::new(&ui.camera.purchase.root, sections, self.prices, screen, ui, &mut ctx.state.text);
        let sent = lab.photo().picture.photo(&lab.filters(), lab.zoom());
        ctx.state.ui.activate(dialog.window.id());
        tracking::log(ctx, Tracked::PurchaseOpened);
        match sent {
            Ok(photo) => ctx.post(&photo),
            Err(e) => {
                log::warn!("room picture: {e}");
                dialog.fail(&mut self.rendered, &mut ctx.state.assets);
                alert(ctx, ALERT_TITLE, TOO_MUCH);
            }
        }
        self.dialog = Some(dialog);
    }

    fn request(&mut self, ctx: &mut Ctx, request: Request) {
        let (Some(dialog), Some(boot)) = (self.dialog.as_mut(), ctx.state.boot.clone()) else { return };
        if !dialog.accepts(request) {
            return;
        }
        let prices = self.prices.unwrap_or(UNKNOWN_PRICES);
        let (credits, duckets) = match request {
            Request::Purchase => (prices.credit_price, prices.ducket_price),
            Request::Publish => (0, prices.publish_ducket_price),
            Request::Compete => (0, 0),
        };
        if let Some(shortage) = ctx.state.wallet.shortage(credits, duckets, DUCKETS) {
            return ctx.emit(shortage.alert(&boot.gamedata));
        }
        dialog.begin(request, &boot.gamedata, &boot.content.ui, &mut ctx.state.text);
        match request {
            Request::Purchase => ctx.post(&PurchasePhoto),
            Request::Publish => ctx.post(&PublishPhoto),
            Request::Compete => ctx.post(&PhotoCompetition),
        }
    }

    fn open_published_page(&self, ctx: &Ctx) {
        let (Some(dialog), Some(boot), Some(me)) = (self.dialog.as_ref(), ctx.state.boot.as_ref(), ctx.state.me.as_ref()) else { return };
        let prefix = boot.gamedata.variables.get(URL_PREFIX).unwrap_or_default();
        crate::engine::browser::open(&format!("{prefix}/profile/{}/photo/{}", me.name, dialog.extra_data_id()));
    }

    fn click_dialog(&mut self, ctx: &mut Ctx, path: &[String], (x, y): (i32, i32)) {
        if let Some(link) = self.dialog.as_ref().and_then(|dialog| dialog.rules_link(x, y)) {
            return crate::engine::browser::open(link);
        }
        match purchase::classify(path) {
            Some(purchase::Click::Close) => {
                self.toggle(ctx, CameraOrigin::PhotoPurchaseCancel);
                self.dialog = None;
            }
            Some(purchase::Click::Buy) => self.request(ctx, Request::Purchase),
            Some(purchase::Click::Publish) => self.request(ctx, Request::Publish),
            Some(purchase::Click::Compete) => self.request(ctx, Request::Compete),
            Some(purchase::Click::Disclaimer) => {
                if let Some(dialog) = self.dialog.as_mut() {
                    dialog.toggle_disclaimer();
                }
            }
            Some(purchase::Click::Inventory) => ctx.emit(Event::ClientLink(INVENTORY_LINK.into())),
            Some(purchase::Click::PublishedPage) => self.open_published_page(ctx),
            None => {}
        }
    }

    fn click_lab(&mut self, ctx: &mut Ctx, path: &[String]) {
        let level = self.level();
        let (Some(lab), Some(boot)) = (self.lab.as_mut(), ctx.state.boot.clone()) else { return };
        match lab::classify(path) {
            lab::Click::Cancel => self.toggle(ctx, CameraOrigin::EffectEditorCancel),
            lab::Click::Close => self.close_lab(ctx),
            lab::Click::Help => ctx.emit(Event::ClientLink(HELP_LINK.into())),
            lab::Click::Save => {
                let Some(folder) = photo_file::downloads() else { return log::warn!("no downloads folder to save the photo in") };
                match photo_file::save(&folder, &photo_file::file_name(&jiff::ZonedDateTime::now()), lab.image()) {
                    Ok(path) => log::info!("photo saved to {}", path.display()),
                    Err(e) => log::warn!("photo not saved: {e}"),
                }
            }
            lab::Click::Zoom => lab.toggle_zoom(&self.images, &mut ctx.state.assets),
            lab::Click::Buy => {
                for name in lab.chosen() {
                    tracking::log(ctx, Tracked::EffectChosen(name));
                }
                self.open_purchase(ctx, &boot);
            }
            lab::Click::Slider => {}
            lab::Click::Effect(name) => {
                let now_ms = ctx.time() * 1000.0;
                lab.choose(&name, level, &self.images, &boot.content.ui, &mut env(ctx.state, now_ms));
            }
            lab::Click::RemoveEffect(name) => lab.remove(&name, &self.images, &mut ctx.state.assets),
            lab::Click::Type(kind) => {
                lab.deselect();
                lab.list(kind);
            }
            lab::Click::Elsewhere => lab.deselect(),
        }
    }

    fn click_finder(&mut self, ctx: &mut Ctx, path: &[String]) {
        let Some(finder) = self.finder.as_mut() else { return };
        match finder::classify(path) {
            Some(finder::Click::Close) => self.hide_finder(),
            Some(finder::Click::Edit) => self.edit(ctx),
            Some(finder::Click::Delete) => {
                self.slots.delete_current();
                finder.refresh_slot(&self.slots, self.slots.active(), &mut ctx.state.assets);
                finder.set_mode(Mode::Live);
            }
            Some(finder::Click::Help) => ctx.emit(Event::ClientLink(HELP_LINK.into())),
            Some(finder::Click::Release) => self.take_photo(ctx),
            Some(finder::Click::Photo(index)) => {
                finder.set_mode(Mode::Live);
                finder.show_photo(&self.slots, index, &mut ctx.state.assets);
                self.slots.activate(index);
                finder.mark_active(index);
            }
            Some(finder::Click::ChooseSlot(index)) => {
                self.slots.activate(index);
                finder.mark_active(index);
                finder.set_mode(Mode::Live);
            }
            None => {}
        }
    }

    fn window(&self, part: Part) -> Option<&Window> {
        match part {
            Part::Finder => self.finder.as_ref().map(|f| &f.window),
            Part::Lab => self.lab.as_ref().map(|l| &l.window),
            Part::Dialog => self.dialog.as_ref().map(|d| &d.window),
        }
        .filter(|w| w.visible)
    }

    fn window_mut(&mut self, part: Part) -> Option<&mut Window> {
        match part {
            Part::Finder => self.finder.as_mut().map(|f| &mut f.window),
            Part::Lab => self.lab.as_mut().map(|l| &mut l.window),
            Part::Dialog => self.dialog.as_mut().map(|d| &mut d.window),
        }
        .filter(|w| w.visible)
    }

    fn part_at(&self, ctx: &Ctx, x: i32, y: i32) -> Option<Part> {
        [Part::Dialog, Part::Lab, Part::Finder]
            .into_iter()
            .find(|&part| self.window(part).is_some_and(|w| w.accepts(&ctx.state.ui, x, y)))
    }

    fn click(&mut self, ctx: &mut Ctx, x: i32, y: i32) {
        let Some(part) = self.part_at(ctx, x, y) else { return };
        let path = self.window(part).and_then(|w| w.hit(x, y)).unwrap_or_default();
        match part {
            Part::Dialog => self.click_dialog(ctx, &path, (x, y)),
            Part::Lab if self.drag.is_none_or(|(dragged, ..)| dragged != Part::Lab) => self.click_lab(ctx, &path),
            Part::Lab => {}
            Part::Finder => self.click_finder(ctx, &path),
        }
    }

    fn press(&mut self, ctx: &mut Ctx, x: i32, y: i32) {
        let Some(part) = self.part_at(ctx, x, y) else { return };
        if part == Part::Lab
            && let (Some(lab), Some(boot)) = (self.lab.as_mut(), ctx.state.boot.clone())
        {
            let now_ms = ctx.time() * 1000.0;
            if lab.press((x, y), &self.images, &boot.content.ui, &mut env(ctx.state, now_ms)) != Pressed::Elsewhere {
                return;
            }
        }
        if part == Part::Finder
            && let Some(finder) = self.finder.as_mut()
        {
            finder.hover(x, y, true);
        }
        let origin = self.window(part).filter(|w| w.drag_handle(x, y)).map(|w| w.origin);
        self.drag = origin.map(|origin| (part, x - origin.0, y - origin.1));
    }

    fn hover(&mut self, ctx: &Ctx, x: i32, y: i32) {
        if let Some((part, dx, dy)) = self.drag
            && let Some(window) = self.window_mut(part)
        {
            window.origin = (x - dx, y - dy);
        }
        if let Some(lab) = self.lab.as_mut().filter(|l| l.window.visible) {
            lab.drag(x);
            lab.window.hover(x, y, false);
        }
        if let Some(finder) = self.finder.as_mut().filter(|f| f.window.visible) {
            finder.hover(x, y, ctx.state.ui.down);
        }
        if let Some(dialog) = self.dialog.as_mut() {
            dialog.window.hover(x, y, false);
        }
    }

    fn release(&mut self, ctx: &mut Ctx) {
        self.drag = None;
        let now_ms = ctx.time() * 1000.0;
        if let (Some(lab), Some(boot)) = (self.lab.as_mut(), ctx.state.boot.clone()) {
            lab.release(&self.images, &boot.content.ui, &mut env(ctx.state, now_ms));
        }
    }

    fn storage_url(&mut self, ctx: &mut Ctx, url: &str) {
        let (Some(dialog), Some(boot)) = (self.dialog.as_mut(), ctx.state.boot.as_ref()) else { return };
        if url.is_empty() {
            dialog.fail(&mut self.rendered, &mut ctx.state.assets);
            return alert(ctx, ALERT_TITLE, RENDER_LIMIT);
        }
        let base = boot.gamedata.variables.get(PHOTO_URL_BASE).unwrap_or_default();
        dialog.load(&ctx.state.assets.http, &format!("{base}{url}"));
    }

    fn purchased(&mut self, ctx: &mut Ctx) {
        let (Some(dialog), Some(boot)) = (self.dialog.as_mut(), ctx.state.boot.clone()) else { return };
        let icon = dialog.icon(&mut self.rendered, &mut ctx.state.assets);
        dialog.purchased(&boot.gamedata, &boot.content.ui, &mut ctx.state.text);
        if let Some((from, image)) = icon {
            ctx.emit(Event::FlyToIcon(Box::new(Flight { icon: ToolbarIcon::Inventory, from, image: vec![image] })));
        }
    }

    fn poll_dialog(&mut self, ctx: &mut Ctx) {
        let (Some(dialog), Some(boot)) = (self.dialog.as_mut(), ctx.state.boot.clone()) else { return };
        let now_ms = ctx.time() * 1000.0;
        let loaded = dialog.poll(&mut self.rendered, &boot.gamedata, &mut env(ctx.state, now_ms), &boot.content.ui);
        if loaded == Some(Loading::Failed) {
            alert(ctx, ALERT_TITLE, RENDER_LIMIT);
        }
    }
}

impl Module<Client> for Camera {
    fn unload(&mut self, ctx: &mut Ctx) {
        self.hide(ctx);
        self.drop_finder(ctx);
        self.rendered.clear(&mut ctx.state.assets);
    }

    fn packet(&mut self, ctx: &mut Ctx, name: &str, r: &mut Reader) {
        match name {
            "PerkAllowances" => {
                if let Ok(perks) = PerkAllowances::parse(r) {
                    self.allowed = perks.is_allowed(CAMERA_PERK);
                }
            }
            "ConfigurationItemStates" => {
                if let Ok(items) = ConfigurationItemStates::parse(r) {
                    self.blocked = items.handitem_control_blocked;
                    if self.blocked {
                        self.hide(ctx);
                    }
                }
            }
            "InitCamera" => self.prices = InitCamera::parse(r).ok().or(self.prices),
            "CameraStorageUrl" => {
                if let Ok(url) = r.str() {
                    self.storage_url(ctx, &url);
                }
            }
            "CameraPurchaseOK" => self.purchased(ctx),
            "CameraPublishStatus" => {
                let now_ms = ctx.time() * 1000.0;
                let (Ok(status), Some(dialog), Some(boot)) = (CameraPublishStatus::parse(r), self.dialog.as_mut(), ctx.state.boot.clone())
                else {
                    return;
                };
                if let Some(refused) = dialog.publish_status(&status, &boot.gamedata, now_ms, &boot.content.ui, &mut ctx.state.text) {
                    alert(ctx, ALERT_TITLE, &refused);
                }
            }
            "CompetitionStatus" => {
                let (Ok(status), Some(dialog), Some(boot)) = (CompetitionStatus::parse(r), self.dialog.as_mut(), ctx.state.boot.clone())
                else {
                    return;
                };
                if !dialog.has_competition() {
                    return;
                }
                dialog.competition_status(&status, &boot.gamedata, &boot.content.ui, &mut ctx.state.text);
                if status == (CompetitionStatus::Rejected { reason: CompetitionStatus::EMAIL_NOT_VERIFIED.into() }) {
                    let kind = AlertKind::ConfirmLabelled {
                        action: ConfirmAction::VerifyEmail,
                        ok: "${email.settings}".into(),
                        cancel: Some("${groupforum.settings.cancel}".into()),
                    };
                    let summary = "${camera.competition.email.not.verified}".into();
                    ctx.emit(Event::Alert(Alert { kind, title: ALERT_TITLE.into(), summary }));
                }
            }
            "Achievements" => {
                if let Ok(list) = parse_achievements(r) {
                    self.achievements = Some(list.achievements);
                }
            }
            "Achievement" => {
                if let (Ok(changed), Some(known)) = (Achievement::parse(r), self.achievements.as_mut())
                    && let Some(entry) = known.iter_mut().find(|a| a.id == changed.id)
                {
                    *entry = changed;
                }
            }
            _ => {}
        }
    }

    fn update(&mut self, ctx: &mut Ctx, _dt: f32) {
        self.images.poll();
        self.develop(ctx);
        self.build_lab(ctx);
        self.poll_dialog(ctx);
        if below_normal_zoom(ctx) && (self.lab.is_some() || self.window(Part::Finder).is_some()) {
            self.hide(ctx);
        }
    }

    fn event(&mut self, ctx: &mut Ctx, event: &Event) {
        match *event {
            Event::Toolbar(ToolbarIcon::Camera) => self.toggle(ctx, CameraOrigin::Toolbar),
            Event::ToggleCamera(origin) => self.toggle(ctx, origin),
            Event::ClientLink(ref link) if link.split('/').take(2).eq(OPEN_LINK.split('/')) => {
                if self.allowed {
                    self.toggle(ctx, CameraOrigin::Chat);
                }
            }
            Event::Confirmed(ConfirmAction::VerifyEmail) => {
                let url = ctx.state.boot.as_ref().and_then(|boot| boot.gamedata.variables.get(EMAIL_VERIFICATION_URL));
                if let Some(url) = url.filter(|url| !url.is_empty()) {
                    crate::engine::browser::open(&url);
                }
            }
            Event::RoomEntered { .. } => self.enter_room(ctx),
            Event::RoomLeft => {
                self.hide(ctx);
                self.images = EffectImages::default();
            }
            Event::Click { x, y } => self.click(ctx, x as i32, y as i32),
            Event::Press { x, y } => self.press(ctx, x as i32, y as i32),
            Event::Hover { x, y } => self.hover(ctx, x as i32, y as i32),
            Event::Release { .. } => self.release(ctx),
            Event::Wheel { steps, x, y } => {
                if let Some(window) = self.window_mut(Part::Lab) {
                    window.scroll_at(x as i32, y as i32, -steps * WHEEL_STEP);
                }
            }
            _ => {}
        }
    }

    fn draw(&mut self, ctx: &mut Ctx, frame: &mut Frame) {
        let now_ms = ctx.time() * 1000.0;
        let state = &mut *ctx.state;
        let Some(boot) = state.boot.as_ref() else { return };
        let ui = &boot.content.ui;
        let mut env = Env { assets: &mut state.assets, text: &mut state.text, ui: &mut state.ui, now_ms };
        if let Some(finder) = self.finder.as_mut() {
            finder.draw(&mut state.capture, ui, &mut env, frame);
        }
        if let Some(lab) = self.lab.as_mut() {
            lab.draw(ui, &mut env, frame);
        }
        if let Some(dialog) = self.dialog.as_mut() {
            dialog.draw(&mut self.rendered, ui, &mut env, frame);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn achievement(category: &str, badge: &str, level: i32, final_level: bool) -> Achievement {
        Achievement {
            id: 1,
            level,
            badge_id: badge.into(),
            score_at_start_of_level: 0,
            score_limit_raw: 1,
            level_reward_points: 0,
            level_reward_point_type: 0,
            current_points_raw: 0,
            final_level,
            category: category.into(),
            sub_category: String::new(),
            level_count: 10,
            display_method: 0,
            state: 0,
        }
    }

    #[test]
    fn the_photo_level_is_the_last_finished_one() {
        assert_eq!(photo_level(&[]), 0);
        assert_eq!(photo_level(&[achievement("explore", "ACH_CameraPhotoCount4", 4, false)]), 3);
        assert_eq!(photo_level(&[achievement("archive", "ACH_CameraPhotoCount10", 10, true)]), 10);
        assert_eq!(photo_level(&[achievement("social", "ACH_CameraPhotoCount3", 3, false)]), 0);
    }
}
