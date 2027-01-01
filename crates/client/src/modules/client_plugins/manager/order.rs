use std::path::PathBuf;

use plugins::keys::Shortcut;

use super::question::Answer;
use super::record::Wants;
use super::shelf::Shelf;
use super::shop::Shop;
use crate::modules::client_plugins::running::Running;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Order {
    TurnOn(String),
    TurnOff(String),
    MoveToBar(String),
    Accept {
        id: String,
        wants: Wants,
    },
    StartAgain(String),
    Remove(String),
    StopAssistant(String),
    ForgetTalks(String),
    Discard(PathBuf),
    Rebind {
        id: String,
        slot: String,
        shortcut: Option<Shortcut>,
    },
    Run {
        id: String,
        action: usize,
    },
    Install {
        id: String,
        wants: Wants,
    },
    InstallAll(Vec<(String, Wants)>),
    Add(Answer),
    Visit {
        name: String,
        address: String,
    },
    Look,
    LookDaily,
    OpenFolder,
    AddFile,
    Develop,
    Workbench,
}

#[derive(Clone, Copy)]
pub struct Shown<'a> {
    pub shelf: &'a Shelf,
    pub shop: &'a Shop,
    pub running: &'a [Running],
}
