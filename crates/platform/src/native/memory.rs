#[cfg(windows)]
pub use super::windows::private_memory as private;

#[cfg(target_os = "macos")]
#[expect(unsafe_code, reason = "only the system knows what the process occupies")]
pub fn private() -> Option<u64> {
    let mut usage = std::mem::MaybeUninit::<libc::rusage_info_v4>::zeroed();
    let id = libc::c_int::try_from(std::process::id()).ok()?;
    // SAFETY: the buffer is as large as the version asked for, and it is only read when the system says that it filled it.
    unsafe {
        (libc::proc_pid_rusage(id, libc::RUSAGE_INFO_V4, usage.as_mut_ptr().cast()) == 0).then(|| usage.assume_init().ri_phys_footprint)
    }
}

#[cfg(target_os = "linux")]
pub fn private() -> Option<u64> {
    anonymous(&std::fs::read_to_string("/proc/self/status").ok()?)
}

#[cfg(not(any(windows, target_os = "macos", target_os = "linux")))]
pub fn private() -> Option<u64> {
    None
}

#[cfg(any(target_os = "linux", test))]
fn anonymous(status: &str) -> Option<u64> {
    let amount = status.lines().find_map(|line| line.strip_prefix("RssAnon:"))?;
    amount.trim().strip_suffix("kB")?.trim().parse::<u64>().ok().map(|kilobytes| kilobytes * 1024)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn linux_tells_apart_what_is_shared() {
        assert_eq!(anonymous("VmRSS:\t   500 kB\nRssAnon:\t   420 kB\nRssFile:\t    80 kB\n"), Some(420 * 1024));
        assert_eq!(anonymous("VmRSS:\t   500 kB\n"), None);
    }
}
