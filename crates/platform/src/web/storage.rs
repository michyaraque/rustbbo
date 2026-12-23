use std::io;
use std::path::Path;

fn place(name: &str) -> Option<(web_sys::Storage, String)> {
    let window = web_sys::window()?;
    let page = window.location().pathname().ok()?;
    Some((window.local_storage().ok()??, format!("{page}#{name}")))
}

pub fn read(dir: Option<&Path>, name: &str) -> Option<String> {
    dir?;
    let (storage, key) = place(name)?;
    storage.get_item(&key).ok()?
}

pub fn settle() {}

pub fn save(dir: Option<&Path>, name: &str, text: String) {
    if dir.is_some()
        && let Err(e) = write(name, &text)
    {
        log::warn!("{name} not saved: {e}");
    }
}

fn write(name: &str, text: &str) -> io::Result<()> {
    let (storage, key) = place(name).ok_or_else(|| io::Error::new(io::ErrorKind::Unsupported, "the browser keeps no storage"))?;
    storage.set_item(&key, text).map_err(|e| io::Error::other(super::reason(&e)))
}
