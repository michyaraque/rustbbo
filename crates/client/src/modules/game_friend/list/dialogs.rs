use ui::layout::Node;
use ui::window::Window;

use crate::content::FriendListLayouts;
use crate::localization::Params;

pub const MESSAGE_LIMIT: usize = 120;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DialogKind {
    Remove { ids: Vec<i32> },
    Invite { ids: Vec<i32>, message: String },
}

pub struct Dialog {
    pub kind: DialogKind,
    pub window: Window,
    pub placed: bool,
    pub drag: Option<(i32, i32)>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Answer {
    Ok,
    Cancel,
    Message,
}

pub fn answer(path: &[String]) -> Option<Answer> {
    path.iter().rev().find_map(|p| match p.as_str() {
        "ok" => Some(Answer::Ok),
        "cancel" | "header_button_close" => Some(Answer::Cancel),
        "message_input" => Some(Answer::Message),
        _ => None,
    })
}

fn frame(template: &Node) -> Window {
    let mut window = Window::new(template.clone());
    window.arrange();
    window
}

pub fn remove(layouts: &FriendListLayouts, ids: Vec<i32>, names: &str, text: impl Fn(&str) -> String) -> Dialog {
    let mut window = frame(&layouts.remove_confirm.root);
    window.caption("remove_info", text("friendlist.removefriendconfirm.userlist").fill_param("user_names", names));
    Dialog { kind: DialogKind::Remove { ids }, window, placed: false, drag: None }
}

pub fn invite(layouts: &FriendListLayouts, ids: Vec<i32>, text: impl Fn(&str) -> String) -> Dialog {
    let mut window = frame(&layouts.invite_confirm.root);
    window.caption("invite_summary", text("friendlist.invite.summary").fill_param("count", &ids.len().to_string()));
    Dialog { kind: DialogKind::Invite { ids, message: String::new() }, window, placed: false, drag: None }
}

impl Dialog {
    pub fn set_message(&mut self, text: &str, focused: bool) {
        let DialogKind::Invite { message, .. } = &mut self.kind else { return };
        *message = text.chars().take(MESSAGE_LIMIT).collect();
        let shown = message.clone();
        if let Some(input) = self.window.node_mut("message_input") {
            input.caption = shown;
            input.vars.insert("caret".into(), if focused { "true" } else { "false" }.into());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dialog_buttons_answer() {
        let path = |p: &[&str]| p.iter().map(|s| s.to_string()).collect::<Vec<_>>();
        assert_eq!(answer(&path(&["alert_ 0", "ok"])), Some(Answer::Ok));
        assert_eq!(answer(&path(&["alert_ 0", "titlebar", "header_button_close"])), Some(Answer::Cancel));
        assert_eq!(answer(&path(&["alert_ 2", "border", "message_input"])), Some(Answer::Message));
    }
}
