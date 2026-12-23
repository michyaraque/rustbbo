//! Which files a plugin can save, the same in the client and in the pretend one of the tests.

use std::collections::BTreeMap;

/// The bytes of all the files of a plugin together.
pub const LARGEST: usize = 8 << 20;
const MOST_FILES: usize = 200;
const LONGEST_NAME: usize = 60;
/// Names that Windows gives to devices in any folder: writing to them does not write a file.
const DEVICES: [&str; 4] = ["con", "prn", "aux", "nul"];

/// Whether a file can have this name.
pub fn is_name(name: &str) -> bool {
    let is_plain = name.bytes().all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.'));
    let base = name.split('.').next().unwrap_or_default().to_ascii_lowercase();
    let is_device = DEVICES.contains(&base.as_str()) || base.strip_prefix("com").or(base.strip_prefix("lpt")).is_some_and(|n| n.len() == 1);
    is_plain && !is_device && name.len() <= LONGEST_NAME && name.starts_with(|c: char| c.is_ascii_alphanumeric()) && !name.ends_with('.')
}

/// Why a file cannot be written beside the others, if it cannot.
pub fn refusal(files: &BTreeMap<String, Vec<u8>>, name: &str, length: usize) -> Option<String> {
    let others: usize = files.iter().filter(|(other, _)| *other != name).map(|(_, bytes)| bytes.len()).sum();
    if !is_name(name) {
        return Some(format!(
            "a file cannot be called \"{name}\": use letters without accents, numbers, dashes, dots and _, such as looks.json"
        ));
    }
    if others + length > LARGEST {
        return Some(format!("there is no room for {name}: all the files together can have {} MB", LARGEST >> 20));
    }
    (!files.contains_key(name) && files.len() >= MOST_FILES)
        .then(|| format!("there is no room for {name}: a plugin can have {MOST_FILES} files"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_never_leave_the_folder() {
        assert!(is_name("looks.json") && is_name("a-b_2") && is_name("computer") && is_name("com.json") && is_name("console.txt"));
        for name in ["", "..", "../x", "a/b", "a\\b", ".hidden", "c:x", "a.", "á", "NUL", "con.json", "COM1", "lpt9.txt", "aux"] {
            assert!(!is_name(name), "{name}");
        }
    }

    #[test]
    fn a_file_is_refused_with_its_reason() {
        let mut files = BTreeMap::from([("a.json".to_owned(), vec![0; LARGEST - 10])]);
        assert_eq!((refusal(&files, "b.json", 10), refusal(&files, "a.json", LARGEST)), (None, None));
        assert!(refusal(&files, "b.json", 11).is_some_and(|why| why.contains("8 MB")));
        assert!(refusal(&files, "a b.json", 1).is_some_and(|why| why.contains("\"a b.json\"")));
        files = (0..MOST_FILES).map(|number| (number.to_string(), Vec::new())).collect();
        assert!(refusal(&files, "0", 1).is_none() && refusal(&files, "new", 1).is_some());
    }
}
