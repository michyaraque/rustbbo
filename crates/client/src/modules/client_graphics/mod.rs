mod lights;
mod new_lights;
mod texts;

pub use self::lights::SlowLights;
pub use self::new_lights::NewLights;

use framework::{Manifest, Module, ModuleDef};

use crate::host::{Client, Ctx, Event, State};
use crate::session::notification::{Notification, NotificationStyle};

const SHOWN_MS: u32 = 20_000;

#[derive(Default)]
pub struct SoftwareNotice;

impl ModuleDef<Client> for SoftwareNotice {
    const MANIFEST: Manifest = Manifest::new("client_graphics")
        .describe("Tells once that the processor is drawing instead of the graphics card")
        .deps(&["game_notifications"])
        .autoload(38);
}

fn untold(state: &State) -> Option<String> {
    if platform::RUNS_IN_A_PAGE || state.me.is_none() || state.loading.visible {
        return None;
    }
    let adapter = state.stats.adapter.as_ref().filter(|adapter| adapter.is_software())?;
    let name = adapter.name.split(" (").next().unwrap_or_default();
    (state.options.software_told.as_deref() != Some(name)).then(|| name.to_string())
}

impl Module<Client> for SoftwareNotice {
    fn update(&mut self, ctx: &mut Ctx, _dt: f32) {
        let Some(name) = untold(ctx.state) else { return };
        let text = texts::for_hotel(ctx.state.language_hotel());
        ctx.state.options.software_told = Some(name);
        ctx.emit(Event::Notify(Notification::new(text, NotificationStyle::Info).display_ms(SHOWN_MS)));
    }
}

#[cfg(test)]
mod tests {
    use super::texts::{for_hotel, slow_lights};

    #[test]
    fn every_language_names_the_settings_and_has_its_own_text() {
        let hotels = ["es", "de", "fr", "it", "com.br", "nl", "fi", "com.tr", "com"];
        let texts: std::collections::HashSet<&str> = hotels.iter().map(|hotel| for_hotel(Some(hotel))).collect();
        assert_eq!(texts.len(), hotels.len());
        let slow: std::collections::HashSet<&str> = hotels.iter().map(|hotel| slow_lights(Some(hotel))).collect();
        assert_eq!(slow.len(), hotels.len());
    }
}
