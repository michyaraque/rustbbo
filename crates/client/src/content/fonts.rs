use assets::fetch::Http;
use platform::task;

use super::LOADERS;
use super::bundle::Bundle;
use super::includes::bundle_bytes;
use crate::engine::text::FontFace;

pub async fn load_fonts(http: &Http, root: &str) -> Result<Vec<(FontFace, text::Font)>, String> {
    let bundle = Bundle::load(http, root, "window-manager-com").await?;
    let loaded = task::gather(&FontFace::ALL, LOADERS, async |&face| (face, load_font(http, &bundle, face).await)).await;
    let mut fonts = Vec::with_capacity(loaded.len());
    for (face, font) in loaded {
        match font {
            Ok(font) => fonts.push((face, font)),
            Err(e) => log::warn!("font {}: {e}", face.asset()),
        }
    }
    Ok(fonts)
}

pub async fn load_deferred_font(http: &Http, root: &str, face: FontFace) -> Result<text::Font, String> {
    load_font(http, &Bundle::load(http, root, "window-manager-com").await?, face).await
}

async fn load_font(http: &Http, bundle: &Bundle, face: FontFace) -> Result<text::Font, String> {
    let bytes = bundle_bytes(http, bundle, face.asset()).await?;
    text::Font::parse(&bytes).map_err(|e| e.to_string())
}
