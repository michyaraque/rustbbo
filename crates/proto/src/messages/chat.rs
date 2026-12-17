use crate::wire::{Reader, WireResult};

#[derive(Debug, Clone, PartialEq)]
pub struct Chat {
    pub index: i32,
    pub text: String,
    pub gesture: i32,
    pub style: i32,
}

impl Chat {
    pub fn parse(r: &mut Reader) -> WireResult<Self> {
        Ok(Self { index: r.int()?, text: r.string()?, gesture: r.int()?, style: r.int()? })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AccountPreferences {
    pub ui_volume: i32,
    pub furni_volume: i32,
    pub trax_volume: i32,
    pub chat_style: i32,
    pub chat_size: i32,
}

pub fn parse_account_preferences(r: &mut Reader) -> WireResult<AccountPreferences> {
    let (ui_volume, furni_volume, trax_volume) = (r.int()?, r.int()?, r.int()?);
    let (_free_flow_disabled, _invites_ignored, _camera_follow_disabled) = (r.bool()?, r.bool()?, r.bool()?);
    let _ui_flags = r.int()?;
    let chat_style = r.int()?;
    let (_wired_menu, _wired_inspect, _play_test) = (r.bool()?, r.bool()?, r.bool()?);
    r.int()?;
    let _wired_whisper_disabled = r.bool()?;
    if r.remaining() > 0 {
        r.bool()?;
    }
    if r.remaining() > 0 {
        r.str()?;
    }
    let chat_size = if r.remaining() > 0 { r.int()? } else { 0 };
    Ok(AccountPreferences { ui_volume, furni_volume, trax_volume, chat_style, chat_size })
}

pub fn parse_style_ids(r: &mut Reader) -> WireResult<Vec<i32>> {
    (0..r.int()?.max(0)).map(|_| r.int()).collect()
}

pub fn parse_style_change(r: &mut Reader) -> WireResult<(bool, i32)> {
    Ok((r.bool()?, r.int()?))
}
