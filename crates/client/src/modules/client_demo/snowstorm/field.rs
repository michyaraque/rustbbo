use proto::messages::games::*;
use proto::wire::{Reader, Writer};
use snowwar::{Human, TILE_WIDTH, TilePosition};

use super::lobby::{GUESTS, lobby};
use super::{MACHINE, PILE, SIDE, SNOWMAN, WAVES};

const SNOWMAN_HIT_POINTS: i32 = 20;
const TREE_HEIGHT: i32 = 6000;

pub(super) struct Furniture {
    name: &'static str,
    id: i32,
    x: i32,
    y: i32,
    height: i32,
}

pub(super) const FURNITURE: [Furniture; 9] = [
    Furniture { name: "snst_tree1", id: 101, x: 6, y: 7, height: TREE_HEIGHT },
    Furniture { name: "snst_tree1_d", id: 102, x: 17, y: 8, height: TREE_HEIGHT },
    Furniture { name: "snst_tree1", id: 103, x: 9, y: 18, height: TREE_HEIGHT },
    Furniture { name: "snst_block1", id: 104, x: 11, y: 9, height: 3000 },
    Furniture { name: "snst_block1", id: 105, x: 12, y: 14, height: 3000 },
    Furniture { name: "snst_iceblock", id: 106, x: 4, y: 13, height: 4000 },
    Furniture { name: "snst_fence", id: 107, x: 19, y: 15, height: 2000 },
    Furniture { name: "snst_ballpile", id: 100 + MACHINE, x: 8, y: 11, height: 0 },
    Furniture { name: "snst_ballpile", id: 100 + PILE, x: 15, y: 11, height: 0 },
];

const TREES: std::ops::Range<usize> = 0..3;

fn furniture(mode: GameMode) -> impl Iterator<Item = &'static Furniture> + Clone {
    FURNITURE.iter().chain((mode == GameMode::Cooperative).then_some(&SNOWMAN_FURNITURE))
}

const SNOWMAN_FURNITURE: Furniture = Furniture { name: "xmas_c18_snowman", id: 170, x: 12, y: 11, height: 0 };

fn height_map() -> String {
    let row = |y: i32| -> String {
        let is_corner = |x: i32| x.min(SIDE - 1 - x) + y.min(SIDE - 1 - y) < 4;
        (0..SIDE).map(|x| if is_corner(x) { 'x' } else { '0' }).collect()
    };
    (0..SIDE).map(row).collect::<Vec<_>>().join("\r")
}

pub(super) fn write_level(w: &mut Writer, mode: GameMode) {
    let pieces = furniture(mode);
    w.int(SIDE).int(SIDE).str(&height_map()).int(pieces.clone().count() as i32);
    for piece in pieces {
        w.str(piece.name).int(piece.id).int(piece.x).int(piece.y).int(1).int(1).int(piece.height).int(0).int(0);
        w.bool(piece.height == 0).int(0).str("0");
    }
}

pub(super) fn parsed_level(mode: GameMode) -> Result<GameLevel, String> {
    let mut bytes = Vec::new();
    let mut w = Writer::begin(&mut bytes, 0);
    write_level(&mut w, mode);
    w.finish();
    GameLevel::parse(&mut Reader::new(&bytes[6..])).map_err(|error| error.to_string())
}

pub(super) fn human(id: i32, source: &LobbyPlayer, tile: TilePosition, bot: i32) -> HumanData {
    let location = (tile.x * TILE_WIDTH as i32, tile.y * TILE_WIDTH as i32);
    HumanData {
        variables: HumanVariables {
            id,
            x: location.0,
            y: location.1,
            tile_x: tile.x,
            tile_y: tile.y,
            body_direction: if source.team == 1 { 2 } else { 6 },
            hit_points: if bot == 0 { 5 } else { 2 },
            snowballs: 5,
            bot,
            next_tile_x: tile.x,
            next_tile_y: tile.y,
            move_target_x: location.0,
            move_target_y: location.1,
            team: source.team,
            user_id: source.user_id,
            ..Default::default()
        },
        name: source.name.clone(),
        mission: String::new(),
        figure: source.figure.clone(),
        gender: source.gender.clone(),
    }
}

pub(super) fn objects(mode: GameMode) -> Vec<GameObject> {
    let players = lobby(mode, GUESTS.len() + 1).players;
    let humans = players.iter().enumerate().map(|(index, player)| {
        let column = if index.is_multiple_of(2) { 4 } else { SIDE - 5 };
        GameObject::Human(human(index as i32 + 1, player, TilePosition { x: column, y: 9 + index as i32 }, 0))
    });
    let at = |piece: &Furniture| (piece.x * TILE_WIDTH as i32, piece.y * TILE_WIDTH as i32);
    let trees = FURNITURE[TREES].iter().zip(60..).map(|(piece, id)| {
        let (x, y) = at(piece);
        GameObject::Tree(TreeData { id, x, y, height: TREE_HEIGHT, fuse_object_id: piece.id, maximum_hits: 4, ..Default::default() })
    });
    let (machine, pile) = (&FURNITURE[7], &FURNITURE[8]);
    let supplies = [
        GameObject::Machine(MachineData {
            id: MACHINE,
            x: at(machine).0,
            y: at(machine).1,
            maximum_snowballs: 5,
            snowballs: 2,
            fuse_object_id: machine.id,
            ..Default::default()
        }),
        GameObject::Pile(PileData {
            id: PILE,
            x: at(pile).0,
            y: at(pile).1,
            maximum_snowballs: 12,
            snowballs: 12,
            fuse_object_id: pile.id,
        }),
    ];
    let snowman = (mode == GameMode::Cooperative).then(|| {
        let (x, y) = at(&SNOWMAN_FURNITURE);
        let variables = SnowmanVariables {
            id: SNOWMAN,
            x,
            y,
            direction: 4,
            collision_height: 5000,
            maximum_hit_points: SNOWMAN_HIT_POINTS,
            hit_points: SNOWMAN_HIT_POINTS,
            total_waves: WAVES,
            ..Default::default()
        };
        GameObject::Snowman(SnowmanData { variables, outcome: SnowmanOutcome::Pending })
    });
    humans.chain(trees).chain(supplies).chain(snowman).collect()
}

pub(super) fn is_beside(human: &Human, piece: &Furniture) -> bool {
    let tile = TilePosition::containing(human.location);
    (tile.x - piece.x).abs() <= 1 && (tile.y - piece.y).abs() <= 1
}
