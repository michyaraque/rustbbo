mod items;
mod views;
mod window;

use framework::{Manifest, Module, ModuleDef};

use self::items::{Group, Item, Preview};
use self::window::{CatalogueWindow, Click};
use crate::additions::CATALOGUE_LINK;
use crate::host::{Client, Ctx, Event, Focus, Frame, State};
use crate::modules::game_sound::SoundRequest;
use crate::search::fuzzy::{self, Match, Query};
use crate::windows::dialog::{Caret, show_input};
use crate::windows::{WindowPainter, panel};

const NAME: &str = "client_plugins_catalogue";
const SEARCH: &str = "catalogue_search";
const FURNI: &str = "Furni";
const FEWEST_LETTERS: usize = 2;
const MOST_FURNI: usize = 200;
const HELP: &str = "Click something to copy it. Furni are found by their name.";

/// The window for those who write plugins, with everything the API has.
#[derive(Default)]
pub struct Catalogue {
    view: Option<CatalogueWindow>,
    groups: Vec<Group>,
    chosen: usize,
    search: String,
    furni: Vec<Item>,
    found: Vec<Found>,
    drag: panel::Drag,
}

/// Where something that is shown comes from.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Found {
    Api { group: usize, item: usize },
    Furni(usize),
}

impl ModuleDef<Client> for Catalogue {
    const MANIFEST: Manifest =
        Manifest::new(NAME).views(views::VIEWS).describe("Catalogue of the API for those who write plugins").autoload(901).layer(121);
}

fn furni_named(state: &State, words: &str) -> Vec<(Match, Item)> {
    let Some(boot) = state.boot.as_ref().filter(|_| words.trim().chars().count() >= FEWEST_LETTERS) else { return Vec::new() };
    let mut query = Query::new(words);
    let kinds = boot.gamedata.furnidata.types().map(|(kind, _)| kind);
    let mut found: Vec<_> = kinds.filter_map(|kind| Some((query.find_in([&*kind.name, &*kind.classname], [])?, kind))).collect();
    fuzzy::keep_best(&mut found);
    found.sort_by_key(|(rank, kind)| (*rank, kind.name.len(), &kind.classname));
    found.into_iter().take(MOST_FURNI).map(|(rank, kind)| (rank, items::furni(kind))).collect()
}

/// What has the words, the closest first: things of the API and the furni that were found.
fn matching(groups: &[Group], furni: &[Match], words: &str) -> Vec<Found> {
    let mut query = Query::new(words);
    let mut found: Vec<_> = furni.iter().enumerate().map(|(index, rank)| (*rank, Found::Furni(index))).collect();
    for (group, from) in groups.iter().enumerate() {
        for (item, about) in from.items.iter().enumerate() {
            if let Some(rank) = query.find_in([about.code.as_str()], [about.detail.as_ref()]) {
                found.push((rank, Found::Api { group, item }));
            }
        }
    }
    fuzzy::keep_best(&mut found);
    found.sort_by_key(|(rank, _)| *rank);
    found.into_iter().map(|(_, found)| found).collect()
}

impl Found {
    fn item<'a>(self, groups: &'a [Group], furni: &'a [Item]) -> Option<&'a Item> {
        match self {
            Self::Api { group, item } => groups.get(group)?.items.get(item),
            Self::Furni(index) => furni.get(index),
        }
    }
}

impl Catalogue {
    fn open(&mut self, ctx: &mut Ctx) {
        if let Some(view) = &self.view {
            return ctx.state.ui.activate(view.window.id());
        }
        self.view = CatalogueWindow::open(ctx.state);
        self.groups = items::groups();
        ctx.state.focus = Some(Focus::new(NAME, SEARCH, ""));
        self.write(ctx.state);
        self.say(HELP);
    }

    fn close(&mut self, ctx: &mut Ctx) {
        *self = Self::default();
        if ctx.state.focus.as_ref().is_some_and(|focus| focus.owner == NAME) {
            ctx.state.focus = None;
        }
    }

    fn say(&mut self, text: &str) {
        if let Some(view) = &mut self.view {
            view.window.caption("catalogue_status", text);
        }
    }

