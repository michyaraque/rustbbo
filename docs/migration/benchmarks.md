# Benchmarks

Time per frame, uploads and memory of the real client on the demo hotel, without a window.

## How to run

```bash
CARGO_PROFILE_DEV_OPT_LEVEL=3 cargo run -p client --bin bench -- [--frames <count>] [--var <name=value>] [<scene>…]
```

- It always plays on the demo hotel. Without scenes it runs them all; run one scene per process to read its memory.
- Each scene loads, waits 420 frames, opens its windows, waits 420 more and measures 600 frames of 1920x1080 paced at 60 per second.
- Timers are taken inside the process: phases, `packets`, `update` and `draw` of each module, `prepare` (quads to GPU buffers) and `submit` (command encoding).
- `RUST_LOG=error,client::content=debug` also prints each step of the start.
- Medians are comparable between runs on a busy machine only when repeated: other builds can double every number of a run. Compare two builds by alternating them.

| Scene | Contents |
| --- | --- |
| `room` | the demo room, with its variable effects always moving |
| `furni` | `demo.pile=300`: 300 more furni (animated, wall items, group furni, mannequins) in a larger room |
| `avatars` | `demo.crowd=100`: 100 more avatars, walking, dancing and talking |
| `crowded` | both |
| `inventory`, `catalog`, `navigator` | the demo room with that window open (`demo.stock=8000` for the inventory) |
| `windows` | `crowded` with the three windows open |
| `wired` | three layers of furni, overlays, variable effects and the wired menu |
| `snowwar`, `hotel` | a team match, the hotel view |
| `idle` | `demo.quiet=true`: one avatar and four still furni |

## 2026-12-22, performance pass

Intel i9-13900K, GeForce RTX 4090, 32 GB, Windows 11, development profile at optimization level 3. Three other builds were running
on the machine; the two versions were alternated scene by scene. Before is master at `2f21ec88` with the bench added.

Whole frame and its parts, median in microseconds, before → after (99th percentile only for the frame):

| Scene | Frame | Frame p99 | Draw | Compose | Prepare | Submit |
| --- | --- | --- | --- | --- | --- | --- |
| room | 774 → 664 | 1679 → 1409 | 240 → 192 | 27 → 20 | 65 → 13 | 151 → 166 |
| furni | 1190 → 872 | 2340 → 1589 | 358 → 304 | 97 → 55 | 159 → 27 | 213 → 181 |
| avatars | 1347 → 1186 | 2502 → 2462 | 407 → 356 | 126 → 80 | 171 → 38 | 173 → 275 |
| crowded | 1974 → 1286 | 3634 → 2596 | 541 → 476 | 209 → 94 | 403 → 43 | 252 → 235 |
| inventory | 1536 → 982 | 2621 → 2146 | 890 → 432 | 35 → 29 | 112 → 24 | 155 → 184 |
| catalog | 1137 → 829 | 2117 → 2966 | 437 → 229 | 43 → 22 | 76 → 15 | 208 → 178 |
| navigator | 874 → 696 | 2002 → 1583 | 272 → 222 | 29 → 23 | 72 → 15 | 161 → 174 |
| windows | 3748 → 1867 | 6501 → 3522 | 2278 → 761 | 351 → 107 | 468 → 61 | 270 → 437 |
| wired | 1028 → 954 | 1896 → 2099 | 447 → 391 | 45 → 36 | 70 → 25 | 153 → 180 |
| snowwar | 311 → 306 | 845 → 758 | 45 → 41 | 8 → 7 | 8 → 3 | 33 → 38 |
| hotel | 531 → 424 | 1021 → 645 | 200 → 167 | 8 → 8 | 55 → 10 | 153 → 163 |
| idle | 253 → 206 | 661 → 497 | 142 → 96 | 13 → 12 | 9 → 9 | 0 → 0 |

The `windows` run before the pass was slowed by the other builds: an earlier, quieter run of the same build took 2555 without counting
`submit`. The first pair of `avatars` and `wired` runs was as noisy and was repeated; the table has the second pair.

Quads and draw calls that changed, and atlas pages:

| Scene | Quads | Draw calls | Atlas pages, occupancy |
| --- | --- | --- | --- |
| room | 796 | 13 → 1 | 4 to 5, 42 to 52 % |
| furni | 2126 → 1822 | 187 → 1 | 5, 43 % |
| avatars | about 3450 | 99 → 79 | 5, 42 % |
| crowded | 5165 → 3818 | 299 → 117 | 5, 44 % |
| windows | 6139 → 4734 | 305 → 117 | 5, 50 % |
| idle | 502 | 1 | 2, 38 % |

Caches after 600 frames of `windows`: texts 1.0 MiB, hit masks 2.5 MiB, composed images 0.8 MiB, atlas 96 MiB resident, process
247 → 255 MiB.

What each change gave, measured alone:

| Change | Where | Before → after (median µs) |
| --- | --- | --- |
| a window tree remembers its fingerprint until something changes it, and is not sized again once settled | friend bar, room tools, toolbar and purse | 11 to 18 → 4 to 7 each |
| the inventory, shop and navigator write to their trees only what changes | inventory window with 8 000 items | 585 → 213 |
| sprites outside the screen are left out, sprites sort by an integer key, hits are searched instead of sorted | compose of `crowded` | 198 → 94 |
| only the changed span of quads is uploaded, through reused memory | prepare and submit of `crowded` | 650 → 376 |
| additive sprites share the batch of the normal ones | submit of `crowded` | 330 → 208 |

Tried and dropped: skipping the upload of variable effects whose pixels did not change (no difference, they change on every frame they move).

### Start

Work of the loading thread with everything in the disk cache, in milliseconds:

| Step | Before | After |
| --- | --- | --- |
| fonts, game data, localizations | 271 + 327 + 21 | 350 together |
| room, avatar, chat, sounds and products | 210 | 320, beside the interface |
| interface bundles | 410 to 461 | 240 to 310 |
| skins and all layouts | 118 | 85 to 93 |
| total | about 1420 | about 750 |

Instantiating every view that is not deferred took 104 ms and takes 72 now that the shared styles are parsed once. Moving more views to
`content/deferred.rs` could save only part of those 72 ms, beside work that lasts longer, so none was moved.

## Known costs

- `submit` is almost all fixed cost of encoding and submitting one pass (about 170 µs), whatever the number of quads.
- 100 avatars that move at once are composed again in the same frame: about 1 ms every server tick, the 99th percentile of `avatars`.
- Moving variable effects are painted on the CPU and uploaded as new images: about 250 µs per frame with the 16 of the demo.
- The atlas is about 45 % full: sheets of many sizes share 2048 pixel pages, and pages are added in pairs.
- Allocations per frame are not measured: counting them needs a global allocator, which is `unsafe` code, forbidden in every crate.
