use crate::wire::{Reader, WireResult, Writer};

macro_rules! wire_enum {
    ($name:ident { $($variant:ident = $value:literal),+ $(,)? } default $default:ident) => {
        #[derive(Debug, Clone, Copy, PartialEq, Eq)]
        pub enum $name {
            $($variant,)+
        }

        impl Default for $name {
            fn default() -> Self {
                Self::$default
            }
        }

        impl $name {
            pub const ALL: &'static [Self] = &[$(Self::$variant),+];

            pub fn wire(self) -> i32 {
                match self {
                    $(Self::$variant => $value,)+
                }
            }

            pub fn from_wire(value: i32) -> Self {
                match value {
                    $($value => Self::$variant,)+
                    _ => Self::$default,
                }
            }
        }

        impl From<$name> for i32 {
            fn from(value: $name) -> i32 {
                value.wire()
            }
        }
    };
}

wire_enum!(ChatMode { FreeFlow = 0, LineByLine = 1 } default FreeFlow);
wire_enum!(BubbleWidth { Wide = 0, Normal = 1, Thin = 2 } default Normal);
wire_enum!(ScrollSpeed { Fast = 0, Normal = 1, Slow = 2 } default Normal);
wire_enum!(FloodFilter { Strict = 0, Normal = 1, Loose = 2 } default Normal);
wire_enum!(OnlineIndicator { Everyone = 0, RelationshipStatus = 1, Nobody = 2 } default Everyone);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct ChatPreferences {
    pub mode: ChatMode,
    pub bubble_width: BubbleWidth,
    pub scroll_speed: ScrollSpeed,
}

