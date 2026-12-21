use proto::messages::{SetChestNotificationPreferences, SetChestPreferences};

use super::data::{self, ChestKind, ChestStuff};
use crate::host::Ctx;
use crate::modules::game_wired::controls::TextInput;
use crate::modules::game_wired::form::{
    Block, Caption, Checks, Control, ControlId, Dropdown, DropdownOption, DropdownWidth, Form, List, Section, Text, collapsible, section,
};
use crate::modules::game_wired::form_window::{FormEvent, FormWindow};
use crate::modules::game_wired::layout::Scroll;
use crate::modules::game_wired::style::StyleKind;

const SETTINGS_WIDTH: i32 = 300;
const NOTIFICATIONS_WIDTH: i32 = 350;
const SETTINGS_MIN_HEIGHT: i32 = 420;
const NOTIFICATIONS_MIN_HEIGHT: i32 = 320;
const SCROLL_DIVISOR: f32 = 2.4;
const NAME_MAX: usize = 30;
const DESCRIPTION_MAX: usize = 200;
const DESCRIPTION_LINES: usize = 4;
const DESCRIPTION_HEIGHT: i32 = 64;
const SETTINGS_FIELD: &str = "settings";
const NOTIFICATIONS_FIELD: &str = "notifications";
const WIRED_ICON: &str = "${image.library.url}catalogue/icon_80.png";
const CHECKMARK: &str = "icon_checkmark_small";
const CAN_OPEN: i32 = 0;
const CAN_DONATE: i32 = 1;

fn key(name: &str) -> Caption {
    Caption::key(format!("wiredchests.{name}"))
}

fn checks(form: &mut Form, names: &[&str]) -> ControlId {
    form.add(Control::Checks(Checks::new(names.iter().enumerate().map(|(i, name)| (i as i32, key(name))).collect())))
}

fn dropdown(form: &mut Form, options: Vec<(i32, Caption)>) -> ControlId {
    let mut dropdown = Dropdown::new(DropdownWidth::Flexible);
    dropdown.reinit(options.into_iter().map(|(id, caption)| DropdownOption::new(id, caption)).collect(), 0);
    form.add(Control::Dropdown(dropdown))
}

fn keyed(title: Caption, child: Block, id: Option<ControlId>, splitter: bool) -> Block {
    match section(title, child) {
        Block::Section(s) => Block::Section(Section { key: id, splitter, ..s }),
        other => other,
    }
}

fn bordered(title: Caption, child: Block) -> Block {
    section(title, Block::Bordered(Box::new(child)))
}

fn sections(form: &Form, items: Vec<Block>) -> Block {
    Block::List(List::vertical(items).spaced(form.metrics().section_spacing))
}

fn scroll(ctx: &Ctx, min: i32) -> Scroll {
    Scroll { min, max: (ctx.state.screen.resolution().1 as f32 / SCROLL_DIVISOR) as i32 }
}

fn check(form: &Form, id: ControlId, option: i32) -> bool {
    form.checks(id).is_some_and(|c| c.get(option))
}

fn set_check(form: &mut Form, id: ControlId, option: i32, on: bool) {
    if let Some(c) = form.checks_mut(id) {
        c.set(option, on);
    }
}

fn selected(form: &Form, id: ControlId) -> i32 {
    form.dropdown(id).map_or(-1, |d| d.selected)
}

fn choose(form: &mut Form, id: ControlId, value: i32) {
    if let Some(d) = form.dropdown_mut(id) {
        d.selected = if d.options.iter().any(|o| o.id == value) { value } else { -1 };
    }
}

