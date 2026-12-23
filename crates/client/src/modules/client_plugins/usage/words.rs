/// What a player reads when a command of a plugin is not written well. Each `{}` is what changes, in this order.
#[derive(Debug, PartialEq, Eq)]
pub struct Words {
    pub write: &'static str,
    pub here: &'static str,
    pub furni: &'static str,
    pub friend: &'static str,
    pub color: &'static str,
    pub whole: &'static str,
    pub positive: &'static str,
    pub between: &'static str,
    pub decimal: &'static str,
    pub user_first: &'static str,
    pub furni_first: &'static str,
}

const ENGLISH: Words = Words {
    write: "Write {}",
    here: "{} is not in the room",
    furni: "There is no furni called {}",
    friend: "{} is not one of your friends",
    color: "\"{}\" is not a color. Try red or #ff8000",
    whole: "\"{}\" is not a whole number",
    positive: "\"{}\" is not a whole number of 0 or more",
    between: "\"{}\" is not a whole number from {} to {}",
    decimal: "\"{}\" is not a number",
    user_first: "Click on a user first",
    furni_first: "Click on a furni first",
};

const SPANISH: Words = Words {
    write: "Escribe {}",
    here: "{} no está en la sala",
    furni: "No hay ningún furni llamado {}",
    friend: "{} no es de tus amigos",
    color: "\"{}\" no es un color. Prueba con red o #ff8000",
    whole: "\"{}\" no es un número entero",
    positive: "\"{}\" no es un número entero de 0 o más",
    between: "\"{}\" no es un número entero del {} al {}",
    decimal: "\"{}\" no es un número",
    user_first: "Haz clic antes en un usuario",
    furni_first: "Haz clic antes en un furni",
};

const GERMAN: Words = Words {
    write: "Schreib {}",
    here: "{} ist nicht im Raum",
    furni: "Es gibt kein Möbel namens {}",
    friend: "{} gehört nicht zu deinen Freunden",
    color: "\"{}\" ist keine Farbe. Versuch es mit red oder #ff8000",
    whole: "\"{}\" ist keine ganze Zahl",
    positive: "\"{}\" ist keine ganze Zahl ab 0",
    between: "\"{}\" ist keine ganze Zahl von {} bis {}",
    decimal: "\"{}\" ist keine Zahl",
    user_first: "Klick zuerst auf einen Nutzer",
    furni_first: "Klick zuerst auf ein Möbel",
};

const FRENCH: Words = Words {
    write: "Écris {}",
    here: "{} n'est pas dans l'appart",
    furni: "Il n'y a pas de mobi appelé {}",
    friend: "{} ne fait pas partie de tes amis",
    color: "\"{}\" n'est pas une couleur. Essaie red ou #ff8000",
    whole: "\"{}\" n'est pas un nombre entier",
    positive: "\"{}\" n'est pas un nombre entier à partir de 0",
    between: "\"{}\" n'est pas un nombre entier de {} à {}",
    decimal: "\"{}\" n'est pas un nombre",
    user_first: "Clique d'abord sur un utilisateur",
    furni_first: "Clique d'abord sur un mobi",
};

const ITALIAN: Words = Words {
    write: "Scrivi {}",
    here: "{} non è nella stanza",
    furni: "Non esiste un arredo chiamato {}",
    friend: "{} non è tra i tuoi amici",
    color: "\"{}\" non è un colore. Prova con red o #ff8000",
    whole: "\"{}\" non è un numero intero",
    positive: "\"{}\" non è un numero intero da 0 in su",
    between: "\"{}\" non è un numero intero da {} a {}",
    decimal: "\"{}\" non è un numero",
    user_first: "Prima clicca su un utente",
    furni_first: "Prima clicca su un arredo",
};

const DUTCH: Words = Words {
    write: "Typ {}",
    here: "{} is niet in de kamer",
    furni: "Er is geen meubi met de naam {}",
    friend: "{} is geen vriend van je",
    color: "\"{}\" is geen kleur. Probeer red of #ff8000",
    whole: "\"{}\" is geen heel getal",
    positive: "\"{}\" is geen heel getal vanaf 0",
    between: "\"{}\" is geen heel getal van {} tot {}",
    decimal: "\"{}\" is geen getal",
    user_first: "Klik eerst op een gebruiker",
    furni_first: "Klik eerst op een meubi",
};

const PORTUGUESE: Words = Words {
    write: "Escreva {}",
    here: "{} não está no quarto",
    furni: "Não há nenhum mobi chamado {}",
    friend: "{} não está entre os seus amigos",
    color: "\"{}\" não é uma cor. Tente red ou #ff8000",
    whole: "\"{}\" não é um número inteiro",
    positive: "\"{}\" não é um número inteiro a partir de 0",
    between: "\"{}\" não é um número inteiro de {} a {}",
    decimal: "\"{}\" não é um número",
    user_first: "Clique primeiro em um usuário",
    furni_first: "Clique primeiro em um mobi",
};

const FINNISH: Words = Words {
    write: "Kirjoita {}",
    here: "{} ei ole huoneessa",
    furni: "Huonekalua nimeltä {} ei ole",
    friend: "{} ei ole kaverisi",
    color: "\"{}\" ei ole väri. Kokeile red tai #ff8000",
    whole: "\"{}\" ei ole kokonaisluku",
    positive: "\"{}\" ei ole kokonaisluku, joka on vähintään 0",
    between: "\"{}\" ei ole kokonaisluku väliltä {}–{}",
    decimal: "\"{}\" ei ole luku",
    user_first: "Napsauta ensin käyttäjää",
    furni_first: "Napsauta ensin huonekalua",
};

const TURKISH: Words = Words {
    write: "Şöyle yaz: {}",
    here: "{} odada değil",
    furni: "{} adında bir mobi yok",
    friend: "{} arkadaşların arasında değil",
    color: "\"{}\" bir renk değil. red veya #ff8000 dene",
    whole: "\"{}\" bir tam sayı değil",
    positive: "\"{}\" 0 veya daha büyük bir tam sayı değil",
    between: "\"{}\" {} ile {} arasında bir tam sayı değil",
    decimal: "\"{}\" bir sayı değil",
    user_first: "Önce bir kullanıcıya tıkla",
    furni_first: "Önce bir mobiye tıkla",
};

pub fn words(language: &str) -> &'static Words {
    match language {
        "es" => &SPANISH,
        "de" => &GERMAN,
        "fr" => &FRENCH,
        "it" => &ITALIAN,
        "nl" => &DUTCH,
        "pt" => &PORTUGUESE,
        "fi" => &FINNISH,
        "tr" => &TURKISH,
        _ => &ENGLISH,
    }
}
