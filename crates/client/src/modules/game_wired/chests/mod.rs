mod data;
mod settings;
mod storage;
mod upgrade;
mod views;
mod window;

use framework::{Manifest, Module, ModuleDef};
use proto::messages::{
    ChestPreferencesUpdated, CoinsChestContents, ItemsChestContentsChunk, ItemsChestContentsUpdated, SetChestOptions, StuffValues,
    UpgradeChestResult, WithdrawItemsFromChest,
};
use proto::wire::Reader;

use self::data::{ChestKind, ChestStuff};
use self::settings::{ChestNotifications, ChestSettings, SettingsEvent};
use self::upgrade::{Bought, Chest, Purpose, UpgradeWindow};
use self::window::{CAPACITY_INPUT, ChestWindow, Click, Look, Rights, SEARCH_INPUT, WITHDRAW_INPUT, classify};
use crate::content::localization::fill;
use crate::host::{Alert, AlertKind, Boot, Client, ConfirmAction, Ctx, Event, Focus, Frame};
use crate::session::notification::{Notification, NotificationStyle};

const NAME: &str = "game_wired_chests";
const FIELDS: [&str; 3] = [CAPACITY_INPUT, WITHDRAW_INPUT, SEARCH_INPUT];

struct Viewing {
    chest_id: i32,
    class: Box<str>,
    owner: bool,
    room_owner: bool,
    starter: bool,
    values: StuffValues,
    rights: Rights,
}

#[derive(Default)]
pub struct Chests {
    requested: i32,
    active: i32,
    loading: Vec<proto::messages::ChestStorage>,
    viewing: Option<Viewing>,
    view: Option<ChestWindow>,
    settings: Option<ChestSettings>,
    notifications: Option<ChestNotifications>,
    upgrade: Option<UpgradeWindow>,
    drag: Option<(i32, i32)>,
    focused: Option<&'static str>,
    dirty: bool,
}

impl ModuleDef<Client> for Chests {
    const MANIFEST: Manifest = Manifest::new(NAME)
        .views(views::VIEWS)
        .describe("Furni and coins chests: contents, options, settings and upgrades")
        .deps(&["game_wired", "game_furni"])
        .autoload(49)
        .layer(151)
        .packets(&[
            "OpenChest",
            "CoinsChestContents",
            "ItemsChestContentsChunk",
            "ItemsChestContentsUpdated",
            "UpgradeChestResult",
            "ChestPreferencesUpdateSuccess",
        ]);
}

fn send_id(ctx: &mut Ctx, name: &'static str, id: i32) {
    ctx.send(name, |w| {
        w.int(id);
    });
}

fn confirm(ctx: &mut Ctx, name: &str, action: ConfirmAction) {
    ctx.emit(Event::Alert(Alert {
        kind: AlertKind::ConfirmThen(action),
        title: format!("${{wiredchests.{name}.confirm.title}}"),
        summary: format!("${{wiredchests.{name}.confirm.desc}}"),
    }));
}

fn number(text: &str) -> i32 {
    text.parse().unwrap_or(0)
}

impl Chests {
    fn rights(ctx: &Ctx, owner: bool, room_owner: bool) -> Rights {
        Rights { owner, room_owner, read: ctx.state.wired_read(), write: ctx.state.wired_write() }
    }

    fn show(&mut self, ctx: &mut Ctx, id: i32, kind: ChestKind) {
        self.requested = 0;
        self.active = id;
        let Some(boot) = ctx.state.boot.clone() else { return };
        let Some(furni) = ctx.state.furni.floor.get(&id) else { return self.hide(ctx) };
        let owner = ctx.state.me.as_ref().is_some_and(|m| m.id == furni.object.owner_id);
        let room_owner = ctx.state.room.as_ref().is_some_and(|r| r.rights.owner);
        let viewing = Viewing {
            chest_id: id,
            class: furni.class.clone(),
            owner,
            room_owner,
            starter: data::starter(&boot.gamedata.variables, &furni.class),
            values: furni.object.data.values.clone(),
            rights: Self::rights(ctx, owner, room_owner),
        };
        let layouts = &boot.content.ui.chests;
        if self.view.is_none() {
            self.view = ChestWindow::new(layouts);
        }
        let Some(view) = self.view.as_mut() else { return };
        if self.viewing.is_none() || view.kind != kind {
            view.set_kind(layouts, kind);
            self.hide_dialogs(ctx);
        }
        let Some(view) = self.view.as_mut() else { return };
        view.load_options(ChestStuff(&viewing.values));
        view.hide_bubble();
        view.activate = true;
        self.viewing = Some(viewing);
        self.dirty = true;
    }

