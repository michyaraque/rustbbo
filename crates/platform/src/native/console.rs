//! The terminal from which the program was opened.

#[cfg(windows)]
#[expect(unsafe_code, reason = "the system has no other way to ask for it")]
mod parent {
    use windows_sys::Win32::System::Console::{ATTACH_PARENT_PROCESS, AttachConsole};

    /// A program with windows starts without a terminal, even when it is opened from one: it has to ask for it.
    pub fn join() {
        // SAFETY: it only takes a number, and it fails without doing anything when there is no terminal.
        unsafe { AttachConsole(ATTACH_PARENT_PROCESS) };
    }
}

/// Makes sure that what is printed is seen in the terminal that opened the program, if there is one.
pub fn join() {
    #[cfg(windows)]
    parent::join();
}
