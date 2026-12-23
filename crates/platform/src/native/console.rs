#[cfg(windows)]
#[expect(unsafe_code, reason = "the system has no other way to ask for it")]
mod parent {
    use windows_sys::Win32::System::Console::{ATTACH_PARENT_PROCESS, AttachConsole};

    pub fn join() {
        // SAFETY: it only takes a number, and it fails without doing anything when there is no terminal.
        unsafe { AttachConsole(ATTACH_PARENT_PROCESS) };
    }
}

pub fn join() {
    #[cfg(windows)]
    parent::join();
}
