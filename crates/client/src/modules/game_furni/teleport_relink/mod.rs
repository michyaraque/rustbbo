pub mod teleports;
mod views;

use framework::{Manifest, Module, ModuleDef};
use proto::messages::{RelinkTeleport, TeleportRelinkResult};
use proto::wire::Reader;

use self::teleports::{Teleport, is_relinkable, others};
use super::dialog::Dialog;
use super::widget::FurniWidget;
use crate::engine::pick::Target;
use crate::host::{Alert, AlertKind, Client, Ctx, Event, Frame, State};
use crate::windows::WindowPainter;
use crate::windows::dropdown::{DropPopup, populate};

const NAME: &str = "game_furni_teleport_relink";
const VIEW: &str = "teleport_relink";
const TARGETS: &str = "teleport_relink_target";
const LABEL: &str = "teleport_relink_label";
const CONFIRM: &str = "teleport_relink_confirm";
const CANCEL: &str = "teleport_relink_cancel";
const RELINK: &str = "teleport.relink";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Click {
    Close,
    Confirm,
    Targets,
}

fn classify(path: &[String]) -> Option<Click> {
    path.iter().rev().find_map(|name| match name.as_str() {
        "header_button_close" | CANCEL => Some(Click::Close),
        CONFIRM => Some(Click::Confirm),
        TARGETS => Some(Click::Targets),
        _ => None,
    })
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Stage {
    Choosing,
    Waiting,
}

struct Open {
    source_id: i32,
    targets: Vec<Teleport>,
    dialog: Dialog,
    popup: Option<DropPopup>,
    stage: Stage,
}

#[derive(Default)]
pub struct TeleportRelinks {
    open: Option<Open>,
}

impl ModuleDef<Client> for TeleportRelinks {
    const MANIFEST: Manifest = Manifest::new(NAME)
        .views(views::VIEWS)
        .describe("Linking of a teleport with another one of the room")
        .deps(&["game_furni"])
        .packets(&["TeleportRelinkResult"])
        .layer(97);
}

fn text(state: &State, key: &str, default: &str) -> String {
    state.boot.as_ref().and_then(|boot| boot.gamedata.texts.get(key)).unwrap_or_else(|| default.into())
}

fn report(ctx: &mut Ctx, result: TeleportRelinkResult) {
    let title = text(ctx.state, RELINK, "Relink teleport");
    let summary = match result {
        TeleportRelinkResult::Linked => text(ctx.state, "teleport.relink.success", "Teleports linked."),
        TeleportRelinkResult::Failed => text(ctx.state, "teleport.relink.failure", "The teleports could not be linked."),
    };
    ctx.emit(Event::Alert(Alert { kind: AlertKind::Alert, title, summary }));
}

impl Open {
    fn new(state: &mut State, source_id: i32) -> Option<Self> {
        let targets = others(state, source_id);
        let mut dialog = Dialog::from_view(state, VIEW)?;
        let window = &mut dialog.window;
        window.root.set_caption(&text(state, RELINK, "Relink teleport"));
        let label = if targets.is_empty() {
            text(state, "teleport.relink.none", "No other eligible teleports in this room.")
        } else {
            text(state, "teleport.relink.select", "Choose another teleport in this room.")
        };
        window.caption(LABEL, label);
        let first = text(state, "teleport.relink.select.target", "Select teleport");
        let items = std::iter::once(first).chain(targets.iter().map(|teleport| teleport.label.clone())).collect();
        populate(window, TARGETS, items, 0);
        window.enable(TARGETS, !targets.is_empty());
        if let Some(button) = window.node_mut(CONFIRM) {
            button.set_caption(&text(state, RELINK, "Relink"));
        }
        window.enable(CONFIRM, false);
        dialog.fit(state);
        Some(Self { source_id, targets, dialog, popup: None, stage: Stage::Choosing })
    }

    fn choose(&mut self, index: usize) {
        if let Some(menu) = self.dialog.window.node_mut(TARGETS) {
            ui::dropmenu::select(menu, index);
        }
        self.dialog.window.enable(CONFIRM, index > 0);
    }

    fn chosen(&self) -> Option<i32> {
        let index = ui::dropmenu::selection(self.dialog.window.root.find(TARGETS)?)?;
        self.targets.get(index.checked_sub(1)?).map(|teleport| teleport.id)
    }

    fn pick(&mut self, event: &Event) -> bool {
        let Some(popup) = self.popup.as_mut() else { return false };
        match *event {
            Event::Hover { x, y } => {
                popup.window.hover(x as i32, y as i32, false);
                false
            }
            Event::Click { x, y } => {
                let (x, y) = (x as i32, y as i32);
                let (picked, inside) = (popup.picked(x, y), popup.window.contains(x, y));
                self.popup = None;
                if let Some(index) = picked {
                    self.choose(index);
                }
                inside
            }
            _ => false,
        }
    }

    fn open_targets(&mut self, state: &mut State) {
        if self.targets.is_empty() {
            return;
        }
        if let Some(boot) = state.boot.as_ref() {
            self.popup = DropPopup::open(&boot.content.ui, &mut state.text, &self.dialog.window, TARGETS, state.ui.desktop);
        }
    }
}

impl TeleportRelinks {
    fn show(&mut self, state: &mut State, furni_id: i32) {
        if self.open.is_none() && is_relinkable(state, furni_id) {
            self.open = Open::new(state, furni_id);
        }
    }

    fn submit(&mut self, ctx: &mut Ctx) {
        let Some(open) = self.open.as_mut() else { return };
        let Some(target_id) = open.chosen() else { return };
        if !is_relinkable(ctx.state, open.source_id) || !is_relinkable(ctx.state, target_id) {
            self.open = None;
            return report(ctx, TeleportRelinkResult::Failed);
        }
        ctx.post(&RelinkTeleport { source_id: open.source_id, target_id });
        open.stage = Stage::Waiting;
        for part in [CONFIRM, TARGETS] {
            open.dialog.window.enable(part, false);
        }
    }
}

impl Module<Client> for TeleportRelinks {
    fn packet(&mut self, ctx: &mut Ctx, name: &str, r: &mut Reader) {
        if self.open.as_ref().is_none_or(|open| open.stage != Stage::Waiting) {
            return;
        }
        match TeleportRelinkResult::parse(r) {
            Ok(result) => {
                self.open = None;
                report(ctx, result);
            }
            Err(e) => log::warn!("{name}: {e}"),
        }
    }

    fn event(&mut self, ctx: &mut Ctx, event: &Event) {
        match *event {
            Event::FurniWidget { furni_id, widget: FurniWidget::TeleportRelink } => return self.show(ctx.state, furni_id),
            Event::RoomEntered { .. } | Event::RoomLeft => return self.open = None,
            _ => {}
        }
        let Some(open) = self.open.as_mut() else { return };
        if open.pick(event) {
            return;
        }
        let clicked = open.dialog.clicked(&ctx.state.ui, event);
        if open.stage == Stage::Waiting {
            return;
        }
        if let Event::Selected(Some(Target::Furni(id))) = *event
            && let Some(index) = open.targets.iter().position(|teleport| teleport.id == id)
        {
            open.choose(index + 1);
        }
        match clicked.and_then(|path| classify(&path)) {
            Some(Click::Close) => self.open = None,
            Some(Click::Confirm) => self.submit(ctx),
            Some(Click::Targets) => open.open_targets(ctx.state),
            None => {}
        }
    }

    fn draw(&mut self, ctx: &mut Ctx, frame: &mut Frame) {
        let state = &mut *ctx.state;
        let (Some(open), Some(boot)) = (self.open.as_mut(), state.boot.as_ref()) else { return };
        let mut painter = WindowPainter::new(&boot.content.ui, &mut state.assets, &mut state.text, &mut frame.overlay);
        painter.window(&mut open.dialog.window, &mut state.ui);
        if let Some(popup) = open.popup.as_mut() {
            painter.window(&mut popup.window, &mut state.ui);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn clicks_resolve_to_the_parts_of_the_dialog() {
        let path = |names: &[&str]| names.iter().map(ToString::to_string).collect::<Vec<_>>();
        assert_eq!(classify(&path(&["teleport_relink", "", CONFIRM])), Some(Click::Confirm));
        assert_eq!(classify(&path(&["teleport_relink", "", TARGETS])), Some(Click::Targets));
        assert_eq!(classify(&path(&["teleport_relink", "", CANCEL])), Some(Click::Close));
        assert_eq!(classify(&path(&["teleport_relink"])), None);
    }
}
