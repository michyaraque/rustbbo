#![forbid(unsafe_code)]

mod report;
mod samples;
mod scenes;

use std::path::PathBuf;
use std::process::ExitCode;
use std::time::{Duration, Instant};

use client::engine::Engine;
use client::engine::options::GraphicsApi;
use client::host::Settings;
use client::modules;
use render::{Hardware, Magnification, Redraw, Renderer};

use crate::report::Recording;
use crate::scenes::{Ready, SCENES, Scene};

const FRAMES: usize = 600;
const SIZE: (u32, u32) = (1920, 1080);
const STEP: f32 = 1.0 / 60.0;
const PATIENCE: Duration = Duration::from_secs(120);
const SETTLING_FRAMES: usize = 420;
const USAGE: &str =
    "usage: bench [--frames <count>] [--var <name=value>] [--plugins <folder>] [--backend <api>] [--scale <percent>] [--software] [--card <name>] [--only-changes] [--copy] [--wait] [<scene>…]";

struct Options {
    frames: usize,
    variables: Vec<String>,
    plugins: Option<PathBuf>,
    scenes: Vec<&'static Scene>,
    backend: GraphicsApi,
    hardware: Option<Hardware>,
    card: Option<String>,
    redraw: Redraw,
    scale: Magnification,
    finish: Finish,
    target: wgpu::TextureUsages,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Finish {
    Submitted,
    Drawn,
}

fn options() -> Result<Options, String> {
    let mut options = Options {
        frames: FRAMES,
        variables: Vec::new(),
        plugins: None,
        scenes: Vec::new(),
        backend: GraphicsApi::Automatic,
        hardware: None,
        card: None,
        redraw: Redraw::Everything,
        scale: Magnification::default(),
        finish: Finish::Submitted,
        target: wgpu::TextureUsages::empty(),
    };
    let mut args = std::env::args().skip(1);
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--frames" => options.frames = args.next().and_then(|n| n.parse().ok()).ok_or(USAGE)?,
            "--var" => options.variables.push(args.next().ok_or(USAGE)?),
            "--plugins" => options.plugins = Some(args.next().ok_or(USAGE)?.into()),
            "--backend" => options.backend = args.next().and_then(|name| GraphicsApi::named(&name)).ok_or(USAGE)?,
            "--scale" => options.scale = args.next().and_then(|n| n.parse().ok()).map(Magnification::percent).ok_or(USAGE)?,
            "--software" => options.hardware = Some(Hardware::Software),
            "--card" => options.card = Some(args.next().ok_or(USAGE)?),
            "--only-changes" => options.redraw = Redraw::OnlyChanges,
            "--copy" => options.target = wgpu::TextureUsages::COPY_DST,
            "--wait" => options.finish = Finish::Drawn,
            name => {
                let scene = SCENES.iter().find(|scene| scene.name == name);
                options.scenes.push(scene.ok_or_else(|| format!("{USAGE}\nscenes: {}", SCENES.map(|s| s.name).join(", ")))?);
            }
        }
    }
    if options.scenes.is_empty() {
        options.scenes = SCENES.iter().collect();
    }
    Ok(options)
}

pub struct Shown {
    pub prepare: f32,
    pub submit: f32,
    pub changed: bool,
}

struct Stage {
    engine: Engine,
    renderer: Renderer,
    view: wgpu::TextureView,
    finish: Finish,
}