pub struct ChestSettings {
    pub window: FormWindow,
    chest_id: i32,
    access: ControlId,
    name: ControlId,
    description: ControlId,
    state: ControlId,
    preview: ControlId,
    amount: ControlId,
    upgrade: ControlId,
    checkmark: ControlId,
    wired_enabled: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SettingsEvent {
    Upgrade,
    Closed,
}

impl ChestSettings {
    pub fn new(ctx: &Ctx, owner: &'static str) -> Self {
        let mut form = Form::styled(StyleKind::Ubuntu);
        let access = checks(&mut form, &["settings.access.open", "settings.access.donate"]);
        let name = form.add(Control::Input(TextInput::new(NAME_MAX)));
        let mut area = TextInput::new(DESCRIPTION_MAX);
        area.area = Some(DESCRIPTION_HEIGHT);
        area.max_lines = DESCRIPTION_LINES;
        let description = form.add(Control::Input(area));
        let info = sections(
            &form,
            vec![
                keyed(key("settings.info.name"), Block::Control(name), None, false),
                section(key("settings.info.desc"), Block::Control(description)),
            ],
        );
        let options = |name: &str, count: i32| (0..count).map(|i| (i, key(&format!("settings.appearance.{name}.{i}")))).collect();
        let state = dropdown(&mut form, options("state", 4));
        let preview = dropdown(&mut form, options("preview", 8));
        let amount = dropdown(&mut form, (1..=4).map(|i| (i, Caption::Raw(i.to_string()))).collect());
        let note = Text { half: true, ..Text::multiline(key("settings.appearance.preview.note")) };
        let preview_block = Block::List(List::vertical(vec![Block::Control(preview), Block::Text(note)]));
        let appearance = sections(
            &form,
            vec![
                keyed(key("settings.appearance.state"), Block::Control(state), None, false),
                keyed(key("settings.appearance.preview"), preview_block, Some(preview), true),
                keyed(key("settings.appearance.preview_amount"), Block::Control(amount), Some(amount), true),
            ],
        );
        let content = List::row(vec![Block::Image(WIRED_ICON), Block::Text(Text::stretch(key("settings.wired.upgrade")))]);
        let upgrade = form.add(Control::Container(Box::new(Block::List(content))));
        let checkmark = form.add(Control::Anchor);
        let mark = Block::List(List::row(vec![Block::Image(CHECKMARK)]).keyed(checkmark));
        let wired = Block::List(List::row(vec![Block::Control(upgrade), mark]));
        form.blocks = vec![
            bordered(key("settings.access"), Block::Control(access)),
            bordered(key("settings.info"), info),
            bordered(key("settings.appearance"), appearance),
            bordered(key("settings.wired"), wired),
            Block::Footer { save_disabled: false },
        ];
        let window = FormWindow::new(form, (owner, SETTINGS_FIELD), SETTINGS_WIDTH, Some(scroll(ctx, SETTINGS_MIN_HEIGHT)));
        Self { window, chest_id: 0, access, name, description, state, preview, amount, upgrade, checkmark, wired_enabled: false }
    }

    fn set_wired(&mut self, on: bool) {
        self.wired_enabled = on;
        self.window.form.set_section_disabled(self.upgrade, on);
        self.window.form.set_visible(self.checkmark, on);
        self.window.refresh();
    }

    pub fn edit(&mut self, chest_id: i32, kind: ChestKind, chest_type: String, stuff: ChestStuff) {
        self.chest_id = chest_id;
        self.window.title = Caption::Params { key: "wiredchests.settings.title".into(), params: vec![("chest_type", chest_type)] };
        let furni = kind == ChestKind::Furni;
        let form = &mut self.window.form;
        form.set_visible(self.preview, furni);
        form.set_visible(self.amount, furni);
        set_check(form, self.access, CAN_OPEN, stuff.on(data::EVERYONE_CAN_OPEN));
        set_check(form, self.access, CAN_DONATE, stuff.on(data::EVERYONE_CAN_DONATE));
        if let Some(name) = form.input_mut(self.name) {
            name.set(stuff.text(data::NAME));
        }
        if let Some(description) = form.input_mut(self.description) {
            description.set_area(stuff.text(data::DESCRIPTION));
        }
        choose(form, self.state, stuff.number(data::STATE_MODE));
        if furni {
            choose(form, self.preview, stuff.number(data::PREVIEW_MODE));
            choose(form, self.amount, stuff.number(data::PREVIEW_AMOUNT));
            form.set_section_disabled(self.amount, stuff.number(data::PREVIEW_MODE) == 0);
        }
        self.set_wired(stuff.on(data::WIRED_ENABLED));
        self.window.show();
    }

    fn preferences(&self) -> SetChestPreferences {
        let form = &self.window.form;
        SetChestPreferences {
            chest_id: self.chest_id,
            name: form.input(self.name).map(|t| t.text.clone()).unwrap_or_default(),
            description: form.input(self.description).map(TextInput::area_text).unwrap_or_default(),
            everyone_can_open: check(form, self.access, CAN_OPEN),
            everyone_can_donate: check(form, self.access, CAN_DONATE),
            state_mode: selected(form, self.state),
            preview_mode: selected(form, self.preview),
            preview_amount: selected(form, self.amount),
            wired_enabled: self.wired_enabled,
        }
    }

    pub fn upgrade(&mut self, ctx: &mut Ctx) {
        self.set_wired(true);
        ctx.post(&self.preferences());
    }

    pub fn saved(&mut self, ctx: &mut Ctx, chest_id: i32) -> bool {
        let own = chest_id == self.chest_id && self.window.visible();
        if own {
            self.window.hide(ctx);
        }
        own
    }