    /// Finds what is shown: the group that is chosen, or everything with the words.
    fn write(&mut self, state: &State) {
        let is_searching = !self.search.trim().is_empty();
        let (ranks, furni): (Vec<_>, Vec<_>) = furni_named(state, &self.search).into_iter().unzip();
        self.furni = furni;
        self.found = match self.groups.get(self.chosen) {
            _ if is_searching => matching(&self.groups, &ranks, &self.search),
            Some(group) => (0..group.items.len()).map(|item| Found::Api { group: self.chosen, item }).collect(),
            None => Vec::new(),
        };
        let Some(view) = &mut self.view else { return };
        let groups = self.groups.iter().map(|group| (group.name, group.items.len())).chain([(FURNI, 0)]);
        view.show_groups(groups, (!is_searching).then_some(self.chosen));
        view.show_count(self.found.len());
    }

    fn click(&mut self, ctx: &mut Ctx, path: &[String]) {
        if panel::is_close(path) {
            return self.close(ctx);
        }
        if panel::has(path, SEARCH) {
            ctx.state.focus = Some(Focus::new(NAME, SEARCH, self.search.clone()));
            return;
        }
        let item = |index: usize| self.found.get(index)?.item(&self.groups, &self.furni);
        match Click::of(path) {
            Some(Click::Group(group)) => {
                self.chosen = group;
                self.search.clear();
                ctx.state.focus = Some(Focus::new(NAME, SEARCH, ""));
                self.write(ctx.state);
                let is_furni = group == self.groups.len();
                self.say(if is_furni { "Write the name of a furni above." } else { HELP });
            }
            Some(Click::Copy(index)) => {
                if let Some(code) = item(index).map(|item| item.code.clone()) {
                    self.say(&format!("Copied: {code}"));
                    ctx.state.clipboard = Some(code);
                }
            }
            Some(Click::Listen(index)) => {
                if let Some(Preview::Sound(cue)) = item(index).map(|item| &item.preview) {
                    ctx.emit(Event::Sound(SoundRequest::Play(*cue)));
                }
            }
            None => {}
        }
    }
}

impl Module<Client> for Catalogue {
    fn update(&mut self, ctx: &mut Ctx, _: f32) {
        if self.view.is_none() {
            return;
        }
        if !ctx.state.additions.is_for_developers {
            return self.close(ctx);
        }
        if let Some(focus) = ctx.state.focus.as_ref().filter(|focus| focus.is(NAME, SEARCH) && focus.text != self.search) {
            self.search.clone_from(&focus.text);
            self.write(ctx.state);
        }
    }

    fn event(&mut self, ctx: &mut Ctx, event: &Event) {
        if matches!(event, Event::ClientLink(link) if link == CATALOGUE_LINK) {
            return if ctx.state.additions.is_for_developers {
                self.open(ctx)
            };
        }
        let Some(view) = &mut self.view else { return };
        match *event {
            Event::Press { x, y } => {
                self.drag.press(&view.window, &ctx.state.ui, x as i32, y as i32);
            }
            Event::Hover { x, y } => self.drag.hover(&mut view.window, x as i32, y as i32),
            Event::Release { .. } => self.drag.release(),
            Event::Wheel { steps, x, y } => {
                if view.window.accepts(&ctx.state.ui, x as i32, y as i32) {
                    panel::wheel(&mut view.window, steps, x as i32, y as i32);
                }
            }
            Event::Click { x, y } => {
                if let Some(path) = panel::clicked(&view.window, &ctx.state.ui, x as i32, y as i32) {
                    self.click(ctx, &path);
                }
            }
            _ => {}
        }
    }

    fn draw(&mut self, ctx: &mut Ctx, frame: &mut Frame) {
        let (Some(view), Some(boot)) = (&mut self.view, ctx.state.boot.clone()) else { return };
        let state = &mut *ctx.state;
        view.fit(state.screen.size());
        view.refresh(state, |index| self.found.get(index)?.item(&self.groups, &self.furni));
        let editing = state.focus.as_ref().filter(|focus| focus.is(NAME, SEARCH));
        show_input(&mut view.window, SEARCH, &self.search, Caret::of(editing));
        WindowPainter::new(&boot.content.ui, &mut state.assets, &mut state.text, &mut frame.overlay)
            .window(&mut view.window, &mut state.ui);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_words_are_searched_in_the_whole_api() {
        let groups = items::groups();
        let codes = |words: &str| -> Vec<String> {
            matching(&groups, &[], words).into_iter().filter_map(|found| found.item(&groups, &[])).map(|item| item.code.clone()).collect()
        };
        assert!(codes("cuckoo").contains(&"Sound::CuckooClock".to_owned()));
        assert!(codes("walk").contains(&"Me.walk".to_owned()));
        assert!(codes("zzzzqqqq").is_empty());
    }
}
