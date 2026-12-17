mod view;

use ahash::AHashMap;
use framework::{Manifest, Module, ModuleDef};
use proto::messages::{FurnitureLabel, LABEL_VISIBILITY_EVERYONE};

use self::view::LabelView;
use crate::engine::pick::Target;
use crate::host::{Client, Ctx, Event, Frame, State};

#[derive(Default)]
pub struct FurniLabelWidget {
    views: AHashMap<i32, LabelView>,
    hovered: Option<i32>,
    changed: Vec<i32>,
}

impl ModuleDef<Client> for FurniLabelWidget {
    const MANIFEST: Manifest = Manifest::new("game_furni_label").describe("Wired label bubbles over furni").deps(&["game_furni"]).layer(85);
}

fn can_view(state: &State, label: Option<&FurnitureLabel>) -> bool {
    match label {
        Some(l) => l.visibility == LABEL_VISIBILITY_EVERYONE || state.wired_read(),
        None => false,
    }
}

impl FurniLabelWidget {
    fn label(state: &State, id: i32) -> Option<FurnitureLabel> {
        state.furni_labels.label(id).filter(|l| can_view(state, Some(l))).cloned()
    }

    fn toggle(&mut self, state: &State, id: i32) {
        let Some(data) = Self::label(state, id) else {
            self.views.remove(&id);
            return;
        };
        let can_modify = state.wired_write();
        let view = self.views.entry(id).or_insert_with(|| LabelView::new(data.clone(), can_modify));
        if view.is_open() {
            view.set_open(false);
            return;
        }
        view.set_open(true);
    }

    fn hover(&mut self, state: &State, id: i32, on: bool) {
        if !on {
            if let Some(v) = self.views.get_mut(&id) {
                v.set_hovered(false);
            }
            return;
        }
        let Some(data) = Self::label(state, id) else {
            self.views.remove(&id);
            return;
        };
        let can_modify = state.wired_write();
        self.views.entry(id).or_insert_with(|| LabelView::new(data, can_modify)).set_hovered(true);
    }

    fn refresh(&mut self, state: &State, id: i32) {
        let Some(data) = Self::label(state, id) else {
            self.views.remove(&id);
            return;
        };
        let can_modify = state.wired_write();
        match self.views.get_mut(&id) {
            Some(v) => v.apply(data, can_modify),
            None if data.always_open => {
                self.views.insert(id, LabelView::new(data, can_modify));
            }
            None => {}
        }
    }

    fn sync_permissions(&mut self, state: &State) {
        let can_modify = state.wired_write();
        self.views.retain(|&id, v| match Self::label(state, id) {
            Some(data) => {
                v.apply(data, can_modify);
                true
            }
            None => false,
        });
    }
}

impl Module<Client> for FurniLabelWidget {
    fn event(&mut self, ctx: &mut Ctx, event: &Event) {
        match *event {
            Event::RoomEntered { .. } | Event::RoomLeft => {
                self.views.clear();
                self.hovered = None;
            }
            Event::Selected(Some(Target::Furni(id))) if ctx.state.modifiers.none() => self.toggle(ctx.state, id),
            Event::Hover { x, y } => {
                let picked = match ctx.state.over_ui(x, y) {
                    true => None,
                    false => match crate::modules::game_room::picked_at(ctx.state, x, y) {
                        Some(Target::Furni(id)) => Some(id),
                        _ => None,
                    },
                };
                if picked != self.hovered {
                    if let Some(old) = self.hovered {
                        self.hover(ctx.state, old, false);
                    }
                    if let Some(new) = picked {
                        self.hover(ctx.state, new, true);
                    }
                    self.hovered = picked;
                }
            }
            _ => {}
        }
    }

    fn update(&mut self, ctx: &mut Ctx, _dt: f32) {
        let state = &mut *ctx.state;
        state.furni_labels.take_changed(&mut self.changed);
        for i in 0..self.changed.len() {
            let id = self.changed[i];
            self.refresh(state, id);
        }
        self.views.retain(|id, _| state.furni.floor.contains_key(id));
        self.sync_permissions(state);
    }

    fn draw(&mut self, ctx: &mut Ctx, frame: &mut Frame) {
        if self.views.is_empty() {
            return;
        }
        let state = &mut *ctx.state;
        let (Some(view), Some(boot)) = (state.room.as_ref(), state.boot.as_ref()) else { return };
        let ui = &boot.content.ui;
        let scale = view::label_scale(view.geometry.scale(), state.screen.room_zoom);
        for (&id, label) in self.views.iter_mut() {
            if !label.needs_position() {
                continue;
            }
            let Some(furni) = state.furni.floor.get(&id) else { continue };
            let Some((sx, sy, _)) = view.screen(furni.motion.position()) else {
                label.clear_position();
                continue;
            };
            let center = state.screen.center();
            let zoom = state.screen.room_zoom.max(1) as f64;
            let bounds = view::bounds(furni.visual.layers());
            let location = (center[0] as f64 + sx * zoom, center[1] as f64 + sy * zoom);
            let top = bounds.map(|(_, top)| center[1] as f64 + (sy + top as f64) * zoom);
            label.layout(ui, &mut state.text);
            label.place(location, top, scale);
            label.paint(ui, &mut state.assets, &mut state.text, &mut state.ui, &mut frame.overlay);
        }
    }
}
