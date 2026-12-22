use std::ffi::OsStr;
use std::io;
use std::process::{Command, Stdio};

pub fn output<S: AsRef<OsStr>>(program: &str, arguments: impl IntoIterator<Item = S>) -> io::Result<String> {
    let done = Command::new(program).args(arguments).stdin(Stdio::null()).output()?;
    if !done.status.success() {
        let reason = String::from_utf8_lossy(&done.stderr);
        return Err(io::Error::other(format!("{program}: {}", reason.trim())));
    }
    Ok(String::from_utf8_lossy(&done.stdout).trim().to_string())
}
