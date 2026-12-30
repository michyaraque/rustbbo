use plugins::actions::{Argument, Panel, Place};
use plugins::objects::User;
use plugins::windows::Page;
use proto::messages::UnitKind;
use ui::guests::Room;
use ui::skin::Rect;
use ui::window::WindowId;

use super::desk::things::{bot_of, furni_id, furni_of, pet_of};
use super::fixtures::Spot;
use super::people::{look, user_of, user_with_id};
use super::running::Running;
use super::window::{Home, PluginWindow, StripPlace};
use super::{Plugins, pages};
use crate::engine::extensions::{Extension, Extensions};
use crate::engine::pick::Target;
use crate::host::{Ctx, State};
use crate::scene::selection::select;

const GAP: i32 = 4;
const MARGIN: i32 = 14;
const BAR: i32 = 50;
const CHAT_TOP: i32 = 100;
const STRIP_GAP: i32 = 8;
const NOBODY_HERE: i32 = -1;

struct Wanted {
    spot: Spot,
    home: Home,
    title: String,
    given: Argument,
}

struct Section {
    page: Page,
    host: WindowId,
    rect: Rect,
}

fn home_of(place: &Place) -> Option<Home> {
    match place {
        Place::Panel { at: Panel::Side, .. } => Some(Home::Side),
        Place::Panel { at: Panel::Bottom, .. } => Some(Home::Bottom),
        Place::Panel { at, .. } => Some(Home::Stand(*at)),
        Place::Tab { at: Page::Settings, .. } => None,
        Place::Tab { at, .. } => Some(Home::Page(*at)),
        _ => None,
    }
}

fn shown_profile(state: &State) -> Option<User> {
    let profile = state.additions.profile.as_ref()?;
    let stranger = || User {
        index: NOBODY_HERE,
        id: profile.id,
        name: profile.name.clone(),
        motto: profile.motto.clone(),
        look: look(&profile.figure, ""),
        is_me: state.me.as_ref().is_some_and(|me| me.id == profile.id),
        is_friend: state.friends.get(&profile.id).is_some(),
        is_ignored: state.social.is_ignored(profile.id),
        ..User::default()
    };
    Some(user_with_id(state, profile.id).unwrap_or_else(stranger))
}

fn given_in(state: &State, home: Home) -> Option<Argument> {
    match (home, state.selected) {
        (Home::Side | Home::Bottom, _) => state.room.is_some().then_some(Argument::Nothing),
        (Home::Page(Page::Profile), _) => shown_profile(state).map(Argument::User),
        (Home::Page(page), _) => pages::window_of(&state.ui.roll, page).map(|_| Argument::Nothing),
        (Home::Stand(Panel::Furni), Some(target)) => furni_of(state, furni_id(target)?).map(Argument::Furni),
        (Home::Stand(Panel::User), Some(Target::Unit(index))) => user_of(state, index).map(Argument::User),
        (Home::Stand(Panel::Pet), Some(Target::Unit(index))) => pet_of(state, index).map(Argument::Pet),
        (Home::Stand(Panel::Bot), Some(Target::Unit(index))) => bot_of(state, index).map(Argument::Bot),
        _ => None,
    }
}

fn over_the_chat((width, height): (i32, i32), chat: Option<(Rect, i32)>) -> (i32, i32) {
    let (middle, top) = chat.map_or((width / 2, height - CHAT_TOP), |(input, top)| (input.x + input.w / 2, top));
    (middle, top.min(height - BAR) - STRIP_GAP)
}

fn height_of<'w>(windows: impl Iterator<Item = &'w PluginWindow>) -> i32 {
    windows.map(|window| window.size().1 + GAP).sum()
}

impl Plugins {
    pub(super) fn panels(&self) -> impl Iterator<Item = (&str, Home)> {
        let actions = self.running.iter().flat_map(Running::actions);
        actions.flat_map(|action| action.places.iter().filter_map(home_of).map(|home| (action.name.as_ref(), home)))
    }

    pub(super) fn select_for_panel(&self, ctx: &mut Ctx, name: &str) -> bool {
        let Some((_, home)) = self.panels().find(|(known, _)| name.is_empty() || *known == name) else { return false };
        let state = &*ctx.state;
        if let Home::Page(page) = home {
            if pages::window_of(&state.ui.roll, page).is_none() {
                pages::opening(page).into_iter().for_each(|event| ctx.emit(event));
            }
            return true;
        }
        let first =
            |is_wanted: &dyn Fn(i32) -> bool| state.units.map.keys().copied().filter(|&index| is_wanted(index)).min().map(Target::Unit);
        let is = |index: i32, kind: UnitKind| state.units.get(index).is_some_and(|unit| unit.info.kind == kind);
        let target = match home {
            _ if state.selected.is_some() => None,
            Home::Stand(Panel::User) => first(&|index| user_of(state, index).is_some_and(|user| !user.is_me)),
            Home::Stand(Panel::Pet) => first(&|index| is(index, UnitKind::Pet)),
            Home::Stand(Panel::Bot) => first(&|index| is(index, UnitKind::Bot) || is(index, UnitKind::RentableBot)),
            Home::Stand(Panel::Furni) => state.furni.floor.keys().min().map(|&id| Target::Furni(id)),
            _ => None,
        };
        if let Some(target) = target {
            select(ctx, target);
        }
        true
    }

