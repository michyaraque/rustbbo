use render::Hardware;

use crate::engine::options::GraphicsApi;

const MODERN: wgpu::Backends = wgpu::Backends::VULKAN.union(wgpu::Backends::METAL).union(wgpu::Backends::DX12);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Accepts {
    Cards,
    Anything,
}

impl Accepts {
    pub fn takes(self, hardware: Hardware) -> bool {
        self == Self::Anything || hardware == Hardware::Card
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Stage {
    pub name: &'static str,
    pub backends: wgpu::Backends,
    pub accepts: Accepts,
}

const ANYTHING: Stage = Stage { name: "anything", backends: wgpu::Backends::all(), accepts: Accepts::Anything };
pub const MODERN_CARDS: Stage = Stage { name: "modern cards", backends: MODERN, accepts: Accepts::Cards };
pub const OPENGL_CARDS: Stage = Stage { name: "opengl cards", backends: wgpu::Backends::GL, accepts: Accepts::Cards };
pub const MODERN_ANYTHING: Stage = Stage { name: "modern software", backends: MODERN, accepts: Accepts::Anything };
#[cfg(all(unix, not(target_os = "macos")))]
pub const X11_WINDOW: Stage = Stage { name: "x11 window", backends: wgpu::Backends::GL, accepts: Accepts::Cards };
pub const OPENGL_ANYTHING: Stage = Stage { name: "opengl software", backends: wgpu::Backends::GL, accepts: Accepts::Anything };

pub fn stages(api: GraphicsApi, worked: Option<wgpu::Backend>) -> Vec<Stage> {
    let chosen = (api != GraphicsApi::Automatic).then(|| Stage { name: api.tag(), backends: api.backends(), accepts: Accepts::Anything });
    let automatic = match worked {
        _ if platform::RUNS_IN_A_PAGE => vec![ANYTHING, OPENGL_ANYTHING],
        Some(wgpu::Backend::Gl) => vec![OPENGL_CARDS, MODERN_CARDS, MODERN_ANYTHING, OPENGL_ANYTHING],
        _ => vec![MODERN_CARDS, OPENGL_CARDS, MODERN_ANYTHING, OPENGL_ANYTHING],
    };
    chosen.into_iter().chain(automatic).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn first(api: GraphicsApi, worked: Option<wgpu::Backend>, machine: &[(wgpu::Backend, Hardware)]) -> Option<(wgpu::Backend, Hardware)> {
        stages(api, worked).into_iter().find_map(|stage| {
            machine.iter().copied().find(|&(backend, hardware)| stage.backends.contains(backend.into()) && stage.accepts.takes(hardware))
        })
    }

    #[test]
    fn a_card_wins_over_the_processor_whatever_its_api() {
        use GraphicsApi::Automatic;
        use Hardware::{Card, Software};
        use wgpu::Backend::{Gl, Vulkan};
        let old_card = [(Vulkan, Software), (Gl, Card)];
        assert_eq!(first(Automatic, None, &old_card), Some((Gl, Card)));
        assert_eq!(first(Automatic, None, &[(Vulkan, Card), (Gl, Card)]), Some((Vulkan, Card)));
        assert_eq!(first(Automatic, None, &[(Vulkan, Software), (Gl, Software)]), Some((Vulkan, Software)));
        assert_eq!(first(Automatic, None, &[(Gl, Software)]), Some((Gl, Software)));
        assert_eq!(first(Automatic, None, &[]), None);
    }

    #[test]
    fn the_choice_of_the_player_comes_first_and_what_worked_second() {
        use Hardware::{Card, Software};
        use wgpu::Backend::{Gl, Vulkan};
        let machine = [(Vulkan, Software), (Gl, Card)];
        assert_eq!(first(GraphicsApi::Vulkan, None, &machine), Some((Vulkan, Software)));
        assert_eq!(first(GraphicsApi::OpenGl, None, &machine), Some((Gl, Card)));
        assert_eq!(first(GraphicsApi::Dx12, None, &machine), Some((Gl, Card)));
        assert_eq!(first(GraphicsApi::Automatic, Some(Gl), &[(Vulkan, Card), (Gl, Card)]), Some((Gl, Card)));
    }
}
