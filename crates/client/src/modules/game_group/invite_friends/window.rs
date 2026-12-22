use avatar::compose::Composer;
use avatar::figure::{FigureEntry, parse_figure};
use proto::messages::Friend;
use render::Quad;
use ui::layout::Node;
use ui::window::Window;

use super::ledger::{InviteState, Ledger};
use crate::content::localization::fill;
use crate::host::{Ctx, Frame, State};
use crate::imaging::portrait::{FaceIcon, Faces};
use crate::windows::dialog::{Caret, Dialog, show_input};
use crate::windows::{WindowPainter, autosize, disable_section, lists};

const VIEW: &str = "group_invite_friends";
const LIST: &str = "friends_list";
const ROW_PREFIX: &str = "friend_row_";
const FACE_PREFIX: &str = "friend_face_";
const FACE: &str = "face_bitmap";
const NAME_TEXT: &str = "friend_name";
const INVITE: &str = "invite";
const PROFILE: &str = "profile_region";
const INPUT: &str = "search_input";
const PLACEHOLDER: &str = "search_placeholder";
const PREVIOUS: &str = "previous";
const NEXT: &str = "next";
const PAGE_SIZE: usize = 50;
const SPARE_WIDTH: i32 = 10;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Click {
    Close,
    Search,
    Previous,
    Next,
    Profile(usize),
    Invite(usize),
}

pub fn classify(path: &[String]) -> Option<Click> {
    let row = path.iter().find_map(|part| part.strip_prefix(ROW_PREFIX)?.parse().ok());
    path.iter().rev().find_map(|part| {
        Some(match part.as_str() {
            "header_button_close" => Click::Close,
            INPUT => Click::Search,
            PREVIOUS => Click::Previous,
            NEXT => Click::Next,
            PROFILE => Click::Profile(row?),
            INVITE => Click::Invite(row?),
            _ => return None,
        })
    })
}

struct Face {
    slot: String,
    figure: Vec<FigureEntry>,
    quads: Vec<Quad>,
    complete: bool,
}

impl Face {
    fn new(index: usize, figure: &str) -> Self {
        Self { slot: format!("{FACE_PREFIX}{index}"), figure: parse_figure(figure), quads: Vec::new(), complete: false }
    }
}

struct Person {
    id: i32,
    name: String,
    figure: String,
}

pub struct InviteWindow {
    pub dialog: Dialog,
    pub group_id: i32,
    template: Node,
    people: Vec<Person>,
    page: usize,
    search: String,
    faces: Vec<Face>,
    faces_epoch: u64,
    composer: Composer,
    dirty: bool,
}

fn page_count(people: usize) -> usize {
    people.div_ceil(PAGE_SIZE).max(1)
}

fn matching(friends: impl Iterator<Item = Person>, search: &str) -> Vec<Person> {
    let wanted = search.trim().to_lowercase();
    let mut people: Vec<Person> = friends.filter(|person| person.name.to_lowercase().contains(&wanted)).collect();
    people.sort_by_cached_key(|person| person.name.to_lowercase());
    people
}

fn person(friend: &Friend) -> Person {
    Person { id: friend.id, name: friend.name.clone(), figure: friend.figure.clone() }
}

impl InviteWindow {
    pub fn open(ctx: &mut Ctx) -> Option<Self> {
        let mut window = Window::new(ctx.state.instantiate(VIEW)?);
        let template = lists::items_mut(&mut window.root, LIST)?.children.drain(..).next()?;
        Some(Self {
            dialog: Dialog::new(window),
            group_id: 0,
            template,
            people: Vec::new(),
            page: 0,
            search: String::new(),
            faces: Vec::new(),
            faces_epoch: 0,
            composer: Composer::default(),
            dirty: true,
        })
    }

    pub fn is_shown(&self) -> bool {
        self.dialog.window.visible
    }

    pub fn show(&mut self, ctx: &mut Ctx, group_id: i32, group_name: &str, ledger: &Ledger) {
        self.group_id = group_id;
        self.page = 0;
        self.search.clear();
        self.dialog.window.caption("group_name", group_name);
        self.reload(ctx, ledger);
        self.dialog.window.visible = true;
        ctx.state.ui.activate(self.dialog.window.id());
    }

