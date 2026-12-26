mod habbicons;
mod reminder;
mod styles;
mod views;

use crate::content::localization::Params;
use framework::{Manifest, Module, ModuleDef};
use render::Quad;
use ui::window::Window;

use self::reminder::ChatReminder;
use self::styles::{Cells, Pick, StyleSelector};
use crate::chat::available::own_styles;
use crate::host::{Client, Ctx, Event, Frame, HudLayout, Link};
use crate::widgets::spotlight::Source;

pub(crate) const NAME: &str = "client_hud";
const STATUS_COLOR: u32 = 0xFFFFFF;
const PLACEHOLDER_COLOR: &str = "0x999999";
const TYPED_COLOR: &str = "0x000000";
const CHAT_WIDTH: i32 = 471;
const CHAT_HEIGHT: i32 = 100;
const INPUT_TOP: i32 = 60;
const HIDDEN: [&str; 3] = ["chatstyles_menu", "habbicon_menu", HELP_BUTTON];
const HELP_BUTTON: &str = "helpbutton";
const INPUT: &str = "chat_input";
const REMINDER_TEXT: &str = "widgets.chatinput.mode.remind.noobie";
const BLOCK_TEXT: &str = "block_text";
const INPUT_BORDER: &str = "input_border";
const BLOCK_TIME: &str = "time";
const CHAT_HELP_LINK: &str = "habbopages/chat/commands";
const HELP_HOVER_REGION: &str = "helpbutton_show_hover_region";
const HELP_HIDE_MS: f64 = 400.0;
const GAP: i32 = 12;
const BOTTOM_DOCKED: i32 = 104;
const BOTTOM_RAISED: i32 = 160;
const STYLES_ENABLED: &str = "custom.chat.styles.enabled";
const STYLES_REGION: &str = "styles";

fn docked(width: i32, hud: HudLayout) -> Option<i32> {
    let from = hud.toolbar_area + GAP;
    let to = width - hud.friend_bar - CHAT_WIDTH;
    (from <= to).then(|| (width / 2 - CHAT_WIDTH / 2).clamp(from, to))
}

fn chat_origin(width: i32, height: i32, hud: HudLayout) -> (i32, i32) {
    match docked(width, hud) {
        Some(x) => (x, height - BOTTOM_DOCKED),
        None => ((width / 2 - CHAT_WIDTH / 2).max(hud.room_tools_right + GAP), height - BOTTOM_RAISED),
    }
}

#[derive(Default)]
pub struct Hud {
    chat_input: Option<Window>,
    placeholder: String,
    draft: String,
    block_template: String,
    paper: Option<u32>,
    selector: Option<StyleSelector>,
    styles_enabled: bool,
    focused: bool,
    help: HelpButton,
    habbicons: habbicons::ChatHabbicons,
    reminder: ChatReminder,
    reminder_text: String,
}

#[derive(Default)]
struct HelpButton {
    visible: bool,
    over_button: bool,
    hide_at: Option<f64>,
}

impl HelpButton {
    fn hover(&mut self, over_region: bool, over_button: bool, now_ms: f64) {
        if over_region || over_button {
            self.visible = true;
            self.hide_at = None;
        } else if self.visible && self.hide_at.is_none() {
            self.hide_at = Some(now_ms + HELP_HIDE_MS);
        }
        self.over_button = over_button;
    }

    fn tick(&mut self, now_ms: f64) {
        if self.hide_at.is_some_and(|at| now_ms >= at) {
            self.hide_at = None;
            if !self.over_button {
                self.visible = false;
            }
        }
    }
}

impl ModuleDef<Client> for Hud {
    const MANIFEST: Manifest = Manifest::new(NAME).views(views::VIEWS).describe("Status line and the room chat input window").autoload(20).layer(100);
}

impl Hud {
    fn status(state: &mut crate::host::State, frame: &mut Frame) {
        let Some(css) = state.boot.as_ref().and_then(|b| b.content.ui.theme.text.get(ui::text::REGULAR)) else { return };
        let style = crate::windows::css_style(css, STATUS_COLOR);
        let white = state.screen.white;
        let link = match state.net.link {
            Link::Offline => "offline",
            Link::Connecting => "connecting",
            Link::Handshaking => "handshake",
            Link::Online => "online",
        };
        let room = state.room.as_ref().map_or(String::from("no room"), |r| format!("room {} ({})", r.room_id, r.model));
        let s = &state.stats;
        let status = format!(
            "Rustbbo  {link}  {room}  {:.0} fps  {} quads  {} draws  atlas {} KiB/{} pages",
            s.fps,
            s.quads,
            s.draw_calls,
            s.atlas_bytes / 1024,
            s.atlas_pages
        );
        let top = state.settings.stats_top;
        frame.overlay.push(Quad::sprite(white, 0.0, top, false).scaled(state.screen.width as f32, 14.0).tint(0x000000, 170));
        state.text.draw(&mut frame.overlay, style, 6.0, top + 2.0, &status);
    }
}

