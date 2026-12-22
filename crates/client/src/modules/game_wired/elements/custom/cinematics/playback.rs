use super::super::{Def, Logic, Request, checked, named_number, number_value, p, set_checked, set_number};
use super::{duration, option, vertical, zoom_input};
use crate::modules::game_wired::form::{Block, Checks, Control, ControlId, Form, Text, section};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EndCinematic {
    duration: ControlId,
    stop_effects: ControlId,
}

impl Logic for EndCinematic {
    fn build(form: &mut Form) -> Self {
        let (duration, duration_row) = named_number(form, duration(800, 0, 20_000), "wiredfurni.params.cinematic.zoom_back_duration");
        let stop_effects = option(form, "cinematic.stop_effects");
        form.blocks.push(section(p("cinematic.camera"), vertical(vec![duration_row, Block::Control(stop_effects)])));
        Self { duration, stop_effects }
    }

    fn edit_start(&mut self, def: &Def, form: &mut Form) {
        set_number(form, self.duration, def.int(0));
        set_checked(form, self.stop_effects, 0, def.flag(1));
    }

    fn int_params(&self, form: &Form) -> Vec<i32> {
        vec![number_value(form, self.duration), i32::from(checked(form, self.stop_effects, 0))]
    }
}

const ALLOW_WALKING: i32 = 0;
const KEEP_SPEECH: i32 = 1;
const ALLOW_ZOOM: i32 = 2;
const FURNI_INTERACTION: i32 = 3;
const ALLOW_SKIP: i32 = 4;
const CLICK_USERS: i32 = 5;
const CLICK_FURNI: i32 = 6;
const PERMISSION_PARAMS: [(i32, usize); 7] =
    [(ALLOW_WALKING, 0), (KEEP_SPEECH, 7), (ALLOW_ZOOM, 2), (FURNI_INTERACTION, 5), (ALLOW_SKIP, 6), (CLICK_USERS, 8), (CLICK_FURNI, 9)];

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StartCinematic {
    permissions: ControlId,
    allow_chat: ControlId,
    zoom: ControlId,
    duration: ControlId,
}

impl Logic for StartCinematic {
    fn build(form: &mut Form) -> Self {
        let allow_chat = option(form, "cinematic.allow_chat");
        let info = Text::multiline(p("cinematic.allow_skip.info")).colored(form.metrics().soft_text_color);
        let permissions = Checks::new(vec![
            (ALLOW_SKIP, p("cinematic.allow_skip")),
            (ALLOW_WALKING, p("cinematic.allow_walking")),
            (KEEP_SPEECH, p("cinematic.keep_room_speech_visible")),
            (ALLOW_ZOOM, p("cinematic.allow_zoom")),
            (CLICK_USERS, p("cinematic.allow_clicking_users")),
            (CLICK_FURNI, p("cinematic.allow_clicking_furni")),
            (FURNI_INTERACTION, p("cinematic.allow_furniture_interaction")),
        ])
        .with_under(ALLOW_SKIP, Block::Text(info))
        .with_under(KEEP_SPEECH, Block::Control(allow_chat));
        let permissions = form.add(Control::Checks(permissions));
        let (zoom, zoom_row) = named_number(form, zoom_input(), "wiredfurni.params.cinematic.initial_zoom");
        let (duration, duration_row) = named_number(form, duration(800, 0, 20_000), "wiredfurni.params.cinematic.zoom_duration");
        form.blocks.extend([
            section(p("cinematic.permissions"), Block::Control(permissions)),
            section(p("cinematic.camera"), vertical(vec![zoom_row, duration_row])),
        ]);
        Self { permissions, allow_chat, zoom, duration }
    }

    fn edit_start(&mut self, def: &Def, form: &mut Form) {
        for (option, param) in PERMISSION_PARAMS {
            set_checked(form, self.permissions, option, def.flag(param));
        }
        set_checked(form, self.allow_chat, 0, def.flag(7) && def.flag(1));
        set_number(form, self.zoom, def.int(3));
        set_number(form, self.duration, def.int(4));
    }

    fn int_params(&self, form: &Form) -> Vec<i32> {
        let mut params = vec![0; 10];
        for (option, param) in PERMISSION_PARAMS {
            params[param] = i32::from(checked(form, self.permissions, option));
        }
        params[1] = i32::from(checked(form, self.permissions, KEEP_SPEECH) && checked(form, self.allow_chat, 0));
        params[3] = number_value(form, self.zoom);
        params[4] = number_value(form, self.duration);
        params
    }

    fn changed(&mut self, form: &mut Form, control: ControlId) -> Request {
        if control == self.permissions && !checked(form, self.permissions, KEEP_SPEECH) {
            set_checked(form, self.allow_chat, 0, false);
        }
        Request::None
    }
}
