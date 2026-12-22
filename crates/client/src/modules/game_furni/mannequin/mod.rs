mod name;
mod outfit;
mod preview;
mod view;
mod views;

use avatar::figure::{SetGender, parse_figure};
use framework::{Manifest, Module, ModuleDef};
use proto::messages::{SetMannequinFigure, SetMannequinName};
use room::furni::mannequin::{FIGURE_KEY, GENDER_KEY, NAME_KEY};

use self::name::NameState;
use self::outfit::CLOTHING;
use self::preview::Preview;
use self::view::{Click, Content, NAME_FIELD, PREVIEW, Shown, Viewer};
use super::actions;
use super::dialog::Dialog;
use super::field::{Field, FieldChange};
use super::widget::FurniWidget;
use crate::host::{Boot, Client, Ctx, Event, Frame, Me, State};
use crate::session::club::open_center;
use crate::windows::WindowPainter;

const NAME: &str = "game_furni_mannequin";

struct Open {
    furni_id: i32,
    figure: String,
    gender: String,
    club_level: i32,
    saved_name: String,
    name_state: NameState,
    field: Field,
    dialog: Dialog,
    preview: Preview,
}

#[derive(Default)]
pub struct Mannequins {
    open: Option<Open>,
}

impl ModuleDef<Client> for Mannequins {
    const MANIFEST: Manifest = Manifest::new(NAME)
        .views(views::VIEWS)
        .describe("Mannequin window to wear, name and restyle its outfit")
        .deps(&["game_furni"])
        .layer(92);
}

fn same_gender(me: &Me, gender: &str) -> bool {
    me.gender.eq_ignore_ascii_case(gender)
}

impl Open {
    fn is_shown(&self) -> bool {
        self.dialog.window.visible
    }

    fn close(&mut self, state: &mut State) {
        self.field.leave(state);
        self.dialog.window.visible = false;
    }

    fn set_name_state(&mut self, state: &mut State, name_state: NameState, text: Option<String>) {
        self.name_state = name_state;
        view::show_name_state(&mut self.dialog.window, name_state);
        if let Some(text) = text {
            self.field.set(&mut self.dialog.window, state, text);
        }
    }

    fn show_saved_name(&mut self, state: &mut State, boot: &Boot) {
        let name_state = NameState::of_saved(&self.saved_name);
        let text = if name_state == NameState::Hint { view::hint(&boot.gamedata.texts) } else { self.saved_name.clone() };
        self.set_name_state(state, name_state, Some(text));
    }

    fn show(&mut self, state: &mut State, content: Content) {
        let (Some(boot), Some(me)) = (state.boot.clone(), state.me.clone()) else { return };
        let outfit = parse_figure(&self.figure);
        let (figure, club_level) = match content {
            Content::ControllerMain | Content::WrongGender => (outfit::on_mannequin(outfit), self.club_level),
            Content::ControllerSave => {
                let figure = outfit::on_mannequin(parse_figure(&me.figure));
                let level = boot.content.avatar.figure.club_level(&figure, SetGender::parse(&me.gender), &CLOTHING);
                (figure, level)
            }
            Content::PeerMain | Content::NoClub => (outfit::on_user(parse_figure(&me.figure), outfit), self.club_level),
        };
        self.preview.wear(figure);
        self.field.leave(state);
        let shown = Shown { content, club_level, saved_name: &self.saved_name };
        view::show_content(&mut self.dialog, &boot.content.ui.furni_dialogs.mannequin, &boot.gamedata.texts, &shown);
        self.show_saved_name(state, &boot);
        self.dialog.fit(state);
    }

    fn save_name(&mut self, ctx: &mut Ctx) {
        let Some(boot) = ctx.state.boot.clone() else { return };
        let name = name::typed_name(self.field.text(), &view::hint(&boot.gamedata.texts)).to_string();
        ctx.post(&SetMannequinName { furni_id: self.furni_id, name: name.clone() });
        self.saved_name.clone_from(&name);
        self.set_name_state(ctx.state, NameState::Saved, Some(name));
    }

    fn wear(&mut self, ctx: &mut Ctx) {
        let Some(me) = ctx.state.me.as_ref() else { return };
        if me.club_level < self.club_level {
            self.show(ctx.state, Content::NoClub);
        } else if !same_gender(me, &self.gender) {
            self.show(ctx.state, Content::WrongGender);
        } else {
            ctx.send("UseFurniture", |w| {
                w.int(self.furni_id).int(0);
            });
            self.close(ctx.state);
        }
    }

