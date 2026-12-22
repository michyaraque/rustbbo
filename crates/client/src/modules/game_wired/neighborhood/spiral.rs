const BITS: usize = i32::BITS as usize;

fn turn(direction: (i32, i32)) -> (i32, i32) {
    match direction {
        (0, -1) => (-1, 0),
        (1, 0) => (0, -1),
        (0, 1) => (1, 0),
        _ => (0, 1),
    }
}

pub fn walk(side: usize) -> Vec<(i32, i32)> {
    let count = side * side;
    let mut tiles = Vec::with_capacity(count);
    let (mut at, mut direction) = ((0, 0), (1, 0));
    for run in 1..=side {
        for _ in 0..2 {
            for _ in 0..run {
                tiles.push(at);
                if tiles.len() == count {
                    return tiles;
                }
                at = (at.0 + direction.0, at.1 + direction.1);
            }
            direction = turn(direction);
        }
    }
    tiles
}

pub fn parse(params: &[i32], side: usize) -> impl Iterator<Item = (i32, i32)> {
    walk(side)
        .into_iter()
        .enumerate()
        .filter(|(rank, _)| params.get(rank / BITS).is_some_and(|word| word >> (rank % BITS) & 1 == 1))
        .map(|(_, tile)| tile)
}

pub fn encode(side: usize, occupied: impl Fn((i32, i32)) -> bool) -> Vec<i32> {
    let tiles = walk(side);
    let mut params = vec![0; tiles.len().div_ceil(BITS)];
    for (rank, _) in tiles.into_iter().enumerate().filter(|&(_, tile)| occupied(tile)) {
        params[rank / BITS] |= 1 << (rank % BITS);
    }
    params
}
