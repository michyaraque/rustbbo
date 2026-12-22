use crate::messages::Outgoing;
use crate::wire::{Reader, WireResult, Writer};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RaidProtectionCapability {
    pub room_id: i32,
    pub can_manage: bool,
}

impl RaidProtectionCapability {
    pub fn parse(r: &mut Reader) -> WireResult<Self> {
        Ok(Self { room_id: r.int()?, can_manage: r.bool()? })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RaidProtectionRules {
    pub enabled: bool,
    pub detection_sensitivity: i32,
    pub action: i32,
    pub ban_seconds: i32,
    pub guard_enabled: bool,
    pub guard_seconds: i32,
    pub guard_sensitivity: i32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RaidProtectionSettings {
    pub room_id: i32,
    pub rules: RaidProtectionRules,
    pub incident_active: bool,
    pub last_raid_at: i32,
}

impl RaidProtectionSettings {
    pub fn parse(r: &mut Reader) -> WireResult<Self> {
        let room_id = r.int()?;
        Self::parse_of(room_id, r)
    }

    fn parse_of(room_id: i32, r: &mut Reader) -> WireResult<Self> {
        Ok(Self { room_id, rules: RaidProtectionRules::parse(r)?, incident_active: r.bool()?, last_raid_at: r.int()? })
    }

    pub fn write(&self, w: &mut Writer) {
        w.int(self.room_id);
        self.rules.write(w);
        w.bool(self.incident_active).int(self.last_raid_at);
    }
}

impl RaidProtectionRules {
    fn parse(r: &mut Reader) -> WireResult<Self> {
        Ok(Self {
            enabled: r.bool()?,
            detection_sensitivity: r.int()?,
            action: r.int()?,
            ban_seconds: r.int()?,
            guard_enabled: r.bool()?,
            guard_seconds: r.int()?,
            guard_sensitivity: r.int()?,
        })
    }

    fn write(&self, w: &mut Writer) {
        w.bool(self.enabled).int(self.detection_sensitivity).int(self.action).int(self.ban_seconds);
        w.bool(self.guard_enabled).int(self.guard_seconds).int(self.guard_sensitivity);
    }
}

pub const RAID_SETTINGS_SAVED: i32 = 0;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RaidProtectionSettingsResult {
    pub code: i32,
    pub settings: RaidProtectionSettings,
}

impl RaidProtectionSettingsResult {
    pub fn parse(r: &mut Reader) -> WireResult<Self> {
        let (room_id, code) = (r.int()?, r.int()?);
        Ok(Self { code, settings: RaidProtectionSettings::parse_of(room_id, r)? })
    }

    pub fn write(&self, w: &mut Writer) {
        w.int(self.settings.room_id).int(self.code);
        self.settings.rules.write(w);
        w.bool(self.settings.incident_active).int(self.settings.last_raid_at);
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct GetRaidProtectionSettings {
    pub room_id: i32,
}

impl Outgoing for GetRaidProtectionSettings {
    const NAME: &'static str = "GetRaidProtectionSettings";

    fn write(&self, w: &mut Writer) {
        w.int(self.room_id);
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SaveRaidProtectionSettings {
    pub room_id: i32,
    pub rules: RaidProtectionRules,
    pub confirmed: bool,
}

impl SaveRaidProtectionSettings {
    pub fn parse(r: &mut Reader) -> WireResult<Self> {
        Ok(Self { room_id: r.int()?, rules: RaidProtectionRules::parse(r)?, confirmed: r.bool()? })
    }
}

impl Outgoing for SaveRaidProtectionSettings {
    const NAME: &'static str = "SaveRaidProtectionSettings";

    fn write(&self, w: &mut Writer) {
        w.int(self.room_id);
        self.rules.write(w);
        w.bool(self.confirmed);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn body(f: impl FnOnce(&mut Writer)) -> Vec<u8> {
        let mut out = Vec::new();
        let mut w = Writer::begin(&mut out, 1);
        f(&mut w);
        w.finish();
        out[6..].to_vec()
    }

    const RULES: RaidProtectionRules = RaidProtectionRules {
        enabled: true,
        detection_sensitivity: 1,
        action: 1,
        ban_seconds: 3600,
        guard_enabled: false,
        guard_seconds: 900,
        guard_sensitivity: 2,
    };

    #[test]
    fn settings_follow_the_room_and_results_put_their_code_first() {
        let settings = RaidProtectionSettings { room_id: 12, rules: RULES, incident_active: true, last_raid_at: 1_600_000_000 };
        assert_eq!(RaidProtectionSettings::parse(&mut Reader::new(&body(|w| settings.write(w)))).unwrap(), settings);
        let result = RaidProtectionSettingsResult { code: 4, settings };
        assert_eq!(RaidProtectionSettingsResult::parse(&mut Reader::new(&body(|w| result.write(w)))).unwrap(), result);
    }

    #[test]
    fn a_save_ends_with_its_confirmation() {
        let save = SaveRaidProtectionSettings { room_id: 12, rules: RULES, confirmed: true };
        let written = body(|w| save.write(w));
        assert_eq!(
            written,
            body(|w| {
                w.int(12).bool(true).int(1).int(1).int(3600).bool(false).int(900).int(2).bool(true);
            })
        );
        assert_eq!(SaveRaidProtectionSettings::parse(&mut Reader::new(&written)).unwrap(), save);
    }
}