    fn hide_dialogs(&mut self, ctx: &mut Ctx) {
        if let Some(settings) = self.settings.as_mut() {
            settings.window.hide(ctx);
        }
        if let Some(notifications) = self.notifications.as_mut() {
            notifications.window.hide(ctx);
        }
        if self.upgrade.as_ref().is_some_and(|u| u.purpose() == Purpose::Wired) {
            self.upgrade = None;
        }
    }

    fn hide(&mut self, ctx: &mut Ctx) {
        if self.active != 0 {
            send_id(ctx, "CloseChest", self.active);
        }
        self.active = 0;
        self.viewing = None;
        self.drag = None;
        self.focused = None;
        if ctx.state.focus.as_ref().is_some_and(|f| f.owner == NAME) {
            ctx.state.focus = None;
        }
        if let Some(view) = self.view.as_mut() {
            view.storages.initialize(Vec::new());
            view.coins = 0;
            view.contents_changed();
            view.hide_bubble();
        }
        self.hide_dialogs(ctx);
    }

    fn look<'a>(viewing: &'a Viewing, boot: &'a Boot) -> Look<'a> {
        Look {
            ui: &boot.content.ui,
            gamedata: &boot.gamedata,
            stuff: ChestStuff(&viewing.values),
            rights: viewing.rights,
            class: &viewing.class,
            starter: viewing.starter,
        }
    }

    fn sync(&mut self, ctx: &mut Ctx) {
        let Some(viewing) = self.viewing.as_mut() else { return };
        let Some(furni) = ctx.state.furni.floor.get(&viewing.chest_id) else { return self.hide(ctx) };
        let rights = Self::rights(ctx, viewing.owner, viewing.room_owner);
        let changed = furni.object.data.values != viewing.values;
        if !changed && rights == viewing.rights {
            return;
        }
        if changed {
            viewing.values = furni.object.data.values.clone();
            if let Some(view) = self.view.as_mut() {
                view.load_options(ChestStuff(&viewing.values));
            }
        }
        viewing.rights = rights;
        self.dirty = true;
        if !rights.can_read() && !ChestStuff(&viewing.values).on(data::EVERYONE_CAN_OPEN) {
            self.hide(ctx);
        }
    }

    fn send_options(&mut self, ctx: &mut Ctx) {
        let (Some(viewing), Some(view)) = (self.viewing.as_ref(), self.view.as_ref()) else { return };
        ctx.post(&SetChestOptions {
            chest_id: viewing.chest_id,
            locked: view.locked,
            auto_lock: view.auto_locked,
            capacity: number(&view.capacity),
        });
        self.dirty = true;
    }

    fn sync_fields(&mut self, ctx: &mut Ctx) {
        let (Some(viewing), Some(view), Some(boot)) = (self.viewing.as_ref(), self.view.as_mut(), ctx.state.boot.clone()) else { return };
        let focus = ctx.state.focus.as_mut().filter(|f| f.owner == NAME && FIELDS.contains(&f.field));
        let now = focus.as_ref().map(|f| f.field);
        if let Some(focus) = focus {
            let mut text = focus.text.clone();
            if focus.field != SEARCH_INPUT {
                text.retain(|c| c.is_ascii_digit());
            }
            if focus.field == CAPACITY_INPUT {
                let max = Self::look(viewing, &boot).max_capacity(view.kind);
                if text.parse::<i64>().is_ok_and(|n| n > i64::from(max)) {
                    text = max.to_string();
                }
            }
            if focus.text != text {
                focus.text.clone_from(&text);
            }
            let value = match focus.field {
                CAPACITY_INPUT => &mut view.capacity,
                WITHDRAW_INPUT => &mut view.withdraw,
                _ => &mut view.search,
            };
            if *value != text {
                *value = text;
                view.window.show("search_placeholder", view.search.is_empty());
            }
        }
        for field in FIELDS {
            view.show_field(field, now == Some(field));
        }
        if std::mem::replace(&mut self.focused, now) == Some(CAPACITY_INPUT) && now != Some(CAPACITY_INPUT) {
            self.send_options(ctx);
        }
    }

    fn chest(&self) -> Option<Chest> {
        let (viewing, view) = (self.viewing.as_ref()?, self.view.as_ref()?);
        Some(Chest {
            id: viewing.chest_id,
            kind: view.kind,
            class: viewing.class.clone(),
            level: ChestStuff(&viewing.values).level(),
            starter: viewing.starter,
        })
    }

