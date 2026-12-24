mod model;

use assets::gamedata::Variables;
use proto::messages::{
    FurniRoom, GetExtendedProfile, GetFurniByRoomInventory, GuestRoomResult, PickUpAllItemsFromRoom, PickUpAllResult, parse_furni_rooms,
};
use proto::wire::Reader;
use ui::layout::{Node, TOOL_TIP_CAPTION};
use ui::param::INPUT_PROCESSOR;
use ui::skin::State as Look;

use self::model::{Ownership, PickUp, RoomShelf, Status, Tick};
use super::holiday::text;
use super::view::{Category, Click, InventoryView, Menu, has};
use super::{Inventory, NAME};
use crate::content::localization::Params;
use crate::host::{Alert, AlertKind, ConfirmAction, Ctx, Event, State};
use crate::imaging::room_thumbnail::ThumbnailSource;
use crate::windows::lazy_list::LazyList;
use crate::windows::lists;

pub const ROOMS: &str = "FurniByRoomInventory";
pub const PICKED_UP: &str = "PickUpAllItemsFromRoomResult";
pub const FILTER_FIELD: &str = "room_filter";
pub const OWNERSHIP: &str = "room_ownership";
const ENABLED: &str = "enable_furni_by_room_fetching";
const LIST: &str = "room_list";
const HEADER: &str = "room_list_header";
const ROW_PREFIX: &str = "room_";
const SEARCH: &str = "room_search";
const SEARCH_HINT: &str = "room_search_hint";
const CLEAR_SEARCH: &str = "clear_room_search";
const VISIT: &str = "visit_room";
const PICK_UP: &str = "pickup_furni";
const OWNER_LINK: &str = "room_owner_link";
const OWNER: &str = "room_owner";
const STATUS: &str = "room_list_status";
const PARTS: [&str; 3] = [LIST, "room_details", "room_table"];
const THUMBNAIL: &str = "room_thumbnail";
const STRIPES: [u32; 2] = [0xFC_FBF7, 0xEE_EDE6];
const HOVERED: u32 = 0xE0_EBEF;
const LAYOUT_PASSES: usize = 3;

const TITLE: (&str, &str) = ("inventory.furnibyroom.title", "By Room");
const PICK_UP_LABEL: (&str, &str) = ("inventory.furnibyroom.pickupfurnifromhere", "Pick up furni from here");
const PICK_UP_QUESTION: (&str, &str) =
    ("inventory.furnibyroom.pickupall.description", "Are you sure you want to pick up all your furni from %roomname%?");
const FROZEN: (&str, &str) = ("inventory.furnibyroom.frozen", "This room is closed to any sort of activity.");
const ERROR_TITLE: (&str, &str) = ("generic.error_title", "Oops!");
const ERROR: (&str, &str) = ("generic.error", "Something went wrong.");
const CAPTIONS: [(&str, (&str, &str)); 5] = [
    ("room_header", ("inventory.furnibyroom.roomname", "Room name")),
    ("items_header", ("inventory.furnibyroom.items", "Items")),
    (VISIT, ("inventory.furni.gotoroom", "Go to room")),
    (PICK_UP, PICK_UP_LABEL),
    (SEARCH_HINT, ("navigator.filter.input.placeholder", "Filter rooms by…")),
];
const TOOL_TIPS: [(&str, (&str, &str)); 2] =
    [(SEARCH, ("generic.search", "Search")), (OWNER_LINK, ("navigator.tooltip.roominfo.owner", "Room owner"))];
const FILTERS: [(&str, &str); 3] = [
    ("inventory.furni.filter.main.all", "All"),
    ("inventory.furnibyroom.filter.own", "Your rooms"),
    ("inventory.furnibyroom.filter.other", "Other rooms"),
];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RoomClick {
    Row(usize),
    Visit,
    Owner,
    PickUp,
}

#[derive(Default)]
pub struct ByRoom {
    shelf: RoomShelf,
    typed: String,
    shown_text: Option<(String, bool)>,
    template: Option<Node>,
    rows: LazyList,
    row_width: i32,
    hovered: Option<usize>,
    thumbnails: ThumbnailSource,
}

fn is_offered(variables: &Variables) -> bool {
    variables.get(ENABLED).is_none() || variables.boolean(ENABLED)
}

pub fn enabled(ctx: &Ctx) -> bool {
    ctx.state.boot.as_ref().is_some_and(|boot| is_offered(&boot.gamedata.variables))
}

