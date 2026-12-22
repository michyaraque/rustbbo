mod views;
use framework::{Manifest, Module, ModuleDef};
use ui::layout::Node;
use ui::window::{Context, Window};

use super::submenu::{self, highlight};
use crate::host::{Client, Ctx, Event, Frame, ProgressionItem, ToolbarIcon};
use crate::session::pending::TrackRewards;
use crate::widgets::spotlight::Source;
use crate::windows::WindowPainter;

const HIDE_QUESTS: &str = "toolbar.hide.quests";
const DAILY_TASKS: &str = "dailytasks.enabled";
const ITEMS: &str = "menu_items";
const INTRODUCTION: &str = "introduction";
const TRACK_PREFIX: &str = "rewardtrack_";
const FIELD_TEXT: &str = "field_text";

#[derive(Default)]
pub struct ProgMenu {
    window: Option<Window>,
    template: Node,
    visible: bool,
    hovered: Option<String>,
    counted: Option<u32>,
}

impl ModuleDef<Client> for ProgMenu {
    const MANIFEST: Manifest =
        Manifest::new("client_toolbar_prog_menu").views(views::VIEWS).describe("Progression menu above the toolbar progression icon").autoload(31).layer(112);
}

fn item_at(window: &Window, x: i32, y: i32) -> Option<String> {
    let path = window.hit(x, y)?;
    path.into_iter().find(|p| p.starts_with(TRACK_PREFIX) || ProgressionItem::ALL.iter().any(|item| item.name() == p))
}

fn link(item: ProgressionItem) -> Option<&'static str> {
    match item {
        ProgressionItem::DailyTasks => Some("dailytasks/open"),
        ProgressionItem::Leaderboards => Some("badge_leaderboard/0/-1/0"),
        ProgressionItem::Introduction => Some("reward_track/open/introduction"),
        ProgressionItem::Quests | ProgressionItem::Achievements => None,
    }
}

fn track_item(template: &Node, name: &str, label: String) -> Node {
    let mut item = template.clone();
    for suffix in ["_icon_color", "_icon_grey"] {
        if let Some(icon) = item.find_mut(&format!("{INTRODUCTION}{suffix}")) {
            icon.name = format!("{name}{suffix}").into();
        }
    }
    if let Some(text) = item.find_mut(FIELD_TEXT) {
        text.caption = label;
    }
    item.name = name.into();
    item
}

fn sync_tracks(window: &mut Window, template: &Node, tracks: &[TrackRewards], text: impl Fn(&str) -> Option<String>) {
    let names: Vec<(String, &str)> =
        tracks.iter().filter(|t| t.track != INTRODUCTION).map(|t| (format!("{TRACK_PREFIX}{}", t.track), t.track.as_str())).collect();
    let mut added = Vec::new();
    if let Some(items) = window.node_mut(ITEMS) {
        items.children.retain(|c| !c.name.starts_with(TRACK_PREFIX) || names.iter().any(|(n, _)| **n == *c.name));
        for (name, track) in &names {
            if !items.children.iter().any(|c| *c.name == **name) {
                let last = items.children.len().saturating_sub(1);
                items.children.insert(last, track_item(template, name, text(&format!("widget.progmenu.rewardtrack.{track}")).unwrap_or_default()));
                added.push(name);
            }
        }
    }
    for name in added {
        highlight(window, name, false);
    }
    window.arrange();
}

impl ProgMenu {
    fn build(&mut self, ctx: &Ctx) {
        let Some(boot) = ctx.state.boot.as_ref() else { return };
        let flag = |key: &str| boot.gamedata.variables.get(key).is_some_and(|v| matches!(v.to_ascii_lowercase().as_str(), "1" | "true"));
        let mut window = Window::new(boot.content.ui.prog_menu.root.clone()).in_context(Context::Popups);
        self.template = window.root.find(INTRODUCTION).cloned().unwrap_or_default();
        if flag(HIDE_QUESTS) {
            window.show(ProgressionItem::Quests.name(), false);
        }
        if !flag(DAILY_TASKS) {
            window.show(ProgressionItem::DailyTasks.name(), false);
        }
        for item in ProgressionItem::ALL {
            highlight(&mut window, item.name(), false);
        }
        window.arrange();
        self.window = Some(window);
    }

