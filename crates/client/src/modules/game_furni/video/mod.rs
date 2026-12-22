pub(super) mod screens;
mod views;

use framework::{Manifest, Module, ModuleDef};
use ui::window::Window;

use super::dialog::Dialog;
use super::widget::FurniWidget;
use crate::host::{Client, Ctx, Event, Frame, State};
use crate::windows::WindowPainter;
use crate::windows::dialog::named;

const NAME: &str = "game_furni_video";
const VIDEO_ID: &str = "videoId";
const NO_VIDEO_ID: &str = "No configured video id";
const BACKGROUND_MARGIN: i32 = 20;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Player {
    Youtube,
    Vimeo,
}

impl Player {
    fn of(widget: FurniWidget) -> Option<Self> {
        match widget {
            FurniWidget::Youtube => Some(Self::Youtube),
            FurniWidget::Vimeo => Some(Self::Vimeo),
            _ => None,
        }
    }

    fn view(self) -> &'static str {
        match self {
            Self::Youtube => "video_viewer",
            Self::Vimeo => "vimeo_viewer",
        }
    }

    fn title(self) -> &'static str {
        match self {
            Self::Youtube => "YouTube Display",
            Self::Vimeo => "Vimeo Display",
        }
    }
}

fn vimeo_id(data: Option<&str>) -> String {
    data.and_then(|id| id.trim().parse::<f64>().ok())
        .filter(|id| id.is_finite() && *id > 0.0)
        .map_or_else(|| NO_VIDEO_ID.into(), |id| id.to_string())
}

struct Open {
    furni_id: i32,
    player: Player,
    dialog: Dialog,
}

#[derive(Default)]
pub struct VideoDisplays {
    open: Vec<Open>,
}

impl ModuleDef<Client> for VideoDisplays {
    const MANIFEST: Manifest =
        Manifest::new(NAME).views(views::VIEWS).describe("Windows of the video furni").deps(&["game_furni"]).layer(95);
}

fn build(state: &mut State, player: Player, detail: &str) -> Option<Window> {
    let mut root = state.instantiate(player.view())?;
    root.set_caption(player.title());
    let width = root.rect.w;
    let mut window = Window::new(root);
    window.show("video_wrapper", false);
    if let Some(playlists) = window.node_mut("playlists").and_then(|list| list.find_tag_mut("_ITEMLIST")) {
        playlists.children.clear();
    }
    window.caption("no_videos_label", format!("{} playback is not supported in this client yet.\n{detail}", player.title()));
    window.enable("playlist_prev", false);
    window.enable("playlist_next", false);
    if player == Player::Youtube {
        window.show("right_pane", false);
        if let Some(background) = window.node_mut("video_background") {
            let height = background.rect.h;
            background.resize(width - BACKGROUND_MARGIN, height);
        }
    }
    window.caption("video_id", detail);
    window.enable("video_id", false);
    Some(window)
}

impl VideoDisplays {
    fn show(&mut self, state: &mut State, furni_id: i32, player: Player) {
        let Some(furni) = state.furni.floor.get(&furni_id) else { return };
        let detail = match player {
            Player::Youtube => format!("Furniture id: {furni_id}"),
            Player::Vimeo => vimeo_id(furni.object.data.values.get(VIDEO_ID)),
        };
        let Some(window) = build(state, player, &detail) else { return };
        self.open.retain(|open| open.player != player);
        self.open.push(Open { furni_id, player, dialog: Dialog::centered(window, state) });
    }
}

impl Module<Client> for VideoDisplays {
    fn event(&mut self, ctx: &mut Ctx, event: &Event) {
        match *event {
            Event::FurniWidget { furni_id, widget } => {
                if let Some(player) = Player::of(widget) {
                    self.show(ctx.state, furni_id, player);
                }
            }
            Event::RoomEntered { .. } | Event::RoomLeft => self.open.clear(),
            _ => self
                .open
                .retain_mut(|open| !open.dialog.clicked(&ctx.state.ui, event).is_some_and(|path| named(&path, "header_button_close"))),
        }
    }

    fn update(&mut self, ctx: &mut Ctx, _dt: f32) {
        self.open.retain(|open| ctx.state.furni.floor.contains_key(&open.furni_id));
    }

    fn draw(&mut self, ctx: &mut Ctx, frame: &mut Frame) {
        let state = &mut *ctx.state;
        let Some(boot) = state.boot.as_ref() else { return };
        for open in &mut self.open {
            WindowPainter::new(&boot.content.ui, &mut state.assets, &mut state.text, &mut frame.overlay)
                .window(&mut open.dialog.window, &mut state.ui);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_positive_numbers_are_video_ids() {
        assert_eq!(vimeo_id(Some("40036380")), "40036380");
        assert_eq!(
            (vimeo_id(Some("0")), vimeo_id(Some("clip")), vimeo_id(None)),
            (NO_VIDEO_ID.into(), NO_VIDEO_ID.into(), NO_VIDEO_ID.into())
        );
    }
}
