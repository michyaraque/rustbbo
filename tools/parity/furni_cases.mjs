const SHADOW = "sd";
const LETTERS = "abcdefghijklmnopqrstuvwxyz";

const loop = (frames, extra = {}) => ({
  loopCount: 0,
  ...extra,
  frameSequences: { 0: { frames: Object.fromEntries(frames.map((id, i) => [i, { id }])) } },
});

const furni = (name, { logicType, visualizationType, logic, layers, directions = [0], frames, animations, sizes = {}, colors }) => {
  const assets = {};
  const sheet = {};
  let at = 0;
  const add = (asset, [w, h]) => {
    assets[asset] = { x: Math.trunc(w / 2), y: h - 3 };
    sheet[asset] = { frame: { x: at, y: 0, w, h } };
    at += w;
  };
  for (const direction of directions) {
    layers.forEach((_, layer) => {
      for (let frame = 0; frame < (frames[layer] ?? 1); frame++)
        add(`${name}_64_${LETTERS[layer]}_${direction}_${frame}`, sizes[layer]?.[Math.min(frame, sizes[layer].length - 1)] ?? [9 + layer, 7 + frame]);
    });
    add(`${name}_64_${SHADOW}_${direction}_0`, [21, 11]);
  }
  for (const kind of logic?.particleSystems?.[0]?.emitters?.[0]?.particles ?? [])
    for (const frame of kind.frames) if (assets[frame] == null) add(frame, [5, 3]);
  return {
    name,
    logicType,
    visualizationType,
    logic: { model: { dimensions: { x: 1, y: 1, z: 1 }, directions: directions.map((d) => d * 45) }, ...logic },
    visualizations: [{
      size: 64, angle: 45, layerCount: layers.length,
      layers: Object.fromEntries(layers.map((layer, i) => [i, layer])),
      directions: Object.fromEntries(directions.map((d) => [d, {}])),
      ...(animations ? { animations } : {}),
      ...(colors ? { colors } : {}),
    }],
    assets,
    spritesheet: { frames: sheet, meta: { image: `${name}.png` } },
  };
};

const BADGE_LAYERS = [{ z: 0 }, { x: -20, y: -52, z: 1, tag: "BADGE" }, { z: 2, ignoreMouse: true }];
const still = (count) => ({ layers: Object.fromEntries(Array.from({ length: count }, (_, i) => [i, loop([0])])) });

const badge = furni("test_badge", {
  logicType: "furniture_badge_display", visualizationType: "furniture_badge_display", layers: BADGE_LAYERS, directions: [2, 4], frames: [1, 1, 1],
});
const resolution = furni("china_c24_resolution1", {
  logicType: "furniture_achievement_resolution", visualizationType: "furniture_badge_display", layers: BADGE_LAYERS, directions: [0, 2],
  frames: [4, 1, 1], animations: Object.fromEntries([0, 1, 2, 3].map((i) => [i, { layers: { 0: loop([i]) } }])),
});
const planets = furni("test_planets", {
  logicType: "furniture_planet_system", visualizationType: "furniture_planet_system",
  layers: [{}, { z: 2000, ink: "ADD" }, { alpha: 80 }, {}, { x: 4, y: 5, z: 70 }], frames: [3, 1, 1, 2, 1],
  logic: { planetSystems: [
    { id: 0, name: "sun", radius: 0, height: 3 },
    { id: 1, name: "glow", parent: "sun", radius: 0, height: 0 },
    { id: 2, name: "earth", parent: "sun", radius: 0.5, arcSpeed: 45, height: 0 },
    { id: 3, name: "moon", parent: "earth", radius: 0.25, arcSpeed: 180, arcOffset: 90, height: 0.5 },
  ] },
  animations: { 0: { layers: { 0: loop([0, 1, 2], { frameRepeat: 3 }), 3: loop([0, 1], { frameRepeat: 2 }) } } },
});
const beamer = furni("test_beamer", {
  logicType: "furniture_multistate", visualizationType: "furniture_party_beamer", directions: [2, 4],
  layers: [{ z: -50 }, { z: 3000, ink: "ADD" }, { z: 3000, ink: "ADD" }, { z: 3000, ink: "ADD" }, { z: -45 }], frames: [1, 2, 5, 5, 1],
  animations: {
    0: still(5),
    1: { layers: { 0: loop([0]), 1: loop([1]), 2: loop([1, 2, 3, 4], { frameRepeat: 4 }), 3: loop([1, 2, 3, 4], { frameRepeat: 4 }), 4: loop([0]) } },
  },
});
const soundblock = furni("test_soundblock", {
  logicType: "furniture_soundblock", visualizationType: "furniture_soundblock", layers: [{}, {}], frames: [1, 6],
  logic: { soundSample: { id: 3 } }, animations: { 0: { layers: { 1: { frameSequences: { 0: { frames: Object.fromEntries([1, 2, 3, 4, 5, 0].map((id, i) => [i, { id }])) } } } } },
    1: { layers: { 1: { frameRepeat: 2, frameSequences: { 0: { frames: Object.fromEntries([1, 2, 3, 4, 5, 0].map((id, i) => [i, { id }])) } } } } } },
});
const water = (size) => furni("test_water", {
  logicType: "furniture_multistate", visualizationType: "furniture_water_area", directions: [0, 2],
  layers: [{ z: -6010 }, { z: -3000 }, { z: -6010, tag: "shore" }], frames: [1, 3, 1], sizes: { 2: [size] },
  logic: { model: { dimensions: { x: 2, y: 2, z: 0 }, directions: [0, 90] } },
  animations: { 0: { layers: { 0: loop([0]), 1: loop([0, 0, 1, 2], { frameRepeat: 3 }), 2: loop([0]) } } },
});
const rocket = (name, { blend, shape, burstPulse, fuseTime, fade, maxNumParticles = 60 }) => furni(name, {
  logicType: "furniture_fireworks", visualizationType: "furniture_fireworks",
  layers: [{}, {}, { ink: "ADD" }, { ink: "ADD", ignoreMouse: true }, { tag: "start_stop" }], frames: [2, 4, 1, 2, 1], sizes: { 3: [[1, 1], [161, 181]] },
  logic: { particleSystems: [{ size: 64, canvasId: 3, offsetY: 70, ...(blend == null ? {} : { blend }), emitters: [{
    id: 2, name: "rocket", spriteId: 1, maxNumParticles, particlesPerFrame: 20, burstPulse, fuseTime,
    simulation: { force: 300, direction: -1, gravity: 20, airFriction: 0.25, shape, energy: 180 },
    particles: [{ isEmitter: false, lifeTime: 20, fade, frames: ["spark_a", "spark_b"] }, { isEmitter: false, lifeTime: 9, fade, frames: ["spark_c"] }],
  }] }] },
  animations: {
    0: still(5), 1: { layers: { 0: loop([1]), 1: loop([0]), 3: loop([1]) } },
    2: { layers: { 1: loop([1, 2, 3]), 3: loop([1]) } },
  },
});
const storm = furni("test_storm", {
  logicType: "furniture_es", visualizationType: "furniture_resetting_animated", layers: [{}], frames: [4],
  animations: Object.fromEntries([0, 1, 2, 3].map((id) => [id, { layers: { 0: loop([id]) } }])),
});
const forum = furni("test_forum", {
  logicType: "furniture_group_forum_terminal", visualizationType: "furniture_guild_isometric_badge", directions: [0, 2],
  layers: [{}, { tag: "COLOR1" }, { tag: "COLOR2" }, { x: 3, y: -9, z: 40, tag: "THUMBNAIL" }], frames: [1, 1, 1, 1], sizes: { 3: [[20, 32]] },
});