    pub fn event(&mut self, ctx: &mut Ctx, event: FormEvent) -> Option<SettingsEvent> {
        match event {
            FormEvent::Closed => {
                self.window.hide(ctx);
                return Some(SettingsEvent::Closed);
            }
            FormEvent::Saved => ctx.post(&self.preferences()),
            FormEvent::Pressed(id) if id == self.upgrade => return Some(SettingsEvent::Upgrade),
            FormEvent::Changed(id) if id == self.preview => {
                let none = selected(&self.window.form, self.preview) == 0;
                self.window.form.set_section_disabled(self.amount, none);
                self.window.refresh();
            }
            FormEvent::Pressed(_) | FormEvent::Changed(_) => {}
        }
        None
    }
}

const GENERIC: [&str; 2] = ["notification_chest_full", "notification_donation"];
const WIRED: [&str; 3] = ["notification_someone_withdraws", "notification_chest_empty", "notification_wired_transaction"];

pub struct ChestNotifications {
    pub window: FormWindow,
    chest_id: i32,
    generic: ControlId,
    wired: ControlId,
    mode: ControlId,
}

impl ChestNotifications {
    pub fn new(ctx: &Ctx, owner: &'static str) -> Self {
        let mut form = Form::styled(StyleKind::Ubuntu);
        let info = Text::multiline(key("notification_settings.notification_info.desc")).colored(form.metrics().soft_text_color);
        let expand = form.add(Control::Expand(false));
        let info = collapsible(key("notification_settings.notification_info"), Block::Text(info), expand);
        let generic = checks(
            &mut form,
            &["notification_settings.enable_notifications.generic.0", "notification_settings.enable_notifications.generic.1"],
        );
        let wired = checks(
            &mut form,
            &[
                "notification_settings.enable_notifications.wired.0",
                "notification_settings.enable_notifications.wired.1",
                "notification_settings.enable_notifications.wired.2",
            ],
        );
        let enabled = sections(
            &form,
            vec![
                keyed(key("notification_settings.enable_notifications.generic"), Block::Control(generic), None, false),
                keyed(key("notification_settings.enable_notifications.wired"), Block::Control(wired), Some(wired), true),
            ],
        );
        let when = "notification_settings.notification_mode.when";
        let mode = dropdown(&mut form, (0..2).map(|i| (i, key(&format!("{when}.{i}")))).collect());
        form.blocks = vec![
            info,
            bordered(key("notification_settings.enable_notifications"), enabled),
            bordered(key("notification_settings.notification_mode"), keyed(key(when), Block::Control(mode), None, false)),
            Block::Footer { save_disabled: false },
        ];
        let window =
            FormWindow::new(form, (owner, NOTIFICATIONS_FIELD), NOTIFICATIONS_WIDTH, Some(scroll(ctx, NOTIFICATIONS_MIN_HEIGHT)));
        Self { window, chest_id: 0, generic, wired, mode }
    }

    pub fn edit(&mut self, chest_id: i32, chest_type: String, stuff: ChestStuff) {
        self.chest_id = chest_id;
        self.window.title =
            Caption::Params { key: "wiredchests.notification_settings.title".into(), params: vec![("chest_type", chest_type)] };
        let form = &mut self.window.form;
        for (id, names) in [(self.generic, &GENERIC[..]), (self.wired, &WIRED[..])] {
            for (i, name) in names.iter().enumerate() {
                set_check(form, id, i as i32, stuff.on(name));
            }
        }
        choose(form, self.mode, stuff.number(data::NOTIFY_MODE));
        form.set_section_disabled(self.wired, !stuff.on(data::WIRED_ENABLED));
        self.window.show();
    }

    pub fn saved(&mut self, ctx: &mut Ctx, chest_id: i32) {
        if chest_id == self.chest_id && self.window.visible() {
            self.window.hide(ctx);
        }
    }

    pub fn event(&mut self, ctx: &mut Ctx, event: FormEvent) {
        match event {
            FormEvent::Closed => self.window.hide(ctx),
            FormEvent::Saved => {
                let form = &self.window.form;
                ctx.post(&SetChestNotificationPreferences {
                    chest_id: self.chest_id,
                    mode: selected(form, self.mode),
                    chest_full: check(form, self.generic, 0),
                    donation: check(form, self.generic, 1),
                    someone_withdraws: check(form, self.wired, 0),
                    chest_empty: check(form, self.wired, 1),
                    wired_transaction: check(form, self.wired, 2),
                });
            }
            FormEvent::Pressed(_) | FormEvent::Changed(_) => {}
        }
    }
}
