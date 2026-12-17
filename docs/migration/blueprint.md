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
| mouse picking (sprites, alpha) | client::engine::pick | done |
| game/avatar (structure, geometry, image cache) | avatar::* | partial: postures, gestures, dances, hand items; no effects |
| game/room/object/logic (MovingObjectLogic) | client::game_avatar::motion | done |
| game/freeflowchat | client::game_chat | partial: bubbles, faces; no history, no flow scrolling |
| core/window (layouts, skins, element descriptions, window layouts, text styles, dynamic styles) | ui::* | partial: window layout expansion, surfaces, clipping, box sizers, item lists, scroll viewports, drop lists, text focus and caret, word wrap, autosize, drag handles |
| game/ui widgets (chat input, infostand, context menus, room tools) | client::client_hud, game_infostand, game_avatar_menu, game_room_tools | partial: chat input, furni infostand, avatar menus, room tools |
| game/toolbar | client::client_toolbar, game_purse | partial: bottom bar, me icon, purse; no me menu, settings, seasonal rows |
| game/friendbar | client::game_friend_bar | partial: online friend tabs, paging, collapse; no selection controls, notifications |
| game/navigator (new navigator) | client::game_navigator, proto::messages::navigator | partial: window, tabs, filter drop list, search, result blocks (rows), collapse, show more, room entry, room info popup; no tiles, quick links, saved searches, preferences |
| game/catalog | client::game_catalog, client::room_preview, proto::messages::catalog | partial: tabbed window, navigation tree, default_3x3 page with grid, product view with room previewer and rotation, price badge, purchase confirmation, alerts; no search, gifts, other layouts, quantity spinner |
| window manager alerts (AlertDialog, ConfirmDialog) | client::client_alert | done for alert and confirm |
| game/inventory | client::game_inventory | partial: furni tab, badges tab (wear, rarity, achievements); no pets, bots, filters, unseen reset |
| friendlist, messenger, groups, quest, help, moderation, sound | | missing |
| game/roomevents (wired) | | missing |
| room zoom, camera follow | client::game_room | partial: pan, integer zoom |

## 3. Roadmap

Phase A, verification base
- [x] A/B parity harness (`tools/parity`): legacy classes run in Node; plane parser golden passes on 6 maps, 337 planes
- [ ] goldens for furni sprite lists and avatar part placement
- [x] split files over 400 lines

Phase B, room interaction parity
- [x] room zoom (mouse wheel, `:zoom`, integer steps, picking aware)
- [x] sprite picking with 1-bit alpha masks per atlas page
- [x] own avatar context menu (modes, VIP gating) and furni infostand with preview and actions
- [x] context menu for other users and bots
- [ ] context menu for pets
- [x] data-driven actions: sit, lay, wave, blow, laugh, respect, idle, sign, talk, sleep
- [x] dances, carry and use items
- [ ] effects (effect libraries)
- [x] demo hotel: A* with collisions, chairs, beds, gestures, furni use, move, rotate, pick up

Phase C, interface
- [x] window manager events: hover, focus, input caret, scroll, drag
- [ ] window manager: press states, tooltips, text selection
- [x] toolbar (room set)
- [x] bottom bar with me icon, friend bar, purse, room tools
- [ ] me menu, room info popup, settings dropdown, group and event panels
- [x] navigator (rows mode, search, room info)
- [ ] navigator tiles, quick links, saved searches
- [x] inventory furni tab: grouping, icons, preview, floor and wall placement
- [x] me menu
- [x] room controls: left drag pan, shift rotate, ctrl pick up, alt move, double click use, drag to rotate the own avatar, look at users, system cursors
- [x] catalog: index, tabs, tree, default 3x3 pages, room previewer, purchases, alerts
- [x] catalog: search, front page, vouchers, purchase flight to the toolbar
- [ ] catalog: gifts, other layouts, multiple purchase
- [x] inventory badges
- [ ] inventory pets, bots

Phase D, the rest of the hotel
- [ ] friends, messenger, groups, achievements, quests, help, moderation, sound, wired

## 4. Verification

- `cargo test --workspace`, `cargo clippy --workspace --all-targets` with 0 warnings, before every commit.
- Golden parity tests under `tests/golden/`: inputs fed to the original JS in Node and to Rust, outputs compared exactly
  (integers) or within 1e-9 (floats).
- Visual checks with `--demo --snapshot`.
- Benchmarks: frame time and resident memory of the windowed demo, recorded in `docs/migration/benchmarks.md`.
