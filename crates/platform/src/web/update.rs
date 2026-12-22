use std::path::Path;

use crate::update::{InstallError, Keep, Package, Progress, Reach, Record, TransferError, UnpackError, Version};

const UNSUPPORTED: &str = "a page has nothing to update";

#[derive(Debug, Clone)]
pub struct Transfer;

impl Transfer {
    pub fn new(_reach: Reach) -> Self {
        Self
    }

    pub fn fetch(&self, _url: &str, _limit: usize, _report: impl FnMut(usize) -> Progress) -> Result<Vec<u8>, TransferError> {
        Err(TransferError::Transport(UNSUPPORTED.into()))
    }
}

pub fn unpack(_package: Package, _archive: &[u8], _name: &str, _limit: usize) -> Result<Vec<u8>, UnpackError> {
    Err(UnpackError::Unreadable(UNSUPPORTED.into()))
}

#[derive(Debug, Clone)]
pub enum Installation {}

impl Installation {
    pub fn current(_private: &'static [&'static str]) -> Option<Self> {
        None
    }

    pub fn executable(&self) -> &Path {
        match *self {}
    }

    pub fn previous(&self) -> &Path {
        match *self {}
    }

    pub fn check_writable(&self) -> Result<(), InstallError> {
        match *self {}
    }

    pub fn inspect(&self, _running: Version) -> Option<Record> {
        match *self {}
    }

    pub fn install(&self, _binary: &[u8], _wanted: Version, _running: Version) -> Result<(), InstallError> {
        match *self {}
    }

    pub fn pass_trial(&self, _keep: Keep) {
        match *self {}
    }

    pub fn forget_previous(&self) {
        match *self {}
    }

    pub fn restore(&self) -> Result<(), InstallError> {
        match *self {}
    }

    pub fn start(&self) -> std::io::Result<()> {
        match *self {}
    }
}
