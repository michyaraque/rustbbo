use crate::wire::{Reader, WireResult, Writer};

pub const CLICK_DEFAULT: i32 = 0;
pub const CLICK_USER_PASS_THROUGH: i32 = 2;
pub const CLICK_FURNI_PASS_THROUGH: i32 = 1;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct WiredClickSettings {
    pub user_option: i32,
    pub furni_option: i32,
}

impl WiredClickSettings {
    pub fn parse(r: &mut Reader) -> WireResult<Self> {
        Ok(Self { user_option: r.int()?, furni_option: r.int()? })
    }

    pub fn write(&self, w: &mut Writer) {
        w.int(self.user_option).int(self.furni_option);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_user_option_comes_first() {
        let settings = WiredClickSettings { user_option: CLICK_USER_PASS_THROUGH, furni_option: CLICK_FURNI_PASS_THROUGH };
        let mut out = Vec::new();
        let mut w = Writer::begin(&mut out, 0);
        settings.write(&mut w);
        w.finish();
        assert_eq!(out[6..], [0, 0, 0, 2, 0, 0, 0, 1]);
        assert_eq!(WiredClickSettings::parse(&mut Reader::new(&out[6..])).unwrap(), settings);
    }
}
