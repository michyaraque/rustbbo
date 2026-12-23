mod clothing;
mod dialog;
mod menu;
mod views;
mod wired;

use avatar::compose::{Composer, Portrait, Scale};
use avatar::figure::parse_figure;
use framework::{Manifest, Module, ModuleDef};
use proto::messages::{FigureSetIds, GetGroupDetails, GetGuildFurniContextMenuInfo, GuildFurniContextMenuInfo, UpdateFigureData, WiredFurniContextMenu};
use proto::wire::Reader;
use render::Quad;

use self::clothing::Pending;
use self::dialog::{AVATAR_PREVIEW, Answer, ClothingDialog, Texts};
use self::menu::{Click, Guild, Kind, MENU_OFFSET, UsableMenu};
use self::wired::WiredFurniMenu;
use crate::widgets::context_menu::anchor::ObjectRect;
use crate::widgets::context_menu::{buttons, locate};
use crate::additions::{AdditionUse, MenuAdditions, MenuOwner, menu_label};
use crate::engine::pick::Target;
use crate::host::{Client, Ctx, Event, Frame, State};
use crate::modules::game_furni::actions::{self, CLOTHING_LOGIC};
use crate::modules::game_furni::widget::FurniWidget;
use crate::imaging::figure_container::dressed;
use crate::imaging::purchasable_clothing::{FIGURE_PURCHASABLE_SET, wearable_sets};
use crate::imaging::portrait::Faces;
use crate::windows::WindowPainter;

const NAME: &str = "game_furni_context_menu";
const SOUTH_EAST: u8 = 2;
const MYSTERY_BOX_LOGIC: &str = "furniture_mysterybox";
const GUILD_LOGIC: &str = "furniture_guild_customized";
const RANDOM_TELEPORT_LOGIC: &str = "furniture_random_teleport";
const FORUM_LINK: &str = "groupforum";

#[derive(Default)]
pub struct FurniContextMenu {
    menu: Option<UsableMenu>,
    dialog: Option<ClothingDialog>,
    bound: Vec<String>,
    pending: Option<Pending>,
    composer: Composer,
    preview: Vec<Quad>,
    wired: Option<WiredFurniMenu>,
    wired_target: i32,
}

impl ModuleDef<Client> for FurniContextMenu {
    const MANIFEST: Manifest = Manifest::new(NAME).views(views::VIEWS)
        .describe("Furni context menus and the clothing furni confirmation")
        .deps(&["game_furni", "game_room"])
        .autoload(44)
        .packets(&["FigureSetIds", "GuildFurniContextMenuInfo", "WiredFurniContextMenu"])
        .layer(92);
}

fn wall_rect(state: &State, id: i32) -> Option<(ObjectRect, (f64, f64))> {
    let anchor = state.furni.wall.get(&id)?.anchor?;
    Some(locate::on_screen(state, (anchor.x, anchor.y), (f64::from(anchor.top), f64::from(anchor.bottom))))
}

fn object_rect(state: &State, target: i32) -> Option<(ObjectRect, (f64, f64))> {
    if target < 0 { wall_rect(state, -target) } else { locate::floor_furni(state, target) }
}

fn request_guild_info(ctx: &mut Ctx, id: i32) {
    if !ctx.state.furni.floor.contains_key(&id) {
        return;
    }
    let guild_id = actions::guild_of(ctx.state, id).unwrap_or(0);
    ctx.post(&GetGuildFurniContextMenuInfo { object_id: id, guild_id });
}

fn guild_action(ctx: &mut Ctx, guild: Guild, click: Click) {
    match click {
        Click::Join => ctx.send("JoinGroup", |w| {
            w.int(guild.guild_id);
        }),
        Click::HomeRoom => ctx.send("GetGuestRoom", |w| {
            w.int(guild.home_room_id).int(0).int(1);
        }),
        Click::OpenForum => ctx.emit(Event::ClientLink(format!("{FORUM_LINK}/{}", guild.guild_id))),
        Click::Profile => ctx.post(&GetGroupDetails { group_id: guild.guild_id, open: true }),
        Click::Use | Click::Minimize | Click::Maximize | Click::Other => {}
    }
}

