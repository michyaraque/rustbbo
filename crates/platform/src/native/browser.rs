use std::process::Command;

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
