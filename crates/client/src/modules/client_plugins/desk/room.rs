use assets::gamedata::base_class;
use plugins::api::{FurnitureHost, RoomHost, Vote};
use plugins::objects::Tile;
use plugins::room::{Bot, Direction, Furni, FurniClass, FurniId, FurniShape, Pet, Photo, RoomInfo};

use super::Desk;
use super::clock::date_of;
use super::things::{EIGHTH, bot_of, class_of, degrees, everybody, furni_id, furni_of, kind_named, object_of, pet_of, poster, room_of};
use crate::engine::pick::Target;
use crate::host::{Event, State, ToolbarIcon};
use crate::imaging::photos::data::{PhotoData, PhotoKind, PhotoSource};
use crate::modules::game_furni::actions::{self, UseFrom};
use crate::modules::game_furni::moving::FurniMove;
use crate::modules::game_navigator::open_room;
use crate::modules::game_room::click::Touched;
use crate::modules::game_room::picked_at;
use crate::modules::game_walk;
use proto::messages;

const MOST_FOUND: usize = 100;
const FULL_TURN: i32 = 360;

impl Desk<'_, '_> {
    pub(super) fn can_touch(&self, target: Target) -> bool {
        let state = &*self.ctx.state;
        let is_there = match target {
            Target::Furni(id) => state.furni.floor.contains_key(&id),
            Target::WallItem(id) => state.furni.wall.contains_key(&id),
            Target::Unit(index) => state.units.get(index).is_some(),
        };
        is_there && state.clickable(target) && !state.spectator.is_watching()
    }
}

impl Desk<'_, '_> {
    fn answer_door(&mut self, name: &str, is_welcome: bool) {
        self.ctx.send("LetUserIn", |w| {
            w.str(name).bool(is_welcome);
        });
    }
}

impl RoomHost for Desk<'_, '_> {
    fn info(&mut self) -> Option<RoomInfo> {
        room_of(self.ctx.state)
    }

    fn go(&mut self, id: i32) {
        self.ctx.send("GetGuestRoom", |w| {
            w.int(id).int(0).int(1);
        });
    }

    fn go_home(&mut self) {
        self.ctx.emit(Event::Toolbar(ToolbarIcon::Home));
    }

    fn leave(&mut self) {
        self.ctx.emit(Event::LeaveToHotelView);
    }

    fn reload(&mut self) {
        if let Some(id) = self.ctx.state.room.as_ref().map(|room| room.room_id) {
            open_room(self.ctx, id);
        }
    }

    fn let_in(&mut self, name: &str) {
        self.answer_door(name, true);
    }

    fn refuse(&mut self, name: &str) {
        self.answer_door(name, false);
    }

    fn height(&mut self, Tile { x, y }: Tile) -> Option<f32> {
        let view = self.ctx.state.room.as_ref()?;
        view.room_tile_height(x, y).map(|_| view.floor_z(x, y) as f32)
    }

    fn tiles(&mut self) -> Vec<Tile> {
        let Some(view) = &self.ctx.state.room else { return Vec::new() };
        let (width, length) = view.size();
        let all = (0..length).flat_map(|y| (0..width).map(move |x| Tile { x, y }));
        all.filter(|tile| view.room_tile_height(tile.x, tile.y).is_some()).collect()
    }

    fn can_like(&mut self) -> bool {
        self.ctx.state.room.is_some() && self.kept.records.borrow().can_like
    }

    fn like(&mut self) {
        if self.can_like() {
            self.kept.records.borrow_mut().can_like = false;
            self.ctx.emit(Event::LikeRoom);
        }
    }

    fn vote(&mut self, vote: Vote) {
        let vote = if vote == Vote::Dislike { messages::Vote::Dislike } else { messages::Vote::Like };
        self.ctx.emit(Event::AnswerQuiz(vote));
    }

    fn bots(&mut self) -> Vec<Bot> {
        everybody(self.ctx.state, bot_of)
    }

    fn pets(&mut self) -> Vec<Pet> {
        everybody(self.ctx.state, pet_of)
    }