    fn open_upgrade(&mut self, ctx: &mut Ctx, purpose: Purpose) {
        let (Some(chest), Some(boot)) = (self.chest(), ctx.state.boot.clone()) else { return };
        self.upgrade = Some(UpgradeWindow::open(ctx, &boot, purpose, chest));
    }

    fn withdraw(&mut self, ctx: &mut Ctx) {
        let (Some(viewing), Some(view)) = (self.viewing.as_ref(), self.view.as_ref()) else { return };
        let Ok(amount) = view.withdraw.parse::<i32>() else { return };
        let chest_id = viewing.chest_id;
        match view.kind {
            ChestKind::Coins => ctx.send("WithdrawCoinsFromChest", |w| {
                w.int(chest_id).int(amount);
            }),
            ChestKind::Furni => {
                if let Some(group) = view.storages.selected() {
                    ctx.post(&WithdrawItemsFromChest { chest_id, item_type: group.sample().item_type.clone(), amount });
                }
            }
        }
    }

    fn act(&mut self, ctx: &mut Ctx, click: Click) {
        let (Some(viewing), Some(view), Some(boot)) = (self.viewing.as_ref(), self.view.as_mut(), ctx.state.boot.clone()) else { return };
        let id = viewing.chest_id;
        let chest_type = boot.gamedata.texts.get(view.kind.title()).unwrap_or_default();
        match click {
            Click::Close => self.hide(ctx),
            Click::Info => view.show_bubble(&boot.content.ui, &mut ctx.state.text),
            Click::Settings => {
                let settings = self.settings.get_or_insert_with(|| ChestSettings::new(ctx, NAME));
                settings.edit(id, view.kind, chest_type, ChestStuff(&viewing.values));
            }
            Click::Notifications => {
                let notifications = self.notifications.get_or_insert_with(|| ChestNotifications::new(ctx, NAME));
                notifications.edit(id, chest_type, ChestStuff(&viewing.values));
            }
            Click::Upgrade => self.open_upgrade(ctx, Purpose::Capacity),
            Click::WithdrawAll => confirm(ctx, "withdraw_all", ConfirmAction::ChestWithdrawAll),
            Click::Deposit => send_id(ctx, "StartAddingToChest", id),
            Click::Logs => ctx.send("WiredTransactionGetChestLogs", |w| {
                w.int(id).int(crate::modules::game_wired::menu::TRANSACTION_PAGE_SIZE).int(1);
            }),
            Click::Lock if !viewing.owner && (!viewing.room_owner || view.locked) => {}
            Click::AutoLock if !viewing.owner => {}
            Click::Lock if view.locked => confirm(ctx, "unlock", ConfirmAction::ChestUnlock),
            Click::Lock if viewing.owner => self.set_locked(ctx, true),
            Click::Lock => confirm(ctx, "lock", ConfirmAction::ChestLock),
            Click::AutoLock => {
                view.auto_locked = !view.auto_locked;
                self.send_options(ctx);
            }
            Click::Input(field) => {
                let text = match field {
                    CAPACITY_INPUT => &view.capacity,
                    WITHDRAW_INPUT => &view.withdraw,
                    _ => &view.search,
                };
                ctx.state.focus = Some(Focus::new(NAME, field, text.clone()));
            }
            Click::Withdraw => self.withdraw(ctx),
            Click::ClearSearch => {
                view.clear_search();
                self.dirty = true;
            }
            Click::Item(key) => {
                view.select(key);
                self.dirty = true;
            }
        }
    }

    fn set_locked(&mut self, ctx: &mut Ctx, locked: bool) {
        if let Some(view) = self.view.as_mut() {
            view.locked = locked;
            self.send_options(ctx);
        }
    }

    fn click_dialogs(&mut self, ctx: &mut Ctx, x: i32, y: i32) {
        let Some(boot) = ctx.state.boot.clone() else { return };
        if let Some(upgrade) = self.upgrade.as_mut() {
            let (open, bought) = upgrade.click(ctx, &boot, x, y);
            if !open {
                self.upgrade = None;
            }
            match bought {
                Some(Bought::Capacity { chest_id, amount }) => ctx.send("UpgradeChest", |w| {
                    w.int(chest_id).int(amount);
                }),
                Some(Bought::Wired) => {
                    if let Some(settings) = self.settings.as_mut() {
                        settings.upgrade(ctx);
                    }
                }
                None => {}
            }
        }
        if let Some(settings) = self.settings.as_mut()
            && let Some(event) = settings.window.click(ctx, x, y)
        {
            match settings.event(ctx, event) {
                Some(SettingsEvent::Upgrade) => self.open_upgrade(ctx, Purpose::Wired),
                Some(SettingsEvent::Closed) => self.close_wired_upgrade(),
                None => {}
            }
        }
        if let Some(notifications) = self.notifications.as_mut()
            && let Some(event) = notifications.window.click(ctx, x, y)
        {
            notifications.event(ctx, event);
        }
    }

