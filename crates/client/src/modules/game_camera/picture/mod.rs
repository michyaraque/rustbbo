mod avatars;
mod planes;
mod sprites;

use proto::messages::{PictureSprite, RoomPicture};
use ui::skin::Rect;

use crate::host::State;
use crate::scene::capture::RoomShot;

const MAX_EXTERNAL_IMAGES: usize = 30;
const REPLACED_IMAGE: &str = "box";

struct Area {
    view: Rect,
    shift: [f32; 2],
}

impl Area {
    fn local(&self, x: f32, y: f32) -> (i32, i32) {
        let x = (x + self.shift[0]).round() as i32 - self.view.x;
        (x, (y + self.shift[1]).round() as i32 - self.view.y)
    }

    fn shows(&self, (x, y): (i32, i32), (width, height): (i32, i32)) -> bool {
        width > 0 && height > 0 && x < self.view.w && y < self.view.h && x + width > 0 && y + height > 0
    }
}

struct Found {
    sprite: PictureSprite,
    size: (i32, i32),
}

pub fn describe(shot: &RoomShot, state: &State, now_ms: i64) -> Option<RoomPicture> {
    let (view, boot) = (state.room.as_ref()?, state.boot.as_ref()?);
    let area = Area { view: shot.view, shift: shot.shift };
    let mut found = sprites::found(shot, state, boot, &area);
    found.extend(shot.painted.avatars.iter().flat_map(|avatar| avatars::found(avatar, state, &boot.content.avatar.map, &area)));
    found.retain(|f| !f.sprite.name.is_empty() && area.shows((f.sprite.x, f.sprite.y), f.size));
    found.sort_by(|a, b| b.sprite.z.total_cmp(&a.sprite.z));
    let mut sprites: Vec<PictureSprite> = found.into_iter().map(|f| f.sprite).collect();
    for extra in sprites.iter_mut().filter(|s| s.name.starts_with("http")).skip(MAX_EXTERNAL_IMAGES) {
        extra.name = REPLACED_IMAGE.into();
    }
    let planes = planes::drawn(shot, view, &boot.content, &state.assets, sprites.first().map(|s| s.z), sprites.len(), &area);
    let security = state.me.as_ref().map_or(0, |me| me.security_level);
    RoomPicture::new(&planes, &sprites, view.room_id, security, now_ms).map_err(|e| log::warn!("room picture: {e}")).ok()
}