    fn floor_height(&mut self, Tile { x, y }: Tile) -> Option<f32> {
        self.ctx.state.room.as_ref()?.room_tile_height(x, y).map(|height| height as f32)
    }

    fn way(&mut self, from: Tile, to: Tile) -> Vec<Tile> {
        game_walk::way(self.ctx.state, (from.x, from.y), (to.x, to.y)).into_iter().map(Tile::from).collect()
    }
}

fn ids(state: &State) -> impl Iterator<Item = FurniId> {
    let floor = state.furni.floor.keys().map(|&number| FurniId { number, on_wall: false });
    floor.chain(state.furni.wall.keys().map(|&number| FurniId { number, on_wall: true }))
}

fn collected(state: &State, wanted: impl Fn(FurniId) -> bool) -> Vec<Furni> {
    let mut found: Vec<FurniId> = ids(state).filter(|&id| wanted(id)).collect();
    found.sort_unstable();
    found.into_iter().filter_map(|id| furni_of(state, id)).collect()
}

fn code_of(state: &State, id: FurniId) -> &str {
    let number = &id.number;
    let class = if id.on_wall {
        state.furni.wall.get(number).map(|item| &item.class)
    } else {
        state.furni.floor.get(number).map(|furni| &furni.class)
    };
    class.map_or("", |class| class)
}

fn photo_of(source: &PhotoSource, data: &str, kind: PhotoKind) -> Option<Photo> {
    let photo = PhotoData::parse(data).filter(|photo| photo.image_name().is_some())?;
    Some(Photo {
        author: photo.creator_name(),
        author_id: photo.creator_id(),
        taken: photo.taken_ms().and_then(|taken| jiff::Timestamp::from_millisecond(taken).ok()).map(date_of),
        text: photo.text("m", Some("caption")),
        address: source.image_url(&photo, kind),
    })
}

impl FurnitureHost for Desk<'_, '_> {
    fn all(&mut self) -> Vec<Furni> {
        collected(self.ctx.state, |_| true)
    }

    fn named(&mut self, name: &str) -> Vec<Furni> {
        let state = &*self.ctx.state;
        let Some(boot) = &state.boot else { return Vec::new() };
        let wanted = name.to_lowercase();
        let known = &boot.gamedata.furnidata;
        let is_named = |id: FurniId| {
            let kind = if id.on_wall {
                state.furni.wall.get(&id.number).and_then(|item| known.wall(item.type_id))
            } else {
                state.furni.floor.get(&id.number).and_then(|furni| known.floor(furni.object.type_id))
            };
            kind.is_some_and(|kind| kind.name.to_lowercase() == wanted)
        };
        collected(state, |id| code_of(state, id).eq_ignore_ascii_case(name) || is_named(id))
    }

    fn near(&mut self, tile: Tile, distance: i32) -> Vec<Furni> {
        let state = &*self.ctx.state;
        collected(state, |id| {
            let object = state.furni.floor.get(&id.number).filter(|_| !id.on_wall).map(|furni| &furni.object);
            object.is_some_and(|object| tile.distance_to(Tile { x: object.x, y: object.y }) <= distance)
        })
    }

    fn selected(&mut self) -> Option<Furni> {
        furni_of(self.ctx.state, furni_id(self.ctx.state.selected?)?)
    }

    fn under_pointer(&mut self) -> Option<Furni> {
        let state = &*self.ctx.state;
        let (x, y) = (state.ui.mouse.0 as f32, state.ui.mouse.1 as f32);
        let target = picked_at(state, x, y).filter(|_| !state.over_ui(x, y))?;
        furni_of(state, furni_id(target)?)
    }

    fn with_id(&mut self, id: FurniId) -> Option<Furni> {
        furni_of(self.ctx.state, id)
    }

    fn of_class(&mut self, code: &str) -> Vec<Furni> {
        let state = &*self.ctx.state;
        collected(state, |id| code_of(state, id) == code)
    }

    fn class_named(&mut self, name: &str) -> Option<FurniClass> {
        let gamedata = &self.ctx.state.boot.as_ref()?.gamedata;
        if let Some(poster) = poster(gamedata, &name.to_lowercase()) {
            return Some(poster);
        }
        kind_named(gamedata, name, |_| true).map(|(kind, on_wall)| class_of(kind, on_wall))
    }

