use crate::messages::Outgoing;
use crate::messages::empty_message;
use crate::wire::{Reader, WireResult, Writer};

empty_message!(GetMOTD);

pub fn parse_motd(r: &mut Reader) -> WireResult<Vec<String>> {
    let count = r.int()?.max(0);
    (0..count).map(|_| r.string()).collect()
}

pub fn write_motd(w: &mut Writer, messages: &[&str]) {
    w.int(messages.len() as i32);
    for m in messages {
        w.str(m);
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NotificationDialog {
    pub kind: String,
    pub parameters: Vec<(String, String)>,
}

impl NotificationDialog {
    pub fn parse(r: &mut Reader) -> WireResult<Self> {
        let kind = r.string()?;
        let count = r.int()?.max(0);
        let parameters = (0..count).map(|_| Ok((r.string()?, r.string()?))).collect::<WireResult<_>>()?;
        Ok(Self { kind, parameters })
    }

    pub fn write(&self, w: &mut Writer) {
        w.str(&self.kind).int(self.parameters.len() as i32);
        for (k, v) in &self.parameters {
            w.str(k).str(v);
        }
    }

    pub fn get(&self, key: &str) -> Option<&str> {
        self.parameters.iter().find(|(k, _)| k == key).map(|(_, v)| v.as_str())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ModerationMessage {
    pub message: String,
    pub url: String,
}

impl ModerationMessage {
    pub fn parse(r: &mut Reader) -> WireResult<Self> {
        Ok(Self { message: r.string()?, url: r.string()? })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RespectNotification {
    pub user_id: i32,
    pub respect_total: i32,
}

impl RespectNotification {
    pub fn parse(r: &mut Reader) -> WireResult<Self> {
        Ok(Self { user_id: r.int()?, respect_total: r.int()? })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct HotelClosed {
    pub open_hour: i32,
    pub open_minute: i32,
    pub thrown_out: bool,
}

impl HotelClosed {
    pub fn parse(r: &mut Reader, with_thrown_out: bool) -> WireResult<Self> {
        let (open_hour, open_minute) = (r.int()?, r.int()?);
        let thrown_out = if with_thrown_out { r.bool()? } else { true };
        Ok(Self { open_hour, open_minute, thrown_out })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MaintenanceStatus {
    pub in_maintenance: bool,
    pub minutes_until: i32,
    pub duration: i32,
}

const DEFAULT_MAINTENANCE_DURATION: i32 = 15;

impl MaintenanceStatus {
    pub fn parse(r: &mut Reader) -> WireResult<Self> {
        let (in_maintenance, minutes_until) = (r.bool()?, r.int()?);
        let duration = if r.remaining() > 0 { r.int()? } else { DEFAULT_MAINTENANCE_DURATION };
        Ok(Self { in_maintenance, minutes_until, duration })
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RoomMessagesPosted {
    pub room_id: i32,
    pub room_name: String,
    pub count: i32,
}

impl RoomMessagesPosted {
    pub fn parse(r: &mut Reader) -> WireResult<Self> {
        Ok(Self { room_id: r.int()?, room_name: r.string()?, count: r.int()? })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FloodControl {
    pub seconds: i32,
}

impl FloodControl {
    pub fn parse(r: &mut Reader) -> WireResult<Self> {
        Ok(Self { seconds: r.int()? })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RemainingMutePeriod {
    pub seconds_remaining: i32,
}

impl RemainingMutePeriod {
    pub fn parse(r: &mut Reader) -> WireResult<Self> {
        Ok(Self { seconds_remaining: r.int()? })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn body(f: impl FnOnce(&mut Writer)) -> Vec<u8> {
        let mut buf = Vec::new();
        let mut w = Writer::begin(&mut buf, 1);
        f(&mut w);
        w.finish();
        buf[6..].to_vec()
    }

    #[test]
    fn motd_and_dialog_round_trip() {
        assert_eq!(parse_motd(&mut Reader::new(&body(|w| write_motd(w, &["one", "two"])))).unwrap(), vec!["one", "two"]);
        let dialog = NotificationDialog { kind: "cfh.created".into(), parameters: vec![("message".into(), "sent".into())] };
        let parsed = NotificationDialog::parse(&mut Reader::new(&body(|w| dialog.write(w)))).unwrap();
        assert_eq!(parsed.get("message"), Some("sent"));
        assert_eq!(parsed.get("linkUrl"), None);
    }

    #[test]
    fn maintenance_duration_is_optional() {
        let short = MaintenanceStatus::parse(&mut Reader::new(&body(|w| {
            w.bool(false).int(5);
        })))
        .unwrap();
        assert_eq!(short.duration, DEFAULT_MAINTENANCE_DURATION);
        let full = MaintenanceStatus::parse(&mut Reader::new(&body(|w| {
            w.bool(false).int(5).int(30);
        })))
        .unwrap();
        assert_eq!(full.duration, 30);
    }

    #[test]
    fn mute_messages_carry_their_seconds() {
        let flood = FloodControl::parse(&mut Reader::new(&body(|w| {
            w.int(30);
        })))
        .unwrap();
        assert_eq!(flood.seconds, 30);
        let mute = RemainingMutePeriod::parse(&mut Reader::new(&body(|w| {
            w.int(3725);
        })))
        .unwrap();
        assert_eq!(mute.seconds_remaining, 3725);
    }
}
