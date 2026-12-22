use std::collections::BTreeMap;

use crate::modules::game_wired::variables::locale_compare;

const CODES: [&str; 243] = [
    "AC", "AD", "AE", "AF", "AG", "AI", "AL", "AM", "AO", "AR", "AS", "AT", "AU", "AW", "AZ", "BA", "BB", "BD", "BE", "BF", "BG", "BH",
    "BI", "BJ", "BL", "BM", "BN", "BO", "BQ", "BR", "BS", "BT", "BW", "BY", "BZ", "CA", "CC", "CD", "CF", "CG", "CH", "CI", "CK", "CL",
    "CM", "CN", "CO", "CR", "CU", "CV", "CW", "CX", "CY", "CZ", "DE", "DJ", "DK", "DM", "DO", "DZ", "EC", "EE", "EG", "EH", "ER", "ES",
    "ET", "FI", "FJ", "FK", "FM", "FO", "FR", "GA", "GB", "GD", "GE", "GF", "GG", "GH", "GI", "GL", "GM", "GN", "GP", "GQ", "GR", "GT",
    "GU", "GW", "GY", "HK", "HN", "HR", "HT", "HU", "ID", "IE", "IL", "IM", "IN", "IO", "IQ", "IR", "IS", "IT", "JE", "JM", "JO", "JP",
    "KE", "KG", "KH", "KI", "KM", "KN", "KP", "KR", "KW", "KY", "KZ", "LA", "LB", "LC", "LI", "LK", "LR", "LS", "LT", "LU", "LV", "LY",
    "MA", "MC", "MD", "ME", "MF", "MG", "MH", "MK", "ML", "MM", "MN", "MO", "MP", "MQ", "MR", "MS", "MT", "MU", "MV", "MW", "MX", "MY",
    "MZ", "NA", "NC", "NE", "NF", "NG", "NI", "NL", "NO", "NP", "NR", "NU", "NZ", "OM", "PA", "PE", "PF", "PG", "PH", "PK", "PL", "PM",
    "PR", "PS", "PT", "PW", "PY", "QA", "RE", "RO", "RS", "RU", "RW", "SA", "SB", "SC", "SD", "SE", "SG", "SH", "SI", "SJ", "SK", "SL",
    "SM", "SN", "SO", "SR", "SS", "ST", "SV", "SX", "SY", "SZ", "TA", "TC", "TD", "TG", "TH", "TJ", "TK", "TL", "TM", "TN", "TO", "TR",
    "TT", "TV", "TW", "TZ", "UA", "UG", "US", "UY", "UZ", "VA", "VC", "VE", "VG", "VI", "VN", "VU", "WF", "WS", "YE", "YT", "ZA", "ZM",
    "ZW",
];

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Country {
    pub code: String,
    pub name: String,
}

fn known(code: &str) -> bool {
    CODES.binary_search(&code).is_ok()
}

pub fn countries(names: &str, preferred: &str) -> Vec<Country> {
    let names: BTreeMap<String, String> = serde_json::from_str(names).unwrap_or_default();
    let country = |code: &str, name: String| Country { code: code.to_owned(), name };
    let mut rest: Vec<Country> =
        names.iter().filter(|(code, name)| known(code) && !name.is_empty()).map(|(code, name)| country(code, name.clone())).collect();
    rest.sort_by(|a, b| locale_compare(&a.name, &b.name));
    let first = preferred.split(',').filter(|code| known(code));
    let mut all: Vec<Country> = first.map(|code| country(code, names.get(code).cloned().unwrap_or_default())).collect();
    all.append(&mut rest);
    all
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_codes_are_sorted_for_the_search() {
        assert!(CODES.is_sorted());
    }

    #[test]
    fn preferred_countries_come_first_and_stay_in_the_list() {
        let names = r#"{"FI":"Finland","ES":"Spain","DE":"Germany","XX":"Nowhere","AT":""}"#;
        let codes = |preferred: &str| countries(names, preferred).into_iter().map(|c| c.code).collect::<Vec<_>>().join(" ");
        assert_eq!(codes(""), "FI DE ES");
        assert_eq!(codes("ES,XX,FI"), "ES FI FI DE ES");
        assert!(countries("", "").is_empty());
    }
}