    fn search_classes(&mut self, words: &str) -> Vec<FurniClass> {
        let Some(boot) = &self.ctx.state.boot else { return Vec::new() };
        let words = words.to_lowercase();
        let mut found: Vec<_> = boot.gamedata.furnidata.types().filter(|(kind, _)| kind.name.to_lowercase().contains(&words)).collect();
        found.sort_unstable_by_key(|(kind, on_wall)| (&kind.name, kind.id, *on_wall));
        found.into_iter().take(MOST_FOUND).map(|(kind, on_wall)| class_of(kind, on_wall)).collect()
    }

    fn photo(&mut self, id: FurniId) -> Option<Photo> {
        let state = &*self.ctx.state;
        let item = state.furni.wall.get(&id.number).filter(|_| id.on_wall)?;
        let source = PhotoSource::configured(&state.boot.as_ref()?.gamedata.variables);
        photo_of(&source, &item.data, PhotoKind::of(&item.class))
    }

    fn use_it(&mut self, id: FurniId) {
        if self.can_touch(object_of(id)) && self.ctx.state.placing.is_none() {
            self.ctx.emit(Event::UseObject { target: object_of(id), from: UseFrom::Room(room::furni::SpriteTag::Plain) });
        }
    }

    fn click(&mut self, id: FurniId) {
        if self.can_touch(object_of(id)) {
            self.ctx.emit(Event::Touch(Touched::Object(object_of(id))));
        }
    }

    fn shape(&mut self, code: &str) -> Option<FurniShape> {
        let state = &*self.ctx.state;
        let furnidata = &state.boot.as_ref()?.gamedata.furnidata;
        let kind = furnidata.find_floor(code).or_else(|| furnidata.find_wall(code))?;
        let model = state.assets.peek(base_class(code)).and_then(|loaded| loaded.library.furni.as_ref());
        let directions = model.map(|model| model.directions.iter().map(|&degrees| Direction::of_degrees(degrees.into())).collect());
        Some(FurniShape { height: kind.height as f32, directions: directions.unwrap_or_default() })
    }

    fn move_to(&mut self, id: FurniId, tile: Tile, direction: Direction) {
        let state = &*self.ctx.state;
        if id.on_wall || !state.may_modify_objects() || !actions::can_manipulate(state, object_of(id)) {
            return;
        }
        let (Some(furni), Some(model), Some(view)) = (state.furni.floor.get(&id.number), actions::model_of(state, id.number), &state.room)
        else {
            return;
        };
        let dragged = FurniMove::start(id.number, furni.motion.position(), degrees(direction), model);
        let target = dragged.target(view, Some((tile.x, tile.y)));
        if target.valid {
            self.ctx.send("MoveObject", |w| {
                w.int(id.number).int(tile.x).int(tile.y).int(target.direction.rem_euclid(FULL_TURN) / EIGHTH);
            });
        }
    }

    fn turn(&mut self, id: FurniId) {
        if !id.on_wall && actions::can_manipulate(self.ctx.state, object_of(id)) {
            actions::rotate(self.ctx, id.number);
        }
    }

    fn pick_up(&mut self, id: FurniId) {
        if furni_of(self.ctx.state, id).is_some() && actions::can_manipulate(self.ctx.state, object_of(id)) {
            actions::pickup(self.ctx, object_of(id));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_photo_says_who_took_it() {
        let source = PhotoSource { image_base: Some("https://photos.example/".into()), ..PhotoSource::default() };
        let read = |data: &str| photo_of(&source, data, PhotoKind::Poster);
        let photo = read(r#"{"w":"a1","n":"Pip","s":7,"t":1700000000000,"m":"The beach"}"#).expect("a photo");
        assert_eq!((photo.author.as_str(), photo.author_id, photo.text.as_str()), ("Pip", 7, "The beach"));
        assert_eq!((photo.taken.map(|date| date.year), photo.address.as_deref()), (Some(2023), Some("https://photos.example/a1.png")));
        assert_eq!(read(r#"{"id":"abc"}"#), None);
    }
}
