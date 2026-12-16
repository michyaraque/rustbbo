# Migration blueprint

Method: google/skills `migrate-to-rust`, adapted to this project's rules (no comments, typed modules, no project name in code).
Kept from the skill: census, legacy-to-Rust mapping, phased checklist, `#![forbid(unsafe_code)]`, 0 clippy warnings, files at or
under 400 lines (hard limit 600), A/B differential parity against the original JS run in Node, benchmarks of time and memory.
Dropped: rustdoc prose and narrative reports (conflict with the no-comments rule).

## 1. Census

| | Legacy JS (`reference/html5/src/code`) | Rust (`crates/`) |
|---|---|---|
| files | 6254 | 73 |
| non-blank lines | 444 583 (57 679 of them PixiJS, replaced by wgpu) | 9 757 |
| largest file | | under 400 lines |
| unsafe | n/a | forbidden in every crate |

Largest legacy areas by lines: communication 49k, roomevents (wired) 43k, ui widgets 42k, room 40k, catalog 31k,
window manager 20k, inventory 14k, friendbar 13k, avatar 12k, navigator 12k.

## 2. Mapping and status

Status: done, partial, missing.

| Legacy | Rust | Status |
|---|---|---|
| core/communication (wire, Eva format, SocketConnection) | proto::wire, client::engine::net | done |
| game/communication/encryption, demo/IncomingMessages (handshake) | proto::crypto, proto::session | done |
| html5/protocol.js, HabboMessages | proto::protocol | done (words/wordsFor not applied) |
| game/communication/messages (2221 files) | proto::messages | partial: room entry, objects, items, units, chat |
| core/assets, other/runtime/assets (.hab, AssetLibrary) | assets::hab, assets::library | done |
| game/session/furniture (furnidata) | assets::gamedata | done |
| html5/cache.js | assets::cache, assets::fetch | done |
| room/utils/RoomGeometry | room::geometry | done |
| game/room/object/RoomPlaneParser, RoomWallData | room::planes | done, golden parity |
| room visualization planes, PlaneRasterizer, materials | room::materials, client::game_room::planes | partial: first cell only, no landscapes, door mask only |
| furniture visualizations (static, animated) | room::furni | partial: no pets, posters, special types |
| LegacyWallGeometry | room::scene::WallSpot | done |
| room/renderer (sprite canvas, sorting) | client::view::Painter | done |
| mouse picking (planes) | room::scene::tile_at | done |
| mouse picking (sprites, alpha) | | missing |
| game/avatar (structure, geometry, image cache) | avatar::* | partial: std/wlk/sit/lay, no gestures, effects, dances, items |
| game/room/object/logic (MovingObjectLogic) | client::game_avatar::motion | done |
| game/freeflowchat | client::game_chat | partial: bubbles, faces; no history, no flow scrolling |
| core/window (layouts, skins, element descriptions) | ui::* | partial: containers, borders, bitmaps, text; no events, lists, buttons states |
| game/ui widgets (chat input, infostand, context menus, ...) | client::client_hud | partial: chat input only |
| game/toolbar | | missing |
| game/navigator | client::game_navigator | partial: auto entry only |
| game/catalog, inventory, friendlist, messenger, groups, quest, help, moderation, sound | | missing |
| game/roomevents (wired) | | missing |
| room zoom, camera follow | client::game_room | partial: pan, integer zoom |

## 3. Roadmap

Phase A, verification base
- [x] A/B parity harness (`tools/parity`): legacy classes run in Node; plane parser golden passes on 6 maps, 337 planes
- [ ] goldens for furni sprite lists and avatar part placement
- [x] split files over 400 lines

Phase B, room interaction parity
- [ ] room zoom (mouse wheel, integer steps, picking aware)
- [ ] sprite picking with 1-bit alpha masks kept per sheet
- [ ] avatar context menu (name, wave, dance, actions) and furni infostand with actions (use, move, rotate, pick up)
- [ ] postures and gestures: sit, lay, wave, blow, laugh, sign, dance, carry items, effects
- [ ] demo hotel: pathfinding with collisions, sitting on chairs, lying on beds, gestures, furni use

Phase C, interface
- [ ] window manager events: hover, press, focus, input caret, scroll
- [ ] toolbar, room info, purse
- [ ] navigator
- [ ] inventory, catalog

Phase D, the rest of the hotel
- [ ] friends, messenger, groups, achievements, quests, help, moderation, sound, wired

## 4. Verification

- `cargo test --workspace`, `cargo clippy --workspace --all-targets` with 0 warnings, before every commit.
- Golden parity tests under `tests/golden/`: inputs fed to the original JS in Node and to Rust, outputs compared exactly
  (integers) or within 1e-9 (floats).
- Visual checks with `--demo --snapshot`.
- Benchmarks: frame time and resident memory of the windowed demo, recorded in `docs/migration/benchmarks.md`.
