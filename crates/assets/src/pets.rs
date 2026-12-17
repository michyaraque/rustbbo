use crate::gamedata::Variables;

const CONFIGURATION: &str = "pet.configuration";
const DOWNLOAD_URL: &str = "pet.dynamic.download.url";
const NAME_TEMPLATE: &str = "pet.dynamic.download.name.template";
const TYPE: &str = "%type%";

#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct PetTypes {
    names: Vec<Box<str>>,
}

impl PetTypes {
    pub fn parse(configuration: &str) -> Self {
        Self { names: configuration.split(',').map(Into::into).collect() }
    }

    pub fn from_variables(variables: &Variables) -> Self {
        variables.get(CONFIGURATION).map(|c| Self::parse(&c)).unwrap_or_default()
    }

    pub fn name(&self, type_id: i32) -> Option<&str> {
        usize::try_from(type_id).ok().and_then(|i| self.names.get(i)).map(|n| &**n)
    }

    pub fn id(&self, name: &str) -> i32 {
        self.names.iter().rposition(|n| **n == *name).map_or(-1, |i| i as i32)
    }
}

pub fn pet_url(variables: &Variables, name: &str) -> Option<String> {
    let url = format!("{}{}", variables.get(DOWNLOAD_URL)?, variables.get(NAME_TEMPLATE)?);
    Some(url.replacen(TYPE, name, 1))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn type_ids_follow_the_configuration_order() {
        let pets = PetTypes::parse("dog,cat,gnome,gnome");
        assert_eq!(pets.name(1), Some("cat"));
        assert_eq!(pets.name(4), None);
        assert_eq!(pets.name(-1), None);
        assert_eq!(pets.id("gnome"), 3);
        assert_eq!(pets.id("horse"), -1);
        let v = Variables::parse(
            "flash.client.url=https://cdn/g/\npet.dynamic.download.url=${flash.client.url}\npet.dynamic.download.name.template=%type%.swf",
        );
        assert_eq!(pet_url(&v, "cat").unwrap(), "https://cdn/g/cat.swf");
    }
}
