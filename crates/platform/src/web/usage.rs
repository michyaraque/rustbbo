use crate::exchange::Usage;

const PAGE: u64 = 64 * 1024;

#[derive(Debug, Default)]
pub struct Meter;

impl Meter {
    pub fn sample(&mut self) -> Option<Usage> {
        Some(Usage { memory: core::arch::wasm32::memory_size::<0>() as u64 * PAGE, cpu: None })
    }
}
