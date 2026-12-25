use crate::modules::game_chat::translate::engine::Language;

const PREFIX: &str = "avatareditor.name.";

const KEYS: [&str; 20] = [
    "cooldown",
    "new_habbo_name",
    "rules",
    "release_help",
    "currently",
    "check_availability",
    "review",
    "checking_requirements",
    "requirements",
    "one_day_left",
    "days_left",
    "club_required",
    "join_club",
    "insufficient_balance",
    "required_price",
    "slots_full",
    "change_restricted",
    "change_unavailable",
    "wait_complete",
    "slots_used",
];

const SPANISH: [&str; KEYS.len()] = [
    "Podrás volver a cambiarlo dentro de 30 días.",
    "Nuevo nombre",
    "Reglas del nombre",
    "Si liberas un nombre, otra persona podrá usarlo.",
    "Ahora te llamas %name%",
    "Comprobar si está libre",
    "Revisar el cambio",
    "Comprobando los requisitos…",
    "Requisitos para cambiar de nombre",
    "Queda 1 día",
    "Quedan %days% días",
    "Hace falta Habbo Club",
    "Necesitas una suscripción activa a Habbo Club para cambiar de nombre.",
    "Saldo insuficiente",
    "Cambiar de nombre cuesta %price%.",
    "No te quedan nombres reservados",
    "Cambio de nombre restringido",
    "No se puede cambiar el nombre",
    "Han pasado los 30 días de espera",
    "%count% de %limit% nombres reservados",
];

const GERMAN: [&str; KEYS.len()] = [
    "Du kannst ihn in 30 Tagen wieder ändern.",
    "Neuer Name",
    "Regeln für Namen",
    "Gibst du einen Namen frei, kann ihn jemand anderes nehmen.",
    "Du heißt jetzt %name%",
    "Verfügbarkeit prüfen",
    "Änderung prüfen",
    "Voraussetzungen werden geprüft…",
    "Voraussetzungen für die Namensänderung",
    "Noch 1 Tag",
    "Noch %days% Tage",
    "Habbo Club nötig",
    "Du brauchst eine aktive Mitgliedschaft im Habbo Club, um deinen Namen zu ändern.",
    "Guthaben reicht nicht",
    "Die Namensänderung kostet %price%.",
    "Alle reservierten Namen belegt",
    "Namensänderung eingeschränkt",
    "Namensänderung nicht möglich",
    "Die 30 Tage Wartezeit sind vorbei",
    "%count% von %limit% reservierten Namen belegt",
];

const FRENCH: [&str; KEYS.len()] = [
    "Tu pourras le changer à nouveau dans 30 jours.",
    "Nouveau nom",
    "Règles du nom",
    "Si tu libères un nom, quelqu'un d'autre pourra l'utiliser.",
    "Tu t'appelles %name%",
    "Vérifier la disponibilité",
    "Vérifier le changement",
    "Vérification des conditions…",
    "Conditions pour changer de nom",
    "Encore 1 jour",
    "Encore %days% jours",
    "Habbo Club nécessaire",
    "Il te faut un abonnement Habbo Club actif pour changer de nom.",
    "Solde insuffisant",
    "Changer de nom coûte %price%.",
    "Plus de place pour les noms réservés",
    "Changement de nom limité",
    "Changement de nom indisponible",
    "Les 30 jours d'attente sont passés",
    "%count% noms réservés sur %limit%",
];

const ITALIAN: [&str; KEYS.len()] = [
    "Potrai cambiarlo di nuovo tra 30 giorni.",
    "Nuovo nome",
    "Regole del nome",
    "Se liberi un nome, qualcun altro potrà usarlo.",
    "Ora ti chiami %name%",
    "Controlla se è libero",
    "Rivedi il cambio",
    "Controllo dei requisiti…",
    "Requisiti per cambiare nome",
    "Manca 1 giorno",
    "Mancano %days% giorni",
    "Serve Habbo Club",
    "Per cambiare nome ti serve un abbonamento attivo a Habbo Club.",
    "Saldo insufficiente",
    "Cambiare nome costa %price%.",
    "Nomi riservati esauriti",
    "Cambio nome limitato",
    "Cambio nome non disponibile",
    "I 30 giorni di attesa sono passati",
    "%count% di %limit% nomi riservati usati",
];

const PORTUGUESE: [&str; KEYS.len()] = [
    "Você poderá mudar de novo em 30 dias.",
    "Novo nome",
    "Regras do nome",
    "Se você liberar um nome, outra pessoa poderá usá-lo.",
    "Seu nome agora é %name%",
    "Ver se está livre",
    "Revisar a mudança",
    "Verificando os requisitos…",
    "Requisitos para mudar de nome",
    "Falta 1 dia",
    "Faltam %days% dias",
    "É preciso ter Habbo Club",
    "Você precisa de uma assinatura ativa do Habbo Club para mudar de nome.",
    "Saldo insuficiente",
    "Mudar de nome custa %price%.",
    "Nomes reservados esgotados",
    "Mudança de nome restrita",
    "Mudança de nome indisponível",
    "Os 30 dias de espera já passaram",
    "%count% de %limit% nomes reservados usados",
];

