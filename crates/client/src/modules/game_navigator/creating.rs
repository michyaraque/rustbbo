use super::create::{Access, CreateClick, CreateRoomView, CreateTemplates, DESC_INPUT, NAME_INPUT};
use super::{CLUB_BUY_DISABLED, NAME, Navigator, text};
use crate::dropdown::{DropPopup, Menus};
use crate::host::{Ctx, Focus, Frame};
use crate::windows::WindowPainter;

const NAME_INFO: &str = "navigator.createroom.roomnameinfo";
const DESC_INFO: &str = "navigator.createroom.roomdescinfo";
const NAME_ERROR: &str = "navigator.createroom.nameerr";
const TILE_SIZE: &str = "navigator.createroom.tilesize";

fn localize(ctx: &Ctx) -> impl Fn(&str) -> String + use<> {
    let gamedata = ctx.state.boot.as_ref().map(|b| b.gamedata.clone());
    move |raw: &str| match gamedata.as_ref() {
        Some(gamedata) => ui::layout::localize(raw, |k| gamedata.texts.get(k)),
        None => raw.to_string(),
    }
}

fn access(ctx: &Ctx) -> Access {
    let me = ctx.state.me.as_ref();
    let disabled = ctx.state.boot.as_ref().and_then(|b| b.gamedata.variables.get(CLUB_BUY_DISABLED));
    Access {
        club: me.is_some_and(|m| m.has_club()),
        vip: me.is_some_and(|m| m.has_vip()),
        security: me.map_or(0, |m| m.security_level),
        club_buy_disabled: disabled.is_some_and(|v| matches!(v.to_ascii_lowercase().as_str(), "1" | "true")),
    }
}

fn input_text(key: &str, ctx: &Ctx) -> String {
    text(ctx, key, key)
}

impl Navigator {
    fn prepare_create(&mut self, ctx: &mut Ctx) {
        if self.create.is_some() {
            return;
        }
        let Some(boot) = ctx.state.boot.clone() else { return };
        let layouts = &boot.content.ui.create_room;
        let security = ctx.state.me.as_ref().map_or(0, |m| m.security_level);
        let mut view = CreateRoomView::new(&layouts.window.root, input_text(NAME_INFO, ctx), input_text(DESC_INFO, ctx), localize(ctx));
        view.set_categories(&self.categories, security, localize(ctx));
        let b = view.window.root.rect;
        let (w, h) = (ctx.state.screen.width as i32, ctx.state.screen.height as i32);
        view.window.origin = ((w - b.w) / 2 - b.x, (h - b.h) / 2 - b.y);
        self.create = Some(view);
    }

    pub(super) fn show_create(&mut self, ctx: &mut Ctx) {
        self.prepare_create(ctx);
        let Some(boot) = ctx.state.boot.clone() else { return };
        let access = access(ctx);
        let tile_size = input_text(TILE_SIZE, ctx);
        let Some(view) = self.create.as_mut() else { return };
        let layouts = &boot.content.ui.create_room;
        let templates = CreateTemplates { thumbnail: &layouts.thumbnail.root, vip_promo: &layouts.vip_promo.root };
        view.refresh(&templates, access, &tile_size);
        crate::windows::autosize(&mut view.window, &boot.content.ui, &mut ctx.state.text);
        ctx.state.ui.activate(view.window.id());
        self.create_visible = true;
        self.create_typing = None;
    }

    pub(super) fn close_create(&mut self) {
        self.create_visible = false;
        self.create_popup = None;
        self.create_drag = None;
    }

