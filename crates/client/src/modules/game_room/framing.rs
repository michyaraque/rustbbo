use std::cmp::Reverse;

use ahash::AHashMap;
use glam::DVec3;
use room::geometry::RoomGeometry;

const REACH: i32 = 1;
const LEAST_SHARE: usize = 2;
const SIDE_GAP: f32 = 0.25;
const TOP_GAP: f32 = 0.5;

pub type Extent = [f32; 4];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Tile {
    pub at: (i32, i32),
    pub floor: i32,
}

impl Tile {
    fn seen_at(&self) -> (i32, i32) {
        (self.at.0 - self.floor, self.at.1 - self.floor)
    }
}

#[derive(Debug, Clone)]
struct Island {
    tiles: usize,
    extent: Extent,
}

#[derive(Debug, Clone, Default)]
pub struct Islands {
    list: Vec<Island>,
    homes: AHashMap<(i32, i32), usize>,
}

const NOTHING: Extent = [f32::MAX, f32::MAX, f32::MIN, f32::MIN];

fn joined(a: Extent, b: Extent) -> Extent {
    [a[0].min(b[0]), a[1].min(b[1]), a[2].max(b[2]), a[3].max(b[3])]
}

fn neighbourhoods(tiles: &[Tile]) -> Vec<Vec<usize>> {
    let mut waiting: AHashMap<(i32, i32), Vec<usize>> = AHashMap::with_capacity(tiles.len());
    for (index, tile) in tiles.iter().enumerate() {
        waiting.entry(tile.seen_at()).or_default().push(index);
    }
    let mut found = Vec::new();
    for tile in tiles {
        let Some(mut group) = waiting.remove(&tile.seen_at()) else { continue };
        let mut next = 0;
        while let Some(&index) = group.get(next) {
            next += 1;
            let (x, y) = tiles[index].seen_at();
            for near_y in y - REACH..=y + REACH {
                for near_x in x - REACH..=x + REACH {
                    group.extend(waiting.remove(&(near_x, near_y)).into_iter().flatten());
                }
            }
        }
        found.push(group);
    }
    found.sort_by_key(|group| Reverse(group.len()));
    found
}

fn floor_of(geometry: &RoomGeometry, tile: &Tile) -> Extent {
    let (x, y, z) = (f64::from(tile.at.0), f64::from(tile.at.1), f64::from(tile.floor));
    [(-0.5, -0.5), (0.5, -0.5), (0.5, 0.5), (-0.5, 0.5)].into_iter().fold(NOTHING, |extent, (dx, dy)| {
        let at = geometry.screen_point(DVec3::new(x + dx, y + dy, z)).as_vec2();
        joined(extent, [at.x, at.y, at.x, at.y])
    })
}

impl Islands {
    pub fn of(geometry: &RoomGeometry, tiles: &[Tile]) -> Self {
        let mut islands = Self::default();
        for (number, group) in neighbourhoods(tiles).into_iter().enumerate() {
            islands.homes.extend(group.iter().map(|&index| (tiles[index].at, number)));
            let extent = group.iter().fold(NOTHING, |extent, &index| joined(extent, floor_of(geometry, &tiles[index])));
            islands.list.push(Island { tiles: group.len(), extent });
        }
        islands
    }

    pub fn frame(&self, geometry: &RoomGeometry, screen: (f32, f32), target: Option<DVec3>) -> Option<Extent> {
        let scale = geometry.scale() as f32;
        let fits = |[left, top, right, bottom]: Extent| {
            right - left + 2.0 * SIDE_GAP * scale < screen.0 && bottom - top + 2.0 * TOP_GAP * scale < screen.1
        };
        let largest = self.list.first()?;
        let mut framed = largest.extent;
        for island in self.list[1..].iter().take_while(|island| island.tiles * LEAST_SHARE >= largest.tiles) {
            let both = joined(framed, island.extent);
            if fits(both) {
                framed = both;
            }
        }
        let home = target.and_then(|at| self.homes.get(&((at.x + 0.5).floor() as i32, (at.y + 0.5).floor() as i32)));
        let Some((at, home)) = target.zip(home).map(|(at, &home)| (geometry.screen_point(at).as_vec2(), self.list[home].extent)) else {
            return Some(framed);
        };
        let is_seen = |at: f32, low: f32, high: f32, side: f32| (at - (low + high) / 2.0).abs() < side / 2.0 - scale;
        let is_framed = joined(framed, home) == framed;
        let is_visible = is_seen(at.x, framed[0], framed[2], screen.0) && is_seen(at.y, framed[1], framed[3], screen.1);
        Some(if is_framed || is_visible { framed } else { joined(framed, home) })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SCREEN: (f32, f32) = (1700.0, 1300.0);

    fn block(from: (i32, i32), size: i32, floor: i32) -> Vec<Tile> {
        let tile = |x, y| Tile { at: (x, y), floor };
        (0..size * size).map(|index| tile(from.0 + index % size, from.1 + index / size)).collect()
    }

    fn framed(tiles: &[Tile], target: Option<(i32, i32)>) -> Extent {
        let geometry = RoomGeometry::new(RoomGeometry::ZOOMED_IN);
        let target = target.map(|(x, y)| DVec3::new(f64::from(x), f64::from(y), 0.0));
        Islands::of(&geometry, tiles).frame(&geometry, SCREEN, target).expect("there are tiles")
    }

    #[test]
    fn far_tiles_do_not_move_the_room() {
        let room = block((20, 20), 10, 0);
        let alone = framed(&room, None);
        for far in [(0, 0), (60, 0), (0, 60), (60, 60), (45, 20)] {
            let tiles = [room.clone(), block(far, 1, 0)].concat();
            assert_eq!(framed(&tiles, None), alone, "{far:?}");
            assert_eq!(framed(&tiles, Some((25, 25))), alone, "{far:?}");
        }
        let floating = [room, block((30, 20), 1, 30)].concat();
        assert_eq!(framed(&floating, None), alone, "beside the room but far above it");
    }

    #[test]
    fn only_what_touches_the_room_belongs_to_it() {
        let room = block((20, 20), 10, 0);
        let alone = framed(&room, None);
        let with = |x: i32| framed(&[room.clone(), block((x, 20), 1, 0)].concat(), None);
        assert!(with(30)[2] > alone[2]);
        assert_eq!(with(31), alone);
    }

    #[test]
    fn two_halves_of_a_like_size_are_framed_together_when_they_fit() {
        let (left, near, far) = (block((0, 0), 8, 0), block((14, 0), 7, 0), block((80, 0), 7, 0));
        let both = framed(&[left.clone(), near.clone()].concat(), None);
        assert_eq!(both, joined(framed(&left, None), framed(&near, None)));
        assert_eq!(framed(&[left.clone(), far].concat(), None), framed(&left, None));
    }

    #[test]
    fn an_avatar_far_away_is_followed_until_it_comes_to_the_room() {
        let tiles = [block((60, 60), 10, 0), block((0, 0), 1, 0)].concat();
        let room = framed(&tiles, Some((65, 65)));
        let away = framed(&tiles, Some((0, 0)));
        assert!(away[1] < room[1] - SCREEN.1, "{away:?}");
        assert_eq!(framed(&tiles, None), room);
    }

    #[test]
    fn a_smaller_floor_near_the_room_is_not_the_room() {
        let room = block((20, 20), 9, 0);
        assert_eq!(framed(&[room.clone(), block((33, 30), 5, 0)].concat(), None), framed(&room, None));
    }
}
