use zeroize::Zeroizing;

use crate::exchange::VaultError;

fn missing() -> VaultError {
    VaultError("this system has no place for secrets".to_owned())
}

pub fn read(_: &str, _: &str) -> Result<Option<Zeroizing<String>>, VaultError> {
    Ok(None)
}

pub fn save(_: &str, _: &str, _: &str) -> Result<(), VaultError> {
    Err(missing())
}

pub fn forget(_: &str, _: &str) -> Result<(), VaultError> {
    Ok(())
}