    fn close_wired_upgrade(&mut self) {
        if self.upgrade.as_ref().is_some_and(|u| u.purpose() == Purpose::Wired) {
            self.upgrade = None;
        }
    }

    fn upgraded(&mut self, ctx: &mut Ctx, result: UpgradeChestResult) {
        let Some(boot) = ctx.state.boot.as_ref() else { return };
        let text = |key: &str| boot.gamedata.texts.get(key).unwrap_or_default();
        let message = if result.result == UpgradeChestResult::SUCCESS {
            text("wiredchests.upgrade.result.success")
        } else {
            let reason = text(&format!("wiredchests.upgrade.result.error.{}", result.result));
            fill(&text("wiredchests.upgrade.result.error"), "reason", &reason)
        };
        ctx.emit(Event::Notify(Notification::new(message, NotificationStyle::Info)));
        if self.upgrade.as_ref().is_some_and(|u| u.purpose() == Purpose::Capacity) {
            self.upgrade = None;
        }
    }

    fn chunk(&mut self, ctx: &mut Ctx, chunk: ItemsChestContentsChunk) {
        if chunk.fragment == 0 {
            if self.requested != chunk.chest_id {
                return;
            }
            self.loading.clear();
            self.requested = 0;
            self.active = chunk.chest_id;
        }
        self.loading.extend(chunk.storages);
        if chunk.fragment != chunk.total_fragments - 1 {
            return;
        }
        let storages = std::mem::take(&mut self.loading);
        self.show(ctx, chunk.chest_id, ChestKind::Furni);
        if let Some(view) = self.view.as_mut().filter(|_| self.viewing.is_some()) {
            view.storages.initialize(storages);
            view.contents_changed();
        }
    }

    fn coins(&mut self, ctx: &mut Ctx, contents: CoinsChestContents) {
        let expected = if contents.update { self.active } else { self.requested };
        if expected != contents.chest_id {
            return;
        }
        if !contents.update {
            self.show(ctx, contents.chest_id, ChestKind::Coins);
        }
        if let Some(view) = self.view.as_mut().filter(|_| self.viewing.is_some()) {
            view.coins = contents.coins;
            self.dirty = true;
        }
    }
}

impl Module<Client> for Chests {
    fn packet(&mut self, ctx: &mut Ctx, name: &str, r: &mut Reader) {
        match name {
            "OpenChest" => {
                if let Ok(id) = r.int() {
                    self.requested = id;
                    send_id(ctx, "OpenChestAndGetContents", id);
                }
            }
            "CoinsChestContents" => {
                if let Ok(contents) = CoinsChestContents::parse(r) {
                    self.coins(ctx, contents);
                }
            }
            "ItemsChestContentsChunk" => match ItemsChestContentsChunk::parse(r) {
                Ok(chunk) => self.chunk(ctx, chunk),
                Err(e) => log::warn!("chest contents: {e}"),
            },
            "ItemsChestContentsUpdated" => {
                let Ok(updated) = ItemsChestContentsUpdated::parse(r) else { return };
                let current = self.viewing.as_ref().is_some_and(|v| v.chest_id == updated.chest_id);
                if let Some(view) = self.view.as_mut().filter(|_| current) {
                    view.storages.update(&updated.removed, updated.added);
                    view.contents_changed();
                    self.dirty = true;
                }
            }
            "UpgradeChestResult" => {
                if let Ok(result) = UpgradeChestResult::parse(r) {
                    self.upgraded(ctx, result);
                }
            }
            _ => {
                let Ok(updated) = ChestPreferencesUpdated::parse(r) else { return };
                if updated.notifications {
                    if let Some(notifications) = self.notifications.as_mut() {
                        notifications.saved(ctx, updated.chest_id);
                    }
                } else if self.settings.as_mut().is_some_and(|s| s.saved(ctx, updated.chest_id)) {
                    self.close_wired_upgrade();
                }
            }
        }
    }

