#[cfg(windows)]
pub fn read_ahead() {
    super::task::spawn("read ahead", async || {
        let started = std::time::Instant::now();
        let bytes = super::windows::read_program();
        log::info!("{} MiB of the program are in memory after {} ms", bytes >> 20, started.elapsed().as_millis());
    });
}

#[cfg(not(windows))]
pub fn read_ahead() {}