impl ChatPreferences {
    pub fn write(&self, w: &mut Writer) {
        w.bool(false).int(self.mode.wire()).int(self.bubble_width.wire()).int(self.scroll_speed.wire());
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct WiredPreferences {
    pub menu_button: bool,
    pub inspect_button: bool,
    pub play_test: bool,
    pub whisper_disabled: bool,
    pub show_all_notifications: bool,
    pub ui_style: String,
}

impl WiredPreferences {
    pub fn write(&self, w: &mut Writer) {
        w.bool(self.menu_button).bool(self.inspect_button).bool(self.play_test).int(0);
        w.bool(self.whisper_disabled).bool(self.show_all_notifications).str(&self.ui_style);
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct AccountPreferences {
    pub ui_volume: i32,
    pub furni_volume: i32,
    pub trax_volume: i32,
    pub free_flow_chat_disabled: bool,
    pub room_invites_ignored: bool,
    pub room_camera_follow_disabled: bool,
    pub ui_flags: i32,
    pub chat_style: i32,
    pub wired: WiredPreferences,
    pub chat_size: i32,
    pub chat: ChatPreferences,
    pub online_indicator: OnlineIndicator,
    pub keyboard_layout: i32,
    pub sample_volume: i32,
}

pub fn parse_account_preferences(r: &mut Reader) -> WireResult<AccountPreferences> {
    let (ui_volume, furni_volume, trax_volume) = (r.int()?, r.int()?, r.int()?);
    let (mut free_flow_chat_disabled, room_invites_ignored, room_camera_follow_disabled) = (r.bool()?, r.bool()?, r.bool()?);
    let (ui_flags, chat_style) = (r.int()?, r.int()?);
    let (menu_button, inspect_button, play_test) = (r.bool()?, r.bool()?, r.bool()?);
    r.int()?;
    let whisper_disabled = r.bool()?;
    let more = |r: &Reader| r.remaining() > 0;
    let show_all_notifications = if more(r) { r.bool()? } else { false };
    let ui_style = if more(r) { r.string()? } else { String::new() };
    let chat_size = if more(r) { r.int()? } else { 0 };
    let mode = if more(r) {
        let mode = r.int()?;
        free_flow_chat_disabled = mode != ChatMode::FreeFlow.wire();
        ChatMode::from_wire(mode)
    } else {
        ChatMode::FreeFlow
    };
    let bubble_width = if more(r) { BubbleWidth::from_wire(r.int()?) } else { BubbleWidth::Normal };
    let scroll_speed = if more(r) { ScrollSpeed::from_wire(r.int()?) } else { ScrollSpeed::Normal };
    let online_indicator = if more(r) { OnlineIndicator::from_wire(r.int()?) } else { OnlineIndicator::Everyone };
    let keyboard_layout = if more(r) { r.int()? } else { 0 };
    let sample_volume = if more(r) { r.int()? } else { -1 };
    Ok(AccountPreferences {
        ui_volume,
        furni_volume,
        trax_volume,
        free_flow_chat_disabled,
        room_invites_ignored,
        room_camera_follow_disabled,
        ui_flags,
        chat_style,
        wired: WiredPreferences { menu_button, inspect_button, play_test, whisper_disabled, show_all_notifications, ui_style },
        chat_size,
        chat: ChatPreferences { mode, bubble_width, scroll_speed },
        online_indicator,
        keyboard_layout,
        sample_volume,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn body(f: impl FnOnce(&mut Writer)) -> Vec<u8> {
        let mut out = Vec::new();
        let mut w = Writer::begin(&mut out, 0);
        f(&mut w);
        w.finish();
        out[6..].to_vec()
    }

    fn head(w: &mut Writer) {
        w.int(40).int(50).int(60).bool(false).bool(true).bool(true).int(3).int(7);
        w.bool(true).bool(false).bool(true).int(0).bool(true);
    }

    #[test]
    fn short_preferences_fall_back_to_the_defaults() {
        let b = body(head);
        let p = parse_account_preferences(&mut Reader::new(&b)).unwrap();
        assert_eq!((p.ui_volume, p.furni_volume, p.trax_volume, p.chat_style), (40, 50, 60, 7));
        assert!(p.room_invites_ignored && p.room_camera_follow_disabled && p.wired.whisper_disabled);
        assert_eq!(p.chat, ChatPreferences::default());
        assert_eq!((p.online_indicator, p.sample_volume), (OnlineIndicator::Everyone, -1));
    }

    #[test]
    fn full_preferences_read_chat_and_online_indicator() {
        let b = body(|w| {
            head(w);
            w.bool(true).str("volter").int(2).int(1).int(2).int(0).int(2).int(1).int(80);
        });
        let p = parse_account_preferences(&mut Reader::new(&b)).unwrap();
        assert_eq!(p.wired.ui_style, "volter");
        assert_eq!(p.chat_size, 2);
        assert!(p.free_flow_chat_disabled);
        assert_eq!(
            p.chat,
            ChatPreferences { mode: ChatMode::LineByLine, bubble_width: BubbleWidth::Thin, scroll_speed: ScrollSpeed::Fast }
        );
        assert_eq!(p.online_indicator, OnlineIndicator::Nobody);
        assert_eq!((p.keyboard_layout, p.sample_volume), (1, 80));
    }

    #[test]
    fn unknown_values_are_sanitized() {
        assert_eq!(BubbleWidth::from_wire(9), BubbleWidth::Normal);
        assert_eq!(ChatMode::from_wire(-1), ChatMode::FreeFlow);
        assert_eq!(ScrollSpeed::from_wire(3), ScrollSpeed::Normal);
    }

    #[test]
    fn composers_follow_the_reference_order() {
        let chat = ChatPreferences { mode: ChatMode::LineByLine, bubble_width: BubbleWidth::Wide, scroll_speed: ScrollSpeed::Slow };
        assert_eq!(
            body(|w| chat.write(w)),
            body(|w| {
                w.bool(false).int(1).int(0).int(2);
            })
        );
        let wired = WiredPreferences { whisper_disabled: true, ui_style: "x".into(), ..Default::default() };
        assert_eq!(
            body(|w| wired.write(w)),
            body(|w| {
                w.bool(false).bool(false).bool(false).int(0).bool(true).bool(false).str("x");
            })
        );
    }
}