    fn event(&mut self, ctx: &mut Ctx, event: &Event) {
        match event {
            Event::RoomLeft | Event::RoomSessionStarted { .. } => {
                self.requested = 0;
                self.hide(ctx);
            }
            Event::Confirmed(ConfirmAction::ChestLock) => self.set_locked(ctx, true),
            Event::Confirmed(ConfirmAction::ChestUnlock) => self.set_locked(ctx, false),
            Event::Confirmed(ConfirmAction::ChestWithdrawAll) => {
                if let Some(viewing) = self.viewing.as_ref() {
                    send_id(ctx, "WithdrawAllFromChest", viewing.chest_id);
                }
            }
            Event::Submit { focus } if focus.owner == NAME => {
                if focus.field == CAPACITY_INPUT {
                    self.send_options(ctx);
                } else if focus.field == SEARCH_INPUT {
                    if let Some(view) = self.view.as_mut() {
                        view.apply_search();
                        self.dirty = true;
                    }
                } else if let Some(settings) = self.settings.as_mut() {
                    settings.window.submit(ctx, focus);
                }
            }
            &Event::Press { x, y } => {
                let (x, y) = (x as i32, y as i32);
                for form in self.forms() {
                    form.press(ctx, x, y);
                }
                if let Some(upgrade) = self.upgrade.as_mut() {
                    upgrade.press(ctx, x, y);
                }
                let Some(view) = self.view.as_mut().filter(|_| self.viewing.is_some()) else { return };
                if !view.bubble.contains(x, y) {
                    view.hide_bubble();
                }
                let w = &view.window;
                self.drag = (w.accepts(&ctx.state.ui, x, y) && w.drag_handle(x, y)).then(|| (x - w.origin.0, y - w.origin.1));
            }
            Event::Release { .. } => {
                self.drag = None;
                for form in self.forms() {
                    form.release();
                }
                if let Some(upgrade) = self.upgrade.as_mut() {
                    upgrade.release();
                }
            }
            &Event::Hover { x, y } => {
                let (x, y) = (x as i32, y as i32);
                for form in self.forms() {
                    form.hover(x, y);
                }
                if let Some(upgrade) = self.upgrade.as_mut() {
                    upgrade.hover(x, y);
                }
                let Some(view) = self.view.as_mut().filter(|_| self.viewing.is_some()) else { return };
                if let Some((dx, dy)) = self.drag {
                    view.window.origin = (x - dx, y - dy);
                }
                view.hover(x, y);
            }
            &Event::Wheel { steps, x, y } => {
                let (x, y) = (x as i32, y as i32);
                for form in self.forms() {
                    form.wheel(x, y, steps);
                }
                if let Some(view) = self.view.as_mut().filter(|_| self.viewing.is_some()) {
                    view.window.scroll_at(x, y, -steps * super::WHEEL_STEP);
                }
            }
            &Event::Click { x, y } => {
                let (x, y) = (x as i32, y as i32);
                if let Some(link) = self.view.as_ref().and_then(|v| v.bubble_link(x, y)) {
                    ctx.emit(Event::ClientLink(link));
                    return;
                }
                self.click_dialogs(ctx, x, y);
                let Some(view) = self.view.as_ref().filter(|_| self.viewing.is_some()) else { return };
                if view.window.accepts(&ctx.state.ui, x, y)
                    && let Some(click) = view.window.hit(x, y).and_then(|p| classify(&p))
                {
                    self.act(ctx, click);
                }
            }
            _ => {}
        }
    }

    fn update(&mut self, ctx: &mut Ctx, _dt: f32) {
        self.sync(ctx);
        for form in self.forms() {
            form.update(ctx);
        }
        self.sync_fields(ctx);
    }

    fn draw(&mut self, ctx: &mut Ctx, frame: &mut Frame) {
        let Some(boot) = ctx.state.boot.clone() else { return };
        if let (Some(viewing), Some(view)) = (self.viewing.as_ref(), self.view.as_mut()) {
            if std::mem::take(&mut self.dirty) {
                view.refresh(&Self::look(viewing, &boot), &mut ctx.state.text);
            }
            view.follow_resize();
            let state = &mut *ctx.state;
            view.images(&boot.gamedata, &mut state.assets);
            if std::mem::take(&mut view.activate) {
                state.ui.activate(view.window.id());
            }
            view.draw(&boot.content.ui, state, frame);
        }
        for form in self.forms() {
            form.draw(ctx, frame);
        }
        if let Some(upgrade) = self.upgrade.as_mut() {
            upgrade.draw(ctx, &boot, frame);
        }
    }
}

impl Chests {
    fn forms(&mut self) -> impl Iterator<Item = &mut super::form_window::FormWindow> {
        let settings = self.settings.as_mut().map(|s| &mut s.window);
        let notifications = self.notifications.as_mut().map(|n| &mut n.window);
        settings.into_iter().chain(notifications)
    }
}
