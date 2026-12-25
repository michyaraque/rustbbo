use render::{Hardware, Lights};

pub const TOP_MODULES: usize = 5;

const PHASE_SMOOTHING: f32 = 0.1;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Adapter {
    pub name: String,
    pub api: &'static str,
    pub hardware: Hardware,
    pub lights: Lights,
}

impl Adapter {
    pub fn is_software(&self) -> bool {
        self.hardware == Hardware::Software
    }
}

impl std::fmt::Display for Adapter {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        let software = if self.is_software() { ", software" } else { "" };
        write!(f, "{} ({}{software})", self.name, self.api)
    }
}

#[derive(Debug, Clone, Default)]
pub struct Stats {
    pub fps: f32,
    pub frame_ms: f32,
    pub quads: usize,
    pub draw_calls: usize,
    pub atlas_bytes: u64,
    pub atlas_pages: usize,
    pub gpu_ms: Option<f32>,
    pub gpu_memory: Option<u64>,
    pub adapter: Option<Adapter>,
    pub phases: [f32; Phase::ALL.len()],
    pub last_phases: [f32; Phase::ALL.len()],
    pub top_modules: [(&'static str, f32); TOP_MODULES],
}

impl Stats {
    pub fn record(&mut self, phase: Phase, start: platform::clock::Instant) {
        let ms = start.elapsed().as_secs_f32() * 1000.0;
        self.last_phases[phase as usize] = ms;
        let slot = &mut self.phases[phase as usize];
        *slot += (ms - *slot) * PHASE_SMOOTHING;
    }

    pub fn rank_modules<'a>(&mut self, costs: impl Iterator<Item = (&'static str, f32)> + 'a) {
        self.top_modules = [("", 0.0); TOP_MODULES];
        for (name, cost) in costs {
            if let Some(i) = self.top_modules.iter().position(|&(_, c)| cost > c) {
                self.top_modules.copy_within(i..TOP_MODULES - 1, i + 1);
                self.top_modules[i] = (name, cost);
            }
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Phase {
    Network,
    Assets,
    Update,
    Draw,
    Compose,
    Render,
    Acquire,
}

impl Phase {
    pub const ALL: [Phase; 7] = [Phase::Network, Phase::Assets, Phase::Update, Phase::Draw, Phase::Compose, Phase::Render, Phase::Acquire];

    pub fn label(self) -> &'static str {
        match self {
            Phase::Network => "net",
            Phase::Assets => "assets",
            Phase::Update => "update",
            Phase::Draw => "draw",
            Phase::Compose => "compose",
            Phase::Render => "render",
            Phase::Acquire => "acquire",
        }
    }
}
