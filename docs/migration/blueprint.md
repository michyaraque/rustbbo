# Migration blueprint

Method: google/skills `migrate-to-rust`, adapted to this project's rules (no comments, typed modules, no project name in code).
Kept from the skill: census, legacy-to-Rust mapping, phased checklist, `#![forbid(unsafe_code)]`, 0 clippy warnings, files at or
under 400 lines (hard limit 600), A/B differential parity against the original JS run in Node, benchmarks of time and memory.
Dropped: rustdoc prose and narrative reports (conflict with the no-comments rule).

## 1. Census

| | Legacy JS (`reference/html5/src/code`) | Rust (`crates/`) |
|---|---|---|
| files | 6254 | 344 |
| non-blank lines | 444 583 (57 679 of them PixiJS, replaced by wgpu) | 59 576 |
| largest file | | 844 lines; 5 files over the 600 hard limit, see phase E |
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
| game/communication/messages (2221 files) | proto::messages | partial: room entry (full GetGuestRoomResult, ObjectRemove), objects, items, units, chat, catalog, badges, achievements, quests, groups, pets and bots, messenger, sound, wired, user actions (moderation, rights, respect, ignore, relationships, profile, motto, trading request), furniture aliases, pet figure update and experience, trading (open, open failed, item list, accept, close, confirmation, completed, not allowed; add/remove items, accept, unaccept, confirm, decline, close), preferences (full AccountPreferences, chat/wired/sound composers), room settings (data, save, rights, bans, flat categories, entry info) |
| core/assets, other/runtime/assets (.hab, AssetLibrary) | assets::hab, assets::library | done |
| game/session/furniture (furnidata) | assets::gamedata | done |
| html5/cache.js | assets::cache, assets::fetch | done |
| room/utils/RoomGeometry | room::geometry | done |
| game/room/object/RoomPlaneParser, RoomWallData | room::planes | done, golden parity |
| room visualization planes, PlaneRasterizer, materials | room::materials, client::game_room::planes | partial: first cell only, no landscapes, door mask only |
| furniture visualizations (static, animated) | room::furni, room::animation, room::pet | partial: gift wrapping, pets (AnimatedPetVisualization: posture and gesture animation states, palettes, head turning, custom parts, saddle and riding, head only); no posters, special types, pet experience bubble |
| LegacyWallGeometry | room::scene::WallSpot | done |
| room/renderer (sprite canvas, sorting, filters) | client::view::Painter, render::Filter | done: per-quad filter chains (color matrix, inner glow) byte-exact with the reference |
| mouse picking (planes) | room::scene::tile_at | done |
| mouse picking (sprites, alpha) | client::engine::pick | done |
| game/avatar (structure, geometry, image cache) | avatar::* | partial: postures, gestures, dances, hand items; no effects |
| game/room/object/logic (MovingObjectLogic) | client::game_avatar::motion | done |
| game/freeflowchat | client::game_chat, client::game_chat_history, client::client_hud::styles | partial: bubbles, faces, markup, bubble style selector, bubble click selects the user, bubble width preference, history tray (buffer, room change entries, scroll view with springback, smooth wheel and scrollbar, tray animation); no flow scrolling, no font size scaling, no history ignore button |
| core/window (layouts, skins, element descriptions, window layouts, text styles, dynamic styles) | ui::* | partial: window layout expansion, skins per layout and state, surfaces, clipping, box sizers, item lists, scroll viewports, scrollbars (binding, buttons, paging, lift drag), drop menus, buttons fitted to captions, BitmapDataRenderer placement, text focus and caret, word wrap, autosize, drag handles, window stacking (4 window contexts, activation on press and on show), reference press routing (deepest input processor, disabled pass-through, route to parent, drag trigger/target), press states, tooltips (tool_tip_caption, delay, pointer offset, tooltip skin), text field background and border, password mask; no horizontal scrollbars, html text, alpha hit-testing, active-state skins, dynamic tooltips |
| game/ui widgets (chat input, infostand, context menus, room tools) | client::client_hud, game_infostand, game_avatar_menu, game_room_tools | partial: chat input with whisper/shout/speak modes, furni infostand (InfoStandFurniView update, owner row, button rules, desktop layout placement), user infostand (InfoStandUserView: figure, motto editing, worn and group badges, relationships, score, hand item), avatar menus (own menu, other-user AvatarMenuView with every mode and action, ContextInfoView anchoring), room tools (zoom, visit history with back/forward and history list, room link window); no pet and bot infostands, bot name bubble, badge details popup, rarity and limited plaques, purchase buttons |
| game/toolbar | client::client_toolbar, client_me_menu, client_prog_menu, game_purse, client::extensions | partial: bottom bar, me icon, me menu, progression menu, purse (logout exits the client as the reference reboot, duckets and diamonds pages), shared wallet balance, settings dropdown (SettingsExtension) with sound, chat and other settings views, extension stack; no help, seasonal rows, connected accounts, word filter |
| game/friendbar | client::game_friend_bar, game_hotel_view | partial: friend tabs with follow, profile, chat and find friends, messenger indicator, hotel view backgrounds; no landing view widgets, notifications |
| game/navigator (new navigator) | client::game_navigator, proto::messages::navigator | partial: window, tabs, filter drop list, search, result blocks (rows), collapse, show more, room entry, room info popup, in-room room info (RoomInfoViewCtrl) and room settings (RoomSettingsCtrl: basic, access, rights, HC and chat, moderation and bans, delete) in client::game_room_settings; no tiles, quick links, saved searches, preferences, guild info in room info, room filter |
| game/catalog | client::game_catalog, client::room_preview, proto::messages::catalog | partial: tabs, tree, front page, default_3x3, info pages, single_bundle, trophies, room previewer, price badge, search, vouchers, multiple purchase with bundle discounts, gifts with wrapping; no spaces_new, pets, club, marketplace, recycler, guild purchase layouts |
| window manager alerts (AlertDialog, ConfirmDialog) | client::client_alert | done for alert, confirm (with an OK action) and simple alert (SimpleAlertDialog without illustration and link) |
| game/inventory | client::game_inventory | partial: furni tab with filters and sorting, pets and bots tabs, badges tab, NFT filters, trading (TradingModel state machine, TradingView sub view with offer grids, locks, countdown, accept/confirm/decline, minimized view, non-trading tabs disabled, offer button and count); no holiday, rarity overlay, unseen reset, trade item popup, name scam warning, silver fee and NFT trades |
| game/friendlist | client::game_friend_list, proto::messages::messenger | partial: tabs, categories, requests, search, invites; no relationship picker, friend online notifications |
| game/messenger | client::game_messenger | partial: conversations, history, console messages, invites; no habbicons, group chats, report |
| game/groups | client::game_groups, proto::messages::groups | partial: badge composition, info window, room group panel, members; no guild creation and management, extended profile |
| game/quest (achievements) | client::game_achievements | partial: categories, list, details, progress; no resolutions, level-up notification bubble |
| game/quest (quests) | client::game_quests | partial: list, details, tracker, completed dialog; no daily tasks, seasonal calendar, reward track |
| game/sound | sound::*, client::game_sound | partial: sound manager, furni samples, trax engine, jukebox and sound machine; sound settings window; no playlist UI |
| game/roomevents (wired) | client::game_wired, proto::messages::wired | partial: configuration window, frame menu (copy, paste, paste into, clear picks, reset, save, close), furni highlighter (reference filter chains in render::Filter), field based presets (radio grids with icons, checks, sliders, text), 74 trigger/action/condition/addon/selector types; no variables, advanced sections, dropdown/number/message editor/floor editor presets, wired menu, toasts |
| help, moderation, notifications, campaign, nux | | missing |
| room zoom, camera follow | client::game_room | partial: pan, reference zoom levels 0 to 5, normal zoom on entry; no small avatars at level 0 |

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
- [x] window manager: press states, tooltips
- [ ] window manager: text selection
- [x] toolbar (room set)
- [x] bottom bar with me icon, friend bar, purse, room tools
- [ ] group and event panels
- [x] navigator (rows mode, search, room info)
- [ ] navigator tiles, quick links, saved searches
- [x] inventory furni tab: grouping, icons, preview, floor and wall placement
- [x] me menu
- [x] room controls: left drag pan, shift rotate, ctrl pick up, alt move, double click use, drag to rotate the own avatar, look at users, system cursors
- [x] catalog: index, tabs, tree, default 3x3 pages, room previewer, purchases, alerts
- [x] catalog: search, front page, vouchers, purchase flight to the toolbar
- [x] catalog: gifts, info and bundle layouts, trophies, multiple purchase
- [ ] catalog: spaces_new, pets, club, marketplace, recycler layouts
- [x] inventory badges
- [x] inventory filters, pets, bots
- [x] pet visualization for inventory images
- [x] hotel view backgrounds
- [x] scrollbars