const DUTCH: [&str; KEYS.len()] = [
    "Je kunt hem over 30 dagen weer veranderen.",
    "Nieuwe naam",
    "Regels voor namen",
    "Geef je een naam vrij, dan kan iemand anders hem nemen.",
    "Je heet nu %name%",
    "Kijken of hij vrij is",
    "Wijziging bekijken",
    "Voorwaarden controleren…",
    "Voorwaarden om je naam te veranderen",
    "Nog 1 dag",
    "Nog %days% dagen",
    "Habbo Club nodig",
    "Je hebt een actief lidmaatschap van Habbo Club nodig om je naam te veranderen.",
    "Te weinig saldo",
    "Je naam veranderen kost %price%.",
    "Alle gereserveerde namen bezet",
    "Naam veranderen beperkt",
    "Naam veranderen niet mogelijk",
    "De 30 dagen wachttijd zijn voorbij",
    "%count% van %limit% gereserveerde namen gebruikt",
];

const FINNISH: [&str; KEYS.len()] = [
    "Voit vaihtaa sen uudelleen 30 päivän päästä.",
    "Uusi nimi",
    "Nimen säännöt",
    "Jos vapautat nimen, joku muu voi ottaa sen.",
    "Nimesi on nyt %name%",
    "Tarkista saatavuus",
    "Tarkista vaihto",
    "Tarkistetaan vaatimuksia…",
    "Nimenvaihdon vaatimukset",
    "1 päivä jäljellä",
    "%days% päivää jäljellä",
    "Habbo Club vaaditaan",
    "Tarvitset voimassa olevan Habbo Club -jäsenyyden nimen vaihtamiseen.",
    "Saldo ei riitä",
    "Nimen vaihtaminen maksaa %price%.",
    "Varattuja nimiä ei mahdu enempää",
    "Nimenvaihtoa on rajoitettu",
    "Nimeä ei voi vaihtaa",
    "30 päivän odotus on ohi",
    "%count%/%limit% varattua nimeä käytössä",
];

const TURKISH: [&str; KEYS.len()] = [
    "30 gün sonra yeniden değiştirebilirsin.",
    "Yeni isim",
    "İsim kuralları",
    "Bir ismi bırakırsan başkası onu kullanabilir.",
    "Şu anki ismin %name%",
    "Uygun mu diye bak",
    "Değişikliği gözden geçir",
    "Koşullar kontrol ediliyor…",
    "İsim değiştirme koşulları",
    "1 gün kaldı",
    "%days% gün kaldı",
    "Habbo Club gerekli",
    "İsmini değiştirmek için etkin bir Habbo Club üyeliğin olmalı.",
    "Bakiye yetersiz",
    "İsim değiştirmek %price% tutuyor.",
    "Ayrılmış isimler doldu",
    "İsim değiştirme kısıtlı",
    "İsim değiştirilemiyor",
    "30 günlük bekleme süresi doldu",
    "%limit% ayrılmış ismin %count% tanesi dolu",
];

pub fn translated(language: Language, key: &str) -> Option<&'static str> {
    let at = KEYS.iter().position(|known| key.strip_prefix(PREFIX) == Some(known))?;
    let texts = match language {
        Language::Spanish => &SPANISH,
        Language::German => &GERMAN,
        Language::French => &FRENCH,
        Language::Italian => &ITALIAN,
        Language::Portuguese => &PORTUGUESE,
        Language::Dutch => &DUTCH,
        Language::Finnish => &FINNISH,
        Language::Turkish => &TURKISH,
        Language::English | Language::Polish | Language::Russian | Language::Swedish => return None,
    };
    Some(texts[at])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_language_keeps_what_is_filled_in() {
        for texts in [&SPANISH, &GERMAN, &FRENCH, &ITALIAN, &PORTUGUESE, &DUTCH, &FINNISH, &TURKISH] {
            let of = |key: &str| texts[KEYS.iter().position(|known| *known == key).expect("it is a key")];
            assert!(of("currently").contains("%name%") && of("days_left").contains("%days%") && of("required_price").contains("%price%"));
            assert!(of("slots_used").contains("%count%") && of("slots_used").contains("%limit%"));
        }
        assert_eq!(translated(Language::Spanish, "avatareditor.name.rules"), Some("Reglas del nombre"));
        assert_eq!(
            (translated(Language::English, "avatareditor.name.rules"), translated(Language::Spanish, "generic.close")),
            (None, None)
        );
    }
}
