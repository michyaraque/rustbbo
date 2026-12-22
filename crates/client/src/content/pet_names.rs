use assets::gamedata::Variables;
use proto::messages::PetNameStatus;

use super::localization::fill;

pub fn name_error(texts: &Variables, status: PetNameStatus, info: &str) -> Option<String> {
    let reason = match status {
        PetNameStatus::Accepted => return None,
        PetNameStatus::TooLong => "long",
        PetNameStatus::TooShort => "short",
        PetNameStatus::ForbiddenCharacters => "chars",
        PetNameStatus::ForbiddenWords => "bobba",
    };
    let key = format!("catalog.alert.petname.{reason}");
    let detailed = texts.get(&format!("{key}.additionalInfo")).filter(|text| !text.is_empty() && !info.is_empty());
    Some(detailed.map_or_else(|| texts.get(&key).unwrap_or_default(), |text| fill(&text, "additional_info", info)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rejected_names_explain_why() {
        let texts = Variables::parse(
            "catalog.alert.petname.long=Too long\ncatalog.alert.petname.long.additionalInfo=Too long (max %additional_info%)\ncatalog.alert.petname.bobba=Forbidden",
        );
        assert_eq!(name_error(&texts, PetNameStatus::Accepted, ""), None);
        assert_eq!(name_error(&texts, PetNameStatus::TooLong, "15").as_deref(), Some("Too long (max 15)"));
        assert_eq!(name_error(&texts, PetNameStatus::TooLong, "").as_deref(), Some("Too long"));
        assert_eq!(name_error(&texts, PetNameStatus::ForbiddenWords, "x").as_deref(), Some("Forbidden"));
    }
}