    pub(super) fn click_create(&mut self, ctx: &mut Ctx, x: i32, y: i32) -> bool {
        if let Some(popup) = self.create_popup.take() {
            if let (Some(index), Some(view)) = (popup.picked(x, y), self.create.as_mut()) {
                view.select(popup.menu, index);
            }
            if popup.window.contains(x, y) {
                return true;
            }
        }
        let Some(view) = self.create.as_ref().filter(|_| self.create_visible) else { return false };
        if !view.window.accepts(&ctx.state.ui, x, y) {
            return false;
        }
        let Some(click) = view.window.hit(x, y).and_then(|p| view.classify(&p)) else { return true };
        match click {
            CreateClick::Close => self.close_create(),
            CreateClick::Create => self.submit_create(ctx),
            CreateClick::Layout(index) => {
                let access = access(ctx);
                if let Some(view) = self.create.as_mut()
                    && !view.choose(index, access)
                {
                    log::info!("navigator: the club center is not ported yet");
                }
            }
            CreateClick::ClubPromo => log::info!("navigator: the club center is not ported yet"),
            CreateClick::Menu(menu) => {
                let Some(boot) = ctx.state.boot.clone() else { return true };
                if let Some(view) = self.create.as_ref() {
                    self.create_popup = DropPopup::open(&boot.content.ui, &mut ctx.state.text, &view.window, menu, ctx.state.ui.desktop);
                }
            }
            CreateClick::Input(input) => {
                let Some(view) = self.create.as_mut() else { return true };
                let current = view.focus(input);
                ctx.state.focus = Some(Focus::new(NAME, input, current));
                self.create_typing = None;
            }
        }
        true
    }

    fn submit_create(&mut self, ctx: &mut Ctx) {
        let Some(view) = self.create.as_mut() else { return };
        match view.submit() {
            Some(flat) => ctx.send("CreateFlat", |w| {
                w.str(&flat.name).str(&flat.description).str(&flat.model).int(flat.category).int(flat.max_visitors).int(flat.trade_mode);
            }),
            None => {
                let Some(boot) = ctx.state.boot.clone() else { return };
                let message = input_text(NAME_ERROR, ctx);
                let template = &boot.content.ui.room_settings.error.root;
                let mut probe = template.find("error_text").cloned().unwrap_or_default();
                probe.caption = message.clone();
                let width = crate::windows::text_width(&boot.content.ui, &mut ctx.state.text, &probe);
                if let Some(view) = self.create.as_mut() {
                    view.show_name_error(template, message, width);
                }
            }
        }
    }

    pub(super) fn press_create(&mut self, ctx: &Ctx, x: i32, y: i32) -> bool {
        let Some(view) = self.create.as_ref().filter(|_| self.create_visible) else { return false };
        if !view.window.accepts(&ctx.state.ui, x, y) {
            return false;
        }
        if view.window.drag_handle(x, y) {
            self.create_drag = Some((x - view.window.origin.0, y - view.window.origin.1));
        }
        true
    }

    pub(super) fn hover_create(&mut self, x: i32, y: i32) {
        let Some(view) = self.create.as_mut().filter(|_| self.create_visible) else { return };
        if let Some((dx, dy)) = self.create_drag {
            view.window.origin = (x - dx, y - dy);
        }
        view.window.hover(x, y, false);
        if let Some(popup) = self.create_popup.as_mut() {
            popup.window.hover(x, y, false);
        }
    }

    fn track_typing(&mut self, ctx: &mut Ctx) {
        let Some(view) = self.create.as_mut() else { return };
        let focused = ctx.state.focus.as_mut().filter(|f| f.owner == NAME && (f.field == NAME_INPUT || f.field == DESC_INPUT));
        let typing = focused.as_ref().map(|f| f.field);
        let mut changed = typing != self.create_typing;
        if let Some(focus) = focused
            && let Some(field) = view.field_mut(focus.field)
            && field.value() != focus.text
        {
            let accepted = field.accept(&focus.text).to_string();
            if accepted != focus.text {
                focus.text = accepted;
            }
            changed = true;
        }
        if changed {
            view.show_inputs(typing);
            self.create_typing = typing;
        }
    }

    pub(super) fn draw_create(&mut self, ctx: &mut Ctx, frame: &mut Frame) {
        if !self.create_visible {
            return;
        }
        self.track_typing(ctx);
        let Some(boot) = ctx.state.boot.clone() else { return };
        let state = &mut *ctx.state;
        let Some(view) = self.create.as_mut() else { return };
        let mut painter = WindowPainter::new(&boot.content.ui, &mut state.assets, &mut state.text, &mut frame.overlay);
        painter.window(&mut view.window, &mut state.ui);
        if let Some(popup) = self.create_popup.as_mut() {
            painter.window(&mut popup.window, &mut state.ui);
        }
    }
}