    fn wanted_panels(&mut self, ctx: &mut Ctx) -> Vec<Wanted> {
        let mut wanted = Vec::new();
        for spot in self.spots(|place| home_of(place).is_some()) {
            let Some(Place::Panel { label, .. } | Place::Tab { label, .. }) = self.place_at(&spot) else { continue };
            let Some(home) = self.place_at(&spot).as_ref().and_then(home_of) else { continue };
            let Some(given) = given_in(ctx.state, home) else { continue };
            let plugin = &mut self.running[spot.plugin];
            if plugin.offer(ctx, spot.action, spot.place, given.clone()).is_shown {
                let title = plugin.cover().phrases().say(&label);
                wanted.push(Wanted { spot, home, title, given });
            }
        }
        wanted
    }

    pub(super) fn settle_panels(&mut self, ctx: &mut Ctx) {
        let mut wanted = self.wanted_panels(ctx);
        for window in (0..self.interface.windows.len()).rev() {
            let PluginWindow { plugin, action, home: Some(home), .. } = &self.interface.windows[window] else { continue };
            let found = wanted.iter().position(|wanted| {
                (wanted.spot.action, wanted.home) == (*action, *home) && self.running[wanted.spot.plugin].about().id == *plugin
            });
            match found.map(|found| wanted.remove(found)) {
                Some(found) => self.interface.windows[window].given = found.given,
                None => {
                    let closed = self.interface.windows.remove(window);
                    self.remember(&closed.plugin, closed.action, closed.kept_place());
                    closed.leave(ctx);
                }
            }
        }
        for Wanted { spot: Spot { plugin, action, .. }, home, title, given } in wanted {
            let (widgets, wishes) = self.running[plugin].view(ctx, action, given.clone(), None);
            let card =
                widgets.and_then(|widgets| PluginWindow::card(ctx, self.running[plugin].cover(), action, (title, home), given, widgets));
            let strip = self.running[plugin].window_place(action).filter(|_| home == Home::Bottom).map(StripPlace::read);
            self.interface.windows.extend(card.map(|mut card| {
                card.settle_strip(strip.unwrap_or_default());
                card
            }));
            if !wishes.is_empty() {
                self.grant(ctx, plugin, wishes);
            }
        }
    }

    fn at(&self, is_wanted: impl Fn(Home) -> bool) -> impl Iterator<Item = &PluginWindow> {
        self.interface.windows.iter().filter(move |window| window.home.is_some_and(&is_wanted))
    }

    fn sections(&self, state: &State) -> Vec<Section> {
        let mut found: Vec<Section> = Vec::new();
        for window in self.at(|home| matches!(home, Home::Page(_))) {
            let Some(Home::Page(page)) = window.home else { continue };
            if found.iter().any(|section| section.page == page) {
                continue;
            }
            let host = pages::window_of(&state.ui.roll, page);
            let section = host.and_then(|host| Some(Section { page, host, rect: state.ui.rect_of(host)? }));
            found.extend(section);
        }
        found
    }

