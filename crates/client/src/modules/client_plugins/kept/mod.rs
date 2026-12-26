mod allowance;
mod automation;
mod crowd;
mod errands;
mod loans;
pub mod storage;

use std::cell::RefCell;
use std::rc::Rc;

use ahash::AHashSet;
use plugins::packets::PacketName;
use plugins::rhythm::Rhythm;

pub use self::allowance::{Allowance, Charge};
pub use self::automation::Automation;
pub use self::crowd::Crowd;
pub use self::errands::Errands;
pub use self::loans::Loans;
pub use self::storage::Storage;
use super::reach::{Commands, Reach};
use super::records::Records;
use super::scenery::Decor;
use super::workbench::Diary;

pub struct Kept {
    pub allowance: Allowance,
    pub errands: Errands,
    pub crowd: Crowd,
    pub storage: Storage,
    pub decor: Decor,
    pub loans: Loans,
    pub blocked: AHashSet<PacketName>,
    pub records: Rc<RefCell<Records>>,
    pub diary: Diary,
    pub is_clicked: bool,
    pub rhythm: Option<Rhythm>,
    pub automation: Automation,
    pub reach: Reach,
    pub commands: Commands,
}
