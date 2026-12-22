use crate::content::localization::Params;

pub struct Texts {
    pub title: &'static str,
    pub headline: &'static str,
    pub detail: &'static str,
    pub download: &'static str,
    pub later: &'static str,
}

const SPANISH: Texts = Texts {
    title: "Actualización disponible",
    headline: "¡Hay una nueva versión!",
    detail: "La versión %new% ya está disponible. Tienes la %current%.",
    download: "Descargar",
    later: "Más tarde",
};

const ENGLISH: Texts = Texts {
    title: "Update available",
    headline: "A new version is out!",
    detail: "Version %new% is available. You have %current%.",
    download: "Download",
    later: "Later",
};

pub fn for_hotel(hotel: Option<&str>) -> &'static Texts {
    match hotel {
        Some("es") => &SPANISH,
        _ => &ENGLISH,
    }
}

pub fn detail(texts: &Texts, new: &str, current: &str) -> String {
    texts.detail.fill_param("new", new).fill_param("current", current)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_hotel_picks_the_language_and_fills_the_versions() {
        assert_eq!(for_hotel(Some("es")).download, "Descargar");
        assert_eq!(for_hotel(Some("com")).download, "Download");
        assert_eq!(for_hotel(None).later, "Later");
        assert_eq!(detail(&ENGLISH, "0.5.0", "0.4.0"), "Version 0.5.0 is available. You have 0.4.0.");
    }
}
