mod views;

use assets::gamedata::Variables;
use framework::{Manifest, Module, ModuleDef};
use proto::wire::Reader;
use ui::window::Window;

use super::dialog::Dialog;
use crate::content::UiContent;
use crate::engine::text::TextCache;
use crate::host::{Client, Ctx, Event, Frame, State};
use crate::windows::WindowPainter;
use crate::windows::dialog::named;
use crate::windows::html_texts::HtmlTexts;

const NAME: &str = "game_furni_requirements";
const COSTUME: i32 = 1;
const COSTUMES_PAGE: &str = "costumes";
const MIN_AUDIENCE: &str = "respect.talent.show.min.audience";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Missing {
    Costume,
    Stage,
    Audience,
}

impl Missing {
    fn from_code(code: i32) -> Option<Self> {
        match code {
            1 => Some(Self::Costume),
            4 => Some(Self::Stage),
            5 => Some(Self::Audience),
            _ => None,
        }
    }
}

struct Open {
    dialog: Dialog,
    html: HtmlTexts,
}

#[derive(Default)]
pub struct MissingRequirements {
    open: Option<Open>,
}

impl ModuleDef<Client> for MissingRequirements {
    const MANIFEST: Manifest = Manifest::new(NAME)
        .views(views::VIEWS)
        .describe("Notices about the costume, stage or audience that an action needs")
        .deps(&["game_furni"])
        .packets(&["CustomUserNotification"])
        .layer(98);
}

fn costume_notice(ui: &UiContent, texts: &Variables, cache: &mut TextCache) -> (Window, HtmlTexts) {
    let mut window = Window::new(ui.furni_dialogs.requirements.costume.root.clone());
    let mut html = HtmlTexts::default();
    let body = texts.get("costumehopper.costumerequired.bodytext").unwrap_or_default();
    html.set(&mut window, ui, cache, "bodytext", &body);
    (window, html)
}

fn respect_notice(ui: &UiContent, texts: &Variables, variables: &Variables, missing: &str) -> Window {
    let mut window = Window::new(ui.furni_dialogs.requirements.respect.root.clone());
    let mut body = texts.get(&format!("respect.giving.failed.no.{missing}")).unwrap_or_default();
    if let Some(audience) = variables.get(MIN_AUDIENCE) {
        body = body.replacen("%users%", &audience, 1);
    }
    window.caption("body_txt", body);
    if let Some(image) = window.node_mut("respectFailedNotificationBitmap") {
        image.vars.insert("asset_uri".into(), format!("${{image.library.url}}notifications/habbo_talent_show_{missing}.png").into());
    }
    window
}

fn owns_costume(state: &State) -> bool {
    state.avatar_effects.effects().iter().any(|effect| effect.sub_kind == COSTUME)
}

impl MissingRequirements {
    fn show(&mut self, ctx: &mut Ctx, missing: Missing) {
        if self.open.is_some() {
            return;
        }
        let Some(boot) = ctx.state.boot.clone() else { return };
        let (ui, texts) = (&boot.content.ui, &boot.gamedata.texts);
        let (window, html) = match missing {
            Missing::Costume => costume_notice(ui, texts, &mut ctx.state.text),
            Missing::Stage => (respect_notice(ui, texts, &boot.gamedata.variables, "stage"), HtmlTexts::default()),
            Missing::Audience => (respect_notice(ui, texts, &boot.gamedata.variables, "audience"), HtmlTexts::default()),
        };
        self.open = Some(Open { dialog: Dialog::centered(window, ctx.state), html });
    }
}

impl Module<Client> for MissingRequirements {
    fn packet(&mut self, ctx: &mut Ctx, _: &str, r: &mut Reader) {
        if let Some(missing) = r.int().ok().and_then(Missing::from_code) {
            self.show(ctx, missing);
        }
    }

    fn event(&mut self, ctx: &mut Ctx, event: &Event) {
        if let Event::RoomEntered { .. } | Event::RoomLeft = event {
            self.open = None;
        }
        let Some(path) = self.open.as_mut().and_then(|open| open.dialog.clicked(&ctx.state.ui, event)) else { return };
        if named(&path, "buy_costumes") {
            let editor = owns_costume(ctx.state);
            ctx.emit(if editor { Event::OpenAvatarEffects } else { Event::OpenCatalogPage(COSTUMES_PAGE.into()) });
            self.open = None;
        } else if named(&path, "close") || named(&path, "header_button_close") {
            self.open = None;
        }
    }

    fn draw(&mut self, ctx: &mut Ctx, frame: &mut Frame) {
        let state = &mut *ctx.state;
        let (Some(open), Some(boot)) = (self.open.as_mut(), state.boot.as_ref()) else { return };
        let texts = open.html.quads(&open.dialog.window, &mut state.text);
        WindowPainter::new(&boot.content.ui, &mut state.assets, &mut state.text, &mut frame.overlay)
            .with_content(texts)
            .window(&mut open.dialog.window, &mut state.ui);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_club_codes_belong_to_another_notice() {
        assert_eq!(
            [1, 2, 3, 4, 5, 6].map(Missing::from_code),
            [Some(Missing::Costume), None, None, Some(Missing::Stage), Some(Missing::Audience), None]
        );
    }
}