pub fn classify(path: &[String]) -> Option<Click> {
    let parts = [
        (CLEAR_SEARCH, Click::ClearFilter(Category::Rooms)),
        (SEARCH, Click::Filter(Category::Rooms)),
        (VISIT, Click::Room(RoomClick::Visit)),
        (OWNER_LINK, Click::Room(RoomClick::Owner)),
        (PICK_UP, Click::Room(RoomClick::PickUp)),
    ];
    let row = || path.iter().find_map(|name| name.strip_prefix(ROW_PREFIX)?.parse().ok());
    let part = parts.into_iter().find(|(name, _)| has(path, name)).map(|(_, click)| click);
    part.or_else(|| row().map(|row| Click::Room(RoomClick::Row(row))))
}

fn status_text(state: &State, status: Status) -> String {
    let label = match status {
        Status::Failed => ("inventory.furnibyroom.load.failed", "Could not load rooms. Reopen By Room to try again."),
        Status::Loading => ("generic.loading", "Loading…"),
        Status::Empty => ("inventory.furnibyroom.empty", "None of your furniture is in a room."),
        Status::NoMatches => ("navigator.no_rooms", "No rooms found"),
        Status::Listed => return String::new(),
    };
    text(state, label)
}

fn color(row: usize, hovered: Option<usize>) -> u32 {
    if hovered == Some(row) { HOVERED } else { STRIPES[row % STRIPES.len()] }
}

fn alert_error(ctx: &mut Ctx, summary: (&str, &str)) {
    let (title, summary) = (text(ctx.state, ERROR_TITLE), text(ctx.state, summary));
    ctx.emit(Event::Alert(Alert { kind: AlertKind::Alert, title, summary }));
}

impl ByRoom {
    pub fn typed(&self) -> &str {
        &self.typed
    }

    pub fn dismiss(&mut self) {
        self.shelf.dismiss_pick_up();
    }

    fn row(&self, index: usize, room: &FurniRoom) -> Node {
        let mut row = self.template.clone().unwrap_or_default();
        let height = row.rect.h;
        row.name = format!("{ROW_PREFIX}{index}").into();
        row.resize(self.row_width, height);
        row.color = Some(color(index, self.hovered));
        if let Some(selection) = row.find_mut("selection") {
            selection.visible = self.shelf.is_selected(room.room_id);
        }
        for (name, caption) in
            [("room_name", room.room_name.clone()), ("row_owner", room.owner_name.clone()), ("furni_count", room.furni_count.to_string())]
        {
            if let Some(label) = row.find_mut(name) {
                label.caption = caption;
            }
        }
        row
    }
}

impl InventoryView {
    fn room_node(&mut self, name: &str) -> Option<&mut Node> {
        self.tab_node_mut(Category::Rooms, name)
    }

    fn room_caption(&mut self, name: &str, caption: &str) {
        if let Some(node) = self.room_node(name) {
            node.set_caption(caption);
        }
    }
}

impl Inventory {
    pub(super) fn prepare_rooms(&mut self, ctx: &Ctx) {
        let (Some(view), Some(boot)) = (self.view.as_mut(), ctx.state.boot.as_ref()) else { return };
        if !enabled(ctx) {
            return;
        }
        self.by_room.thumbnails = ThumbnailSource::new(&boot.gamedata.variables);
        view.window.show(Category::Rooms.name(), true);
        view.window.caption("furni_by_room_tab_caption", text(ctx.state, TITLE));
        for (name, label) in CAPTIONS {
            view.room_caption(name, &text(ctx.state, label));
        }
        for (name, label) in TOOL_TIPS {
            if let Some(node) = view.room_node(name) {
                node.vars.insert(TOOL_TIP_CAPTION.into(), text(ctx.state, label).into());
            }
        }
        view.populate(Menu::RoomOwner, FILTERS.iter().map(|filter| text(ctx.state, *filter)).collect(), 0);
        let rows = view.room_node(LIST).and_then(|list| lists::items_mut(list, LIST)).map(|items| std::mem::take(&mut items.children));
        self.by_room.template = rows.and_then(|rows| rows.into_iter().next());
        view.window.arrange();
    }

    pub(super) fn show_rooms(&mut self, ctx: &mut Ctx) {
        self.request_rooms(ctx);
        self.by_room.shelf.list(ctx.time());
        self.refresh_rooms(ctx);
    }

    pub(super) fn request_rooms(&mut self, ctx: &mut Ctx) {
        if enabled(ctx) && self.by_room.shelf.request(ctx.time()) {
            ctx.post(&GetFurniByRoomInventory);
        }
    }

    pub(super) fn rooms_received(&mut self, ctx: &Ctx, r: &mut Reader) {
        match parse_furni_rooms(r) {
            Ok(rooms) => {
                let me = ctx.state.me.as_ref().map_or("", |me| me.name.as_str());
                self.by_room.shelf.receive(rooms, me, ctx.time());
                self.refresh_rooms(ctx);
            }
            Err(e) => log::warn!("furni by room: {e}"),
        }
    }

    pub(super) fn room_described(&mut self, result: &GuestRoomResult) {
        if !result.enter_room && !result.forward && self.by_room.shelf.learn(&result.room) {
            self.describe_room();
        }
    }

