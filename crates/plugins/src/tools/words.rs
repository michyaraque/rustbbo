use crate::room::FurniClass;

const SHORTEST: usize = 3;

fn plain(letter: char) -> char {
    match letter {
        'á' | 'à' | 'â' | 'ã' | 'ä' | 'å' => 'a',
        'é' | 'è' | 'ê' | 'ë' => 'e',
        'í' | 'ì' | 'î' | 'ï' | 'ı' => 'i',
        'ó' | 'ò' | 'ô' | 'õ' | 'ö' => 'o',
        'ú' | 'ù' | 'û' | 'ü' => 'u',
        'ç' => 'c',
        'ñ' => 'n',
        'ş' => 's',
        'ğ' => 'g',
        other => other,
    }
}

fn simple(text: &str) -> String {
    if text.is_ascii() {
        return text.to_ascii_lowercase();
    }
    text.to_lowercase().chars().map(plain).collect()
}

fn singular(word: &str) -> [&str; 3] {
    let without = |ending: &str| word.strip_suffix(ending).filter(|stem| stem.len() >= SHORTEST).unwrap_or(word);
    [word, without("s"), without("es")]
}

pub(super) fn with_words<T>(items: Vec<T>, class: impl Fn(&T) -> &FurniClass, words: &str) -> Vec<T> {
    chosen(items, |item| simple(&class(item).name) + "\n" + &simple(&class(item).code), words)
}

pub(super) fn with_names<T>(items: Vec<T>, name: impl Fn(&T) -> &str, words: &str) -> Vec<T> {
    chosen(items, |item| simple(name(item)), words)
}

fn chosen<T>(items: Vec<T>, text: impl Fn(&T) -> String, words: &str) -> Vec<T> {
    let words = simple(words);
    let words: Vec<[&str; 3]> = words.split([' ', '_', ',', '*']).filter(|word| !word.is_empty()).map(singular).collect();
    if words.is_empty() {
        return items;
    }
    let (mut whole, mut some) = (Vec::new(), Vec::new());
    for item in items {
        let text = text(&item);
        let has = |word: &&[&str; 3]| word.iter().any(|form| text.contains(form));
        let found = words.iter().filter(has).count();
        if found == words.len() {
            whole.push(item);
        } else if whole.is_empty() && words.iter().filter(has).any(|word| word[0].len() >= SHORTEST) {
            some.push(item);
        }
    }
    if whole.is_empty() { some } else { whole }
}

pub(super) fn in_singular(words: &str) -> String {
    words.split_whitespace().map(|word| singular(word)[1]).collect::<Vec<_>>().join(" ")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn found(words: &str) -> Vec<String> {
        let kinds = ["Silla roja", "Silla azul", "Lámpara", "Flor"];
        let kinds = kinds.map(|name| FurniClass { name: name.to_owned(), ..FurniClass::default() }).to_vec();
        with_words(kinds, |class| class, words).into_iter().map(|class| class.name).collect()
    }

    #[test]
    fn plurals_accents_and_words_too_many_find_what_is_meant() {
        assert_eq!(found("sillas"), ["Silla roja", "Silla azul"]);
        assert_eq!(found("silla roja"), ["Silla roja"]);
        assert_eq!((found("LAMPARAS"), found("flores")), (vec!["Lámpara".to_owned()], vec!["Flor".to_owned()]));
        assert_eq!(found("lamp lampara light"), ["Lámpara"]);
        assert!(found("mesa").is_empty() && found("de la").is_empty());
        assert_eq!(found("").len(), 4);
        assert_eq!(in_singular("sillas rojas"), "silla roja");
    }
}
