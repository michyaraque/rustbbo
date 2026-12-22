use assets::gamedata::Variables;
use proto::messages::StuffValues;
use render::TexRect;
use room::furni::FurniVisualization;

use crate::engine::assets::AssetStore;
use crate::imaging::photos::thumbnails::Thumbnails;

const SITE: &str = "url.prefix";
const THUMBNAIL: &str = "THUMBNAIL_URL";

const CANVAS: &str = "video";

pub struct Screens {
    thumbnails: Thumbnails,
    revision: Option<u64>,
}

impl Default for Screens {
    fn default() -> Self {
        Self { thumbnails: Thumbnails::named(CANVAS), revision: None }
    }
}

fn address(variables: &Variables, thumbnail: &str) -> Option<String> {
    let site = variables.get(SITE).filter(|site| site.starts_with("http"))?;
    Some(site + thumbnail)
}

impl Screens {
    pub fn image(
        &mut self,
        assets: &mut AssetStore,
        variables: &Variables,
        id: i32,
        values: &StuffValues,
        visual: &mut FurniVisualization,
    ) -> Option<TexRect> {
        self.thumbnails.receive();
        let slot = visual.thumbnail_slot();
        let shown = values.get(THUMBNAIL).map(|path| self.thumbnails.show_at(id, path, || address(variables, path), slot, assets));
        visual.set_thumbnail(shown.as_ref().and_then(|shown| shown.size));
        shown.and_then(|shown| shown.tex)
    }

    pub fn retain(&mut self, assets: &mut AssetStore, revision: u64, exists: impl Fn(i32) -> bool) {
        if self.revision.replace(revision) != Some(revision) {
            self.thumbnails.retain(assets, exists);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn thumbnails_hang_from_the_address_of_the_site() {
        let path = "/videos/7.png";
        let site = Variables::parse("url.prefix=https://hotel.test");
        assert_eq!(address(&site, path).as_deref(), Some("https://hotel.test/videos/7.png"));
        assert_eq!(address(&Variables::parse("url.prefix="), path), None);
        assert_eq!(address(&Variables::parse("url.prefix=file:///c:"), path), None);
    }
}
