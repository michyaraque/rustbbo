mod views;
mod words;

use framework::{Manifest, Module, ModuleDef};
use proto::messages::{GetCustomRoomFilter, RoomFilterEdit, UpdateRoomFilter, parse_filtered_words};
use proto::wire::Reader;
use ui::layout::Node;
use ui::window::Window;

use self::words::Words;
use crate::host::{Client, Ctx, Event, Focus, Frame};
use crate::windows::dialog::{Caret, Dialog, named, show_input};
use crate::windows::{WindowPainter, autosize, panel};

const NAME: &str = "game_room_word_filter";
const VIEW: &str = "iro_room_filter_framed";
const ROW_VIEW: &str = "ros_badword";
const LIST: &str = "badwords_itemlist";
const INPUT: &str = "roomfilter_addword_txt";
const WORD: &str = "badword_txt";
const REGION: &str = "bg_region";
const ADD: &str = "badword_add_btn";
const REMOVE: &str = "badword_remove_btn";
const ROW_PREFIX: &str = "badword_";
const EXAMPLE: &str = "bobba";

struct Panel {
    dialog: Dialog,
    template: Node,
    typed: String,
    hovered: Option<usize>,
    dirty: bool,
}

#[derive(Default)]
pub struct RoomWordFilter {
    room_id: i32,
    panel: Option<Panel>,
    words: Words,
    seen: bool,
}

impl ModuleDef<Client> for RoomWordFilter {
    const MANIFEST: Manifest = Manifest::new(NAME)
        .views(views::VIEWS)
        .describe("Words the owner filters in a room")
        .deps(&["game_room"])
        .autoload(40)
        .layer(121)
        .packets(&["RoomFilterSettings", "RoomEntryInfo"]);
}

fn row_at(path: &[String]) -> Option<usize> {
    if !named(path, REGION) {
        return None;
    }
    path.iter().find_map(|part| part.strip_prefix(ROW_PREFIX)?.parse().ok())
}

impl Panel {
    fn open(ctx: &mut Ctx) -> Option<Self> {
        let mut window = Window::new(ctx.state.instantiate(VIEW)?);
        let template = ctx.state.instantiate(ROW_VIEW)?;
        let boot = ctx.state.boot.as_ref()?;
        autosize(&mut window, &boot.content.ui, &mut ctx.state.text);
        Some(Self { dialog: Dialog::new(window), template, typed: EXAMPLE.to_owned(), hovered: None, dirty: true })
    }

    fn show(&mut self, words: &Words) {
        if !std::mem::take(&mut self.dirty) {
            return;
        }
        let Some(list) = self.dialog.window.node_mut(LIST) else { return };
        list.children.clear();
        for (index, row) in words.rows().iter().enumerate() {
            let mut node = self.template.clone();
            node.name = format!("{ROW_PREFIX}{index}").into();
            node.color = Some(row.color);
            node.alpha = u8::MAX;
            node.visible = !row.removed;
            if let Some(text) = node.find_mut(WORD) {
                text.caption.clone_from(&row.word);
            }
            list.children.push(node);
        }
        self.dialog.window.arrange();
    }

    fn hover(&mut self, words: &mut Words, x: i32, y: i32) {
        let path = self.dialog.window.hit(x, y).unwrap_or_default();
        let hovered = row_at(&path);
        if hovered == self.hovered {
            return;
        }
        if let Some(left) = std::mem::replace(&mut self.hovered, hovered) {
            words.leave(left);
        }
        if let Some(entered) = hovered {
            words.enter(entered);
        }
        self.dirty = true;
    }
}

impl RoomWordFilter {
    fn edit(&mut self, ctx: &mut Ctx, room_id: i32) {
        if std::mem::replace(&mut self.room_id, room_id) != room_id {
            self.words.forget();
        }
        ctx.post(&GetCustomRoomFilter { room_id });
        if self.panel.is_none() {
            self.panel = Panel::open(ctx);
        }
        let Some(panel) = self.panel.as_mut() else { return };
        panel.dirty = true;
        panel.dialog.window.visible = true;
        ctx.state.ui.activate(panel.dialog.window.id());
        if !std::mem::replace(&mut self.seen, true) {
            ctx.send("EventLog", |w| {
                w.str("InterfaceExplorer").str("open").str("room.filter.seen").str("").int(0);
            });
        }
    }

