use proto::messages::LockSide;
use ui::window::Window;

use crate::host::State;
use crate::modules::game_furni::dialog::Dialog;

const VIEW: &str = "lock_confirm";
const FRIEND_LOCK: &str = "other_locked_container";
const LOCK: &str = "lock";
const MESSAGE: &str = "message";
const LOCKED_IMAGE: &str = "${image.library.url}furniextras/locked_image.png";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Answer {
    Confirm,
    Refuse,
}

pub fn classify(path: &[String]) -> Option<Answer> {
    path.iter().rev().find_map(|name| match name.as_str() {
        "confirm_button" => Some(Answer::Confirm),
        "cancel_button" | "header_button_close" => Some(Answer::Refuse),
        _ => None,
    })
}

pub struct Confirm {
    pub furni_id: i32,
    pub dialog: Dialog,
}

fn fold_friend_lock(window: &mut Window) {
    if let Some(container) = window.node_mut(FRIEND_LOCK) {
        container.rect.h = 0;
        for part in &mut container.children {
            part.visible = false;
        }
    }
}

impl Confirm {
    pub fn open(state: &mut State, furni_id: i32, side: LockSide) -> Option<Self> {
        let mut window = Window::new(state.instantiate(VIEW)?);
        match side {
            LockSide::Owner => window.show(MESSAGE, false),
            LockSide::Friend => fold_friend_lock(&mut window),
        }
        Some(Self { furni_id, dialog: Dialog::centered(window, state) })
    }

    pub fn friend_confirmed(&mut self) {
        let window = &mut self.dialog.window;
        if let Some(lock) = window.node_mut(LOCK) {
            lock.vars.insert("asset_uri".into(), LOCKED_IMAGE.into());
        }
        window.show(MESSAGE, true);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn closing_the_dialog_refuses_the_lock() {
        let path = |names: &[&str]| names.iter().map(ToString::to_string).collect::<Vec<_>>();
        assert_eq!(classify(&path(&["", "top_list", "", "confirm_button"])), Some(Answer::Confirm));
        assert_eq!(classify(&path(&["", "top_list", "", "cancel_button"])), Some(Answer::Refuse));
        assert_eq!(classify(&path(&["", "header_button_close"])), Some(Answer::Refuse));
        assert_eq!(classify(&path(&["", "top_list", "subtitle"])), None);
    }
}
