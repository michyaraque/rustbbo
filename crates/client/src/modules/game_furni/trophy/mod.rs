mod badge;
mod card;
mod niko;
mod views;

use assets::gamedata::color_index;
use framework::{Manifest, Module, ModuleDef};
use proto::messages::{BadgeInfo, GetBadgeInfo, GetResolutionAchievements};
use proto::wire::Reader;
use ui::window::Window;

use self::badge::Source;
use self::card::{Card, Engraving, Metal};
use self::niko::Niko;
use super::dialog::Dialog;
use super::widget::FurniWidget;
use crate::engine::browser;
use crate::host::{Alert, AlertKind, Boot, Client, Ctx, Event, Frame, Notice, State};
use crate::session::badges::UNCOMMON_ENABLED;
use crate::windows::WindowPainter;
use crate::windows::dialog::named;
use crate::windows::html_texts::HtmlTexts;

const NAME: &str = "game_furni_trophy";
const TITLE: &str = "widget.furni.trophy.title";
const TITLE_DEFAULT: &str = "Trophy";
const RESOLUTION_ACHIEVED: i32 = 2;
const RESOLUTION_FAILED: i32 = 3;
const FAILED_ILLUSTRATION: &str = "help_error_state";

struct Pending {
    code: String,
    engraving: Engraving,
}

struct Open {
    dialog: Dialog,
    html: HtmlTexts,
}

#[derive(Default)]
pub struct Trophies {
    open: Option<Open>,
    resolution: Option<Open>,
    pending: Option<Pending>,
}

impl ModuleDef<Client> for Trophies {
    const MANIFEST: Manifest = Manifest::new(NAME)
        .views(views::VIEWS)
        .describe("Engraved cards of trophies, badge displays and achievement resolutions")
        .deps(&["game_furni"])
        .packets(&["BadgeInfo"])
        .layer(94);
}

fn title(boot: &Boot) -> String {
    boot.gamedata.texts.get(TITLE).unwrap_or_else(|| TITLE_DEFAULT.into())
}

fn show(state: &mut State, window: Window, html: HtmlTexts) -> Open {
    Open { dialog: Dialog::centered(window, state), html }
}

fn open_store(state: &State) {
    if let Some(url) = state.boot.as_ref().and_then(|boot| boot.gamedata.variables.get(niko::STORE_LINK)).filter(|url| !url.is_empty()) {
        browser::open(&url);
    }
}

impl Trophies {
    fn show_trophy(&mut self, state: &mut State, furni_id: i32) {
        let Some(boot) = state.boot.clone() else { return };
        let Some(furni) = state.furni.floor.get(&furni_id) else { return };
        let engraving = Engraving::from_data(&furni.object.data.state);
        let ui = &boot.content.ui;
        let (window, html) = match Niko::of_extra(furni.object.extra) {
            Some(niko) => niko::build(ui, &boot.gamedata.texts, &boot.gamedata.variables, &mut state.text, niko, &engraving.date),
            None => {
                let card = Card::new(engraving, title(&boot), Metal::of_color(color_index(&furni.class)));
                (card.build(&ui.furni_dialogs.trophy.card), HtmlTexts::default())
            }
        };
        self.open = Some(show(state, window, html));
    }

    fn show_resolution(&mut self, state: &mut State, card: &Card) {
        let Some(boot) = state.boot.clone() else { return };
        self.resolution = Some(show(state, card.build(&boot.content.ui.furni_dialogs.trophy.card), HtmlTexts::default()));
    }

    fn engraved(state: &State, furni_id: i32, source: Source) -> Option<(String, Engraving)> {
        let boot = state.boot.as_ref()?;
        badge::engraving(&boot.gamedata.texts, &state.badge_limits, source, state.furni.floor.get(&furni_id)?.object.data.values.strings())
    }

