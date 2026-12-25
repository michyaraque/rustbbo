use crate::modules::game_chat::translate::engine::Language;

const ENGLISH: &str = "Your processor is drawing the game, so it runs slowly. Install or update the driver of your graphics card, or try another graphics engine in Settings.";
const SPANISH: &str = "Tu procesador está dibujando el juego y por eso va lento. Instala o actualiza el controlador de tu tarjeta gráfica, o prueba otro motor gráfico en Ajustes.";
const GERMAN: &str = "Dein Prozessor zeichnet das Spiel, deshalb läuft es langsam. Installiere oder aktualisiere den Treiber deiner Grafikkarte oder probiere in den Einstellungen eine andere Grafik-Engine.";
const FRENCH: &str = "Ton processeur dessine le jeu, c'est pourquoi il est lent. Installe ou mets à jour le pilote de ta carte graphique, ou essaie un autre moteur graphique dans les Réglages.";
const ITALIAN: &str = "È il processore a disegnare il gioco, per questo va lento. Installa o aggiorna il driver della scheda grafica, oppure prova un altro motore grafico nelle Impostazioni.";
const PORTUGUESE: &str = "O seu processador está desenhando o jogo, por isso ele fica lento. Instale ou atualize o driver da placa de vídeo, ou teste outro motor gráfico nas Configurações.";
const DUTCH: &str = "Je processor tekent het spel, daarom is het traag. Installeer of vernieuw het stuurprogramma van je videokaart, of probeer een andere grafische engine bij Instellingen.";
const FINNISH: &str = "Suoritin piirtää pelin, joten se toimii hitaasti. Asenna tai päivitä näytönohjaimen ajuri tai kokeile toista grafiikkamoottoria asetuksissa.";
const TURKISH: &str = "Oyunu işlemcin çiziyor, bu yüzden yavaş çalışıyor. Ekran kartı sürücünü kur veya güncelle ya da Ayarlar'da başka bir grafik motoru dene.";

pub fn for_hotel(hotel: Option<&str>) -> &'static str {
    match Language::for_hotel(hotel) {
        Language::Spanish => SPANISH,
        Language::German => GERMAN,
        Language::French => FRENCH,
        Language::Italian => ITALIAN,
        Language::Portuguese => PORTUGUESE,
        Language::Dutch => DUTCH,
        Language::Finnish => FINNISH,
        Language::Turkish => TURKISH,
        Language::English | Language::Polish | Language::Russian | Language::Swedish => ENGLISH,
    }
}

pub fn slow_lights(hotel: Option<&str>) -> &'static str {
    match Language::for_hotel(hotel) {
        Language::Spanish => "Las luces de las salas se han apagado porque el juego iba lento. Puedes encenderlas en Ajustes, en Gráficos.",
        Language::German => "Das Licht in den Räumen ist jetzt aus, weil das Spiel langsam lief. Du kannst es in den Einstellungen unter Grafik einschalten.",
        Language::French => "Les lumières des apparts sont éteintes, car le jeu était lent. Tu peux les rallumer dans les Réglages, dans Graphismes.",
        Language::Italian => "Le luci delle stanze sono spente perché il gioco andava lento. Puoi riaccenderle nelle Impostazioni, in Grafica.",
        Language::Portuguese => "As luzes dos quartos foram apagadas porque o jogo estava lento. Você pode acendê-las nas Configurações, em Gráficos.",
        Language::Dutch => "Het licht in de kamers is uit, omdat het spel traag was. Je kunt het bij Instellingen weer aanzetten, onder Beeld.",
        Language::Finnish => "Huoneiden valot sammutettiin, koska peli toimi hitaasti. Voit sytyttää ne asetusten grafiikkasivulla.",
        Language::Turkish => "Oyun yavaş çalıştığı için oda ışıkları kapatıldı. Ayarlar'daki Grafik sayfasından açabilirsin.",
        Language::English | Language::Polish | Language::Russian | Language::Swedish => {
            "The lights of the rooms are off now, because the game was slow. You can turn them on in Settings, in Graphics."
        }
    }
}