impl FurniContextMenu {
    fn open_menu(&mut self, ctx: &mut Ctx, id: i32) {
        self.menu = None;
        match actions::logic_of(ctx.state, id) {
            Some(CLOTHING_LOGIC) => {}
            Some(MYSTERY_BOX_LOGIC) => return self.open_mystery_box_menu(ctx, id),
            Some(GUILD_LOGIC) => return request_guild_info(ctx, id),
            Some(RANDOM_TELEPORT_LOGIC) => return self.open_random_teleport_menu(ctx, id),
            Some(logic) if FurniWidget::of_logic(logic) == Some(FurniWidget::Engraving) => return self.open_friend_furni_menu(ctx, id),
            _ => return,
        }
        let now = ctx.time() * 1000.0;
        let Some(boot) = ctx.state.boot.as_ref() else { return };
        let ui = &boot.content.ui;
        let name = boot.gamedata.texts.get(menu::NAME_KEY);
        let mut built = UsableMenu::new(&ui.usable_menu.root, &ui.minimized_menu.root, id, name, now);
        crate::windows::autosize(&mut built.window, ui, &mut ctx.state.text);
        self.menu = Some(built);
    }

    fn show_additions(&mut self, ctx: &mut Ctx, id: i32) {
        let now = ctx.time() * 1000.0;
        let Some(boot) = ctx.state.boot.clone() else { return };
        let ui = &boot.content.ui;
        let owner = MenuOwner::Furni(id);
        if self.menu.is_none() && !ctx.state.additions.menu.labels(owner).is_empty() && ctx.state.furni.floor.contains_key(&id) {
            let name = wired::title(ctx.state, &boot.gamedata, id).map(|name| menu_label(ui, &mut ctx.state.text, name));
            self.menu = Some(UsableMenu::only_additions(&ui.usable_menu.root, &ui.minimized_menu.root, id, name, now));
        }
        let Some(menu) = self.menu.as_mut().filter(|menu| menu.furni_id == id) else { return };
        if let Some(list) = menu.window.node_mut(menu::BUTTONS) {
            ctx.state.additions.menu.write(owner, list);
        }
        menu.window.arrange();
        crate::windows::autosize(&mut menu.window, ui, &mut ctx.state.text);
        menu::paint_states(&mut menu.window);
    }

    fn open_random_teleport_menu(&mut self, ctx: &mut Ctx, id: i32) {
        let now = ctx.time() * 1000.0;
        let Some(boot) = ctx.state.boot.clone() else { return };
        let Some(template) = ctx.state.instantiate(menu::RANDOM_TELEPORT_VIEW) else { return };
        let ui = &boot.content.ui;
        let name = boot.gamedata.texts.get(menu::RANDOM_TELEPORT_KEY).unwrap_or_default();
        let mut built = UsableMenu::new(&template, &ui.minimized_menu.root, id, Some(name), now);
        crate::windows::autosize(&mut built.window, ui, &mut ctx.state.text);
        self.menu = Some(built);
    }

    fn open_friend_furni_menu(&mut self, ctx: &mut Ctx, id: i32) {
        if !actions::is_unlocked(ctx.state, id) {
            return;
        }
        let now = ctx.time() * 1000.0;
        let Some(boot) = ctx.state.boot.clone() else { return };
        let Some(template) = ctx.state.instantiate(menu::FRIEND_FURNI_VIEW) else { return };
        let ui = &boot.content.ui;
        let mut built = UsableMenu::friend_furni(&template, &ui.minimized_menu.root, id, now);
        crate::windows::autosize(&mut built.window, ui, &mut ctx.state.text);
        self.menu = Some(built);
    }

    fn open_mystery_box_menu(&mut self, ctx: &mut Ctx, id: i32) {
        let now = ctx.time() * 1000.0;
        let Some(boot) = ctx.state.boot.as_ref() else { return };
        let ui = &boot.content.ui;
        let caption = boot.gamedata.texts.get(if actions::is_owner(ctx.state, id) { menu::OPEN_BOX_KEY } else { menu::USE_KEY_KEY }).unwrap_or_default();
        let mut built = UsableMenu::mystery_box(&ui.mystery_box.menu.root, &ui.minimized_menu.root, id, caption, now);
        crate::windows::autosize(&mut built.window, ui, &mut ctx.state.text);
        self.menu = Some(built);
    }

