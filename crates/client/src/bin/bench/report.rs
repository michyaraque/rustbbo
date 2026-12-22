use std::fmt::Write;

use client::engine::Engine;
use client::host::Phase;
use platform::usage::Meter;
use render::Renderer;

use crate::Shown;
use crate::samples::Samples;

const MIB: f64 = 1024.0 * 1024.0;
const SHOWN_MODULES: usize = 14;
const NEGLIGIBLE: f32 = 0.0005;
const MICROS: f32 = 1000.0;

#[derive(Debug, Default)]
struct ModuleSamples {
    name: &'static str,
    packets: Samples,
    update: Samples,
    draw: Samples,
}

#[derive(Debug, Clone, Copy)]
struct Counters {
    composed: u64,
    texts: u64,
    atlas: u64,
}

impl Counters {
    fn of(engine: &Engine, renderer: &Renderer) -> Self {
        Self { composed: engine.state.compositions.baked(), texts: engine.state.text.rasterized(), atlas: renderer.atlas.generation() }
    }
}

pub struct Recording {
    phases: [Samples; Phase::ALL.len()],
    prepare: Samples,
    submit: Samples,
    total: Samples,
    modules: Vec<ModuleSamples>,
    frames: usize,
    changed: usize,
    quads: Samples,
    draw_calls: Samples,
    first: Counters,
}

impl Recording {
    pub fn new(engine: &Engine, renderer: &Renderer) -> Self {
        let modules = engine.modules.last_costs().map(|(name, _)| ModuleSamples { name, ..Default::default() }).collect();
        Self {
            phases: Default::default(),
            prepare: Samples::default(),
            submit: Samples::default(),
            total: Samples::default(),
            modules,
            frames: 0,
            changed: 0,
            quads: Samples::default(),
            draw_calls: Samples::default(),
            first: Counters::of(engine, renderer),
        }
    }

    pub fn frame(&mut self, engine: &Engine, renderer: &Renderer, shown: &Shown) {
        let phases = &engine.state.stats.last_phases;
        for (samples, &ms) in self.phases.iter_mut().zip(phases) {
            samples.push(ms);
        }
        self.prepare.push(shown.prepare);
        self.submit.push(shown.submit);
        self.total.push(phases.iter().sum::<f32>() + shown.prepare + shown.submit);
        for (name, cost) in engine.modules.last_costs() {
            if let Some(module) = self.modules.iter_mut().find(|m| m.name == name) {
                module.packets.push(cost.packets);
                module.update.push(cost.update);
                module.draw.push(cost.draw);
            }
        }
        self.frames += 1;
        self.changed += usize::from(shown.changed);
        self.quads.push(engine.list.quads.len() as f32);
        self.draw_calls.push(renderer.last_draw_calls() as f32);
    }

    pub fn finish(mut self, name: &str, engine: &Engine, renderer: &Renderer) -> String {
        for samples in
            self.phases.iter_mut().chain([&mut self.prepare, &mut self.submit, &mut self.total, &mut self.quads, &mut self.draw_calls])
        {
            samples.sort();
        }
        for module in &mut self.modules {
            for samples in [&mut module.packets, &mut module.update, &mut module.draw] {
                samples.sort();
            }
        }
        self.write(name, engine, renderer).unwrap_or_default()
    }

    fn write(&self, name: &str, engine: &Engine, renderer: &Renderer) -> Result<String, std::fmt::Error> {
        let mut out = String::new();
        let last = Counters::of(engine, renderer);
        let per_frame = |now: u64, before: u64| (now - before) as f64 / self.frames.max(1) as f64;
        writeln!(out, "== {name}: {} frames, {} changed", self.frames, self.changed)?;
        writeln!(out, "{:<28}{:>10}{:>10}{:>10}", "microseconds", "median", "p99", "mean")?;
        line(&mut out, "frame", &self.total)?;
        for (phase, samples) in Phase::ALL.iter().zip(&self.phases).take(Phase::Render as usize) {
            line(&mut out, phase.label(), samples)?;
        }
        line(&mut out, "prepare", &self.prepare)?;
        line(&mut out, "submit", &self.submit)?;
        let mut modules: Vec<(f32, &ModuleSamples)> =
            self.modules.iter().map(|m| (m.packets.mean() + m.update.mean() + m.draw.mean(), m)).collect();
        modules.sort_unstable_by(|a, b| b.0.total_cmp(&a.0));
        for (_, module) in modules.iter().filter(|(mean, _)| *mean > NEGLIGIBLE).take(SHOWN_MODULES) {
            for (kind, samples) in [("packets", &module.packets), ("update", &module.update), ("draw", &module.draw)] {
                if samples.mean() > NEGLIGIBLE {
                    line(&mut out, &format!("{} {kind}", module.name), samples)?;
                }
            }
        }
        writeln!(
            out,
            "per frame: {:.0} quads, {:.0} draw calls, {:.2} composed images, {:.2} texts, {:.2} atlas changes",
            self.quads.median(),
            self.draw_calls.median(),
            per_frame(last.composed, self.first.composed),
            per_frame(last.texts, self.first.texts),
            per_frame(last.atlas, self.first.atlas)
        )?;
        memory(&mut out, engine, renderer)?;
        Ok(out)
    }
}

fn line(out: &mut String, name: &str, samples: &Samples) -> std::fmt::Result {
    writeln!(out, "{name:<28}{:>10.1}{:>10.1}{:>10.1}", samples.median() * MICROS, samples.p99() * MICROS, samples.mean() * MICROS)
}

fn memory(out: &mut String, engine: &Engine, renderer: &Renderer) -> std::fmt::Result {
    let state = &engine.state;
    let atlas = &renderer.atlas;
    let mib = |bytes: u64| bytes as f64 / MIB;
    let pages = atlas.page_count() as u64 * u64::from(atlas.page_size).pow(2) * 4;
    let (ready, asked) = state.assets.stats();
    writeln!(
        out,
        "atlas: {} pages, {:.1} of {:.1} MiB used ({:.0}%), {:.1} MiB resident",
        atlas.page_count(),
        mib(atlas.used_bytes()),
        mib(pages),
        atlas.used_bytes() as f64 / pages.max(1) as f64 * 100.0,
        mib(atlas.resident_bytes())
    )?;
    writeln!(
        out,
        "caches: {ready}/{asked} bundles, {} composed images in {:.1} MiB, texts {:.1} MiB, hit masks {:.1} MiB; process {:.0} MiB",
        state.compositions.len(),
        mib(state.compositions.resident_bytes()),
        mib(state.text.resident_bytes() as u64),
        mib(state.assets.masks.as_ref().map_or(0, |m| m.resident_bytes()) as u64),
        mib(Meter::default().sample().map_or(0, |usage| usage.memory))
    )
}
