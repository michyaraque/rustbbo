use std::cmp::Reverse;
use std::collections::{BinaryHeap, VecDeque};

use ahash::AHashMap;

const STEPS: [(i32, i32); 8] = [(0, -1), (1, 0), (0, 1), (-1, 0), (1, -1), (1, 1), (-1, 1), (-1, -1)];
const MAX_CLIMB: f64 = 1.5;

pub trait Grid {
    fn height(&self, x: i32, y: i32) -> Option<f64>;
    fn walkable(&self, x: i32, y: i32, goal: (i32, i32)) -> bool;
}

fn passable(grid: &impl Grid, from: (i32, i32), to: (i32, i32), goal: (i32, i32)) -> bool {
    let (Some(a), Some(b)) = (grid.height(from.0, from.1), grid.height(to.0, to.1)) else { return false };
    if !grid.walkable(to.0, to.1, goal) || (b - a).abs() > MAX_CLIMB {
        return false;
    }
    let diagonal = to.0 != from.0 && to.1 != from.1;
    !diagonal || (grid.walkable(to.0, from.1, goal) && grid.walkable(from.0, to.1, goal))
}

pub fn find(grid: &impl Grid, start: (i32, i32), goal: (i32, i32)) -> Option<Vec<(i32, i32)>> {
    if start == goal || !grid.walkable(goal.0, goal.1, goal) {
        return None;
    }
    let h = |p: (i32, i32)| (p.0 - goal.0).abs().max((p.1 - goal.1).abs());
    let mut open = BinaryHeap::new();
    let mut came: AHashMap<(i32, i32), (i32, i32)> = AHashMap::new();
    let mut cost: AHashMap<(i32, i32), i32> = AHashMap::new();
    cost.insert(start, 0);
    open.push(Reverse((h(start), 0, start)));
    while let Some(Reverse((_, g, at))) = open.pop() {
        if at == goal {
            let mut path = vec![at];
            let mut cur = at;
            while let Some(&prev) = came.get(&cur) {
                if prev == start {
                    break;
                }
                path.push(prev);
                cur = prev;
            }
            path.reverse();
            return Some(path);
        }
        if g > *cost.get(&at).unwrap_or(&i32::MAX) {
            continue;
        }
        for (dx, dy) in STEPS {
            let next = (at.0 + dx, at.1 + dy);
            if !passable(grid, at, next, goal) {
                continue;
            }
            let ng = g + 1;
            if ng < *cost.get(&next).unwrap_or(&i32::MAX) {
                cost.insert(next, ng);
                came.insert(next, at);
                open.push(Reverse((ng + h(next), ng, next)));
            }
        }
    }
    None
}

pub fn most_direct(grid: &impl Grid, start: (i32, i32), goal: (i32, i32)) -> Option<Vec<(i32, i32)>> {
    if start == goal || !grid.walkable(goal.0, goal.1, goal) {
        return None;
    }
    let mut left: AHashMap<(i32, i32), i32> = AHashMap::from([(goal, 0)]);
    let mut open = VecDeque::from([goal]);
    while let Some(at) = open.pop_front().filter(|_| !left.contains_key(&start)) {
        for (dx, dy) in STEPS {
            let before = (at.0 + dx, at.1 + dy);
            if !left.contains_key(&before) && (before == start || grid.walkable(before.0, before.1, goal)) && passable(grid, before, at, goal) {
                left.insert(before, left[&at] + 1);
                open.push_back(before);
            }
        }
    }
    let mut path = Vec::with_capacity(usize::try_from(*left.get(&start)?).unwrap_or_default());
    let mut at = start;
    while at != goal {
        let nearer = left[&at] - 1;
        let away = |next: &(i32, i32)| (next.0 - goal.0).pow(2) + (next.1 - goal.1).pow(2);
        let next = STEPS.map(|(dx, dy)| (at.0 + dx, at.1 + dy)).into_iter();
        at = next.filter(|next| left.get(next) == Some(&nearer) && passable(grid, at, *next, goal)).min_by_key(away)?;
        path.push(at);
    }
    Some(path)
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Map(Vec<&'static str>);
    impl Grid for Map {
        fn height(&self, x: i32, y: i32) -> Option<f64> {
            let c = self.0.get(y as usize)?.as_bytes().get(x as usize)?;
            (*c != b'x' && *c != b'#').then(|| (*c - b'0') as f64)
        }
        fn walkable(&self, x: i32, y: i32, _: (i32, i32)) -> bool {
            self.0.get(y as usize).and_then(|r| r.as_bytes().get(x as usize)).is_some_and(|c| *c != b'x' && *c != b'#')
        }
    }

    #[test]
    fn walks_around_obstacles_without_cutting_corners() {
        let map = Map(vec!["0000", "0##0", "0000"]);
        let path = find(&map, (0, 1), (3, 1)).unwrap();
        assert_eq!(path.last(), Some(&(3, 1)));
        assert!(path.iter().all(|&(x, y)| map.walkable(x, y, (3, 1))));
        assert_eq!(path, vec![(0, 0), (1, 0), (2, 0), (3, 0), (3, 1)]);
        assert!(find(&Map(vec!["0x0"]), (0, 0), (2, 0)).is_none());
        assert!(find(&Map(vec!["03"]), (0, 0), (1, 0)).is_none(), "too steep");
    }

    #[test]
    fn the_most_direct_way_goes_diagonally_first() {
        let open = Map(vec!["000000"; 6]);
        assert_eq!(most_direct(&open, (0, 0), (4, 2)), Some(vec![(1, 1), (2, 2), (3, 2), (4, 2)]));
        let wall = Map(vec!["0000", "0##0", "0000"]);
        assert_eq!(most_direct(&wall, (0, 1), (3, 1)).map(|path| path.len()), Some(5));
        assert_eq!(most_direct(&Map(vec!["0x0"]), (0, 0), (2, 0)), None);
        assert_eq!(most_direct(&open, (2, 2), (2, 2)), None);
    }
}