impl Hud {
    fn build(&mut self, ctx: &Ctx) {
        let Some(boot) = ctx.state.boot.as_ref() else { return };
        let ui = &boot.content.ui;
        self.styles_enabled = boot.gamedata.variables.get(STYLES_ENABLED).as_deref() == Some("true");
        let mut root = ui.chat_input.root.clone();
        for name in HIDDEN {
            if let Some(n) = root.find_mut(name) {
                n.visible = false;
            }
        }
        root.resize(CHAT_WIDTH, CHAT_HEIGHT);
        self.paper = root.find(INPUT_BORDER).and_then(|border| border.color);
        let mut window = Window::new(root);
        window.reword(&ctx.state.ui.wording);
        self.chat_input = Some(window);
    }

    fn build_selector(&mut self, ctx: &Ctx) -> Option<StyleSelector> {
        let boot = ctx.state.boot.as_ref()?;
        let chat = &ctx.state.chat_style;
        let skins = &boot.content.chat;
        let ids = own_styles(ctx.state);
        let entries: Vec<(i32, String)> = ids
            .iter()
            .filter_map(|&id| skins.selector_preview(id).and_then(|asset| skins.bundle.url(&asset)).map(|url| (id, url)))
            .collect();
        let ui = &boot.content.ui;
        let mut selector =
            StyleSelector::new(Cells { menu: &ui.style_menu.root, style: &ui.style_cell.root, font: &ui.font_cell.root }, &entries);
        if let Some(id) = chat.chosen {
            selector.select_style(id);
        }
        Some(selector)
    }

    fn click(&mut self, ctx: &mut Ctx, x: i32, y: i32) {
        if let Some(window) = self.chat_input.as_ref() {
            match self.habbicons.click(ctx, window, x, y) {
                habbicons::Outcome::Handled => return,
                habbicons::Outcome::HideStyles => {
                    if let Some(selector) = self.selector.as_mut() {
                        selector.open = false;
                    }
                    return;
                }
                habbicons::Outcome::None => {}
            }
        }
        if let Some(selector) = self.selector.as_mut().filter(|s| s.open)
            && selector.window.contains(x, y)
        {
            match selector.window.hit(x, y).and_then(|p| styles::classify(&p)) {
                Some(Pick::Style(id)) => {
                    ctx.state.chat_style.chosen = Some(id);
                    ctx.state.chat_style.lent = None;
                    selector.select_style(id);
                }
                Some(Pick::Font(mode)) => {
                    let chat = &mut ctx.state.chat_style;
                    chat.font_mode = mode;
                    let style = chat.preferred;
                    selector.select_font(mode);
                    ctx.send("SetChatStylePreference", |w| {
                        w.int(style).int(mode);
                    });
                }
                None => {}
            }
            return;
        }
        let path = self.chat_input.as_ref().filter(|w| w.contains(x, y)).and_then(|w| w.hit(x, y));
        let on = |name: &str| path.as_ref().is_some_and(|p| p.iter().any(|n| n == name));
        if on(HELP_BUTTON) {
            let anchor = self.chat_input.as_ref().and_then(|w| w.rect_of(INPUT_BORDER));
            ctx.emit(match anchor {
                Some(anchor) => Event::ClientLinkAbove { link: CHAT_HELP_LINK.into(), anchor },
                None => Event::ClientLink(CHAT_HELP_LINK.into()),
            });
            if let Some(selector) = self.selector.as_mut() {
                selector.open = false;
            }
            return;
        }
        let on_styles = on(STYLES_REGION);
        if on_styles && self.styles_enabled {
            self.habbicons.hide(ctx, true);
            if self.selector.as_ref().is_none_or(|selector| !selector.open) {
                self.selector = self.build_selector(ctx);
            }
            if let Some(selector) = self.selector.as_mut() {
                selector.open = !selector.open;
                selector.select_font(ctx.state.chat_style.font_mode);
            }
            return;
        }
        if self.chat_input.as_ref().is_some_and(|w| w.contains(x, y)) {
            self.focused = true;
            ctx.state.focus = None;
        }
        if let Some(selector) = self.selector.as_mut() {
            selector.open = false;
        }
    }
}

