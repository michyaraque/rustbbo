use crate::modules::game_chat::translate::engine::Language;

pub struct Choice {
    pub name: &'static str,
    pub hint: &'static str,
}

pub struct Texts {
    pub title: &'static str,
    pub headline: &'static str,
    pub summary: &'static str,
    pub choose: &'static str,
    pub at_once: &'static str,
    pub choices: [Choice; 3],
    pub own: &'static str,
    pub slow: &'static str,
    pub later: &'static str,
    pub more: &'static str,
    pub done: &'static str,
}

impl Texts {
    pub fn captions(&self) -> [(&'static str, String); 16] {
        let [off, soft, night] = &self.choices;
        [
            ("new_lights", self.title),
            ("headline", self.headline),
            ("summary", self.summary),
            ("choose", self.choose),
            ("at_once", self.at_once),
            ("off_name", off.name),
            ("off_hint", off.hint),
            ("soft_name", soft.name),
            ("soft_hint", soft.hint),
            ("night_name", night.name),
            ("night_hint", night.hint),
            ("tip_own", self.own),
            ("tip_slow", self.slow),
            ("tip_later", self.later),
            ("more", self.more),
            ("done", self.done),
        ]
        .map(|(name, text)| (name, text.to_owned()))
    }
}

const fn choice(name: &'static str, hint: &'static str) -> Choice {
    Choice { name, hint }
}

const ENGLISH: Texts = Texts {
    title: "Lights in rooms",
    headline: "Furni give light now",
    summary: "Fires, candles, lamps and neon signs light up what is near them, and light from outside comes in through the windows.",
    choose: "Choose how you want to see it",
    at_once: "The room changes as you choose",
    choices: [
        choice("Off", "Like before"),
        choice("Soft", "The room as always, with more atmosphere"),
        choice("Night", "The room in the dark and its lights on"),
    ],
    own: "Only your screen changes. Everyone chooses their own.",
    slow: "If the game runs slowly, choose Off.",
    later: "You can change it later in Settings, in Graphics. How strong the lights are is there too.",
    more: "Lighting settings",
    done: "Done",
};

const SPANISH: Texts = Texts {
    title: "Luces en las salas",
    headline: "Ahora los furnis dan luz",
    summary: "Los fuegos, las velas, las lámparas y los neones iluminan lo que tienen cerca, y por las ventanas entra luz de fuera.",
    choose: "Elige cómo quieres verlo",
    at_once: "La sala cambia al momento",
    choices: [
        choice("Apagadas", "Como hasta ahora"),
        choice("Suave", "La sala de siempre, con más ambiente"),
        choice("Noche", "La sala a oscuras y sus luces encendidas"),
    ],
    own: "Solo cambia tu pantalla. Cada persona elige lo suyo.",
    slow: "Si el juego te va lento, elige Apagadas.",
    later: "Puedes cambiarlo después en Ajustes, en Gráficos. Ahí también está la fuerza de las luces.",
    more: "Ajustes de iluminación",
    done: "Listo",
};

const GERMAN: Texts = Texts {
    title: "Licht in Räumen",
    headline: "Möbel geben jetzt Licht",
    summary: "Feuer, Kerzen, Lampen und Neonlichter beleuchten ihre Umgebung, und durch die Fenster kommt Licht von draußen.",
    choose: "Wähle, wie du es sehen willst",
    at_once: "Der Raum ändert sich sofort",
    choices: [
        choice("Aus", "Wie bisher"),
        choice("Sanft", "Der Raum wie immer, mit mehr Stimmung"),
        choice("Nacht", "Der Raum im Dunkeln, die Lichter an"),
    ],
    own: "Nur dein Bildschirm ändert sich. Jeder wählt für sich.",
    slow: "Wenn das Spiel langsam läuft, wähle Aus.",
    later: "Du kannst es später in den Einstellungen unter Grafik ändern. Dort stellst du auch die Stärke ein.",
    more: "Licht einstellen",
    done: "Fertig",
};

const FRENCH: Texts = Texts {
    title: "Lumières des apparts",
    headline: "Les mobis éclairent maintenant",
    summary: "Feux, bougies, lampes et néons éclairent ce qui les entoure, et la lumière du dehors entre par les fenêtres.",
    choose: "Choisis comment tu veux les voir",
    at_once: "L'appart change tout de suite",
    choices: [
        choice("Éteintes", "Comme avant"),
        choice("Douces", "L'appart de toujours, avec plus d'ambiance"),
        choice("Nuit", "L'appart dans le noir, lumières allumées"),
    ],
    own: "Seul ton écran change. Chacun choisit pour soi.",
    slow: "Si le jeu est lent, choisis Éteintes.",
    later: "Tu peux changer plus tard dans les Réglages, dans Graphismes. L'intensité des lumières y est aussi.",
    more: "Réglages de l'éclairage",
    done: "Terminé",
};

const ITALIAN: Texts = Texts {
    title: "Luci nelle stanze",
    headline: "Ora i furni fanno luce",
    summary: "Fuochi, candele, lampade e neon illuminano ciò che hanno vicino, e dalle finestre entra la luce di fuori.",
    choose: "Scegli come vuoi vederle",
    at_once: "La stanza cambia subito",
    choices: [
        choice("Spente", "Come prima"),
        choice("Soffuse", "La stanza di sempre, con più atmosfera"),
        choice("Notte", "La stanza al buio e le sue luci accese"),
    ],
    own: "Cambia solo il tuo schermo. Ognuno sceglie per sé.",
    slow: "Se il gioco va lento, scegli Spente.",
    later: "Puoi cambiare dopo nelle Impostazioni, in Grafica. Lì trovi anche la forza delle luci.",
    more: "Impostazioni delle luci",
    done: "Fatto",
};

const PORTUGUESE: Texts = Texts {
    title: "Luzes nos quartos",
    headline: "Agora os mobis dão luz",
    summary: "Fogos, velas, luminárias e neons iluminam o que está perto, e a luz de fora entra pelas janelas.",
    choose: "Escolha como você quer ver",
    at_once: "O quarto muda na hora",
    choices: [
        choice("Apagadas", "Como antes"),
        choice("Suave", "O quarto de sempre, com mais clima"),
        choice("Noite", "O quarto no escuro e as luzes acesas"),
    ],
    own: "Só a sua tela muda. Cada pessoa escolhe a sua.",
    slow: "Se o jogo estiver lento, escolha Apagadas.",
    later: "Você pode mudar depois nas Configurações, em Gráficos. Lá também fica a força das luzes.",
    more: "Configurações de luz",
    done: "Pronto",
};

const DUTCH: Texts = Texts {
    title: "Licht in kamers",
    headline: "Meubi geven nu licht",
    summary: "Vuren, kaarsen, lampen en neon verlichten wat dichtbij is, en door de ramen komt licht van buiten.",
    choose: "Kies hoe je het wilt zien",
    at_once: "De kamer verandert meteen",
    choices: [
        choice("Uit", "Zoals eerst"),
        choice("Zacht", "De kamer zoals altijd, met meer sfeer"),
        choice("Nacht", "De kamer in het donker, met de lichten aan"),
    ],
    own: "Alleen jouw scherm verandert. Iedereen kiest zelf.",
    slow: "Is het spel traag? Kies dan Uit.",
    later: "Je kunt het later wijzigen bij Instellingen, onder Beeld. Daar staat ook de sterkte van het licht.",
    more: "Lichtinstellingen",
    done: "Klaar",
};

const FINNISH: Texts = Texts {
    title: "Huoneiden valot",
    headline: "Huonekalut valaisevat nyt",
    summary: "Tulet, kynttilät, lamput ja neonit valaisevat ympäristönsä, ja ikkunoista tulee valoa ulkoa.",
    choose: "Valitse, miltä haluat sen näyttävän",
    at_once: "Huone muuttuu heti",
    choices: [
        choice("Pois", "Kuten ennen"),
        choice("Pehmeä", "Tuttu huone, enemmän tunnelmaa"),
        choice("Yö", "Huone pimeänä ja valot päällä"),
    ],
    own: "Vain sinun näyttösi muuttuu. Jokainen valitsee itse.",
    slow: "Jos peli toimii hitaasti, valitse Pois.",
    later: "Voit vaihtaa sen myöhemmin asetusten grafiikkasivulla. Siellä säädetään myös valojen voimakkuus.",
    more: "Valojen asetukset",
    done: "Valmis",
};

const TURKISH: Texts = Texts {
    title: "Odalardaki ışıklar",
    headline: "Mobiler artık ışık veriyor",
    summary: "Ateşler, mumlar, lambalar ve neonlar çevrelerini aydınlatıyor, pencerelerden dışarının ışığı giriyor.",
    choose: "Nasıl görmek istediğini seç",
    at_once: "Oda hemen değişir",
    choices: [
        choice("Kapalı", "Eskisi gibi"),
        choice("Yumuşak", "Her zamanki oda, daha hoş bir havada"),
        choice("Gece", "Oda karanlık, ışıkları açık"),
    ],
    own: "Yalnızca senin ekranın değişir. Herkes kendisi seçer.",
    slow: "Oyun yavaş çalışıyorsa Kapalı'yı seç.",
    later: "Daha sonra Ayarlar'daki Grafik sayfasından değiştirebilirsin. Işıkların gücü de orada.",
    more: "Işık ayarları",
    done: "Tamam",
};

pub fn for_hotel(hotel: Option<&str>) -> &'static Texts {
    match Language::for_hotel(hotel) {
        Language::Spanish => &SPANISH,
        Language::German => &GERMAN,
        Language::French => &FRENCH,
        Language::Italian => &ITALIAN,
        Language::Portuguese => &PORTUGUESE,
        Language::Dutch => &DUTCH,
        Language::Finnish => &FINNISH,
        Language::Turkish => &TURKISH,
        Language::English | Language::Polish | Language::Russian | Language::Swedish => &ENGLISH,
    }
}
