use keyring::{Entry, Error};
use zeroize::Zeroizing;

use crate::exchange::VaultError;

impl From<Error> for VaultError {
    fn from(error: Error) -> Self {
        Self(error.to_string())
    }
}

pub fn read(service: &str, name: &str) -> Result<Option<Zeroizing<String>>, VaultError> {
    match Entry::new(service, name)?.get_password() {
        Ok(secret) => Ok(Some(Zeroizing::new(secret))),
        Err(Error::NoEntry) => Ok(None),
        Err(error) => Err(error.into()),
    }
}

pub fn save(service: &str, name: &str, secret: &str) -> Result<(), VaultError> {
    Ok(Entry::new(service, name)?.set_password(secret)?)
}

pub fn forget(service: &str, name: &str) -> Result<(), VaultError> {
    match Entry::new(service, name)?.delete_credential() {
        Ok(()) | Err(Error::NoEntry) => Ok(()),
        Err(error) => Err(error.into()),
    }
}
