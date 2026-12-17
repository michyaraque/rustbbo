pub const COLOR_BUTTON_NAMES: [&str; 8] = ["blue", "purple", "green", "yellow", "white", "red", "orange", "cyan"];
pub const FIELD_MAX_LINES: usize = 14;
pub const FIELD_MAX_CHARS: usize = 500;
pub const SPAM_WALL_COLOR: &str = "FFFF33";
const POST_IT_TYPE: &str = "post_it";
const STICKIE_ASSET: &str = "stickie";
const RGB_MASK: u32 = 0xFF_FFFF;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Furni,
    SpamWall,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Note {
    pub kind: Kind,
    pub object_id: i32,
    pub object_type: String,
    pub location: String,
    pub text: String,
    pub color_hex: String,
    pub controller: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Outcome {
    Nothing,
    SetItemData { id: i32, color_hex: String, text: String },
    AddSpamWallPostIt { id: i32, location: String, color_hex: String, text: String },
    RemoveItem { id: i32 },
}

pub fn color_hex(rgb: u32) -> String {
    format!("{:06X}", rgb & RGB_MASK)
}

pub fn background_asset(object_type: &str) -> String {
    object_type.replace(POST_IT_TYPE, STICKIE_ASSET)
}

pub fn limit(text: &mut String, mut lines: impl FnMut(&str) -> usize) {
    if text.chars().count() > FIELD_MAX_CHARS {
        *text = text.chars().take(FIELD_MAX_CHARS).collect();
    }
    if lines(text) >= FIELD_MAX_LINES {
        text.pop();
    }
}

impl Note {
    pub fn furni(object_id: i32, object_type: String, color_hex: String, text: String, controller: bool) -> Self {
        Self { kind: Kind::Furni, object_id, object_type, location: String::new(), text, color_hex, controller }
    }

    pub fn spam_wall(object_id: i32, location: String, object_type: String) -> Self {
        Self { kind: Kind::SpamWall, object_id, object_type, location, text: String::new(), color_hex: SPAM_WALL_COLOR.into(), controller: true }
    }

    pub fn shows_colors(&self) -> bool {
        self.controller && self.object_type == POST_IT_TYPE
    }

    pub fn close(&self, edited: &str) -> Outcome {
        match self.kind {
            Kind::Furni if edited != self.text => {
                Outcome::SetItemData { id: self.object_id, color_hex: self.color_hex.clone(), text: edited.into() }
            }
            Kind::Furni => Outcome::Nothing,
            Kind::SpamWall => Outcome::AddSpamWallPostIt {
                id: self.object_id,
                location: self.location.clone(),
                color_hex: self.color_hex.clone(),
                text: edited.into(),
            },
        }
    }

    pub fn recolor(&mut self, rgb: u32, edited: &str) -> Option<Outcome> {
        self.text = edited.into();
        let hex = color_hex(rgb);
        if hex == self.color_hex {
            return None;
        }
        self.color_hex = hex;
        Some(match self.kind {
            Kind::Furni => Outcome::SetItemData { id: self.object_id, color_hex: self.color_hex.clone(), text: self.text.clone() },
            Kind::SpamWall => Outcome::Nothing,
        })
    }

    pub fn delete(&self) -> Option<Outcome> {
        match self.kind {
            Kind::Furni if self.controller => Some(Outcome::RemoveItem { id: self.object_id }),
            Kind::Furni => None,
            Kind::SpamWall => Some(Outcome::Nothing),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn note(controller: bool) -> Note {
        Note::furni(31, "post_it".into(), "FFFF33".into(), "first".into(), controller)
    }

    #[test]
    fn closing_saves_only_changed_text() {
        let n = note(false);
        assert_eq!(n.close("first"), Outcome::Nothing);
        assert_eq!(n.close("second"), Outcome::SetItemData { id: 31, color_hex: "FFFF33".into(), text: "second".into() });
    }

    #[test]
    fn recolouring_sends_the_last_six_hex_digits_once() {
        let mut n = note(true);
        assert_eq!(
            n.recolor(0xFF9C_CEFF, "edited"),
            Some(Outcome::SetItemData { id: 31, color_hex: "9CCEFF".into(), text: "edited".into() })
        );
        assert_eq!(n.recolor(0x9CCEFF, "edited"), None);
        assert_eq!(color_hex(0xFF00_FF00), "00FF00");
    }

    #[test]
    fn only_controllers_delete_and_see_colours_on_plain_notes() {
        assert_eq!(note(true).delete(), Some(Outcome::RemoveItem { id: 31 }));
        assert_eq!(note(false).delete(), None);
        assert!(note(true).shows_colors() && !note(false).shows_colors());
        let special = Note::furni(31, "post_it_vd".into(), "FFFF33".into(), String::new(), true);
        assert!(!special.shows_colors());
        assert_eq!(background_asset("post_it_vd"), "stickie_vd");
        assert_eq!(background_asset("post_it"), "stickie");
    }

    #[test]
    fn spam_wall_notes_post_on_close_and_recolour_locally() {
        let mut n = Note::spam_wall(8, ":w=1,2 l=3,4 r".into(), "post_it".into());
        assert_eq!(n.recolor(0xFFFF_9C9C, ""), Some(Outcome::Nothing));
        assert_eq!(
            n.close("hello"),
            Outcome::AddSpamWallPostIt { id: 8, location: ":w=1,2 l=3,4 r".into(), color_hex: "FF9C9C".into(), text: "hello".into() }
        );
        assert_eq!(n.delete(), Some(Outcome::Nothing));
    }

    #[test]
    fn the_field_keeps_under_the_line_and_character_limits() {
        let mut long = "a".repeat(FIELD_MAX_CHARS + 20);
        limit(&mut long, |_| 1);
        assert_eq!(long.chars().count(), FIELD_MAX_CHARS);
        let mut tall = "x\n".repeat(FIELD_MAX_LINES);
        let before = tall.len();
        limit(&mut tall, |t| t.split('\n').count());
        assert_eq!(tall.len(), before - 1);
    }
}
