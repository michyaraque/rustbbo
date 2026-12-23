pub mod signature;
#[cfg(test)]
pub mod testing;

use platform::update::Reach;

const HOSTS: [&str; 4] = ["api.github.com", "github.com", "release-assets.githubusercontent.com", "objects.githubusercontent.com"];

pub const OFFICIAL: Reach = Reach::Hosts(&HOSTS);
pub const LARGEST_SIGNATURE: usize = 64 << 10;

pub fn signature_name(file: &str) -> String {
    format!("{file}.minisig")
}