    pub(super) fn place_cards(&mut self, ctx: &mut Ctx) {
        let left = Extensions::left(ctx.state.screen.width);
        let column = height_of(self.at(|home| home == Home::Side));
        if column > 0 {
            ctx.state.extensions.attach(Extension::Added, column);
        } else {
            ctx.state.extensions.detach(Extension::Added);
        }
        ctx.state.additions.stand.asked = (height_of(self.at(|home| matches!(home, Home::Stand(_)))) - GAP).max(0);
        let sections = self.sections(ctx.state);
        self.fit_sections(ctx, &sections);
        let rooms: Vec<Room> = sections
            .iter()
            .map(|section| Room::new(section.host, height_of(self.at(|home| home == Home::Page(section.page))) + MARGIN - GAP))
            .collect();
        ctx.state.ui.guests.floor = BAR;
        ctx.state.ui.guests.ask(rooms.iter().copied());
        let mut below = ctx.state.extensions.top(Extension::Added);
        let stand = ctx.state.additions.stand.given;
        let mut in_stand = ctx.state.additions.stand.ready();
        let mut in_pages: Vec<(Page, Option<(i32, i32)>)> = sections
            .iter()
            .zip(&rooms)
            .map(|(section, room)| {
                let is_made = ctx.state.ui.guests.is_made(section.host);
                (section.page, is_made.then_some((section.rect.x + MARGIN, section.rect.y + section.rect.h - room.height)))
            })
            .collect();
        let mut seated = Vec::new();
        let now = ctx.time();
        let (screen, hud) = (ctx.state.screen.size(), &ctx.state.hud);
        let mut strips = over_the_chat(screen, hud.chat_input.zip(hud.chat_top));
        for window in &mut self.interface.windows {
            let height = window.size().1 + GAP;
            match window.home {
                Some(Home::Side) => {
                    window.is_hidden = below.is_none();
                    if let Some(top) = &mut below {
                        window.put((left, *top));
                        *top += height;
                    }
                }
                Some(Home::Stand(_)) => {
                    window.is_hidden |= stand.is_none();
                    seated.extend(stand.map(|stand| (window.id(), stand.window)));
                    if let Some(room) = &mut in_stand {
                        window.put((room.x, room.y));
                        room.y += height;
                    }
                }
                Some(Home::Page(page)) => {
                    let section = sections.iter().find(|section| section.page == page);
                    window.is_hidden |= section.is_none();
                    seated.extend(section.map(|section| (window.id(), section.host)));
                    if let Some((_, Some((x, y)))) = in_pages.iter_mut().find(|(known, _)| *known == page) {
                        window.put((*x, *y));
                        *y += height;
                    }
                }
                Some(Home::Bottom) => {
                    window.follow_fold(now);
                    window.put(window.strip_origin(strips.0, strips.1, screen));
                    window.lean_inside(screen);
                    if window.strip.corner.is_none() && !window.is_upright() {
                        strips.1 -= window.size().1 + STRIP_GAP;
                    }
                }
                None => {}
            }
        }
        ctx.state.ui.guests.seat(seated);
    }

    fn fit_sections(&mut self, ctx: &mut Ctx, sections: &[Section]) {
        let screen = ctx.state.screen.size().1;
        for section in sections {
            let count = self.at(|home| home == Home::Page(section.page)).count().max(1) as i32;
            let left = screen - (section.rect.h - ctx.state.ui.guests.height_of(section.host)) - MARGIN - BAR;
            let size = (section.rect.w - 2 * MARGIN, (left / count - GAP).max(1));
            for window in self.interface.windows.iter_mut().filter(|window| window.home == Some(Home::Page(section.page))) {
                if let Some(plugin) = self.running.iter().find(|plugin| plugin.about().id == window.plugin) {
                    window.fit(ctx, plugin.cover(), size);
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_strip_begins_over_the_chat_wherever_it_is() {
        let (screen, chat) = ((1700, 950), |x: i32, top: i32| Some((Rect::new(x, top - 60, 471, 100), top)));
        assert_eq!(over_the_chat(screen, chat(615, 850)), (850, 842));
        assert_eq!(over_the_chat(screen, chat(540, 904)), (775, 892), "the bar of the bottom is left free");
        assert_eq!(over_the_chat(screen, None), (850, 842));
    }

    #[test]
    fn the_information_of_a_furni_of_the_wall_has_sections_too() {
        use proto::wire::Writer;

        use crate::engine::Engine;
        use crate::host::Settings;
        use crate::modules::game_furni::wall_items::WallItems;
        use crate::modules::game_room::Room;

        let mut engine = Engine::new(Settings::default(), |m| {
            m.register::<Room>().register::<WallItems>();
        });
        engine.modules.load(&mut engine.state, "game_furni_wall_items").expect("it loads");
        let mut out = Vec::new();
        let mut w = Writer::begin(&mut out, 0);
        w.str("8").int(1).str(":w=3,2 l=6,58 l").str("0").int(-1).int(0).int(1).str("Tester");
        w.finish();
        engine.modules.packet(&mut engine.state, "ItemAdd", &out[6..]);
        engine.state.selected = Some(Target::WallItem(8));
        let given = given_in(&engine.state, Home::Stand(Panel::Furni));
        assert!(matches!(given, Some(Argument::Furni(furni)) if furni.id.on_wall && furni.id.number == 8));
        assert!(given_in(&engine.state, Home::Stand(Panel::User)).is_none());
    }

    #[test]
    fn a_strip_comes_back_where_and_how_it_was_left() {
        for corner in [None, Some((40, 700)), Some((0, 0))] {
            for (is_folded, is_upright) in [(false, false), (true, false), (false, true), (true, true)] {
                let place = StripPlace { corner, is_folded, is_upright };
                assert_eq!(StripPlace::read(place.saved()), place);
            }
        }
    }

    #[test]
    fn a_section_is_in_any_window_but_the_settings_which_have_pages() {
        let tab = |at| Place::Tab { at, label: "Notes".into() };
        assert_eq!((home_of(&tab(Page::Friends)), home_of(&tab(Page::Settings))), (Some(Home::Page(Page::Friends)), None));
        let panel = |at| home_of(&Place::Panel { at, label: "Notes".into() });
        assert_eq!((panel(Panel::Side), panel(Panel::Pet)), (Some(Home::Side), Some(Home::Stand(Panel::Pet))));
    }
}