    fn request_badge_display(&mut self, ctx: &mut Ctx, furni_id: i32) {
        if let Some((code, engraving)) = Self::engraved(ctx.state, furni_id, Source::BadgeDisplay) {
            ctx.post(&GetBadgeInfo(code.clone()));
            self.pending = Some(Pending { code, engraving });
        }
    }

    fn use_resolution(&mut self, ctx: &mut Ctx, furni_id: i32) {
        let Some(furni) = ctx.state.furni.floor.get(&furni_id) else { return };
        match furni.object.data.state_number() {
            RESOLUTION_ACHIEVED => {
                self.pending = None;
                let engraved = Self::engraved(ctx.state, furni_id, Source::Resolution);
                if let (Some((_, engraving)), Some(boot)) = (engraved, ctx.state.boot.clone()) {
                    self.show_resolution(ctx.state, &Card::new(engraving, title(&boot), Metal::Gold));
                }
            }
            RESOLUTION_FAILED => {
                self.pending = None;
                ctx.emit(Event::Alert(Alert {
                    kind: AlertKind::Notice(Box::new(Notice {
                        subtitle: "${resolution.failed.subtitle}".into(),
                        illustration: Some(FAILED_ILLUSTRATION),
                        ..Notice::default()
                    })),
                    title: "${resolution.failed.title}".into(),
                    summary: "${resolution.failed.text}".into(),
                }));
            }
            0 | 1 => ctx.post(&GetResolutionAchievements { furni_id, achievement_id: None }),
            _ => {}
        }
    }

    fn close_all(&mut self) {
        *self = Self::default();
    }
}

fn clicked(open: &mut Option<Open>, state: &State, event: &Event) {
    let Some(path) = open.as_mut().and_then(|open| open.dialog.clicked(&state.ui, event)) else { return };
    if named(&path, "close") || named(&path, "header_button_close") {
        *open = None;
    } else if named(&path, "store_link") || named(&path, "appstore_region") {
        open_store(state);
    }
}

impl Module<Client> for Trophies {
    fn packet(&mut self, ctx: &mut Ctx, name: &str, r: &mut Reader) {
        let info = match BadgeInfo::parse(r) {
            Ok(info) => info,
            Err(e) => return log::warn!("{name}: {e}"),
        };
        let Some(pending) = self.pending.take_if(|pending| pending.code == info.code) else { return };
        let Some(boot) = ctx.state.boot.clone() else { return };
        let uncommon = boot.gamedata.variables.boolean(UNCOMMON_ENABLED);
        self.show_resolution(ctx.state, &badge::display_card(&boot.gamedata.texts, pending.engraving, &info, uncommon));
    }

    fn event(&mut self, ctx: &mut Ctx, event: &Event) {
        match *event {
            Event::FurniWidget { furni_id, widget: FurniWidget::Trophy } => self.show_trophy(ctx.state, furni_id),
            Event::FurniWidget { furni_id, widget: FurniWidget::BadgeDisplay } => self.request_badge_display(ctx, furni_id),
            Event::FurniWidget { furni_id, widget: FurniWidget::Resolution } => self.use_resolution(ctx, furni_id),
            Event::RoomEntered { .. } | Event::RoomLeft => self.close_all(),
            _ => {
                clicked(&mut self.open, ctx.state, event);
                clicked(&mut self.resolution, ctx.state, event);
            }
        }
    }

    fn draw(&mut self, ctx: &mut Ctx, frame: &mut Frame) {
        let state = &mut *ctx.state;
        let Some(boot) = state.boot.as_ref() else { return };
        for open in [self.open.as_mut(), self.resolution.as_mut()].into_iter().flatten() {
            let texts = open.html.quads(&open.dialog.window, &mut state.text);
            WindowPainter::new(&boot.content.ui, &mut state.assets, &mut state.text, &mut frame.overlay)
                .with_content(texts)
                .window(&mut open.dialog.window, &mut state.ui);
        }
    }
}
