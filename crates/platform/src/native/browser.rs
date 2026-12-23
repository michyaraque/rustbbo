use std::path::Path;
use std::process::Command;

const FILE_MANAGER: &str = if cfg!(windows) {
    "explorer"
} else if cfg!(target_os = "macos") {
    "open"
} else {
    "xdg-open"
};

pub(crate) fn show_folder(folder: &Path) {
    if let Err(e) = Command::new(FILE_MANAGER).arg(folder).spawn() {
        log::warn!("could not show {}: {e}", folder.display());
    }
}

pub(crate) fn open(url: &str) {
    let url = url.to_string();
    super::task::spawn("browser", async move || start(&url));
}

fn start(url: &str) {
    #[cfg(windows)]
    let mut command = {
        let mut c = Command::new("rundll32");
        c.args(["url.dll,FileProtocolHandler", url]);
        c
    };
    #[cfg(target_os = "macos")]
    let mut command = {
        let mut c = Command::new("open");
        c.arg(url);
        c
    };
    #[cfg(all(unix, not(target_os = "macos")))]
    let mut command = {
        let mut c = Command::new("xdg-open");
        c.arg(url);
        c
    };
    if let Err(e) = command.spawn() {
        log::warn!("could not open {url}: {e}");
    }
}