    pub fn hide(&mut self) {
        self.dialog.window.visible = false;
        self.dialog.release();
    }

    pub fn search(&self) -> &str {
        &self.search
    }

    pub fn set_search(&mut self, ctx: &Ctx, search: &str, ledger: &Ledger) {
        search.clone_into(&mut self.search);
        self.page = 0;
        self.reload(ctx, ledger);
    }

    pub fn reload(&mut self, ctx: &Ctx, ledger: &Ledger) {
        self.people = matching(ctx.state.friends.values().map(person), &self.search);
        self.page = self.page.min(page_count(self.people.len()) - 1);
        self.show_page(ctx, ledger);
    }

    pub fn renew(&mut self, ctx: &Ctx, ledger: &Ledger) {
        let friends = &ctx.state.friends;
        let known = self.people.iter().all(|person| friends.get(&person.id).is_some_and(|friend| friend.name == person.name));
        if !known {
            return self.reload(ctx, ledger);
        }
        for (index, person) in self.people.iter_mut().enumerate() {
            let Some(friend) = friends.get(&person.id).filter(|friend| friend.figure != person.figure) else { continue };
            person.figure.clone_from(&friend.figure);
            let face = index.checked_sub(self.page * PAGE_SIZE).and_then(|row| Some((row, self.faces.get_mut(row)?)));
            if let Some((row, face)) = face {
                *face = Face::new(row, &friend.figure);
            }
        }
    }

    fn row(&self, index: usize, person: &Person) -> Node {
        let mut row = self.template.clone();
        row.name = format!("{ROW_PREFIX}{index}").into();
        if let Some(name) = row.find_mut(NAME_TEXT) {
            name.caption.clone_from(&person.name);
        }
        if let Some(face) = row.find_mut(FACE) {
            face.name = format!("{FACE_PREFIX}{index}").into();
        }
        row
    }

    fn show_page(&mut self, ctx: &Ctx, ledger: &Ledger) {
        let shown = self.people.iter().skip(self.page * PAGE_SIZE).take(PAGE_SIZE);
        let rows: Vec<Node> = shown.clone().enumerate().map(|(index, person)| self.row(index, person)).collect();
        self.faces = shown.enumerate().map(|(index, person)| Face::new(index, &person.figure)).collect();
        let (empty, pages) = (rows.is_empty(), page_count(self.people.len()));
        let window = &mut self.dialog.window;
        if let Some(items) = lists::items_mut(&mut window.root, LIST) {
            items.children = rows;
            items.scroll = 0;
        }
        window.show("empty", empty);
        for (name, disabled) in [(PREVIOUS, self.page == 0), (NEXT, self.page + 1 >= pages)] {
            if let Some(button) = window.node_mut(name) {
                disable_section(button, disabled);
            }
        }
        if let Some(boot) = ctx.state.boot.as_ref() {
            let text = boot.gamedata.texts.get("groups.invite_friends.page").unwrap_or_default();
            let text = fill(&fill(&text, "page", &(self.page + 1).to_string()), "pages", &pages.to_string());
            window.caption("page", text);
        }
        self.show_states(ctx, ledger);
        self.dirty = true;
    }

    pub fn show_states(&mut self, ctx: &Ctx, ledger: &Ledger) {
        let Some(boot) = ctx.state.boot.as_ref() else { return };
        let Some(items) = lists::items_mut(&mut self.dialog.window.root, LIST) else { return };
        let shown = self.people.iter().skip(self.page * PAGE_SIZE);
        for (row, person) in items.children.iter_mut().zip(shown) {
            let Some(button) = row.find_mut(INVITE) else { continue };
            let state = ledger.state(self.group_id, person.id);
            let key = match state {
                InviteState::Open => "groups.invite_friends.invite",
                InviteState::Sending => "groups.invite_friends.sending",
                InviteState::Sent => "groups.invite_friends.sent",
            };
            button.set_caption(&boot.gamedata.texts.get(key).unwrap_or_default());
            disable_section(button, state != InviteState::Open);
        }
    }

