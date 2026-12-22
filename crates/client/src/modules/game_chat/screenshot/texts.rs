use crate::scene::screenshot::Refusal;

#[derive(Debug, PartialEq, Eq)]
pub struct Texts {
    pub saved: &'static str,
    pub not_saved: &'static str,
    too_large: &'static str,
    not_drawn: &'static str,
}

const SPANISH: Texts = Texts {
    saved: "Captura guardada en tu carpeta de descargas.",
    not_saved: "No se pudo guardar la captura en tu carpeta de descargas.",
    too_large: "La sala es demasiado grande para hacerle una captura en este equipo.",
    not_drawn: "No se pudo hacer la captura. Inténtalo de nuevo.",
};

const ENGLISH: Texts = Texts {
    saved: "Screenshot saved to your downloads folder.",
    not_saved: "The screenshot could not be saved to your downloads folder.",
    too_large: "The room is too large to take a screenshot of it on this computer.",
    not_drawn: "The screenshot could not be taken. Please try again.",
};

pub fn for_hotel(hotel: Option<&str>) -> &'static Texts {
    match hotel {
        Some("es") => &SPANISH,
        _ => &ENGLISH,
    }
}

impl Texts {
    pub fn refusal(&self, refusal: Refusal) -> &'static str {
        match refusal {
            Refusal::TooLarge => self.too_large,
            Refusal::Lost => self.not_drawn,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_refusal_is_told_in_the_language_of_the_hotel() {
        assert_eq!(for_hotel(Some("es")).refusal(Refusal::TooLarge), SPANISH.too_large);
        assert_eq!(for_hotel(None).refusal(Refusal::Lost), ENGLISH.not_drawn);
        assert_ne!(ENGLISH.refusal(Refusal::TooLarge), ENGLISH.refusal(Refusal::Lost));
    }
}
