use super::Outgoing;
use super::users::user_id_message;
use crate::wire::{Reader, WireResult, Writer};

user_id_message!(RoomDimmerGetPresets, RoomDimmerChangeState, SetMannequinFigure);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DimmerPreset {
    pub id: i32,
    pub effect: i32,
    pub color: u32,
    pub brightness: i32,
    pub keeps_furni_lights: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RoomDimmerPresets {
    pub selected: i32,
    pub presets: Vec<DimmerPreset>,
    pub is_on: bool,
    pub item_id: i32,
}

const COLOR_RADIX: u32 = 16;

fn dimmer_color(text: &str) -> u32 {
    let digits = text.get(1..).unwrap_or_default();
    let end = digits.find(|c: char| !c.is_ascii_hexdigit()).unwrap_or(digits.len());
    u32::from_str_radix(&digits[..end], COLOR_RADIX).unwrap_or(0)
}

impl DimmerPreset {
    fn parse(r: &mut Reader) -> WireResult<Self> {
        Ok(Self {
            id: r.int()?,
            effect: r.int()?,
            color: dimmer_color(r.str()?.as_ref()),
            brightness: r.int()?,
            keeps_furni_lights: r.bool()?,
        })
    }

    fn write(&self, w: &mut Writer) {
        w.int(self.id).int(self.effect).str(&format!("#{:06X}", self.color)).int(self.brightness).bool(self.keeps_furni_lights);
    }
}

impl RoomDimmerPresets {
    pub fn parse(r: &mut Reader) -> WireResult<Self> {
        let count = r.int()?.max(0);
        let selected = r.int()?;
        let presets = (0..count).map(|_| DimmerPreset::parse(r)).collect::<WireResult<_>>()?;
        Ok(Self { selected, presets, is_on: r.bool()?, item_id: r.int()? })
    }

    pub fn write(&self, w: &mut Writer) {
        w.int(self.presets.len() as i32).int(self.selected);
        for preset in &self.presets {
            preset.write(w);
        }
        w.bool(self.is_on).int(self.item_id);
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RoomDimmerSavePreset {
    pub preset: DimmerPreset,
    pub apply: bool,
    pub item_id: i32,
}

impl RoomDimmerSavePreset {
    pub fn parse(r: &mut Reader) -> WireResult<Self> {
        let (id, effect, color, brightness) = (r.int()?, r.int()?, dimmer_color(r.str()?.as_ref()), r.int()?);
        let (apply, keeps_furni_lights) = (r.bool()?, r.bool()?);
        Ok(Self { preset: DimmerPreset { id, effect, color, brightness, keeps_furni_lights }, apply, item_id: r.int()? })
    }
}

impl Outgoing for RoomDimmerSavePreset {
    const NAME: &'static str = "RoomDimmerSavePreset";

    fn write(&self, w: &mut Writer) {
        let p = &self.preset;
        w.int(p.id).int(p.effect).str(&format!("#{:06X}", p.color)).int(p.brightness);
        w.bool(self.apply).bool(p.keeps_furni_lights).int(self.item_id);
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SetRoomBackgroundColorData {
    pub furni_id: i32,
    pub hue: i32,
    pub saturation: i32,
    pub lightness: i32,
}

impl SetRoomBackgroundColorData {
    pub fn parse(r: &mut Reader) -> WireResult<Self> {
        Ok(Self { furni_id: r.int()?, hue: r.int()?, saturation: r.int()?, lightness: r.int()? })
    }
}

impl Outgoing for SetRoomBackgroundColorData {
    const NAME: &'static str = "SetRoomBackgroundColorData";

    fn write(&self, w: &mut Writer) {
        w.int(self.furni_id).int(self.hue).int(self.saturation).int(self.lightness);
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct SetObjectData {
    pub furni_id: i32,
    pub values: Vec<(String, String)>,
}

impl SetObjectData {
    pub fn parse(r: &mut Reader) -> WireResult<Self> {
        let furni_id = r.int()?;
        let values = (0..r.int()?.max(0) / 2).map(|_| Ok((r.string()?, r.string()?))).collect::<WireResult<_>>()?;
        Ok(Self { furni_id, values })
    }
}

impl Outgoing for SetObjectData {
    const NAME: &'static str = "SetObjectData";

    fn write(&self, w: &mut Writer) {
        w.int(self.furni_id).int(self.values.len() as i32 * 2);
        for (key, value) in &self.values {
            w.str(key).str(value);
        }
    }
}

pub const ABOVE_STACK: i32 = -100;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SetCustomStackingHeight {
    pub furni_id: i32,
    pub centimeters: i32,
    pub multi_walk: Option<bool>,
}

impl Outgoing for SetCustomStackingHeight {
    const NAME: &'static str = "SetCustomStackingHeight";

    fn write(&self, w: &mut Writer) {
        w.int(self.furni_id).int(self.centimeters);
        if let Some(multi_walk) = self.multi_walk {
            w.bool(multi_walk);
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AdjacentHeight {
    Lower,
    Higher,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SetAdjacentCustomStackingHeight {
    pub furni_id: i32,
    pub adjacent: AdjacentHeight,
}

impl SetAdjacentCustomStackingHeight {
    pub fn parse(r: &mut Reader) -> WireResult<Self> {
        Ok(Self { furni_id: r.int()?, adjacent: if r.bool()? { AdjacentHeight::Lower } else { AdjacentHeight::Higher } })
    }
}

impl Outgoing for SetAdjacentCustomStackingHeight {
    const NAME: &'static str = "SetAdjacentCustomStackingHeight";

    fn write(&self, w: &mut Writer) {
        w.int(self.furni_id).bool(self.adjacent == AdjacentHeight::Lower);
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SetMannequinName {
    pub furni_id: i32,
    pub name: String,
}

impl SetMannequinName {
    pub fn parse(r: &mut Reader) -> WireResult<Self> {
        Ok(Self { furni_id: r.int()?, name: r.string()? })
    }
}

impl Outgoing for SetMannequinName {
    const NAME: &'static str = "SetMannequinName";

    fn write(&self, w: &mut Writer) {
        w.int(self.furni_id).str(&self.name);
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OpenMysteryTrophy {
    pub furni_id: i32,
    pub inscription: String,
}

impl OpenMysteryTrophy {
    pub fn parse(r: &mut Reader) -> WireResult<Self> {
        Ok(Self { furni_id: r.int()?, inscription: r.string()? })
    }
}

impl Outgoing for OpenMysteryTrophy {
    const NAME: &'static str = "OpenMysteryTrophy";

    fn write(&self, w: &mut Writer) {
        w.int(self.furni_id).str(&self.inscription);
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RecolorFurniture {
    pub furni_id: i32,
    pub scope: i32,
    pub color: u32,
}

impl RecolorFurniture {
    pub fn parse(r: &mut Reader) -> WireResult<Self> {
        let (furni_id, scope) = (r.int()?, r.int()?);
        let mut channel = || r.int().map(|value| value as u32 & 0xFF);
        let color = (channel()? << 16) | (channel()? << 8) | channel()?;
        Ok(Self { furni_id, scope, color })
    }
}

impl Outgoing for RecolorFurniture {
    const NAME: &'static str = "RecolorFurniture";

    fn write(&self, w: &mut Writer) {
        let [_, red, green, blue] = self.color.to_be_bytes().map(i32::from);
        w.int(self.furni_id).int(self.scope).int(red).int(green).int(blue);
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GetBadgeInfo(pub String);

impl Outgoing for GetBadgeInfo {
    const NAME: &'static str = "GetBadgeInfo";

    fn write(&self, w: &mut Writer) {
        w.str(&self.0);
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BadgeInfo {
    pub id: i32,
    pub code: String,
    pub owner_count: i32,
    pub rarity: i32,
}

impl BadgeInfo {
    pub fn parse(r: &mut Reader) -> WireResult<Self> {
        Ok(Self { id: r.int()?, code: r.string()?, owner_count: r.int()?, rarity: r.int()? })
    }

    pub fn write(&self, w: &mut Writer) {
        w.int(self.id).str(&self.code).int(self.owner_count).int(self.rarity);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn bytes(write: impl FnOnce(&mut Writer)) -> Vec<u8> {
        let mut buf = Vec::new();
        let mut w = Writer::begin(&mut buf, 0);
        write(&mut w);
        w.finish();
        buf[6..].to_vec()
    }

    #[test]
    fn object_data_counts_keys_and_values() {
        let sent = SetObjectData { furni_id: 4, values: vec![("offsetX".into(), "1".into()), ("offsetY".into(), "-2".into())] };
        let data = bytes(|w| sent.write(w));
        assert_eq!(&data[4..8], &[0, 0, 0, 4]);
        assert_eq!(SetObjectData::parse(&mut Reader::new(&data)), Ok(sent));
    }

    #[test]
    fn dimmer_presets_carry_the_count_before_the_selection() {
        let preset = DimmerPreset { id: 1, effect: 2, color: 0x74F5F5, brightness: 200, keeps_furni_lights: true };
        let presets = RoomDimmerPresets { selected: 1, presets: vec![preset], is_on: true, item_id: 40 };
        let data = bytes(|w| presets.write(w));
        assert_eq!(&data[..8], &[0, 0, 0, 1, 0, 0, 0, 1]);
        assert_eq!(RoomDimmerPresets::parse(&mut Reader::new(&data)).unwrap(), presets);
    }

    #[test]
    fn dimmer_colors_read_like_a_lenient_hexadecimal_number() {
        assert_eq!([dimmer_color("#0053F7"), dimmer_color("#12zz"), dimmer_color("")], [0x0053F7, 0x12, 0]);
    }

    #[test]
    fn saved_presets_put_the_apply_flag_before_the_lights() {
        let preset = DimmerPreset { id: 3, effect: 1, color: 0xFF, brightness: 90, keeps_furni_lights: false };
        let save = RoomDimmerSavePreset { preset, apply: true, item_id: 7 };
        let data = bytes(|w| save.write(w));
        assert_eq!(data[data.len() - 6..], [1, 0, 0, 0, 0, 7]);
        assert_eq!(RoomDimmerSavePreset::parse(&mut Reader::new(&data)).unwrap(), save);
    }

    #[test]
    fn stacking_heights_only_send_the_walk_mode_when_it_changes() {
        let height = SetCustomStackingHeight { furni_id: 5, centimeters: 150, multi_walk: None };
        assert_eq!(bytes(|w| height.write(w)).len(), 8);
        assert_eq!(bytes(|w| SetCustomStackingHeight { multi_walk: Some(true), ..height }.write(w))[8..], [1]);
        let lower = SetAdjacentCustomStackingHeight { furni_id: 5, adjacent: AdjacentHeight::Lower };
        assert_eq!(bytes(|w| lower.write(w))[4..], [1]);
    }

    #[test]
    fn recolours_split_the_colour_into_whole_channels() {
        let recolor = RecolorFurniture { furni_id: 9, scope: 2, color: 0x10_2030 };
        let data = bytes(|w| recolor.write(w));
        assert_eq!(data.len(), 20);
        assert_eq!(RecolorFurniture::parse(&mut Reader::new(&data)).unwrap(), recolor);
    }
}
