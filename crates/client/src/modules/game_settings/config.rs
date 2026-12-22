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

    pub fn integer(self, key: &str, default: i32) -> i32 {
        self.variables.get(key).and_then(|v| v.trim().parse().ok()).unwrap_or(default)
    }
}
