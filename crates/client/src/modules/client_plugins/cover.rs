use plugin_host::{About, Package};
use plugins::phrases::Phrases;

use super::images::Images;
use super::labels::labels;

/// What a window of a plugin needs to be shown: its name, its pictures, its views and its translations.
pub struct Cover {
    package: Package,
    images: Images,
    phrases: Phrases,
    language: &'static str,
}

impl Cover {
    pub fn new(package: Package, language: &'static str) -> Self {
        let (images, phrases) = (Images::of(&package), Phrases::new(package.texts(language)).with_choices(labels(language)));
        Self { package, images, phrases, language }
    }

    pub fn about(&self) -> &About {
        &self.package.about
    }

    /// How it is called in the language of the hotel.
    pub fn name(&self) -> &str {
        self.package.about.name_in(self.language)
    }

    pub fn language(&self) -> &'static str {
        self.language
    }

    pub fn package(&self) -> &Package {
        &self.package
    }

    pub fn images(&self) -> &Images {
        &self.images
    }

    pub fn phrases(&self) -> &Phrases {
        &self.phrases
    }
}
