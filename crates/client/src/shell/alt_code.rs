use winit::keyboard::{KeyCode, PhysicalKey};

const LONGEST: usize = 6;
const PRINTABLE: u32 = 0x20;
const DELETE: u32 = 0x7F;
const BYTE: u32 = 0x100;
const WINDOWS_FROM: u32 = 0x80;
const OEM_FROM: u32 = 0x80;
const WINDOWS: &str = "€\0‚ƒ„…†‡ˆ‰Š‹Œ\0Ž\0\0‘’“”•–—˜™š›œ\0žŸ";
const OEM_LOW: &str = "☺☻♥♦♣♠•◘○◙♂♀♪♫☼►◄↕‼¶§▬↨↑↓→←∟↔▲▼";
const OEM_HIGH: &str = "ÇüéâäàåçêëèïîìÄÅÉæÆôöòûùÿÖÜø£Ø×ƒáíóúñÑªº¿®¬½¼¡«»░▒▓│┤ÁÂÀ©╣║╗╝¢¥┐\
     └┴┬├─┼ãÃ╚╔╩╦╠═╬¤ðÐÊËÈıÍÎÏ┘┌█▄¦Ì▀ÓßÔÒõÕµþÞÚÛÙýÝ¯´\u{ad}±‗¾¶§÷¸°¨·¹³²■\u{a0}";

#[derive(Debug, Default)]
pub struct AltCode {
    digits: String,
}

fn digit(key: PhysicalKey) -> Option<char> {
    let PhysicalKey::Code(code) = key else { return None };
    Some(match code {
        KeyCode::Numpad0 => '0',
        KeyCode::Numpad1 => '1',
        KeyCode::Numpad2 => '2',
        KeyCode::Numpad3 => '3',
        KeyCode::Numpad4 => '4',
        KeyCode::Numpad5 => '5',
        KeyCode::Numpad6 => '6',
        KeyCode::Numpad7 => '7',
        KeyCode::Numpad8 => '8',
        KeyCode::Numpad9 => '9',
        _ => return None,
    })
}

fn windows_char(code: u32) -> Option<char> {
    let from_table = code.checked_sub(WINDOWS_FROM).and_then(|index| WINDOWS.chars().nth(index as usize));
    from_table.or_else(|| char::from_u32(code)).filter(|c| !c.is_control())
}

fn oem_char(code: u32) -> Option<char> {
    match code % BYTE {
        0 => None,
        low @ 1..PRINTABLE => OEM_LOW.chars().nth(low as usize - 1),
        DELETE => Some('⌂'),
        ascii @ PRINTABLE..DELETE => char::from_u32(ascii),
        high => OEM_HIGH.chars().nth((high - OEM_FROM) as usize),
    }
}

fn decode(digits: &str) -> Option<char> {
    let code = digits.parse().ok()?;
    if digits.starts_with('0') { windows_char(code) } else { oem_char(code) }
}

impl AltCode {
    pub fn press(&mut self, key: PhysicalKey) -> bool {
        let Some(digit) = digit(key) else {
            self.digits.clear();
            return false;
        };
        if self.digits.len() < LONGEST {
            self.digits.push(digit);
        }
        true
    }

    pub fn release(&mut self) -> Option<char> {
        let typed = decode(&self.digits);
        self.digits.clear();
        typed
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_leading_zero_uses_the_windows_table() {
        let typed = ["0169", "0128", "0241", "0153", "065", "0256", "0129", "010", ""].map(decode);
        assert_eq!(typed, [Some('©'), Some('€'), Some('ñ'), Some('™'), Some('A'), Some('Ā'), None, None, None]);
    }

    #[test]
    fn without_it_the_code_comes_from_the_dos_table() {
        let typed = ["3", "13", "65", "127", "164", "184", "255", "259", "256"].map(decode);
        assert_eq!(typed, [Some('♥'), Some('♪'), Some('A'), Some('⌂'), Some('ñ'), Some('©'), Some('\u{a0}'), Some('♥'), None]);
        assert_eq!((WINDOWS.chars().count(), OEM_LOW.chars().count(), OEM_HIGH.chars().count()), (32, 31, 128));
    }

    #[test]
    fn the_code_is_typed_when_alt_goes_up_and_another_key_drops_it() {
        let numpad = |code| PhysicalKey::Code(code);
        let mut alt = AltCode::default();
        assert!([KeyCode::Numpad0, KeyCode::Numpad1, KeyCode::Numpad6, KeyCode::Numpad9].map(numpad).into_iter().all(|key| alt.press(key)));
        assert_eq!((alt.release(), alt.release()), (Some('©'), None));
        assert!(alt.press(numpad(KeyCode::Numpad3)) && !alt.press(numpad(KeyCode::KeyA)));
        assert_eq!(alt.release(), None);
    }
}
