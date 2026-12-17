#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Token {
    pub environment: String,
    pub ticket: String,
}

pub fn validate(text: &str) -> Option<Token> {
    if text.is_empty() {
        return None;
    }
    let parts: Vec<&str> = text.split('.').collect();
    if parts.len() != 3 && parts.len() != 4 {
        return None;
    }
    let environment = parts[0].replacen("hh", "", 1).replacen("br", "pt", 1).replacen("us", "en", 1);
    Some(Token { environment, ticket: format!("{}.{}", parts[1], parts[2]) })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn three_or_four_parts_name_the_environment_and_the_ticket() {
        let token = validate("hhes.00000000-1111-2222-3333-444444444444-1.V4.someone").unwrap();
        assert_eq!(token, Token { environment: "es".into(), ticket: "00000000-1111-2222-3333-444444444444-1.V4".into() });
        assert_eq!(validate("hhbr.abc.V4").unwrap().environment, "pt");
        assert_eq!(validate("hhus.abc.V4").unwrap().environment, "en");
        assert!(validate("").is_none());
        assert!(validate("hhes.abc").is_none());
        assert!(validate("a.b.c.d.e").is_none());
    }
}