export const CASES = [
  { name: "badge display", furni: badge, direction: 90, steps: [
    { ticks: 1 }, { state: 0, values: ["0", "TEST", "Someone", "01-01-2020"], ticks: 2 }, { badge: [38, 35], ticks: 2 },
    { state: 0, values: ["0", "OTHER"], ticks: 2 },
  ] },
  { name: "achievement resolution", furni: resolution, direction: 90, steps: [
    { state: 0, values: ["0", "ACH_0"], ticks: 2 }, { state: 1, values: ["1", "TEST"], badge: [40, 40], ticks: 2 },
    { state: 2, values: ["2", "TEST"], ticks: 2 }, { state: 3, values: ["3", "TEST"], ticks: 2 },
  ] },
  { name: "planet system", furni: planets, steps: [{ state: 0, ticks: 120 }] },
  { name: "party beamer", furni: beamer, direction: 90, steps: [{ state: 0, ticks: 5 }, { state: 1, ticks: 150 }, { state: 0, ticks: 12 }] },
  { name: "sound block low", furni: soundblock, steps: [{ state: 0, ticks: 9 }, { state: 1, ticks: 20 }, { state: 0, ticks: 12 }] },
  { name: "sound block high", furni: soundblock, height: 3.3, steps: [{ state: 0, ticks: 9 }, { state: 1, ticks: 20 }, { state: 0, ticks: 12 }] },
  { name: "sound block folded", furni: soundblock, height: 8, steps: [{ state: 0, ticks: 3 }, { state: 1, ticks: 26 }] },
  ...[0, 1, 0b1111, 0b10000, 0b110110010101, 0b1001, 0xfff].map((state) => (
    { name: `water ${state.toString(2)}`, furni: water([186, 100]), direction: state % 2 === 0 ? 0 : 90, steps: [{ state, ticks: 8 }] })),
  { name: "water of odd height", furni: water([186, 99]), steps: [{ state: 5, ticks: 3 }] },
  { name: "fireworks sphere", furni: rocket("test_rocket", { shape: "sphere", burstPulse: 1, fuseTime: 5 }), steps: [
    { state: 0, ticks: 3 }, { state: 1, ticks: 2 }, { state: 2, ticks: 45 }, { state: 0, ticks: 2 }] },
  { name: "fireworks with trails", furni: rocket("test_trails", { blend: 0.35, shape: "cone", burstPulse: 4, fuseTime: 9, fade: true }), steps: [
    { state: 1, ticks: 2 }, { state: 2, ticks: 60 }] },
  { name: "fireworks plane", furni: rocket("test_plane", { blend: 0.95, shape: "plane", burstPulse: 8, fuseTime: 3, fade: true, maxNumParticles: 40 }), steps: [
    { state: 0, ticks: 1 }, { state: 2, ticks: 40 }] },
  { name: "ice storm", furni: storm, steps: [{ state: 0, ticks: 2 }, { state: 2200, ticks: 8 }, { state: 3000, ticks: 2 }, { state: 1050, ticks: 4 }] },
  { name: "forum terminal", furni: forum, direction: 90, steps: [{ state: 0, values: ["0", "7", "TEST", "FFD601", "31A0E8"], ticks: 2 }] },
];