    fn click(&mut self, ctx: &mut Ctx, click: Click) {
        match click {
            Click::Close => self.close(ctx.state),
            Click::Save => {
                ctx.post(&SetMannequinFigure(self.furni_id));
                self.close(ctx.state);
            }
            Click::Wear => self.wear(ctx),
            Click::Configure => {
                self.save_name(ctx);
                self.show(ctx.state, Content::ControllerSave);
            }
            Click::Back => self.show(ctx.state, Content::ControllerMain),
            Click::GetClub => {
                ctx.emit(open_center());
                self.close(ctx.state);
            }
            Click::Name => {
                let cleared = (self.name_state == NameState::Hint).then(String::new);
                self.set_name_state(ctx.state, NameState::Writing, cleared);
                self.field.focus(ctx.state);
            }
        }
    }
}

impl Mannequins {
    fn open(&mut self, state: &mut State, furni_id: i32) {
        let (Some(boot), Some(me)) = (state.boot.clone(), state.me.clone()) else { return };
        let Some(furni) = state.furni.floor.get(&furni_id) else { return };
        let value = |key: &str| furni.object.data.values.get(key).unwrap_or_default().to_string();
        let (figure, gender, saved_name) = (value(FIGURE_KEY), value(GENDER_KEY), value(NAME_KEY));
        let parts = parse_figure(&figure);
        let club_level = boot.content.avatar.figure.club_level(&parts, SetGender::parse(&gender), &CLOTHING);
        let content = Content::first(Viewer {
            controls_room: actions::controls_room(state),
            same_gender: same_gender(&me, &gender),
            has_level: me.club_level >= club_level,
        });
        let (dialog, preview) = match self.open.take() {
            Some(open) => (open.dialog, open.preview),
            None => (Dialog::centered(view::frame(&boot.content.ui.furni_dialogs.mannequin), state), Preview::default()),
        };
        let open = self.open.insert(Open {
            furni_id,
            figure,
            gender,
            club_level,
            saved_name,
            name_state: NameState::Hint,
            field: Field::new(NAME, NAME_FIELD),
            dialog,
            preview,
        });
        open.dialog.window.visible = true;
        open.show(state, content);
    }
}

impl Module<Client> for Mannequins {
    fn event(&mut self, ctx: &mut Ctx, event: &Event) {
        match event {
            &Event::FurniWidget { furni_id, widget: FurniWidget::Mannequin } => return self.open(ctx.state, furni_id),
            Event::RoomEntered { .. } | Event::RoomLeft => {
                if let Some(open) = self.open.take() {
                    open.field.leave(ctx.state);
                }
                return;
            }
            _ => {}
        }
        let Some(open) = self.open.as_mut().filter(|open| open.is_shown()) else { return };
        if let Event::Submit { focus } = event
            && focus.is(NAME, NAME_FIELD)
        {
            open.field.sync(&mut open.dialog.window, ctx.state);
            return open.save_name(ctx);
        }
        if let Some(click) = open.dialog.clicked(&ctx.state.ui, event).and_then(|path| view::classify(&path)) {
            open.click(ctx, click);
        }
    }

    fn update(&mut self, ctx: &mut Ctx, _dt: f32) {
        let Some(open) = self.open.as_mut().filter(|open| open.is_shown()) else { return };
        if open.field.sync(&mut open.dialog.window, ctx.state) == FieldChange::Edited && open.name_state != NameState::Writing {
            open.set_name_state(ctx.state, NameState::Writing, None);
        }
    }

    fn draw(&mut self, ctx: &mut Ctx, frame: &mut Frame) {
        let state = &mut *ctx.state;
        let Some(open) = self.open.as_mut().filter(|open| open.is_shown()) else { return };
        open.preview.paint(state);
        let Some(boot) = state.boot.as_ref() else { return };
        WindowPainter::new(&boot.content.ui, &mut state.assets, &mut state.text, &mut frame.overlay)
            .with_bitmaps(&[(PREVIEW, open.preview.quads())])
            .window(&mut open.dialog.window, &mut state.ui);
    }
}