    pub(super) fn room_emptied(&mut self, ctx: &mut Ctx, r: &mut Reader) {
        let Ok(result) = PickUpAllResult::parse(r) else { return };
        let answer = self.by_room.shelf.picked_up(result, ctx.time());
        self.describe_room();
        if answer == Some(false) {
            alert_error(ctx, ERROR);
        }
    }

    pub(super) fn tick_rooms(&mut self, ctx: &mut Ctx) {
        let now = ctx.time();
        match self.by_room.shelf.tick(now) {
            Some(Tick::Request) => {
                ctx.post(&GetFurniByRoomInventory);
                self.refresh_rooms(ctx);
            }
            Some(Tick::Failed) => self.refresh_rooms(ctx),
            Some(Tick::PickUpFailed) => {
                self.describe_room();
                alert_error(ctx, ERROR);
            }
            None => {}
        }
        let in_view = self.visible && self.current() == Category::Rooms;
        if let Some(room_id) = self.by_room.shelf.take_preview_request(now, in_view) {
            ctx.send("GetGuestRoom", |w| {
                w.int(room_id).int(0).int(0);
            });
        }
    }

    fn refresh_rooms(&mut self, ctx: &Ctx) {
        let (Some(view), by_room) = (self.view.as_mut(), &mut self.by_room) else { return };
        let status = by_room.shelf.status();
        view.set_content(Category::Rooms, &PARTS, status == Status::Listed);
        view.show_in(Category::Rooms, STATUS, status != Status::Listed);
        view.room_caption(STATUS, &status_text(ctx.state, status));
        let height = by_room.template.as_ref().map_or(0, |row| row.rect.h);
        by_room.rows.set_heights(std::iter::repeat_n(height, by_room.shelf.len()));
        if let Some(items) = view.room_node(LIST).and_then(|list| lists::items_mut(list, LIST)) {
            items.scroll = 0;
        }
        view.window.arrange();
        self.describe_room();
    }

    fn describe_room(&mut self) {
        let (Some(view), by_room) = (self.view.as_mut(), &mut self.by_room) else { return };
        let Some(room) = by_room.shelf.selected() else { return };
        let preview = by_room.shelf.preview();
        let linked = preview.is_some_and(|preview| preview.owner_id.is_some());
        view.room_caption("selected_room_name", &room.room_name);
        view.room_caption(OWNER, &room.owner_name);
        view.room_caption("room_description", preview.map_or("", |preview| &preview.description));
        if let Some(link) = view.room_node(OWNER_LINK) {
            link.params = if linked { link.params | INPUT_PROCESSOR } else { link.params & !INPUT_PROCESSOR };
        }
        if let Some(owner) = view.room_node(OWNER) {
            owner.vars.insert("underline".into(), if linked { "true" } else { "false" }.into());
        }
        if let Some(button) = view.room_node(PICK_UP) {
            button.state = if by_room.shelf.can_pick_up() { Look::Default } else { Look::Disabled };
        }
        if let Some(image) = view.room_node(THUMBNAIL) {
            image.vars.insert("asset_uri".into(), by_room.thumbnails.of_room(room.room_id).unwrap_or_default().into());
        }
        view.window.arrange();
    }

    pub(super) fn refresh_room_rows(&mut self) {
        if self.current() != Category::Rooms || self.by_room.shelf.status() != Status::Listed {
            return;
        }
        let (Some(view), by_room) = (self.view.as_mut(), &mut self.by_room) else { return };
        let mut rows = std::mem::take(&mut by_room.rows);
        for _ in 0..LAYOUT_PASSES {
            let Some(items) = view.room_node(LIST).and_then(|list| lists::items_mut(list, LIST)) else { break };
            let width = items.rect.w;
            if by_room.row_width != width {
                by_room.row_width = width;
                rows.invalidate();
            }
            let built = rows.refresh(items, |index, _| by_room.shelf.row(index).map(|room| by_room.row(index, room)).unwrap_or_default());
            if !built {
                break;
            }
            if let Some(header) = view.room_node(HEADER) {
                let height = header.rect.h;
                header.resize(width, height);
            }
            view.window.arrange();
        }
        by_room.rows = rows;
    }

    pub(super) fn hover_room(&mut self, x: i32, y: i32) {
        if self.current() != Category::Rooms {
            return;
        }
        let (Some(view), by_room) = (self.view.as_mut(), &mut self.by_room) else { return };
        let hovered = match view.window.hit(x, y).and_then(|path| super::view::classify(&path)) {
            Some(Click::Room(RoomClick::Row(row))) => Some(row),
            _ => None,
        };
        let previous = std::mem::replace(&mut by_room.hovered, hovered);
        if previous != hovered {
            for row in previous.into_iter().chain(hovered) {
                if let Some(node) = view.room_node(&format!("{ROW_PREFIX}{row}")) {
                    node.color = Some(color(row, hovered));
                }
            }
        }
    }

