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

The `avatars`, `crowded` and `windows` rows of this pass measured still avatars: the crowd of the demo sent a wrong movement message until
`b4b2c409`. The numbers with walking avatars are in the next section.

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

Memory reserved in the card, as Windows counts it, before and after asking wgpu for small blocks (`MemoryHints::MemoryUsage`) instead
of blocks of 128 to 256 MiB. The time per frame stays the same (median of `crowded`, five runs of each: 1370 and 1225 µs).

| Scene | Before → after (MiB) |
| --- | --- |
| crowded, Vulkan | 527 → 209 |
| windows, Vulkan | 543 → 241 |
| crowded, DirectX 12 | 438 → 143 |

Pages of images in long sessions: `guillotiere` fills them to 78 % and `etagere` filled them to about 52 % (sheets of real sizes in
eight rooms), an empty page is given back wherever it is, and what only the last room used can go 300 frames after entering another
one. The time per frame of `crowded` stays the same (1187 and 1217 µs).

`glow` is a room with 4000 animated furni highlighted by the wired. Equal glows are drawn once and kept while their animation may
repeat them:

| `glow` | Before → after |
| --- | --- |
| slowest compose of a frame (dev profile) | 264 → 2.5 ms |
| memory for images | 2240 → 96 MiB |
| with every glow different | 2.7 ms, 352 MiB |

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

## 2026-12-22, variable effects and submission

Same machine and profile, still shared with other builds. Before is master at `dded817e`; the two builds were alternated scene by scene
four times. Each cell is the median of the four runs, in microseconds, with the lowest and the highest run in brackets.

| Scene | Frame, before | Frame, after | Frame p99, before | Frame p99, after |
| --- | --- | --- | --- | --- |
| room | 725 [644-775] | 573 [522-706] | 1756 [1620-1929] | 1031 [860-1246] |
| catalog | 777 [689-985] | 624 [546-651] | 1835 [1627-1903] | 1050 [1014-1125] |
| wired | 959 [871-1023] | 818 [738-870] | 1938 [1678-2354] | 1436 [1316-1578] |
| avatars | 1321 [1218-1606] | 1086 [966-1146] | 3818 [3499-5097] | 3189 [2789-3442] |
| crowded | 1374 [1243-1414] | 1218 [1084-1328] | 3487 [3129-3699] | 3602 [3489-4881] |
| windows | 2005 [1912-2249] | 1754 [1584-2590] | 5108 [4243-8800] | 4134 [3754-13649] |

In `catalog`, `wired` and `avatars` no run after is slower than any run before, neither in the median nor in the 99th percentile; in `room`
only the medians overlap. In `crowded` and `windows` both overlap, so their difference is not proven: their 99th percentile is the avatars,
which this pass did not touch.

What the 13 variable effects of the demo cost, mean per frame in `room`:

| Part | Before | After |
| --- | --- | --- |
| painting (`update` of the module) | 153 | 40 |
| `draw` of the module | 28 | 18 |
| uploads (`assets`) | 85 | 17 |
| atlas changes | 6.7 | 0.6 |

- Opaque pixels are copied instead of blended in floating point.
- An effect is drawn as strips of 8 pixels kept by content in 2 MiB, so a step uploads only the strips never seen before. Of 14 000 changes
  recorded in the demo, 14 % needed an upload when whole images were kept and 3 % with strips.

### Walking avatars

With the crowd walking, `game_avatar draw` has a 99th percentile of 1.9 to 2.7 ms, against a median of 0.14 ms: every 82 ms the 100 avatars
change their animation frame at once and are all composed again in the same frame. Against the table of the first pass, the 99th percentile of
master rises from 2462 to 3818 in `avatars`, from 2596 to 3487 in `crowded` and from 3522 to 5108 in `windows`.

An avatar costs 16.8 µs: 15.1 composing it, 1.4 asking for its libraries and 0.4 collecting its images. Of 10 000 compositions, about 92 % gave
a result already seen in the previous 2000, and the whole run had about 2000 different ones.

### What `submit` is made of

Medians in `room`, in microseconds:

| Part | Cost |
| --- | --- |
| `Queue::submit`; an empty encoder already costs 60 to 150 | 77 to 83 |
| `CommandEncoder::finish`, which records the pass in the driver | 52 to 55 |
| copy of the changed quads | 8 |
| encoder, start and end of the pass, draw calls, recall of the staging memory | 8 |

- The GPU timer adds 13 to 22 to every frame of the window, not of the bench. It now runs only while the performance overlay is shown.
- About 3 % of the copies of quads stall for 170 to 240, whatever their size: that is the 99th percentile of `submit`.
- The debug assertions of the development profile made no difference that could be told from the noise.
- Every separate image upload costs 40 to 60.

### The 99th percentile of `catalog` and `wired`

The rise of the first pass was noise. Alternating `2f21ec88` with the bench added and `9f325609` eight times, the median of the 99th
percentile went from 1967 to 1558 in `catalog` and from 2376 to 2028 in `wired`; single runs of one build ranged from 1364 to 4489.

## 2026-12-25, what a full room sends to the card

Same machine, workspace at optimization level 3 and with other programs open, so the runs of one build differ by up to 40 %. The two builds
were alternated scene by scene three times. Median of `submit` in microseconds, with the lowest and the highest run in brackets:

| Scene | Before | After |
| --- | --- | --- |
| crowded | 484 [287-578] | 435 [331-473] |
| wired | 280 [263-282] | 194 [159-221] |
| avatars | 431 [418-507] | 389 [217-404] |

Only `wired` is proven: in the other two the runs overlap, and none of the three shows a difference in the whole frame that can be told
from the noise.

- The background of a bubble is tinted once, like the original does, and kept with the composed images. `crowded` goes from 131 draw calls
  to 1, which alone gave about a tenth of `submit`: the draw calls were not the main cost.
- The main cost was copying the quads. With Vulkan they are written straight into the memory of the card, about 250 µs for the 345 KB of
  `crowded`, and everything between the first and the last change was sent. Now the blocks of 16 that did not change are left out:
  23 % less in `crowded`, 36 % in `avatars` and 91 % in `wired`, measured quad by quad.
- The furni are cheap in a release build: 107 µs with 300 more and 232 µs with 1500. The 1.7 ms written down before were of the
  development profile, which compiles the workspace at level 1.

## Lights in the rooms

`crowded`, 100 avatars and 300 furni, with the wait for the graphics card (RTX 4090, dev profile, median µs):

| Lights | Frame | Prepare | Submit and draw |
| --- | --- | --- | --- |
| off | 2182 | 54 | 1088 |
| night | 4220 | 327 | 2333 |

The same room at 1920x1080 on an integrated card (Intel UHD 770, `--card UHD`, median µs of a whole frame): 11759 off and 17877 at
night. The light is worked out once for each two pixels of the drawing and shared between its neighbours of the same surface.

Off, nothing of them runs or is kept in memory. Drawing with the processor they do not finish in a reasonable time, so they begin off.

## Known costs

- `submit` is almost all fixed cost of the driver for encoding and submitting one pass (about 170 µs), and the rest is the copy of the quads that changed.
- 100 walking avatars are composed again in the same frame: about 2 ms every 82 ms, the 99th percentile of `avatars`.
- Variable effects are still painted on the CPU: about 40 µs per frame with the 13 of the demo.
- The atlas of `crowded` is about 61 % full: sheets of many sizes share 2048 pixel pages, and pages are added in pairs.
- Allocations per frame are not measured: counting them needs a global allocator, which is `unsafe` code, forbidden in every crate.
