const DIGITS: usize = 6;
const RADIX: u32 = 16;
pub const MAX_CHARS: &str = "7";

pub fn format(color: u32) -> String {
    format!("#{color:06X}")
}

pub fn parse(text: &str) -> Option<u32> {
    let text = text.trim();
    let digits = text.strip_prefix('#').unwrap_or(text);
    let valid = digits.len() == DIGITS && digits.bytes().all(|b| b.is_ascii_hexdigit());
    valid.then(|| u32::from_str_radix(digits, RADIX).ok()).flatten()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn colours_read_back_with_or_without_their_hash() {
        assert_eq!(format(0x53F7), "#0053F7");
        assert_eq!([parse("#0053F7"), parse(" 0053f7 ")], [Some(0x53F7); 2]);
        assert_eq!([parse("#0053F"), parse("##053F7"), parse("00é3F")], [None; 3]);
    }
}