    fn refresh(&mut self, ctx: &mut Ctx) {
        let revision = ctx.state.pending.revision();
        let Some(window) = self.window.as_mut().filter(|_| self.counted != Some(revision)) else { return };
        self.counted = Some(revision);
        let (daily, tracks) = (ctx.state.pending.daily_tasks(), ctx.state.pending.reward_tracks().to_vec());
        let boot = ctx.state.boot.as_ref();
        sync_tracks(window, &self.template, &tracks, |key| boot.and_then(|b| b.gamedata.texts.get(key)));
        let names: Vec<String> =
            tracks.iter().map(|t| if t.track == INTRODUCTION { t.track.clone() } else { format!("{TRACK_PREFIX}{}", t.track) }).collect();
        let mut counts = vec![(ProgressionItem::DailyTasks.name(), daily)];
        if !tracks.iter().any(|t| t.track == INTRODUCTION) {
            counts.push((INTRODUCTION, 0));
        }
        counts.extend(names.iter().map(String::as_str).zip(tracks.iter().map(|t| t.claimable)));
        submenu::count(ctx, window, &counts);
    }
}

impl Module<Client> for ProgMenu {
    fn event(&mut self, ctx: &mut Ctx, event: &Event) {
        match *event {
            Event::Toolbar(ToolbarIcon::Progression) => self.visible = !self.visible,
            Event::Toolbar(_) => self.visible = false,
            Event::Hover { x, y } => {
                let Some(window) = self.window.as_mut().filter(|_| self.visible) else { return };
                let hovered = item_at(window, x as i32, y as i32);
                if hovered != self.hovered {
                    if let Some(old) = &self.hovered {
                        highlight(window, old, false);
                    }
                    if let Some(new) = &hovered {
                        highlight(window, new, true);
                    }
                    self.hovered = hovered;
                }
            }
            Event::Click { x, y } => {
                let Some(window) = self.window.as_ref().filter(|_| self.visible) else { return };
                let Some(name) = item_at(window, x as i32, y as i32) else { return };
                self.visible = false;
                if let Some(track) = name.strip_prefix(TRACK_PREFIX) {
                    ctx.emit(Event::ClientLink(format!("reward_track/open/{track}")));
                } else if let Some(item) = ProgressionItem::ALL.into_iter().find(|i| i.name() == name) {
                    ctx.emit(link(item).map_or(Event::Progression(item), |link| Event::ClientLink(link.to_owned())));
                }
            }
            _ => {}
        }
    }

    fn draw(&mut self, ctx: &mut Ctx, frame: &mut Frame) {
        self.visible |= ctx.state.spotlight.opens(ProgressionItem::ALL.map(ProgressionItem::name));
        if !self.visible {
            return;
        }
        if self.window.is_none() {
            self.build(ctx);
        }
        self.refresh(ctx);
        let state = &mut *ctx.state;
        let (Some(window), Some(boot)) = (self.window.as_mut(), state.boot.as_ref()) else { return };
        submenu::place(window, state.screen.height as i32);
        WindowPainter::new(&boot.content.ui, &mut state.assets, &mut state.text, &mut frame.overlay).window(window, &mut state.ui);
        state.spotlight.offer(Source::ProgressionMenu, window);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reward_tracks_sit_before_the_spacer_and_leave_with_their_track() {
        let named = |name: &str, children: Vec<Node>| Node { name: name.into(), children, ..Node::default() };
        let introduction =
            named(INTRODUCTION, vec![named("introduction_icon_color", vec![]), named(FIELD_TEXT, vec![]), named("introduction_icon_grey", vec![])]);
        let mut window = Window::new(named("buttons", vec![named(ITEMS, vec![introduction.clone(), named("spacer", vec![])])]));
        let names = |w: &Window| w.root.find(ITEMS).unwrap().children.iter().map(|c| c.name.to_string()).collect::<Vec<_>>();
        let track = |id: &str| TrackRewards { track: id.into(), claimable: 0 };
        sync_tracks(&mut window, &introduction, &[track(INTRODUCTION), track("spring")], |key| Some(key.to_uppercase()));
        assert_eq!(names(&window), ["introduction", "rewardtrack_spring", "spacer"]);
        assert!(window.root.find("rewardtrack_spring_icon_grey").is_some());
        assert_eq!(window.root.find("rewardtrack_spring").unwrap().find(FIELD_TEXT).unwrap().caption, "WIDGET.PROGMENU.REWARDTRACK.SPRING");
        sync_tracks(&mut window, &introduction, &[track("summer")], |_| None);
        assert_eq!(names(&window), ["introduction", "rewardtrack_summer", "spacer"]);
    }
}
