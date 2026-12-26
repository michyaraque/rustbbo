use plugins::rhythm;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Automation {
    BuiltBefore,
    Asked,
    Explained,
}

impl Automation {
    pub fn of(additions: u32) -> Self {
        if additions < rhythm::SINCE { Self::BuiltBefore } else { Self::Asked }
    }

    pub fn is_asked(self) -> bool {
        self != Self::BuiltBefore
    }

    pub fn explains(&mut self) -> bool {
        std::mem::replace(self, Self::Explained) == Self::Asked
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_plugin_built_before_goes_on_as_it_was_and_the_others_are_told_once() {
        assert!(!Automation::of(rhythm::SINCE - 1).is_asked());
        let mut automation = Automation::of(rhythm::SINCE);
        assert!(automation.is_asked() && automation.explains());
        assert!(automation.is_asked() && !automation.explains());
    }
}