impl Stage {
    fn open(scene: &Scene, options: &Options) -> Result<Self, String> {
        let settings = Settings {
            client_assets: client::content::DEFAULT_CLIENT_ASSETS.into(),
            cache_dir: std::env::var_os("OC_CACHE").map(PathBuf::from).or_else(|| Some("cache".into())),
            demo: true,
            variables: scene.variables.iter().map(|v| v.to_string()).chain(options.variables.iter().cloned()).collect(),
            plugins_dir: options.plugins.clone(),
            writes_plugins: options.plugins.is_some(),
            ..Default::default()
        };
        let backends = options.backend.backends();
        let opened = match &options.card {
            Some(name) => render::headless_named(backends, name),
            None => render::headless_on(backends, options.hardware),
        };
        let mut renderer = opened.ok_or("no gpu adapter")?;
        renderer.redraw_only(options.redraw);
        let view = target(&renderer, options.target);
        let mut engine = Engine::new(settings, modules::register);
        engine.forget_options();
        engine.state.screen.native_zoom = options.scale;
        engine.start();
        Ok(Self { engine, renderer, view, finish: options.finish })
    }

    fn frame(&mut self) -> Shown {
        let begun = Instant::now();
        self.engine.frame(&mut self.renderer, SIZE, STEP);
        let start = Instant::now();
        let changed = self.renderer.prepare(SIZE, self.engine.state.screen.zoom, &self.engine.list);
        let prepare = start.elapsed().as_secs_f32() * 1000.0;
        let start = Instant::now();
        if changed {
            self.renderer.draw(&self.view);
        }
        if self.finish == Finish::Drawn {
            let _ = self.renderer.device.poll(wgpu::PollType::wait_indefinitely());
        }
        let submit = start.elapsed().as_secs_f32() * 1000.0;
        std::thread::sleep(Duration::from_secs_f32(STEP).saturating_sub(begun.elapsed()));
        Shown { prepare, submit, changed }
    }

    fn wait(&mut self, ready: Ready) -> Result<(), String> {
        let start = Instant::now();
        while !ready.reached(&self.engine.state) {
            if start.elapsed() > PATIENCE {
                return Err(format!("{ready:?} was not ready after {PATIENCE:?}"));
            }
            self.frame();
        }
        Ok(())
    }

    fn settle(&mut self) {
        for _ in 0..SETTLING_FRAMES {
            self.frame();
        }
    }
}

fn target(renderer: &Renderer, usage: wgpu::TextureUsages) -> wgpu::TextureView {
    let texture = renderer.device.create_texture(&wgpu::TextureDescriptor {
        label: Some("bench"),
        size: wgpu::Extent3d { width: SIZE.0, height: SIZE.1, depth_or_array_layers: 1 },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: renderer.format,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT | usage,
        view_formats: &[],
        texture_binding_view_dimension: None,
    });
    texture.create_view(&Default::default())
}

fn measure(scene: &Scene, options: &Options) -> Result<String, String> {
    let begun = Instant::now();
    let mut stage = Stage::open(scene, options)?;
    let entry = if scene.ready == Ready::SnowWar { Ready::Room } else { scene.ready };
    stage.wait(entry)?;
    let started = begun.elapsed();
    stage.settle();
    for opened in scene.opened {
        let event = opened.event(&stage.engine.state);
        stage.engine.emit(event);
        stage.frame();
    }
    stage.wait(scene.ready)?;
    stage.settle();
    let mut recording = Recording::new(&stage.engine, &stage.renderer);
    for _ in 0..options.frames {
        let shown = stage.frame();
        recording.frame(&stage.engine, &stage.renderer, &shown);
    }
    let report = recording.finish(scene.name, &stage.engine, &stage.renderer);
    stage.engine.shutdown();
    Ok(format!("{report}started in {} ms\n", started.as_millis()))
}

fn main() -> ExitCode {
    env_logger::Builder::from_env(env_logger::Env::default().default_filter_or("error")).init();
    let options = match options() {
        Ok(options) => options,
        Err(usage) => {
            eprintln!("{usage}");
            return ExitCode::FAILURE;
        }
    };
    for scene in &options.scenes {
        match measure(scene, &options) {
            Ok(report) => println!("{report}"),
            Err(error) => {
                eprintln!("{}: {error}", scene.name);
                return ExitCode::FAILURE;
            }
        }
    }
    ExitCode::SUCCESS
}