    fn hide(&mut self, ctx: &mut Ctx) {
        self.room_id = 0;
        ctx.state.focus.take_if(|focus| focus.owner == NAME);
        if let Some(panel) = self.panel.as_mut() {
            panel.dialog.window.visible = false;
            panel.dialog.release();
        }
    }

    fn close(&mut self, ctx: &mut Ctx) {
        ctx.state.focus.take_if(|focus| focus.owner == NAME);
        self.panel = None;
        self.words.forget();
    }

    fn click(&mut self, ctx: &mut Ctx, path: &[String]) {
        let Some(panel) = self.panel.as_mut() else { return };
        if panel::is_close(path) {
            self.close(ctx);
        } else if named(path, INPUT) {
            ctx.state.focus = Some(Focus::new(NAME, INPUT, panel.typed.as_str()));
        } else if let Some(row) = row_at(path) {
            self.words.select(row);
            panel.dirty = true;
        } else if named(path, ADD) {
            if panel.typed.is_empty() {
                return;
            }
            let word = std::mem::replace(&mut panel.typed, EXAMPLE.to_owned());
            if let Some(focus) = ctx.state.focus.as_mut().filter(|focus| focus.owner == NAME) {
                *focus = Focus::new(NAME, INPUT, EXAMPLE);
            }
            ctx.post(&UpdateRoomFilter { room_id: self.room_id, edit: RoomFilterEdit::Add, word });
            ctx.post(&GetCustomRoomFilter { room_id: self.room_id });
        } else if named(path, REMOVE)
            && let Some(word) = self.words.remove_selected()
        {
            panel.dirty = true;
            ctx.post(&UpdateRoomFilter { room_id: self.room_id, edit: RoomFilterEdit::Remove, word });
        }
    }
}

impl Module<Client> for RoomWordFilter {
    fn packet(&mut self, ctx: &mut Ctx, name: &str, r: &mut Reader) {
        if name == "RoomEntryInfo" {
            return self.hide(ctx);
        }
        let Ok(words) = parse_filtered_words(r) else { return };
        self.words.learn(words);
        if let Some(panel) = self.panel.as_mut() {
            panel.dirty = true;
        }
    }

    fn event(&mut self, ctx: &mut Ctx, event: &Event) {
        match *event {
            Event::EditRoomFilter { room_id } => return self.edit(ctx, room_id),
            Event::RoomLeft => return self.hide(ctx),
            _ => {}
        }
        let Some(panel) = self.panel.as_mut().filter(|panel| panel.dialog.window.visible) else { return };
        let path = panel.dialog.handle(&ctx.state.ui, event);
        match *event {
            Event::Hover { x, y } => panel.hover(&mut self.words, x as i32, y as i32),
            Event::Wheel { steps, x, y } => panel::wheel(&mut panel.dialog.window, steps, x as i32, y as i32),
            _ => {}
        }
        if let Some(path) = path {
            self.click(ctx, &path);
        }
    }

    fn draw(&mut self, ctx: &mut Ctx, frame: &mut Frame) {
        let Some(panel) = self.panel.as_mut().filter(|panel| panel.dialog.window.visible) else { return };
        panel.dialog.place(ctx);
        panel.show(&self.words);
        let state = &mut *ctx.state;
        let focus = state.focus.as_ref().filter(|focus| focus.is(NAME, INPUT));
        if let Some(focus) = focus.filter(|focus| focus.text != panel.typed) {
            panel.typed.clone_from(&focus.text);
        }
        show_input(&mut panel.dialog.window, INPUT, &panel.typed, Caret::of(focus));
        let Some(boot) = state.boot.as_ref() else { return };
        WindowPainter::new(&boot.content.ui, &mut state.assets, &mut state.text, &mut frame.overlay)
            .window(&mut panel.dialog.window, &mut state.ui);
    }
}