    fn guild_info(&mut self, ctx: &mut Ctx, info: GuildFurniContextMenuInfo) {
        if self.wired.is_some() || !ctx.state.furni.floor.contains_key(&info.object_id) {
            return;
        }
        let now = ctx.time() * 1000.0;
        let Some(boot) = ctx.state.boot.as_ref() else { return };
        let ui = &boot.content.ui;
        let tool_tip = boot.gamedata.texts.get(menu::PROFILE_TOOL_TIP_KEY).unwrap_or_else(|| menu::PROFILE_TOOL_TIP_DEFAULT.into());
        let guild = Guild {
            guild_id: info.guild_id,
            home_room_id: info.home_room_id,
            user_is_member: info.user_is_member,
            has_readable_forum: info.has_readable_forum,
        };
        let mut built = UsableMenu::guild(&ui.guild_furni_menu.root, &ui.minimized_menu.root, info.object_id, info.guild_name, tool_tip, guild, now);
        crate::windows::autosize(&mut built.window, ui, &mut ctx.state.text);
        self.menu = Some(built);
        self.show_additions(ctx, info.object_id);
    }

    fn open_dialog(&mut self, ctx: &mut Ctx, id: i32) {
        if !actions::is_owner(ctx.state, id) {
            return;
        }
        self.menu = None;
        let state = &*ctx.state;
        let (Some(boot), Some(me), Some(furni)) = (state.boot.as_ref(), state.me.as_ref(), state.furni.floor.get(&id)) else { return };
        let Some(data) = boot.gamedata.furnidata.floor(furni.object.type_id) else { return };
        let sets = match data.special_type {
            FIGURE_PURCHASABLE_SET => wearable_sets(&data.custom_params, &boot.content.avatar.figure, &me.gender),
            _ => Vec::new(),
        };
        let figure = dressed(&me.figure, &me.gender, &sets);
        if self.bound.iter().any(|name| **name == *data.classname) {
            let gender = me.gender.clone();
            ctx.post(&UpdateFigureData { figure, gender });
            return;
        }
        if data.special_type != FIGURE_PURCHASABLE_SET {
            return;
        }
        let ui = &boot.content.ui;
        let title = boot.gamedata.texts.get(dialog::title_key()).unwrap_or_default();
        let screen = state.screen.size();
        let window = dialog::window(
            &ui.use_product_frame.root,
            &ui.clothing_confirmation.root,
            Texts { title: &title, product: &data.name },
            screen,
        );
        self.dialog = Some(ClothingDialog { window, furni_id: id, furni_class: data.classname.to_string(), figure, drag: None });
    }

    fn select(&mut self, target: i32) {
        self.wired_target = target;
        self.wired = None;
    }

    fn wired_menu(&mut self, ctx: &mut Ctx, packet: WiredFurniContextMenu) {
        if packet.id != self.wired_target || packet.menu.is_empty() {
            return;
        }
        let state = &mut *ctx.state;
        let Some(boot) = state.boot.as_ref() else { return };
        let Some(title) = wired::title(state, &boot.gamedata, packet.id) else { return };
        self.menu = None;
        let mut built = self.wired.take().unwrap_or_else(|| WiredFurniMenu::new(&boot.content.ui));
        built.show(&boot.content.ui, &mut state.text, packet.id, &title, &packet.menu);
        self.wired = Some(built);
    }

