<p align="center"><img src="docs/assets/banner.png" alt="Rustbbo"></p>

<p align="center">
  <img src="https://img.shields.io/badge/port-100.0%25-blue" alt="Port progress 100.0%">
  <img src="https://img.shields.io/badge/protocol-1195%2F1195-blue" alt="Protocol 1195 of 1195 messages">
  <img src="https://img.shields.io/badge/interfaces-562%2F562-blue" alt="Interfaces 562 of 562 layouts">
  <img src="https://img.shields.io/badge/license-MIT-green" alt="MIT license">
</p>

# Rustbbo

Native port of the Habbo client, in Rust with a wgpu renderer. It talks to the real hotels with your own login
ticket and reads all game data and assets at runtime from the hotel and its CDN; its windows, controls and skins are HTML + CSS
components converted one to one from the original client's layouts.

## Run

```sh
cargo run --release -p client -- --ticket <sso ticket>        # play on your hotel (prefix hhbr./hhtr./… picks the hotel)
cargo run --release -p client -- --demo                       # offline demo hotel on localhost, real assets
cargo run --release -p client -- --demo --snapshot room.png   # headless: render a few seconds into a PNG
```

| Option | Meaning |
|---|---|
| `--ticket`, `OC_TICKET` | SSO ticket from the Habbo site: the V4 login ticket (`hhXX.<uuid>-<id>.V4`, any `.suffix` after it is dropped) or the web V2 one (`hhXX-…/….V2`, from `/api/client/clientv2url`); both are sent as is and the prefix picks the hotel; without it (and without `--demo`) the client opens its login screen to paste one |
| `--hotel com,de,com.br,...` | hotel when the ticket has no prefix |
| `--fingerprint`, `OC_FINGERPRINT` | browser fingerprint (`x-habbo-fingerprint`) the ticket was issued for |
| `--var key=value` | override an external variable (repeatable), e.g. `custom.chat.styles.enabled=true` |
| `--gamedata <url>` | site serving `/gamedata/hashes2` (default the hotel's own website) |
| `--client-assets <url>` | client bundles: a classic-js release `…/generated` URL on the Habbo CDN (default the current release) or a local unpacked folder |
| `--deeplink "habbo://hab?server=hhes&token=…"` | log in with a login link of the website; with the button `Use as default client` of the login screen the system opens those links with this client, and gives them back to the program that had them when you stop using it |
| `--folder <path>` | work in that folder (used by the links) |
| `--demo` | start a local hotel that speaks the real protocol |
| `--login` | open the login screen even in `--demo` (any well-formed invented ticket enters the demo hotel) |
| `--snapshot <png> [--seconds n] [--size w,h] [--scale percent] [--walk x,y] [--say text]` | render headless, as in a system with that scale |
| `--open <icon> [--click x,y] [--press x,y] [--move x,y] [--release x,y] [--type text]` | snapshot script: open a toolbar window, then click, drag and type in order |
| `--no-cache`, `OC_CACHE` | disable or move the disk cache (default `./cache`) |
| `--stats` | show the fps, quad and atlas line at the top |

The browser version is built and served with `python tools/web.py build` and `python tools/web.py serve`; it needs the address of a
gamedata copy other sites may read (`--gamedata`, or `?gamedata=` in the page).

In the window: left click walks, left drag pans the room (15 px threshold), the wheel zooms the room, type and Enter to chat, Ctrl +/− changes the
interface zoom, F11 or `:fs` toggles fullscreen. On furniture: double click uses it, Shift + click rotates, Ctrl + click picks it
up, Alt + press starts moving it (it follows the cursor until the next click), Escape cancels moving or placing.

## Layout

| Crate | Role |
|---|---|
| `crates/proto` | wire format, protocol files, RSA/DH/RC4, sans-IO handshake session, typed message parsers |
| `crates/assets` | `.hab` bundles, sprite libraries, furni visualization data, gamedata, fetch pool, disk and LRU caches |
| `crates/room` | room geometry, plane parser, plane materials, furni visualizer, wall placement, picking |
| `crates/avatar` | figure data, figure map, animations, avatar composition |
| `crates/ui` | window layouts, element descriptions and bitmap skins |
| `crates/markup` | HTML and CSS views, themes and skins built into the window tree |
| `crates/render` | wgpu instanced quad renderer with atlas pages |
| `crates/core` (`framework`) | typed module system |
| `crates/platform` | what differs between the desktop and the browser: HTTP, cache, files, tasks, clock |
| `crates/web` | the browser page |
| `crates/client` | the `rustbbo` executable, engine and feature modules |

The protocol files in `crates/proto/protocols` are extracted from the official client bundles by the Rust tool in
`tools/protocol`; see `tools/protocol/README.md` for the scheduled refresh, matching and manual overrides.

Features are modules under `crates/client/src/modules/<prefix>_<name>/`, each with a manifest (dependencies,
load-later, autoload priority, packets, draw layer). They share a typed `State`, an `Event` enum and the outbox.
Their windows are single-file HTML and CSS components in each module's `views/` folder; `docs/views.md` explains how
they are written.

## Memory

- One instanced pipeline draws the whole frame; a room is a handful of draw calls.
- Every image lives in a shared atlas page; furni and figure assets are sub-rectangles of their uploaded sheet, CPU
  pixels are dropped right after upload, and idle libraries are evicted when the atlas passes its budget.
- Parsing is zero-copy where possible, buffers are reused frame to frame, and caches are bounded by bytes.
- Avatars are drawn part by part on the GPU instead of being composited into per-avatar images.

## Status

| Port progress | Done | Total | % |
|---|---|---|---|
| protocol (incoming and outgoing messages handled) | 1195 | 1195 | 100.0 |
| interfaces (window layouts of the original client) | 562 | 562 | 100.0 |
| both together | 1757 | 1757 | 100.0 |

The messages are those of release 147, the one of the official hotels. It has 94 more messages and 85 more windows that its own
client never uses: they are listed with the reason ([messages](docs/migration/dead-messages.md),
[windows](docs/migration/dead-windows.md)) and do not count. 100 % means that every one is there, not that every detail is finished.

Recompute with `python tools/progress.py` and update this table and the badges above; details per bundle in
`docs/migration/blueprint.md`.

Working: login handshake and encryption, room entry, floors and walls with their materials, stairs, floor and wall
furniture with animation, avatars with walking, chat with the original bubble skins, the original chat input window,
pixel-exact text, integer zoom, tile picking and walking, sitting, lying, gestures, dances, hand items, the avatar and
furni menus, the in-room HUD (bottom bar with the me icon, friend bar, purse, room tools), the navigator, the
furni inventory with placement, group furni colors and badges, the catalogue (front page, navigation tree, search, room previewer, purchases, gifts, trophies),
the marketplace (public, own and private offers, selling from the inventory), trading, friends and messenger,
sound and trax, alerts and the disconnection alert, the offline demo hotel.

Not yet: landscapes and window masks, effects, the remaining windows (see the roadmap in `docs/migration/blueprint.md`).

## Plugins

The client has a shop of plugins: small programs of other players that add something to it or change it. Each one runs isolated,
says who made it and asks for permission for what it does.

They are written in Rust. This one stops you from walking with a key:

```rust
use plugins::prelude::*;

#[plugin]
struct Statue {
    is_on: bool,
}

#[events]
impl Events for Statue {
    fn walk(&mut self, step: &mut Walk) {
        if self.is_on {
            step.cancel();
        }
    }
}

#[actions]
impl Statue {
    /// Stops walking, or walks again.
    #[key(Key::F6)]
    fn toggle(&mut self) {
        self.is_on = !self.is_on;
    }
}
```

`cargo plugin new` and `cargo plugin dev` open it in a demo room in a minute. [The guide](docs/plugins.md) has the rest.

## License

MIT, see [LICENSE](LICENSE).