    pub fn turn(&mut self, ctx: &Ctx, by: isize, ledger: &Ledger) {
        let page = self.page.checked_add_signed(by);
        if let Some(page) = page.filter(|&page| page < page_count(self.people.len())) {
            self.page = page;
            self.show_page(ctx, ledger);
        }
    }

    pub fn friend_at(&self, row: usize) -> Option<i32> {
        self.people.get(self.page * PAGE_SIZE + row).map(|person| person.id)
    }

    pub fn show_search(&mut self, caret: Caret) {
        show_input(&mut self.dialog.window, INPUT, &self.search, caret);
        self.dialog.window.show(PLACEHOLDER, self.search.is_empty());
    }

    fn draw_faces(&mut self, state: &mut State) {
        let Some(boot) = state.boot.as_ref() else { return };
        let Some(viewport) = self.dialog.window.rect_of(LIST) else { return };
        let epoch = state.assets.epoch();
        if std::mem::replace(&mut self.faces_epoch, epoch) != epoch {
            self.faces.iter_mut().for_each(|face| face.complete = false);
        }
        let mut faces = Faces { avatar: &boot.content.avatar, gamedata: &boot.gamedata, assets: &mut state.assets };
        for face in self.faces.iter_mut().filter(|face| !face.complete && !face.figure.is_empty()) {
            if self.dialog.window.rect_of(&face.slot).is_some_and(|area| !area.intersect(viewport).is_empty()) {
                face.complete = faces.icon(&mut self.composer, &face.figure, FaceIcon::FriendBar, &mut face.quads);
            }
        }
    }

    pub fn draw(&mut self, ctx: &mut Ctx, frame: &mut Frame) {
        if !self.is_shown() {
            return;
        }
        self.dialog.place(ctx);
        let state = &mut *ctx.state;
        let Some(boot) = state.boot.clone() else { return };
        let window = &mut self.dialog.window;
        if std::mem::take(&mut self.dirty) {
            autosize(window, &boot.content.ui, &mut state.text);
            let spare = if lists::shows_scroll_bar(&window.root, LIST) { 0 } else { SPARE_WIDTH };
            lists::set_row_width(&mut window.root, LIST, self.template.rect.w + spare);
            window.arrange();
        }
        self.draw_faces(state);
        let faces: Vec<(&str, &[Quad])> = self.faces.iter().map(|face| (face.slot.as_str(), face.quads.as_slice())).collect();
        WindowPainter::new(&boot.content.ui, &mut state.assets, &mut state.text, &mut frame.overlay)
            .with_bitmaps(&faces)
            .window(&mut self.dialog.window, &mut state.ui);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn people(names: &[&str]) -> Vec<Person> {
        let named = |(id, name): (usize, &&str)| Person { id: id as i32, name: (*name).to_owned(), figure: String::new() };
        names.iter().enumerate().map(named).collect()
    }

    #[test]
    fn friends_are_sorted_and_found_in_any_case() {
        let found: Vec<String> =
            matching(people(&["vera", "Alma", "Bruno", "alvaro"]).into_iter(), " AL ").into_iter().map(|person| person.name).collect();
        assert_eq!(found, ["Alma", "alvaro"]);
        assert_eq!(matching(people(&["b", "A"]).into_iter(), "")[0].name, "A");
    }

    #[test]
    fn rows_keep_their_buttons_apart() {
        let path = |parts: &[&str]| parts.iter().map(|part| (*part).to_owned()).collect::<Vec<_>>();
        assert_eq!(classify(&path(&["group_invite_friends", "friend_row_3", "invite"])), Some(Click::Invite(3)));
        assert_eq!(classify(&path(&["group_invite_friends", "friend_row_3", "profile_region", "friend_face_3"])), Some(Click::Profile(3)));
        assert_eq!(classify(&path(&["group_invite_friends", "next"])), Some(Click::Next));
        assert_eq!((page_count(0), page_count(50), page_count(51)), (1, 1, 2));
    }
}