impl Hud {
    fn expect_newcomer(&mut self, ctx: &Ctx) {
        self.reminder.left_room();
        let Some(boot) = ctx.state.boot.as_ref().filter(|_| ctx.state.hotel.newcomer.is_new()) else { return };
        self.reminder_text = boot.gamedata.texts.get(REMINDER_TEXT).unwrap_or_default();
        self.reminder.newcomer_entered(&boot.gamedata.variables, ctx.time() * 1000.0);
    }

    fn draw_habbicons(&mut self, ctx: &mut Ctx, frame: &mut Frame) {
        if !self.habbicons.visible() {
            return;
        }
        self.habbicons.sync(ctx);
        let texts = crate::modules::game_habbicons::texts(ctx);
        let Some(boot) = ctx.state.boot.clone() else { return };
        let anchor = self.chat_input.as_ref().and_then(|w| w.rect_of(habbicons::BUTTON));
        let state = &mut *ctx.state;
        let Some(picker) = self.habbicons.picker.as_mut() else { return };
        if picker.refresh(&state.habbicons, &texts) {
            crate::windows::autosize(&mut picker.window, &boot.content.ui, &mut state.text);
        }
        if let Some(anchor) = anchor {
            self.habbicons.place(anchor);
        }
        if let Some(picker) = self.habbicons.picker.as_mut() {
            picker.draw(&boot.content.ui, state, &mut frame.overlay);
        }
    }
}

impl Module<Client> for Hud {
    fn event(&mut self, ctx: &mut Ctx, event: &Event) {
        match *event {
            Event::LanguageChanged => {
                self.chat_input = None;
                self.placeholder.clear();
                self.block_template.clear();
            }
            Event::Click { .. } if !ctx.state.shows_chat_input() => {}
            Event::Click { x, y } if ctx.state.room.is_some() => self.click(ctx, x as i32, y as i32),
            Event::Hover { x, y } => {
                if let Some(selector) = self.selector.as_mut().filter(|s| s.open) {
                    selector.hover(x as i32, y as i32);
                }
                self.habbicons.hover(x as i32, y as i32);
                if let Some(window) = self.chat_input.as_mut() {
                    window.hover(x as i32, y as i32, false);
                }
                let path = self.chat_input.as_ref().filter(|w| w.contains(x as i32, y as i32)).and_then(|w| w.hit(x as i32, y as i32));
                let on = |name: &str| path.as_ref().is_some_and(|p| p.iter().any(|n| n == name));
                let over_button = self.help.visible && on(HELP_BUTTON);
                self.help.hover(on(HELP_HOVER_REGION) || on(INPUT), over_button, ctx.time() * 1000.0);
            }
            Event::Wheel { steps, x, y } => {
                self.habbicons.wheel(x as i32, y as i32, steps);
            }
            Event::Cancel { ref focus } if focus.is(NAME, habbicons::SEARCH_FIELD) => self.habbicons.cancel(ctx),
            Event::RoomEntered { .. } => {
                self.selector = None;
                self.focused = false;
                self.expect_newcomer(ctx);
            }
            Event::RoomLeft => self.reminder.left_room(),
            _ => {}
        }
    }

