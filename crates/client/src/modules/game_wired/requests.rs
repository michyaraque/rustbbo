use proto::messages::UnitKind;
use ui::layout::localize;
use ui::window::Window;

use super::elements::custom::{Captured, Request};
use super::form::{Control, ControlId};
use super::{ConfirmDialog, Wired, alert, toast};
use crate::host::{Ctx, Event};
use crate::modules::game_sound::SoundRequest;

const DESCRIPTION: &str = "DESCRIPTION";

impl Wired {
    pub(super) fn serve_requests(&mut self, ctx: &mut Ctx) {
        for request in std::mem::take(&mut self.requests) {
            match request {
                Request::None => {}
                Request::Link(link) => ctx.emit(Event::ClientLink(link.into())),
                Request::Confirm { title, body, undo } => self.ask_undo(ctx, title, body, undo),
                Request::Alert { title, body } => {
                    let boot = ctx.state.boot.clone();
                    let text = |key: &str| boot.as_ref().and_then(|b| b.gamedata.texts.get(key)).unwrap_or_else(|| key.to_string());
                    alert(ctx, text(title), text(body));
                }
                Request::SynchronizeSharedAddons => {
                    if let Some(id) = self.editor.as_ref().map(|e| e.def.id) {
                        ctx.send("SynchronizeSharedAddons", |w| {
                            w.int(id);
                        });
                    }
                }
                Request::InsertText { area, text } => self.insert_message(ctx, area, &text),
                Request::GenerateApiKey { read } => {
                    if let Some(id) = self.editor.as_ref().map(|e| e.def.id) {
                        ctx.send("WiredGenerateWebApiKey", |w| {
                            w.int(id).bool(read);
                        });
                    }
                }
                Request::Copy { text, notice } => {
                    ctx.state.clipboard = Some(text);
                    toast(ctx, notice);
                }
                Request::Area(request) => self.serve_area(ctx, request),
                Request::PreferNeighborhood(size) => {
                    if let Some(editor) = self.editor.as_ref() {
                        self.neighborhood_sizes.insert(editor.spec.code, size);
                    }
                }
                Request::PreviewSample(sample) => ctx.emit(Event::Sound(SoundRequest::PreviewSample(sample))),
                Request::StopSamplePreview => ctx.emit(Event::Sound(SoundRequest::StopSamplePreview)),
                Request::RememberVariable(id) => {
                    if let Some(picker) = self.editor.as_mut().and_then(|e| e.form.variable_mut(id)) {
                        picker.finalize(&mut ctx.state.wired_variable_history);
                    }
                }
                Request::CaptureHandItem => {
                    let me = ctx.state.me.as_ref().map(|m| m.id);
                    let carry = ctx
                        .state
                        .units
                        .map
                        .values()
                        .find(|u| Some(u.info.web_id) == me && u.info.kind == UnitKind::User)
                        .and_then(|u| u.carry)
                        .map_or(0, |c| c.item as i32);
                    self.capture(Captured::HandItem(carry));
                }
                Request::CaptureFigure => {
                    if let Some(figure) = ctx.state.me.as_ref().map(|m| m.figure.clone()) {
                        self.capture(Captured::Figure(figure));
                    }
                }
            }
        }
    }

    pub(super) fn capture(&mut self, value: Captured) {
        if let Some(editor) = self.editor.as_mut() {
            editor.element.captured(&mut editor.form, value);
            self.dirty = true;
        }
    }

    fn ask_undo(&mut self, ctx: &mut Ctx, title: &str, body: &str, undo: (ControlId, i32)) {
        let Some(boot) = ctx.state.boot.clone() else { return };
        let texts = &boot.gamedata.texts;
        let mut root = boot.content.ui.confirm.root.clone();
        root.set_caption(&localize(title, |k| texts.get(k)));
        if let Some(summary) = root.find_tag_mut(DESCRIPTION) {
            summary.caption = localize(body, |k| texts.get(k));
        }
        let mut window = Window::new(root);
        window.arrange();
        self.confirm = Some(ConfirmDialog { window, placed: false, undo: Some(undo) });
    }

    pub(super) fn uncheck(&mut self, id: ControlId, option: i32) {
        let Some(editor) = self.editor.as_mut() else { return };
        if let Some(Control::Checks(c)) = editor.form.control_mut(id) {
            c.set(option, false);
        }
        self.dirty = true;
    }
}