    fn click(&mut self, ctx: &mut Ctx, x: i32, y: i32) {
        if let Some(wired) = self.wired.as_ref()
            && wired.menu.window.accepts(&ctx.state.ui, x, y)
        {
            if let Some(selected) = wired.clicked(x, y) {
                self.wired = None;
                ctx.post(&selected);
            }
            return;
        }
        if let Some(d) = self.dialog.as_ref()
            && let Some(answer) = d.window.hit(x, y).and_then(|p| dialog::classify(&p))
        {
            let d = self.dialog.take().expect("dialog");
            if answer == Answer::Save {
                self.redeem(ctx, d);
            }
            return;
        }
        let minimized = ctx.state.menus_minimized;
        let Some(menu) = self.menu.as_mut() else { return };
        let window = menu.active(minimized);
        let Some(path) = window.hit(x, y).filter(|_| window.accepts(&ctx.state.ui, x, y)) else { return };
        if let Some(entry) = buttons::clicked_button(&path).and_then(MenuAdditions::entry) {
            self.menu = None;
            return ctx.emit(Event::Addition(AdditionUse::MenuEntry(entry)));
        }
        let click = menu::classify(&path, minimized);
        match click {
            Click::Use => {
                let (id, kind) = (menu.furni_id, menu.kind);
                self.menu = None;
                match kind {
                    Kind::FriendFurni => ctx.send("UseFurniture", |w| {
                        w.int(id).int(0);
                    }),
                    Kind::Usable | Kind::Guild(_) => {
                        ctx.emit(Event::UseObject { target: Target::Furni(id), from: actions::UseFrom::Menu });
                    }
                }
            }
            Click::Join | Click::HomeRoom | Click::OpenForum | Click::Profile => {
                let kind = menu.kind;
                self.menu = None;
                if let Kind::Guild(guild) = kind {
                    guild_action(ctx, guild, click);
                }
            }
            Click::Minimize => ctx.state.menus_minimized = true,
            Click::Maximize => ctx.state.menus_minimized = false,
            Click::Other if path.iter().any(|p| p == "buttons") => self.menu = None,
            Click::Other => {}
        }
    }

    fn redeem(&mut self, ctx: &mut Ctx, d: ClothingDialog) {
        let gender = ctx.state.me.as_ref().map(|m| m.gender.clone()).unwrap_or_default();
        self.pending = Some(Pending { furni_class: d.furni_class, figure: d.figure, gender, at_ms: ctx.time() * 1000.0 });
        ctx.send("CustomizeAvatarWithFurni", |w| {
            w.int(d.furni_id);
        });
    }

    fn figure_set_ids(&mut self, ctx: &mut Ctx, ids: FigureSetIds) {
        self.bound = ids.bound_furniture;
        let now = ctx.time() * 1000.0;
        let Some(pending) = self.pending.take() else { return };
        if !pending.fresh(now) {
            return;
        }
        if !pending.bound_by(&self.bound) {
            self.pending = Some(pending);
            return;
        }
        ctx.post(&UpdateFigureData { figure: pending.figure, gender: pending.gender });
    }

    fn draw_menu(&mut self, ctx: &mut Ctx, frame: &mut Frame) {
        let now = ctx.time() * 1000.0;
        let minimized = ctx.state.menus_minimized;
        let state = &mut *ctx.state;
        let Some(menu) = self.menu.as_mut() else { return };
        let (Some(boot), Some((rect, location))) = (state.boot.as_ref(), locate::floor_furni(state, menu.furni_id)) else {
            self.menu = None;
            return;
        };
        if menu.fade.gone(now) {
            self.menu = None;
            return;
        }
        let blend = menu.fade.blend(now) as f32;
        let mouse_over = menu.mouse_over;
        let window = menu.active(minimized);
        if !mouse_over {
            let b = window.root.rect;
            let (x, y) = menu.anchor.place(rect, location, (b.w, b.h), MENU_OFFSET);
            let window = menu.active(minimized);
            window.origin = (x - b.x, y - b.y);
        }
        let start = frame.overlay.quads.len();
        WindowPainter::new(&boot.content.ui, &mut state.assets, &mut state.text, &mut frame.overlay)
            .window(menu.active(minimized), &mut state.ui);
        for q in &mut frame.overlay.quads[start..] {
            q.opacity *= blend;
        }
    }

    fn draw_wired(&mut self, ctx: &mut Ctx, frame: &mut Frame) {
        let state = &mut *ctx.state;
        let Some(wired) = self.wired.as_mut() else { return };
        let (Some(boot), Some(rect)) = (state.boot.as_ref(), object_rect(state, wired.target)) else {
            self.wired = None;
            return;
        };
        wired.place(rect);
        WindowPainter::new(&boot.content.ui, &mut state.assets, &mut state.text, &mut frame.overlay).window(&mut wired.menu.window, &mut state.ui);
    }

