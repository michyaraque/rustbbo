use proto::messages::{FURNI_SOURCE_FURNI_PICKS_1, FURNI_SOURCE_FURNI_PICKS_2, InputSources, WiredKind};

pub(super) const MOVE_AND_ROTATE: i32 = 4;
pub(super) const MOVE_FURNI_TO_FURNI: i32 = 34;
pub(super) const STUFF_TYPE_MATCHES: i32 = 8;
const CHANGE_VARIABLE: i32 = 41;
const SET_FURNI_TRANSPARENCY: i32 = 61;
const PLAY_TRAX_SOUND: i32 = 85;
const CONTEXT_MENU: i32 = 2004;
const CONTEXT_MENU_SOURCES: usize = 12;
const TRIGGERED: [i32; 3] = [0, 200, 201];

fn triggered(furni: usize, users: usize) -> InputSources {
    InputSources {
        allowed_furni: vec![TRIGGERED.to_vec(); furni],
        allowed_users: vec![TRIGGERED.to_vec(); users],
        default_furni: vec![0; furni],
        default_users: vec![0; users],
    }
}

fn picked(lists: &[i32]) -> InputSources {
    let allowed = |pick: &i32| std::iter::once(*pick).chain(TRIGGERED).collect();
    InputSources { allowed_furni: lists.iter().map(allowed).collect(), default_furni: lists.to_vec(), ..InputSources::default() }
}

pub(super) fn advanced(kind: WiredKind, code: i32) -> Option<InputSources> {
    Some(match (kind, code) {
        (WiredKind::Action, MOVE_AND_ROTATE) => picked(&[FURNI_SOURCE_FURNI_PICKS_1]),
        (WiredKind::Action, MOVE_FURNI_TO_FURNI) | (WiredKind::Condition, STUFF_TYPE_MATCHES) => {
            picked(&[FURNI_SOURCE_FURNI_PICKS_1, FURNI_SOURCE_FURNI_PICKS_2])
        }
        (WiredKind::Action, CHANGE_VARIABLE | PLAY_TRAX_SOUND) => triggered(2, 2),
        (WiredKind::Action, SET_FURNI_TRANSPARENCY) => triggered(1, 2),
        (WiredKind::Addon, CONTEXT_MENU) => triggered(CONTEXT_MENU_SOURCES, CONTEXT_MENU_SOURCES),
        _ => return None,
    })
}
