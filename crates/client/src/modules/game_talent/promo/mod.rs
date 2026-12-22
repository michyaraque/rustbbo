mod views;

use framework::{Manifest, Module, ModuleDef};
use proto::messages::{GetTalentTrackLevel, TalentLevelUp, TalentTrackLevel};
use proto::wire::Reader;
use ui::window::Window;

use crate::engine::extensions::{Extension, Extensions};
use crate::host::{Client, Ctx, Event, Frame, State};
use crate::session::talents;
use crate::windows::{WindowPainter, autosize};

const VIEW: &str = "track_promo";
const TRACK: &str = "talentpromo.track";
const BACKGROUND_TAG: &str = "BGCOLOR";
const LIGHT: u32 = 0xff78_746d;
const DARK: u32 = 0xff55_534e;
const SLOT: usize = 7;

#[derive(Default)]
pub struct TalentPromo {
    window: Option<Window>,
    level: i32,
    max_level: i32,
    pointed: bool,
}

impl ModuleDef<Client> for TalentPromo {
    const MANIFEST: Manifest = Manifest::new("game_talent_promo")
        .views(views::VIEWS)
        .describe("Bar under the purse that promotes a talent track")
        .deps(&["game_talent"])
        .autoload(41)
        .packets(&["UserObject", "TalentTrackLevel", "TalentLevelUp"])
        .layer(96);
}

fn promoted(state: &State) -> Option<String> {
    let track = state.boot.as_ref()?.gamedata.variables.get(TRACK)?;
    (talents::enabled(state) && !track.is_empty()).then_some(track)
}

fn window(state: &mut State, track: &str) -> Option<Window> {
    let boot = state.boot.clone()?;
    let (ui, texts) = (&boot.content.ui, &boot.gamedata.texts);
    let mut window = state.views.window(VIEW, ui, texts, &mut state.text, &[])?;
    window.caption("title_txt", texts.get(&format!("talentpromo.{track}.title")).unwrap_or_default());
    autosize(&mut window, ui, &mut state.text);
    window.anchored = true;
    Some(window)
}

impl TalentPromo {
    fn refresh(&mut self, state: &mut State, track: &str) {
        if self.level >= self.max_level {
            state.extensions.detach(Extension::TalentPromo);
            self.window = None;
        } else if self.window.is_none() {
            self.window = window(state, track);
        }
    }
}

impl Module<Client> for TalentPromo {
    fn packet(&mut self, ctx: &mut Ctx, name: &str, r: &mut Reader) {
        let Some(track) = promoted(ctx.state) else { return };
        match name {
            "TalentTrackLevel" => {
                if let Some(level) = TalentTrackLevel::parse(r).ok().filter(|level| level.track == track) {
                    (self.level, self.max_level) = (level.level, level.max_level);
                    self.refresh(ctx.state, &track);
                }
            }
            "TalentLevelUp" => {
                if let Some(up) = TalentLevelUp::parse(r).ok().filter(|up| up.track == track) {
                    self.level = up.level;
                    self.refresh(ctx.state, &track);
                }
            }
            _ => ctx.post(&GetTalentTrackLevel(track)),
        }
    }

    fn event(&mut self, ctx: &mut Ctx, event: &Event) {
        let Some(window) = self.window.as_mut() else { return };
        match *event {
            Event::Hover { x, y } => {
                let over = window.accepts(&ctx.state.ui, x as i32, y as i32);
                if std::mem::replace(&mut self.pointed, over) != over
                    && let Some(background) = window.root.find_tag_mut(BACKGROUND_TAG)
                {
                    background.color = Some(if over { LIGHT } else { DARK });
                }
            }
            Event::Click { x, y } if window.accepts(&ctx.state.ui, x as i32, y as i32) => {
                if let Some(track) = promoted(ctx.state) {
                    talents::open_track(ctx, &track, "talentpromo");
                }
            }
            _ => {}
        }
    }

    fn draw(&mut self, ctx: &mut Ctx, frame: &mut Frame) {
        let state = &mut *ctx.state;
        let (Some(window), Some(boot)) = (self.window.as_mut(), state.boot.as_ref()) else { return };
        state.extensions.attach_at(Extension::TalentPromo, window.root.rect.h, SLOT);
        let Some(top) = state.extensions.top(Extension::TalentPromo) else { return };
        window.origin = (Extensions::left(state.screen.width), top);
        WindowPainter::new(&boot.content.ui, &mut state.assets, &mut state.text, &mut frame.overlay).window(window, &mut state.ui);
    }
}
