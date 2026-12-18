# Rustbbo

Native Rust + wgpu port from HTML5 client. The original JS client lives in `reference/html5` (gitignored). Specs extracted from it are in `docs/specs/`.

## Standing rules

Everything the user asks for once becomes a rule here; never make them repeat it. When the user gives a new instruction that applies beyond the current task, add it to this list in the same turn.

1. No comments in code. Only a comment that is truly critical (a non-obvious invariant or a workaround that would otherwise be undone) is allowed. No doc comments that explain the obvious.
2. Good software engineering: clear module boundaries, small types with one responsibility, design patterns where they fit (sans-IO protocol state machines, registries, builders, services), tests for logic.
3. Commits: exactly one English ASCII title line in conventional form, e.g. `feat(room): …`, `fix(net): …`, `refactor(core): …`. No body. No AI attribution or Co-Authored-By lines. Commit at each working milestone. Merge commits too: never keep git's default `Merge branch …` title; every merge, including an agent merging master into its worktree branch, gets a conventional title (`chore(<area>): sync … with master`, `feat(<area>): merge …`), so agents always merge with `git merge master -m "…"`. A commit lands in its final form: while unpushed, a later change that revises or fixes it (a value retuned, a follow-up fix, its blueprint note) is folded into it with a fixup instead of stacking `fix(…)`/`feat(…)` commits that rework it; pushed history is never rewritten without asking.
4. Bump versions only when asked.
5. Use memory well: bounded caches by bytes, atlas-packed GPU textures, free CPU pixels after upload, zero-copy parsing, reused buffers, no unbounded growth.
6. Features are modules: every feature is a self-contained folder named `<prefix>_<name>` (`client_` for the shell, `game_` for gameplay) with a manifest (name, description, dependencies, load-later, autoload and priority), load and unload hooks, its logic split into small files by concern and its UI layouts beside it; no feature reaches into another, they talk through shared state and events. Here it is compact and typed:
   - engine pieces are crates in `crates/`: `proto`, `assets`, `room`, `render`, `core` (package `framework`, since `core` is Rust's own crate), `client`;
   - each feature is a folder `crates/client/src/modules/<prefix>_<name>/` (`client_`, `game_`, …) with a `ModuleDef` whose `MANIFEST` declares name, dependencies, load-later, autoload priority, packets and draw layer;
   - related features share one domain folder with a sub-folder per feature (`game_room/{color,event,settings,tools}`, `game_chat/{history,typing}`, `game_wired/{effects,environment,menu,variable_fx}`, `game_furni/{context_menu,label,wall_items,stickies}`, `client_toolbar/{me_menu,prog_menu}`, `game_avatar/{editor,menu,effects}`, `game_group/{info,manage,badge_leaderboard}`, `game_friend/{bar,list}`), never sibling folders like `game_room_color`; the domain's base feature, when there is one, lives in the domain folder itself (`game_room`, `game_chat`, `game_wired`); each sub-folder keeps its own `ModuleDef`, its manifest name joins the path (`game_room_color`), and no file is named like its own folder;
   - registering a module is one line in `crates/client/src/modules/mod.rs`;
   - modules share state only through the host's typed `State` struct, its `Event` enum and the outbox.
7. Strong, explicit types everywhere. No `dyn Any`, type maps or downcasting to pass data around: shared state is a typed struct with named fields, events are enums, messages are typed structs. Generics and traits over type erasure.
8. Pixel art must be razor sharp: nearest sampling, every sprite, glyph and camera position snapped to whole pixels, zoom only by integer factors, no filtering or fractional scaling. Chat bubble faces follow the reference exactly (large head halved, 25x25 crop); previews the reference shrinks by 0.5 (such as the wired inspector's) are drawn at full size instead. Room zoom level 0 follows the reference: the 0.5 canvas reduced by 2x2 averaging. Fonts, HUD, windows and chat bubbles follow the original client's design 1:1, built from its own skins, layouts and fonts rather than lookalikes. Text everywhere (windows, HUD, bubbles, notifications, tooltips) is as sharp as the friend list: one shared text path, faces, sizes and antialiasing taken from the reference text styles, never ad hoc styles.
9. The project name (Rustbbo) appears only where the product is named: the binary, the window title, the README. Never in crate, folder, module, type or variable names; use plain descriptive names.
10. The user writes in Spanish; reply in Spanish.
11. Never use the "Habbo" brand in names: no `Habbo…` identifiers, types, modules or message names. Protocol names drop it when normalized (`HabboUserBadgesMessageEvent` → `UserBadges`, `GetHabboGroupBadges` → `GetGroupBadges`). Only external data keeps it, such as asset file names fetched at runtime.
12. Never test against the live hotel and never put real data (user names, mottos, ids, tickets, cookies, room names, captured traffic) in code, tests, docs or commits. Work from the reference sources and the demo hotel; tests use invented values. Nothing is ever tested in production, by the main session or any agent: no logging in with tickets or cookies, no calls to the hotel's APIs or game servers; verification runs only with `--demo`, which like the real client reads the hotel's public gamedata and CDN bundles.
13. This is a port: no heuristics, guesses or invented behaviour, constants or offsets. Every behaviour, value and layout comes from the reference (its sources, assets and layouts); when the reference does not cover something, stop and say so instead of making it up.
14. Keep `docs/migration/blueprint.md` current: update its census, progress (`python tools/progress.py`: protocol coverage and interfaces, the reference window layouts already ported, overall and per bundle), mapping and roadmap with every milestone or merge, never let it lag behind the code. The README's Status table and the progress badges under its banner (shields.io: port %, protocol, interfaces) carry the same numbers and are updated together with it.
15. The port is 1:1 with the original in behaviour, layout and look, but not in its internals: performance and the architecture around it must beat the original (no per-frame allocations, cached and batched drawing, work only on change, data structures chosen for speed), as long as what the user sees and the server receives stays identical.
16. Before starting a large batch of work, ask the user whether it should run with agents or only in the main session. With agents: at most 4 at a time, each in its own worktree on one area with no file overlap; the main session orchestrates, reviews, merges, runs the checks and keeps the blueprint current.
17. When the user explicitly asks for a look or behaviour the reference does not have, that request is the approval: implement it as a deliberate deviation, record it in the blueprint's approved deviations line, and never make the user ask twice. Rule 13 still applies to everything the user has not asked for.
18. Windows of our own (not ported from a reference layout) are written as views: an `.html` and a `.css` beside the module, declared in its `Manifest` with `.views(&[View { … }])` and created through `state.views.window(name, …)`; never as new XML. Shared components live in `crates/client/src/views/components.html`; themes in `crates/client/src/views/themes/` (`illumina` by default, `classic` for windows that keep the reference's original style), picked per view with `theme="…"` on its root.

## Layout

- `crates/proto`: wire codec, protocol files, crypto, handshake session, message parsers.
- `crates/assets`: `.hab` bundles, gamedata, HTTP + disk cache, byte-budgeted LRU.
- `crates/room`: room geometry, planes, materials, furni visualization, wall placement (no GPU).
- `crates/avatar`: figure data and map, animations, avatar composition.
- `crates/ui`: window layouts, element descriptions, bitmap skins.
- `crates/text`: Flash/AIR 51 native text from the `*_air51` font bundles: layout, metrics and the retained advanced/normal rasterizers, byte-exact against the legacy renderer (`tools/parity/text.mjs`).
- `crates/sound`: MP3 decoding, audio output with a headless fallback, pitched samples and the trax engine (song data, sample packing, sequencing, mixing).
- `crates/render`: wgpu instanced quad renderer with atlas pages.
- `crates/markup`: our own windows as HTML + CSS views (strict subset: flexbox via Taffy, integer `px`, `ui-*` tags from the theme's element descriptions, `<template>`/`<slot>` components, `:root` variables) built into the same `ui::Node` tree as the reference layouts.
- `crates/core` (package `framework`): module system (`Host`, `Manifest`, `Module`, `Modules`, `Ctx`).
- `crates/client`: the `rustbbo` executable, engine and modules.

Verify visual work with `cargo run -p client -- --demo --snapshot <png>` and look at the image: the dev profile builds incrementally in seconds (dependencies stay optimized), so iterate there; build `--release` only for releases or when the user wants to run it.

## Checks

`cargo test --workspace` must pass before every commit. `cargo clippy --workspace` should stay clean.