Phase D, the rest of the hotel
- [x] friend list and messenger (core)
- [x] groups: info, badges, members, room panel
- [ ] groups: creation and management, badge editor
- [x] achievements window, progression menu, quests
- [x] sound manager and trax
- [x] wired configuration window (core element types)
- [ ] notifications, help, moderation

Phase E, consolidation
- [ ] split the files over 600 lines: game_groups, game_inventory, game_friend_list (mod, view), content
- [ ] LARGE_TO_SMALL avatars for zoom level 0

Phase F, reported on the live hotel (2026-12-17)
- [x] entering the own room: furni vanish right after the room loads (RoomReady only resets on a new room id, scene disposed on session start, Objects/Items add instead of replace, room info forwards only when not entering, delayed ObjectRemove)
- [x] wired window: header and frame drawn wrong at the top (compare with `wired_style_illumina.xml` and `FramePreset`)
- [x] wired window: frame menu button does not open (`FramePreset.createMenuPreset`)
- [x] wired: selected furni are not highlighted (`RoomObjectHighLighter` shader)
- [ ] wired: element types still without presets (need dropdown, number input, option extras, checkbox grids, message editor, floor editor, variables, chests): see the wired row
- [ ] chests cannot be opened: furni chest window as in the reference (stored item grid with counts, preview with amount and withdraw, lock and auto-lock options, capacity field and max capacity with upgrade, withdraw all, start deposit, logs, notification and settings buttons, stored-stats header)
- [x] chat history window
- [x] room settings window
- [x] avatar and game settings (settings dropdown, sound and chat preferences)
- [ ] floor plan editor
- [ ] camera
- [ ] user profiles (extended profile)
- [ ] report user (help and moderation)
- [ ] public rooms (cafeteria and others): background image and room ads do not load
- [ ] screen flickers now and then
- [x] user context menu: almost no action works (trade, report and replenish respect wait for their windows)
- [x] user context menu is placed far above the avatar instead of over its head (check the anchor against the reference context menu positioning)
- [x] trading
- [x] pets get stuck while loading in rooms: pets now drawn (pet content from pet.configuration and pet.dynamic.download.*, palettes, AnimatedPetVisualization, PetLogic)
- [x] furniture aliases: handle FurnitureAliases and use the alias in furni download names (RoomContentLoader.getRoomObjectAlias)
- [x] dragging a scrollbar lift drags the whole window (the window drag handle wins over the scrollbar)
- [x] room tools: previous, next and room history navigation buttons do nothing
- [x] room tools: link to this room (no clipboard copy yet)
- [ ] option to hide invisible furni
- [ ] area hiding furni: do not render what is inside the hidden area (`areaHideData` from the floor heightmap)
- [ ] chat bubbles: each bubble style carries its own icon (notification and bot styles), not always the user face (`free-flow-chat-com` style assets)
- [ ] purse buttons: help (help not ported); settings done; logout done as the reference reboot (exits the client)
- [ ] wired visual results: animations, effects, object motions and tweens triggered by wired (movement, slides, state changes, avatar effects)
- [ ] room colouring furni: background toner (room background colour) and dimmer / mood light (room colour and brightness), plus other special room visualizations
- [ ] counter and timer furni (game timers, stopwatches): render their time digits correctly from the object state
- [ ] pet experience bubble (room-object-visualization-lib pet_experience_bubble_png, Volter text)
- [ ] avatar riding posture on pets
- [ ] move animated furniture onto room::animation (random frames, directional offsets)
- [ ] avatar clothing: some outfits miss a part or draw parts in the wrong order (check part sets, hidden layers and draw order against the reference avatar composer)
- [x] window stacking: clicking a window brings it above the others (window manager z-order and activation)
- [ ] habbicons / chat stickers ("stickermoji"): picker and rendering in chat and messenger (`game/habbicons`, `game/messenger/habbicons`)
- [ ] avatar editor and wardrobe (`avatar-editor-com`)
- [ ] NFT collectibles window (collector view, `collectible_view` and related)
- [ ] group management: the Manage buttons open nothing (GuildManagementWindowCtrl, badge editor, colours, settings; see phase D)
- [ ] group forums (forum list, threads, posts, moderation)
- [ ] navigator results as in the reference: per category view mode toggle (list / thumbnails), room thumbnail tiles with user count and info button, alternating highlighted rows, active scrollbar
- [ ] change name (avatar name change flow and window)
- [ ] wired label furni: dark speech-like label bubble with its text over the furni (`FurnitureLabelData`, label settings)
- [ ] wired variable leaderboards: in-room leaderboard overlay (title, description, ranked rows with avatar heads, paging, drag to place on a tile with offset) and its variable addon configuration (columns, order, page size, multi-variable mode, filter, location) (`roomevents/variable_leaderboard`)
- [ ] wired variables in general: variable addons, pickers, value-or-variable inputs and the variables synchronizer (`WiredVariablesSynchronizer`)
- [ ] progression menu: leaderboards (badge and competition leaderboards)
- [ ] progression menu: introduction and the reward track / battle pass (`game/quest/rewardtrack`)
- [x] user infostand (InfoStandUserView), opened by clicking an avatar or a user name in a chat bubble
- [x] replenish respect (confirm dialog with a callback and the ducket balance)
- [ ] text ignores node blend in some windows (disabled sections and blended captions, e.g. trading help text 0.6, disabled inventory tabs)
- [ ] Popups context only reorders within its own slots: drop lists hide under activated Desktop windows drawn later (navigator filter dropdown invisible)
- [ ] text is not clipped to its box as Flash does (room settings guild disclaimer overflows)
- [ ] chat line-by-line mode and scroll speed preferences have no effect (no flow scrolling)
- [ ] bot and pet context views (name bubble with fade) and bot/pet infostands
- [ ] blocked users (BlockedUsersManager) in the avatar menu and infostand
- [ ] infostand badge details popup, rarity glow and group badge click

## 4. Verification

- `cargo test --workspace`, `cargo clippy --workspace --all-targets` with 0 warnings, before every commit.
- Golden parity tests under `tests/golden/`: inputs fed to the original JS in Node and to Rust, outputs compared exactly
  (integers) or within 1e-9 (floats).
- Visual checks with `--demo --snapshot`.
- Benchmarks: frame time and resident memory of the windowed demo, recorded in `docs/migration/benchmarks.md`.
