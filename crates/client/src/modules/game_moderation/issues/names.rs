use assets::gamedata::Variables;

pub fn source(category: i32) -> &'static str {
    match category {
        1 | 2 => "Normal",
        3 => "Automatic",
        4 => "Automatic IM",
        5 => "Guide System",
        6 => "IM",
        7 => "Room",
        8 => "Panic",
        9 => "Guardian",
        10 => "Automatic Helper",
        11 => "Discussion",
        12 => "Selfie",
        14 => "Photo",
        15 => "Ambassador",
        _ => "Unknown",
    }
}

fn old_category(category: i32) -> &'static str {
    match category {
        0 => "Automatic",
        101 | 111 | 121 | 132 => "Sex",
        102 | 122 | 134 => "PII",
        103 | 112 => "Scam",
        104 | 123 | 1025 => "Bullying",
        105 | 113 => "Disruption",
        106 | 114 | 124 => "Other",
        130 => "Hate",
        131 => "Violence",
        133 => "Illegal",
        135 => "Copyright",
        136 => "Spam",
        1024 => "Guide",
        1026 => "Severe Alert",
        _ => "Unknown",
    }
}

pub fn category(texts: &Variables, category: i32) -> String {
    let topic = texts.get(&format!("help.cfh.topic.{category}")).filter(|name| !name.is_empty());
    topic.unwrap_or_else(|| old_category(category).to_owned())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn topics_use_their_text_and_old_categories_their_name() {
        let mut texts = Variables::default();
        texts.extend("help.cfh.topic.6=Bullying someone");
        assert_eq!(category(&texts, 6), "Bullying someone");
        assert_eq!((category(&texts, 121).as_str(), category(&texts, 7).as_str()), ("Sex", "Unknown"));
        assert_eq!((source(2), source(13)), ("Normal", "Unknown"));
    }
}
