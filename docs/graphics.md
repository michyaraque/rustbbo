# Graphics

How the client chooses what draws the game, and what a player can do when it chooses badly.

## The order

The native client looks for a graphics card before it settles for the processor, whatever the API of either:

1. what the player chose in Settings, Graphics engine, or with `--backend`;
2. a card with Vulkan, Metal or DirectX 12;
3. a card with OpenGL;
4. the processor with Vulkan or DirectX 12 (llvmpipe, WARP);
5. the processor with OpenGL.

An adapter only counts when it gives a device, every shader and pipeline is accepted, and the window shows a first
picture. If anything of that fails, the next one is tried in the same start. The browser build takes what the browser
gives.

`src/shell/stages.rs` is the order, `src/shell/gpu.rs` the opening, `src/shell/attempts.rs` the memory and
`src/shell/windowing.rs` the kind of window on Linux.

## What is remembered

`<cache>/graphics` keeps, for this version of the client only:

- `trying`: what is being opened. It disappears with the third picture or an orderly exit. If it is still there at the
  next start, the last one died while opening it, so that adapter is skipped in this start, and for a week when it
  happened twice. When it was the player's choice in Settings, the choice goes back to Automatic;
- `failed`: those failures. The name of the adapter includes its driver, so a new driver is tried at once;
- `worked`: the API of the card that worked, tried first for a week. After that the whole order is followed again, so a
  new driver or card is noticed.

Deleting the file forgets everything. `--backend` ignores the failures.

## `--backend`

`--backend auto|vulkan|gl|dx12|metal` draws with that API in this run without changing Settings. If it cannot open, the
usual order follows. `--backend auto` is the way back from a wrong choice.

## OpenGL on Linux

Everything asked of a card is what OpenGL ES 3.0 and WebGL 2 have (`least_limits` in `crates/render/src/device.rs`), and
`crates/render/tests/old_cards.rs` fails if a shader or a limit goes beyond it. OpenGL 3.3 is enough on the desktop.

wgpu-hal 31.0.1 cannot open OpenGL on Wayland with Mesa (gfx-rs/wgpu#11459), so when OpenGL is needed there the client
opens an X11 window through Xwayland. Without Xwayland or `libxkbcommon-x11` it stays on Wayland and the processor draws.
Remove `windowing.rs` once wgpu is fixed.

## Drawing with the processor

With the processor, or OpenGL on the desktop, the picture is kept between frames and only the areas that changed are
drawn again (`Redraw::OnlyChanges`: `damage.rs` and `canvas.rs` in `crates/render`); the pixels are the same. With the
processor the limit "Monitor" also means 30 pictures per second; any other limit is respected. The player is told once, and
the performance panel says `software` beside the API.

## The scale of the system

The interface is as large as the system asks (`Magnification`), as in the reference. With a whole scale (100, 200, 300 %)
each pixel is drawn whole and nothing is blended. With any other (125, 150, 175 %) the reference draws at x1 and lets the
browser smooth the picture, which blurs it. Here it is drawn at x1 in a picture apart and `stretch.wgsl` enlarges it: a
pixel of the screen that falls inside of one of the picture takes its colour, and one that falls between two takes the
share of each. `--snapshot --size 1650,1080 --scale 150` gives the picture of a window in a system at 150 %.

## Looking at a problem

`RUST_LOG=info` lists every adapter that was found and why one was refused; `RUST_LOG=info,wgpu_hal=debug,wgpu_core=debug`
adds what the driver says. `bench --backend gl|vulkan|dx12 --software --only-changes --wait` measures each way of
drawing without a window, and `--snapshot` with `--backend` and `--only-changes` gives pictures to compare.