    fn draw_dialog(&mut self, ctx: &mut Ctx, frame: &mut Frame) {
        let state = &mut *ctx.state;
        let (Some(d), Some(boot)) = (self.dialog.as_mut(), state.boot.as_ref()) else { return };
        self.preview.clear();
        let figure = parse_figure(&d.figure);
        let mut faces = Faces { avatar: &boot.content.avatar, gamedata: &boot.gamedata, assets: &mut state.assets };
        let portrait = Portrait { scale: Scale::Large, dir: SOUTH_EAST, head_only: false };
        if let Some(tex) = faces.avatar_image(&mut self.composer, &mut state.compositions, &figure, portrait, false, None) {
            self.preview.push(Quad::sprite(tex, 0.0, 0.0, false));
        }
        let bitmaps = [(AVATAR_PREVIEW, self.preview.as_slice())];
        WindowPainter::new(&boot.content.ui, &mut state.assets, &mut state.text, &mut frame.overlay)
            .with_bitmaps(&bitmaps)
            .window(&mut d.window, &mut state.ui);
    }
}

impl Module<Client> for FurniContextMenu {
    fn packet(&mut self, ctx: &mut Ctx, name: &str, r: &mut Reader) {
        if name == "FigureSetIds"
            && let Ok(ids) = FigureSetIds::parse(r)
        {
            self.figure_set_ids(ctx, ids);
        }
        if name == "GuildFurniContextMenuInfo"
            && let Ok(info) = GuildFurniContextMenuInfo::parse(r)
        {
            self.guild_info(ctx, info);
        }
        if name == "WiredFurniContextMenu"
            && let Ok(packet) = WiredFurniContextMenu::parse(r)
        {
            self.wired_menu(ctx, packet);
        }
    }

    fn event(&mut self, ctx: &mut Ctx, event: &Event) {
        match *event {
            Event::Selected(Some(Target::Furni(id))) => {
                self.select(id);
                self.open_menu(ctx, id);
            }
            Event::Selected(Some(Target::WallItem(id))) => {
                self.select(-id);
                self.menu = None;
            }
            Event::Selected(_) => {
                self.select(0);
                self.menu = None;
            }
            Event::RoomEntered { .. } | Event::RoomLeft => {
                self.select(0);
                self.menu = None;
                self.dialog = None;
            }
            Event::Addition(AdditionUse::MenuChanged(MenuOwner::Furni(id))) => self.show_additions(ctx, id),
            Event::FurniWidget { widget: FurniWidget::MysteryBox, .. } => self.menu = None,
            Event::ClothingFurniUsed { furni_id } => self.open_dialog(ctx, furni_id),
            Event::Click { x, y } => self.click(ctx, x as i32, y as i32),
            Event::Press { x, y } => {
                let (x, y) = (x as i32, y as i32);
                if let Some(d) = self.dialog.as_mut().filter(|d| d.window.drag_handle(x, y)) {
                    d.drag = Some((x - d.window.origin.0, y - d.window.origin.1));
                }
            }
            Event::Release { .. } => {
                if let Some(d) = self.dialog.as_mut() {
                    d.drag = None;
                }
            }
            Event::Hover { x, y } => {
                let (x, y) = (x as i32, y as i32);
                if let Some(d) = self.dialog.as_mut() {
                    if let Some((dx, dy)) = d.drag {
                        d.window.origin = (x - dx, y - dy);
                    }
                    d.window.hover(x, y, false);
                }
                if let Some(wired) = self.wired.as_mut() {
                    wired.hover(&ctx.state.ui, x, y);
                }
                let minimized = ctx.state.menus_minimized;
                if let Some(menu) = self.menu.as_mut() {
                    let window = menu.active(minimized);
                    let over = window.accepts(&ctx.state.ui, x, y);
                    window.hover(x, y, false);
                    menu::paint_states(window);
                    menu.mouse_over = over;
                }
            }
            _ => {}
        }
    }

    fn draw(&mut self, ctx: &mut Ctx, frame: &mut Frame) {
        self.draw_menu(ctx, frame);
        self.draw_wired(ctx, frame);
        self.draw_dialog(ctx, frame);
    }
}
