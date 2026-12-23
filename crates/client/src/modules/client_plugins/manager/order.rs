use std::path::PathBuf;

use plugins::keys::Shortcut;

use super::question::Answer;
use super::record::Wants;
use super::shelf::Shelf;
use super::shop::Shop;
use crate::modules::client_plugins::running::Running;

/// What the player wants done with the plugins.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Order {
    TurnOn(String),
    TurnOff(String),
    Accept {
        id: String,
        wants: Wants,
    },
    StartAgain(String),
    Remove(String),
    /// Deletes a file that is of no use.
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
    /// Adds the plugin of the file that was dropped, or lets go of it.
    Add(Answer),
    /// Takes the player to the page of its author, once the address is accepted.
    Visit {
        name: String,
        address: String,
    },
    Look,
    LookDaily,
    OpenFolder,
    /// Shows what is for those who write plugins, or takes it away.
    Develop,
    /// Opens the developer window.
    Workbench,
}

/// Where the manager reads: it changes nothing by itself.
#[derive(Clone, Copy)]
pub struct Shown<'a> {
    pub shelf: &'a Shelf,
    pub shop: &'a Shop,
    pub running: &'a [Running],
}
