mod bar;

use avatar::compose::Composer;
use avatar::figure::parse_figure;
use framework::{Manifest, Module, ModuleDef};
use proto::messages::{Friend, FriendChange, parse_friend_fragment, parse_friend_update};
use proto::wire::Reader;
use render::Quad;

use self::bar::{BarFriend, FriendBar, Tab, Templates};
use crate::host::{Client, Ctx, Event, Frame};
use crate::portrait::{FaceIcon, Faces, ICON_SIZE};
use crate::windows::WindowPainter;

const CANVAS: i32 = 10;

#[derive(Default)]
pub struct FriendBarModule {
    friends: Vec<BarFriend>,
    bar: Option<FriendBar>,
    width: i32,
    dirty: bool,
    composer: Composer,
    faces: Vec<(String, Vec<Quad>)>,
}

impl ModuleDef<Client> for FriendBarModule {
    const MANIFEST: Manifest = Manifest::new("game_friend_bar")
        .describe("Online friends along the bottom bar")
        .deps(&["client_toolbar"])
        .autoload(35)
        .packets(&["FriendListFragment", "FriendListUpdate"])
        .layer(96);
}

fn bar_friend(f: Friend) -> Option<BarFriend> {
    f.online.then(|| BarFriend { id: f.id, figure: parse_figure(&f.figure), name: f.name })
}

impl FriendBarModule {
    fn apply(&mut self, change: FriendChange) {
        match change {
            FriendChange::Removed(id) => self.friends.retain(|f| f.id != id),
            FriendChange::Added(f) | FriendChange::Updated(f) => {
                let id = f.id;
                let entry = bar_friend(f);
                match (self.friends.iter().position(|f| f.id == id), entry) {
                    (Some(i), Some(e)) => self.friends[i] = e,
                    (Some(i), None) => {
                        self.friends.remove(i);
                    }
                    (None, Some(e)) => self.friends.push(e),
                    (None, None) => {}
                }
            }
        }
        self.dirty = true;
    }

    fn click(&mut self, ctx: &mut Ctx, x: i32, y: i32) {
        let Some(bar) = self.bar.as_mut() else { return };
        let Some(path) = bar.window.hit(x, y) else {
            if let Some(tab) = bar.tab_at(x, y) {
                log::info!("friend bar: {tab:?} is not ported yet");
            }
            return;
        };
        match path.last().map(String::as_str) {
            Some("collapse_left") => bar.collapsed = false,
            Some("collapse_right") => bar.collapsed = true,
            Some("button_left_page") => bar.start = bar.start.saturating_sub(1),
            Some("button_right_page") => bar.start += 1,
            Some(other) => {
                log::info!("friend bar: {other} is not ported yet");
                return;
            }
            None => return,
        }
        self.dirty = true;
        let _ = ctx;
    }

    fn refresh_faces(&mut self, ctx: &mut Ctx) {
        let state = &mut *ctx.state;
        let Some(boot) = state.boot.as_ref() else { return };
        let mut faces = Faces { avatar: &boot.content.avatar, gamedata: &boot.gamedata, assets: &mut state.assets };
        let offset = ((CANVAS - ICON_SIZE) / 2) as f32;
        let tabs = self.bar.as_ref().map_or(&[][..], |b| b.tabs.as_slice());
        self.faces.resize_with(tabs.len(), Default::default);
        for (slot, tab) in self.faces.iter_mut().zip(tabs) {
            let Tab::Friend(id) = *tab else {
                slot.1.clear();
                continue;
            };
            let Some(friend) = self.friends.iter().find(|f| f.id == id) else { continue };
            slot.0 = Tab::face_slot(id);
            faces.icon(&mut self.composer, &friend.figure, FaceIcon::FriendBar, &mut slot.1);
            for q in &mut slot.1 {
                *q = q.translated(offset, offset);
            }
        }
    }
}

impl Module<Client> for FriendBarModule {
    fn packet(&mut self, _ctx: &mut Ctx, name: &str, r: &mut Reader) {
        match name {
            "FriendListFragment" => {
                if let Ok(fragment) = parse_friend_fragment(r) {
                    if fragment.index == 0 {
                        self.friends.clear();
                    }
                    self.friends.extend(fragment.friends.into_iter().filter_map(bar_friend));
                    self.dirty = true;
                }
            }
            "FriendListUpdate" => {
                for change in parse_friend_update(r).unwrap_or_default() {
                    self.apply(change);
                }
            }
            _ => {}
        }
    }

    fn event(&mut self, ctx: &mut Ctx, event: &Event) {
        match *event {
            Event::Authenticated { .. } => ctx.send("MessengerInit", |_| {}),
            Event::Hover { x, y } => {
                if let Some(bar) = self.bar.as_mut() {
                    bar.hover(x as i32, y as i32);
                }
            }
            Event::Click { x, y } => self.click(ctx, x as i32, y as i32),
            _ => {}
        }
    }

    fn draw(&mut self, ctx: &mut Ctx, frame: &mut Frame) {
        let Some(boot) = ctx.state.boot.clone() else { return };
        let ui = &boot.content.ui;
        let bar = self.bar.get_or_insert_with(|| {
            FriendBar::new(Templates {
                bar: ui.friend_bar.root.clone(),
                friend: ui.friend_tab.root.clone(),
                find: ui.find_tab.root.clone(),
            })
        });
        let (screen_w, screen_h) = (ctx.state.screen.width as i32, ctx.state.screen.height as i32);
        let width = screen_w - ctx.state.hud.toolbar_right;
        if self.dirty || width != self.width {
            bar.rebuild(&self.friends, width);
            self.width = width;
            self.dirty = false;
        }
        bar.place(screen_w, screen_h);
        ctx.state.hud.friend_bar = bar.reserved();
        self.refresh_faces(ctx);
        let state = &mut *ctx.state;
        let Some(bar) = self.bar.as_ref() else { return };
        let slots: Vec<(&str, &[Quad])> = self.faces.iter().map(|(n, q)| (n.as_str(), q.as_slice())).collect();
        WindowPainter::new(ui, &mut state.assets, &mut state.text, &mut frame.overlay)
            .with_bitmaps(&slots)
            .window(&bar.window, &mut state.ui_rects);
    }
}