    pub(super) fn click_room(&mut self, ctx: &mut Ctx, click: RoomClick) {
        match click {
            RoomClick::Row(row) => {
                let Some(id) = self.by_room.shelf.row(row).map(|room| room.room_id) else { return };
                self.by_room.shelf.select(id, ctx.time());
                self.by_room.rows.invalidate();
                self.describe_room();
            }
            RoomClick::Visit => {
                if let Some(room) = self.by_room.shelf.selected() {
                    ctx.emit(Event::ClientLink(format!("navigator/goto/{}", room.room_id)));
                }
            }
            RoomClick::Owner => {
                if let Some(user_id) = self.by_room.shelf.preview().and_then(|preview| preview.owner_id) {
                    ctx.post(&GetExtendedProfile { user_id, open: true });
                }
            }
            RoomClick::PickUp => self.ask_pick_up_room(ctx),
        }
    }

    fn ask_pick_up_room(&mut self, ctx: &mut Ctx) {
        let Some((room, answer)) = self.by_room.shelf.ask_pick_up() else { return };
        if answer == PickUp::Refused {
            alert_error(ctx, FROZEN);
            return;
        }
        let title = text(ctx.state, PICK_UP_LABEL);
        let summary = text(ctx.state, PICK_UP_QUESTION).fill_param("roomname", &room.room_name);
        let kind = AlertKind::ConfirmThen(ConfirmAction::PickUpRoomFurni(room.room_id));
        ctx.emit(Event::Alert(Alert { kind, title, summary }));
    }

    pub(super) fn pick_up_room(&mut self, ctx: &mut Ctx, room_id: i32) {
        match self.by_room.shelf.confirm_pick_up(room_id, ctx.time()) {
            PickUp::Send => {
                ctx.post(&PickUpAllItemsFromRoom(room_id));
                self.describe_room();
            }
            PickUp::Refused => alert_error(ctx, ERROR),
        }
    }

    pub(super) fn filter_rooms(&mut self, ctx: &Ctx) {
        let selection = self.view.as_ref().and_then(|view| view.menu(Menu::RoomOwner)).and_then(ui::dropmenu::selection).unwrap_or(0);
        let ownership = Ownership::ALL.get(selection).copied().unwrap_or_default();
        if self.by_room.shelf.filter(&self.by_room.typed, ownership, ctx.time()) {
            self.refresh_rooms(ctx);
        }
    }

    pub(super) fn type_room_filter(&mut self, ctx: &Ctx, typed: &str) {
        if self.by_room.typed != typed {
            self.by_room.typed = typed.to_string();
            self.filter_rooms(ctx);
        }
    }

    pub(super) fn sync_room_filter(&mut self, ctx: &Ctx) {
        if self.current() != Category::Rooms {
            return;
        }
        let typing = ctx.state.focus.as_ref().filter(|focus| focus.is(NAME, FILTER_FIELD));
        if let Some(focus) = typing {
            self.type_room_filter(ctx, &focus.text);
        }
        let (typed, focused) = (&self.by_room.typed, typing.is_some());
        if self.by_room.shown_text.as_ref().is_some_and(|(text, caret)| text == typed && *caret == focused) {
            return;
        }
        let Some(view) = self.view.as_mut() else { return };
        if let Some(input) = view.room_node(SEARCH) {
            input.caption.clone_from(typed);
            input.vars.insert("caret".into(), if focused { "true" } else { "false" }.into());
        }
        view.show_in(Category::Rooms, CLEAR_SEARCH, !typed.is_empty());
        view.show_in(Category::Rooms, SEARCH_HINT, typed.is_empty());
        self.by_room.shown_text = Some((typed.clone(), focused));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rows_buttons_and_the_search_box_answer_clicks() {
        let click = |name: &str| classify(&["contentArea", "furni_by_room", name].map(String::from));
        assert_eq!(click("room_12"), Some(Click::Room(RoomClick::Row(12))));
        assert_eq!(click(PICK_UP), Some(Click::Room(RoomClick::PickUp)));
        assert_eq!(click(CLEAR_SEARCH), Some(Click::ClearFilter(Category::Rooms)));
        assert_eq!(click(SEARCH), Some(Click::Filter(Category::Rooms)));
        assert_eq!(click("room_details"), None);
    }

    #[test]
    fn only_a_hotel_that_turns_the_tab_off_hides_it() {
        let offered = |text: &str| is_offered(&Variables::parse(text));
        assert!(offered("") && offered("enable_furni_by_room_fetching=true"));
        assert!(!offered("enable_furni_by_room_fetching=false"));
    }
}
