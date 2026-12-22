mod arrow;

use framework::{Manifest, Module, ModuleDef};
use proto::wire::Reader;
use render::Quad;
use ui::skin::Rect;

use self::arrow::{Arrow, Facing};
use crate::host::{Client, Ctx, Frame, State, ToolbarIcon};

const ARROW: &str = "common_green_arrow_vertical";
const CREDITS: &str = "credit_count";
const POINTED: [ToolbarIcon; 4] = [ToolbarIcon::Navigator, ToolbarIcon::MeMenu, ToolbarIcon::Inventory, ToolbarIcon::Catalogue];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Target {
    Icon(ToolbarIcon),
    Credits,
    Chat,
}

impl Target {
    fn named(key: &str) -> Option<Self> {
        if key == CREDITS {
            return Some(Self::Credits);
        }
        ToolbarIcon::from_region(key).filter(|icon| POINTED.contains(icon)).map(Self::Icon)
    }

    fn rect(self, state: &State) -> Option<Rect> {
        match self {
            Self::Icon(icon) => state.hud.icons[icon.index()],
            Self::Credits => state.hud.credits,
            Self::Chat => state.hud.chat_reminder,
        }
    }
}

#[derive(Debug, Clone, Copy)]
struct Hint {
    target: Target,
    arrow: Arrow,
}

#[derive(Default)]
pub struct Hints {
    hint: Option<Hint>,
    elapsed: f32,
}

impl ModuleDef<Client> for Hints {
    const MANIFEST: Manifest = Manifest::new("client_hints")
        .describe("Green arrow the server points at an icon of the interface")
        .autoload(44)
        .packets(&["ElementPointer"])
        .layer(238);
}

impl Hints {
    fn point(&mut self, state: &State, key: &str) {
        if key.is_empty() {
            self.hint = None;
            return;
        }
        let Some(target) = Target::named(key).filter(|target| target.rect(state).is_some()) else { return };
        if self.hint.is_none_or(|hint| hint.target != target) {
            self.hint = Some(Hint { target, arrow: Arrow::default() });
        }
    }

    fn follow_chat(&mut self, state: &State) {
        let pointed = self.hint.is_some_and(|hint| hint.target == Target::Chat);
        match (state.hud.chat_reminder.is_some(), pointed) {
            (true, false) => self.hint = Some(Hint { target: Target::Chat, arrow: Arrow::default() }),
            (false, true) => self.hint = None,
            _ => {}
        }
    }
}

impl Module<Client> for Hints {
    fn packet(&mut self, ctx: &mut Ctx, name: &str, r: &mut Reader) {
        match r.string() {
            Ok(key) => self.point(ctx.state, &key),
            Err(error) => log::warn!("{name}: {error}"),
        }
    }

    fn update(&mut self, ctx: &mut Ctx, dt: f32) {
        self.elapsed = dt;
        self.follow_chat(ctx.state);
    }

    fn draw(&mut self, ctx: &mut Ctx, frame: &mut Frame) {
        let Some(hint) = self.hint.as_mut() else { return };
        let now_ms = ctx.time() * 1000.0;
        let state = &mut *ctx.state;
        let (Some(target), Some(boot)) = (hint.target.rect(state), state.boot.as_ref()) else { return };
        let Some(tex) = state.assets.image(ARROW, || boot.content.ui.url(ARROW)) else { return };
        let (width, height) = (tex.w as f32, tex.h as f32);
        let placed = hint.arrow.update(target, (width, height), state.screen.height as f32, now_ms, self.elapsed);
        let mut quad = Quad::sprite(tex, placed.x.round(), placed.y.round(), false);
        if placed.facing == Facing::Up {
            quad.origin[1] += height;
            quad.axis_y[1] = -height;
        }
        let start = frame.overlay.quads.len();
        frame.overlay.quads.push(quad);
        state.ui.float(start..frame.overlay.quads.len());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_registered_elements_are_pointed_at() {
        assert_eq!(Target::named("NAVIGATOR"), Some(Target::Icon(ToolbarIcon::Navigator)));
        assert_eq!(Target::named("credit_count"), Some(Target::Credits));
        assert_eq!(Target::named("CAMERA"), None);
        assert_eq!(Target::named("unknown"), None);
    }
}
