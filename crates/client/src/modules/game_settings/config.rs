use assets::gamedata::Variables;

#[derive(Clone, Copy)]
pub struct Config<'a> {
    variables: &'a Variables,
}

impl<'a> Config<'a> {
    pub fn new(variables: &'a Variables) -> Self {
        Self { variables }
    }

    pub fn flag(self, key: &str) -> bool {
        self.variables.boolean(key)
    }

    pub fn flag_unless_unset(self, key: &str) -> bool {
        self.variables.get(key).is_none() || self.flag(key)
    }
}
