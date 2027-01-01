use assets::image::decode_png_premultiplied;

use crate::assistant::Service;
use crate::engine::assets::{AssetStore, Decoded};

fn png(service: Service) -> &'static [u8] {
    match service {
        Service::Anthropic => include_bytes!("logos/anthropic.png"),
        Service::OpenAi => include_bytes!("logos/open_ai.png"),
        Service::Google => include_bytes!("logos/google.png"),
        Service::OpenRouter => include_bytes!("logos/open_router.png"),
        Service::OpenCode => include_bytes!("logos/open_code.png"),
        Service::DeepSeek => include_bytes!("logos/deep_seek.png"),
        Service::Groq => include_bytes!("logos/groq.png"),
        Service::Mistral => include_bytes!("logos/mistral.png"),
        Service::Xai => include_bytes!("logos/xai.png"),
        Service::Compatible => include_bytes!("logos/compatible.png"),
        Service::Ollama => include_bytes!("logos/ollama.png"),
        Service::LmStudio => include_bytes!("logos/lm_studio.png"),
        Service::ClaudeCode => include_bytes!("logos/claude_code.png"),
    }
}

pub fn asset(service: Service) -> String {
    format!("assistant_{}", service.slug())
}

pub fn adopt(assets: &mut AssetStore) {
    for service in Service::ALL {
        match decode_png_premultiplied(png(service)) {
            Ok(image) => assets.keep(&asset(service), Decoded::Image(image)),
            Err(error) => log::warn!("the logo of {} is not valid: {error}", service.slug()),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SIDE: u32 = 18;

    #[test]
    fn every_service_has_its_logo_at_the_size_it_is_drawn() {
        for service in Service::ALL {
            let image = decode_png_premultiplied(png(service)).expect("a picture");
            assert_eq!((image.width, image.height), (SIDE, SIDE), "{service:?}");
        }
    }
}
