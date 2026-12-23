mod views;
use framework::{Manifest, Module, ModuleDef};
use proto::messages::PerkAllowances;
use proto::wire::Reader;
use ui::window::{Context, Window};

use super::submenu::{self, highlight};
use crate::host::{Client, Ctx, Event, Frame, ToolbarIcon};
use crate::session::notification::HelpRequest;
use crate::session::talents;
use crate::widgets::spotlight::Source;
use crate::windows::WindowPainter;

const MINI_MAIL: &str = "minimail";
const COLLECTIBLES: &str = "collectibles";
const COLLECTIBLES_ENABLED: [&str; 2] = ["classic.collectibles.hub.enabled", "collectibles.hub.enabled"];
const COLLECTIBLES_LINK: &str = "collectibles/open";
const TALENTS: &str = "talents";
const GUIDE: &str = "guide";
const GUIDES_ENABLED: &str = "guides.enabled";
const GUIDE_PERK: &str = "USE_GUIDE_TOOL";
const ITEMS: [&str; 9] = [GUIDE, TALENTS, MINI_MAIL, "profile", "groups", "rooms", "clothes", "forums", COLLECTIBLES];
const OWN_ROOMS: &str = "myworld_view";
const GROUPS_LINK: &str = "groups/open";
const FORUMS_LINK: &str = "groupforum/list/my";

#[derive(Default)]
pub struct MeMenu {
    window: Option<Window>,
    visible: bool,
    hovered: Option<&'static str>,
    counted: Option<u32>,
    guide: bool,
}

impl ModuleDef<Client> for MeMenu {
    const MANIFEST: Manifest = Manifest::new("client_toolbar_me_menu").views(views::VIEWS).describe("Me menu above the toolbar head icon").autoload(31).layer(112).packets(&["PerkAllowances"]);
}

fn item_at(window: &Window, x: i32, y: i32) -> Option<&'static str> {
    let path = window.hit(x, y)?;
    ITEMS.into_iter().find(|item| path.iter().any(|p| p == item))
}

impl MeMenu {
    fn build(ctx: &Ctx, guide: bool) -> Option<Window> {
        let mut window = Window::new(ctx.state.boot.as_ref()?.content.ui.me_menu.root.clone()).in_context(Context::Popups);
        let variables = &ctx.state.boot.as_ref()?.gamedata.variables;
        window.show(MINI_MAIL, false);
        window.show(COLLECTIBLES, COLLECTIBLES_ENABLED.into_iter().all(|key| variables.boolean(key)));
        window.show(GUIDE, guide);
        window.show(TALENTS, talents::enabled(ctx.state));
        for item in ITEMS {
            highlight(&mut window, item, false);
        }
        window.arrange();
        Some(window)
    }

    fn act(&mut self, ctx: &mut Ctx, item: &str) {
        self.visible = false;
        match item {
            "rooms" => ctx.emit(Event::NavigatorSearch { code: OWN_ROOMS }),
            "profile" => {
                let user_id = ctx.state.me.as_ref().map_or(0, |m| m.id);
                ctx.post(&proto::messages::GetExtendedProfile { user_id, open: true });
            }
            "clothes" => ctx.emit(Event::OpenAvatarEditor),
            "groups" => ctx.emit(Event::ClientLink(GROUPS_LINK.into())),
            "forums" => ctx.emit(Event::ClientLink(FORUMS_LINK.into())),
            TALENTS => talents::request_track(ctx, talents::current_track(ctx.state)),
            GUIDE => {
                ctx.emit(Event::Help(HelpRequest::GuideTool));
                super::Toolbar::track_click(ctx, "GUIDE");
            }
            COLLECTIBLES => ctx.emit(Event::ClientLink(COLLECTIBLES_LINK.into())),
            other => log::info!("me menu: {other} is not ported yet"),
        }
    }
}

impl Module<Client> for MeMenu {
    fn packet(&mut self, ctx: &mut Ctx, _: &str, r: &mut Reader) {
        let enabled = ctx.state.boot.as_ref().is_some_and(|boot| boot.gamedata.variables.boolean(GUIDES_ENABLED));
        self.guide = enabled && PerkAllowances::parse(r).is_ok_and(|perks| perks.is_allowed(GUIDE_PERK));
        if let Some(window) = self.window.as_mut() {
            window.show(GUIDE, self.guide);
            window.arrange();
        }
    }

    fn event(&mut self, ctx: &mut Ctx, event: &Event) {
        match *event {
            Event::Toolbar(ToolbarIcon::MeMenu) => self.visible = !self.visible,
            Event::Toolbar(_) => self.visible = false,
            Event::Hover { x, y } => {
                let Some(window) = self.window.as_mut().filter(|_| self.visible) else { return };
                let hovered = item_at(window, x as i32, y as i32);
                if hovered != self.hovered {
                    if let Some(old) = self.hovered {
                        highlight(window, old, false);
                    }
                    if let Some(new) = hovered {
                        highlight(window, new, true);
                    }
                    self.hovered = hovered;
                }
            }
            Event::Click { x, y } => {
                let Some(window) = self.window.as_ref().filter(|_| self.visible) else { return };
                if let Some(item) = item_at(window, x as i32, y as i32) {
                    self.act(ctx, item);
                }
            }
            _ => {}
        }
    }

    fn draw(&mut self, ctx: &mut Ctx, frame: &mut Frame) {
        self.visible |= ctx.state.spotlight.opens(ITEMS);
        if !self.visible {
            return;
        }
        if self.window.is_none() {
            self.window = Self::build(ctx, self.guide);
        }
        let Some(window) = self.window.as_mut() else { return };
        let revision = ctx.state.pending.revision();
        if self.counted != Some(revision) {
            self.counted = Some(revision);
            let pending = &ctx.state.pending;
            let counts = [
                ("minimail", pending.mini_mail()),
                ("groups", pending.group_invitations()),
                ("forums", pending.forums()),
                (COLLECTIBLES, pending.collectibles()),
            ];
            submenu::count(ctx, window, &counts);
        }
        let state = &mut *ctx.state;
        let Some(boot) = state.boot.as_ref() else { return };
        submenu::place(window, state.screen.height as i32);
        WindowPainter::new(&boot.content.ui, &mut state.assets, &mut state.text, &mut frame.overlay).window(window, &mut state.ui);
        state.spotlight.offer(Source::MeMenu, window);
    }
}
