use super::environment::normalized;

const FIRST_LETTERS: &str = "hh";

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Token {
    pub environment: String,
    pub ticket: String,
}

pub fn validate(text: &str) -> Option<Token> {
    let text = percent_decoded(text.trim());
    let mut parts = text.splitn(4, '.');
    let (environment, id, version) = (parts.next()?, parts.next()?, parts.next()?);
    let environment = environment.rfind(FIRST_LETTERS).map_or(environment, |at| &environment[at..]);
    if environment.is_empty() || id.is_empty() || version.is_empty() {
        return None;
    }
    Some(Token { environment: normalized(environment), ticket: format!("{id}.{version}") })
}

fn percent_decoded(text: &str) -> String {
    let bytes = text.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        let hex = |b: u8| (b as char).to_digit(16);
        match (bytes[i], bytes.get(i + 1).copied().and_then(hex), bytes.get(i + 2).copied().and_then(hex)) {
            (b'%', Some(high), Some(low)) => {
                out.push((high * 16 + low) as u8);
                i += 3;
            }
            (b, _, _) => {
                out.push(b);
                i += 1;
            }
        }
    }
    String::from_utf8_lossy(&out).into_owned()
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
        assert!(validate("hhes..V4").is_none());
    }

    #[test]
    fn what_was_written_before_the_code_is_left_out() {
        let expected = validate("hhes.abc.V4");
        assert!(expected.is_some());
        for written in ["code hhes.abc.V4", "enhhes.abc.V4", "hhhhes.abc.V4"] {
            assert_eq!(validate(written), expected, "{written}");
        }
    }

    #[test]
    fn pasted_tokens_with_encoded_or_dotted_trailing_parts_keep_their_ticket() {
        let expected = Token { environment: "es".into(), ticket: "00000000-1111-2222-3333-444444444444-1.V4".into() };
        assert_eq!(validate(" hhes.00000000-1111-2222-3333-444444444444-1.V4.%3A..Someone.. "), Some(expected.clone()));
        assert_eq!(validate("hhes%2E00000000-1111-2222-3333-444444444444-1%2EV4"), Some(expected));
        assert_eq!(percent_decoded("a%3Ab%zz%4"), "a:b%zz%4");
    }
}
