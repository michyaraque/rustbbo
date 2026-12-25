mod capture;
mod editing;
mod effect_images;
mod effects;
mod finder;
mod input;
mod lab;
mod picture;
mod pixels;
mod publishing;
mod purchase;
mod slider;
mod slots;
mod texts;
pub mod thumbnail;
mod tracking;
mod views;

use framework::{Manifest, Module, ModuleDef};
use proto::messages::{
    Achievement, CameraPublishStatus, CompetitionStatus, ConfigurationItemStates, InitCamera, PerkAllowances, parse_achievements,
};
use proto::wire::Reader;

use self::capture::cannot_photograph;
use self::effect_images::EffectImages;
use self::finder::{Env, ViewFinder};
use self::input::Part;
use self::lab::PhotoLab;
use self::purchase::PurchaseDialog;
use self::slots::PhotoSlots;
use crate::host::{Alert, AlertKind, CameraOrigin, Client, ConfirmAction, Ctx, Event, Frame, LockedWindow, State, ToolbarIcon};
use crate::imaging::canvas::Canvas;

const NAME: &str = "game_camera";
pub const CAMERA_PERK: &str = "CAMERA";
const OPEN_LINK: &str = "camera/open";
const EFFECTS_ENABLED: &str = "camera.effects.enabled";
const AVAILABLE_EFFECTS: &str = "camera.available.effects";
const EMAIL_VERIFICATION_URL: &str = "email.verification.url";
const WHEEL_STEP: i32 = 21;
const ALERT_TITLE: &str = "${generic.alert.title}";
const TOO_MUCH: &str = "${camera.alert.too_much_stuff}";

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
                    self.blocked = items.camera_blocked;
                    if self.blocked && !ctx.state.unlocked_windows.contains(LockedWindow::Camera) {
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
        if cannot_photograph(ctx) && (self.lab.is_some() || self.window(Part::Finder).is_some()) {
            self.hide(ctx);
        }
    }

    fn event(&mut self, ctx: &mut Ctx, event: &Event) {
        match *event {
            Event::Toolbar(ToolbarIcon::Camera) => self.toggle(ctx, CameraOrigin::Toolbar),
            Event::ToggleCamera(origin) => self.toggle(ctx, origin),
            Event::ClientLink(ref link) if link.split('/').take(2).eq(OPEN_LINK.split('/')) => {
                if self.allowed || ctx.state.unlocked_windows.contains(LockedWindow::Camera) {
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
    use crate::engine::Engine;
    use crate::host::Settings;
    use proto::wire::Writer;

    fn blocked_after(states: [bool; 6]) -> bool {
        let mut engine = Engine::new(Settings::default(), |_| {});
        let mut ctx = Ctx { state: &mut engine.state, bus: &mut engine.modules.bus, module: NAME };
        let mut out = Vec::new();
        let mut w = Writer::begin(&mut out, 0);
        for state in states {
            w.bool(state);
        }
        w.finish();
        let mut camera = Camera::default();
        camera.packet(&mut ctx, "ConfigurationItemStates", &mut Reader::new(&out[6..]));
        camera.blocked
    }

    #[test]
    fn only_the_last_state_of_a_room_turns_the_camera_off() {
        assert!(!blocked_after([true, true, true, true, true, false]));
        assert!(blocked_after([false, false, false, false, false, true]));
    }
}
