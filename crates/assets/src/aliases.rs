use ahash::AHashMap;

#[derive(Debug, Default)]
pub struct ObjectAliases {
    aliases: AHashMap<Box<str>, Box<str>>,
    originals: AHashMap<Box<str>, Box<str>>,
}

impl ObjectAliases {
    pub fn set(&mut self, name: &str, alias: &str) {
        self.aliases.insert(name.into(), alias.into());
        self.originals.insert(alias.into(), name.into());
    }

    pub fn alias<'a>(&'a self, name: &'a str) -> &'a str {
        self.aliases.get(name).map_or(name, |a| a)
    }

    pub fn original<'a>(&'a self, alias: &'a str) -> &'a str {
        self.originals.get(alias).map_or(alias, |n| n)
    }

    pub fn len(&self) -> usize {
        self.aliases.len()
    }

    pub fn is_empty(&self) -> bool {
        self.aliases.is_empty()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unknown_names_map_to_themselves() {
        let mut a = ObjectAliases::default();
        assert_eq!(a.alias("chair"), "chair");
        a.set("chair", "chair_alt");
        a.set("chair", "chair_new");
        assert_eq!(a.alias("chair"), "chair_new");
        assert_eq!(a.original("chair_new"), "chair");
        assert_eq!(a.original("chair_alt"), "chair");
        assert_eq!(a.original("table"), "table");
        assert_eq!(a.len(), 1);
    }
}
