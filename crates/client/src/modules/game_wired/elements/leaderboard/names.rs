const FALLBACK: &str = "Variable";

pub fn suggest(technical: &str) -> String {
    let words: Vec<String> = technical
        .split(|c: char| c == '_' || c == '-' || c.is_whitespace())
        .filter(|w| !w.is_empty())
        .map(|w| {
            let lower = w.to_lowercase();
            let mut chars = lower.chars();
            chars.next().map(|first| first.to_uppercase().chain(chars).collect()).unwrap_or_default()
        })
        .collect();
    if words.is_empty() { FALLBACK.into() } else { words.join(" ") }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn technical_names_become_title_case_words() {
        assert_eq!(suggest("total_POINTS-won"), "Total Points Won");
        assert_eq!(suggest("  coins "), "Coins");
        assert_eq!(suggest("__"), "Variable");
        assert_eq!(suggest(""), "Variable");
    }
}
