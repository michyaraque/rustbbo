use std::path::Path;

const WEB: [&str; 2] = ["http://", "https://"];

fn is_web(url: &str) -> bool {
    WEB.iter().any(|scheme| url.get(..scheme.len()).is_some_and(|start| start.eq_ignore_ascii_case(scheme)))
}

pub fn open(url: &str) {
    if is_web(url) {
        crate::imp::browser::open(url);
    } else {
        log::warn!("not a web link: {url}");
    }
}

/// Shows a folder in the file manager of the system. A file is never opened: it could be a program.
pub fn show_folder(folder: &Path) {
    if folder.is_dir() {
        crate::imp::browser::show_folder(folder);
    } else {
        log::warn!("not a folder: {}", folder.display());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_web_links_leave_the_client() {
        assert!(is_web("https://example.com/page"));
        assert!(is_web("HTTP://example.com"));
        assert!(!is_web("file:///c:/tool.exe"));
        assert!(!is_web("c:/tool.exe"));
        assert!(!is_web("\\\\example\\share\\tool.exe"));
        assert!(!is_web("http"));
        assert!(!is_web(""));
    }
}
