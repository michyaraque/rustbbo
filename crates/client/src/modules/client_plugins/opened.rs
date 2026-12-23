use std::fmt;

use plugin_host::{Engine, Fault, Machine, Package, PackageError};

use super::manager::shelf::{Trouble, Trust};

pub struct Opened {
    pub package: Package,
    pub machine: Machine,
    pub lie: Option<Fault>,
}

#[derive(Debug)]
pub enum Unopened {
    Package(PackageError),
    Program(Fault),
}

impl fmt::Display for Unopened {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        match self {
            Self::Package(error) => error.fmt(f),
            Self::Program(fault) => fault.fmt(f),
        }
    }
}

impl From<&Unopened> for Trouble {
    fn from(error: &Unopened) -> Self {
        match error {
            Unopened::Package(error) => error.into(),
            Unopened::Program(fault) => fault.into(),
        }
    }
}

impl Opened {
    pub fn new(engine: &Engine, package: Result<Package, PackageError>, trust: Trust) -> Result<Self, Unopened> {
        let mut package = package.map_err(Unopened::Package)?;
        let program = std::mem::take(&mut package.program);
        let machine = Machine::open(engine, &program).map_err(Unopened::Program)?;
        let lie = machine.agrees_with(&package.about).err();
        match (lie, trust) {
            (Some(lie), Trust::OfThePlayer) => Err(Unopened::Program(lie)),
            (lie, _) => Ok(Self { package, machine, lie }),
        }
    }
}