    fn draw(&mut self, ctx: &mut Ctx, frame: &mut Frame) {
        if ctx.state.settings.stats {
            Self::status(ctx.state, frame);
        }
        (ctx.state.hud.chat_top, ctx.state.hud.chat_input) = (None, None);
        ctx.state.hud.chat_reminder = None;
        if ctx.state.boot.is_none() || ctx.state.room.is_none() {
            return;
        }
        if self.chat_input.is_none() {
            self.build(ctx);
        }
        if !ctx.state.shows_chat_input() {
            ctx.state.input.clone_from(&self.draft);
            self.focused = false;
            self.selector = None;
            return;
        }
        self.draft.clone_from(&ctx.state.input);
        let now_ms = ctx.time() * 1000.0;
        let state = &mut *ctx.state;
        let Some(boot) = state.boot.clone() else { return };
        let ui = &boot.content.ui;
        let Some(window) = self.chat_input.as_mut() else { return };
        self.help.tick(now_ms);
        window.show(HELP_BUTTON, self.help.visible);
        let paper = state.chat_dress.paper.or(self.paper);
        if window.root.find(INPUT_BORDER).is_some_and(|border| border.color != paper) {
            window.amend(&[INPUT_BORDER], |border| border.color = paper);
        }
        let blocked = state.chat_block.remaining();
        window.amend(&[BLOCK_TEXT], |text| {
            if self.block_template.is_empty() {
                self.block_template = text.caption.clone();
            }
            text.visible = blocked.is_some();
            if let Some(seconds) = blocked {
                let caption = self.block_template.fill_param(BLOCK_TIME, &seconds.to_string());
                if text.caption != caption {
                    text.caption = caption;
                }
            }
        });
        window.amend(&[INPUT], |input| {
            input.visible = blocked.is_none();
            if self.placeholder.is_empty() {
                self.placeholder = input.caption.clone();
            }
            if !state.input.is_empty() {
                self.focused = true;
                self.reminder.typed();
            }
            if self.focused {
                self.reminder.focused();
            }
            self.reminder.tick(now_ms);
            let focused = self.focused && state.focus.is_none();
            let placeholder = !self.focused && state.input.is_empty();
            if placeholder {
                input.caption.clone_from(if self.reminder.is_told() { &self.reminder_text } else { &self.placeholder });
            } else if input.caption != state.input {
                input.caption.clone_from(&state.input);
            }
            let ink = state.chat_dress.ink.as_deref().unwrap_or(TYPED_COLOR);
            let flag = |on: bool| if on { "true" } else { "false" };
            for (key, value) in [
                ("text_color", if placeholder { PLACEHOLDER_COLOR } else { ink }),
                ("italic", flag(placeholder)),
                ("caret", flag(focused)),
            ] {
                if input.var(key) != Some(value) {
                    input.vars.insert(key.into(), value.into());
                }
            }
        });
        window.origin = chat_origin(state.screen.width as i32, state.screen.height as i32, state.hud);
        window.origin.1 -= self.reminder.lift(now_ms);
        let origin = window.origin;
        self.habbicons.update_button(window, &mut state.habbicons, &mut state.assets, ui, &mut state.text);
        let (mx, my) = state.ui.mouse;
        state.ui.claim_rect(
            ui::skin::Rect::new(origin.0, origin.1 + INPUT_TOP, CHAT_WIDTH, CHAT_HEIGHT - INPUT_TOP),
            window.pointer_at(mx, my).unwrap_or_default(),
        );
        let set_icon = [(habbicons::SET_ICON, self.habbicons.set_icon())];
        crate::windows::WindowPainter::new(ui, &mut state.assets, &mut state.text, &mut frame.overlay)
            .with_bitmaps(&set_icon)
            .paint_tree(&window.root, origin);
        state.hud.chat_top = Some(origin.1 + INPUT_TOP);
        state.hud.chat_input = Some(window.bounds());
        state.hud.chat_reminder = window.rect_of(INPUT).filter(|_| self.reminder.is_nudging());
        state.spotlight.offer_with_button(Source::ChatInput, window, Some(INPUT));
        let anchor = window.rect_of(STYLES_REGION);
        if let (Some(selector), Some(anchor)) = (self.selector.as_mut().filter(|s| s.open), anchor) {
            selector.place(anchor);
            crate::windows::WindowPainter::new(ui, &mut state.assets, &mut state.text, &mut frame.overlay)
                .window(&mut selector.window, &mut state.ui);
        }
        self.draw_habbicons(ctx, frame);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::host::ToolbarIcon;

    const HUD: HudLayout = HudLayout {
        toolbar_right: 550,
        toolbar_area: 397,
        friend_bar: 120,
        room_tools_right: 0,
        icons: [None; ToolbarIcon::ALL.len()],
        credits: None,
        bounce: None,
        chat_top: None,
        chat_input: None,
        chat_reminder: None,
        infostand: None,
    };

    #[test]
    fn the_chat_goes_in_the_bar_whenever_it_fits() {
        assert_eq!(chat_origin(1920, 900, HUD), (725, 796));
        assert_eq!(chat_origin(1383, 900, HUD), (456, 796));
    }

    #[test]
    fn the_chat_leaves_the_centre_only_as_much_as_it_needs() {
        assert_eq!(chat_origin(1061, 900, HUD), (409, 796));
        assert_eq!(chat_origin(1383, 900, HudLayout { toolbar_area: 40, friend_bar: 639, ..HUD }), (273, 796));
    }

    #[test]
    fn the_chat_goes_up_when_there_is_no_room() {
        assert_eq!(chat_origin(999, 900, HUD), (264, 740));
        assert_eq!(chat_origin(800, 900, HudLayout { room_tools_right: 200, ..HUD }), (212, 740));
    }
}
