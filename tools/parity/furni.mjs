import { writeFileSync } from "node:fs";
import { join } from "node:path";
import { Dice, Legacy } from "./autoload.mjs";
import { AssetCollection, Bitmap, BitmapAsset, flips } from "./bitmap.mjs";
import { CASES } from "./furni_cases.mjs";

const [root, out] = process.argv.slice(2);
const STEP = 41;
const VIEW = { scale: 64, direction: { x: -135, y: 0, z: 0 }, updateId: 1 };
const LOADED_BADGE = "badge_TEST";

let now = 0;
const legacy = new Legacy(join(root, "code"), {
  BitmapData: Bitmap,
  BitmapDataAsset: BitmapAsset,
  Rasterizer: flips,
  getTimer: () => now,
});

const emitters = legacy.get("FurnitureParticleSystemEmitter").prototype;
const { init } = legacy.get("FurnitureParticleSystemParticle").prototype;
emitters.init = function (...values) {
  const { state } = legacy.dice;
  init.apply(this, values);
  legacy.dice.state = state;
};

const stuff = (step) => {
  if (step.values == null) {
    const data = new (legacy.get("LegacyStuffData"))();
    data.setString(String(step.state));
    return data;
  }
  const data = new (legacy.get("StringArrayStuffData"))();
  data.setArray(step.values);
  return data;
};

const sprites = (visualization) => {
  const drawn = [];
  for (let i = 0; i < visualization.spriteCount; i++) {
    const sprite = visualization.getSprite(i);
    if (sprite == null || !sprite.visible || sprite.asset == null || sprite.assetName === "") continue;
    const name = sprite.asset.name ?? "canvas";
    drawn.push([name, sprite.offsetX, sprite.offsetY, Number(sprite.relativeDepth.toFixed(9)), sprite.alpha, sprite.color]);
  }
  return drawn;
};

const run = ({ name, furni, direction = 0, height = 0, seed = 7, steps }) => {
  now = 0;
  legacy.dice = new Dice(seed);
  const type = furni.name;
  const object = new (legacy.get("RoomObject"))(1, 1, type);
  const vector = legacy.get("Vector3d");
  const logicXml = legacy.xml(legacy.get("buildObjectLogicXml")(furni));
  const visualizationXml = legacy.xml(legacy.get("buildObjectVisualizationXml")(type, furni));
  const logics = legacy.get("RoomObjectFactory").prototype.createRoomObjectLogic_;
  const looks = legacy.get("RoomObjectVisualizationFactory").prototype;
  const collection = new AssetCollection(furni);
  const visualization = new (legacy.retry(() => looks.createRoomObjectVisualization(furni.visualizationType)))();
  visualization.assetCollection = collection;
  const data = new (legacy.retry(() => looks.getRoomObjectVisualizationData(furni.visualizationType)))();
  data.initialize(visualizationXml);
  visualization.initialize(data);
  object.setVisualization(visualization);
  const logic = new (legacy.retry(() => logics(furni.logicType)))();
  logic.eventDispatcher = { dispatchEvent: () => {} };
  object.setEventHandler(logic);
  logic.initialize(logicXml);
  const place = legacy.get("RoomObjectUpdateMessage");
  logic.processUpdateMessage(new place(new vector(1, 1, height), new vector(direction, 0, 0)));

  const frames = [];
  const canvases = [];
  for (const step of steps) {
    if (step.state != null) {
      const message = legacy.get("RoomObjectDataUpdateMessage");
      logic.processUpdateMessage(new message(step.state, stuff(step)));
    }
    if (step.badge != null) {
      collection.addAsset(LOADED_BADGE, new Bitmap(step.badge[0], step.badge[1], true, 0xffffffff), true);
      logic.processUpdateMessage(new (legacy.get("RoomObjectGroupBadgeUpdateMessage"))("TEST", LOADED_BADGE));
    }
    for (let tick = 0; tick < step.ticks; tick++) {
      logic.update(now);
      visualization.update(VIEW, now, true, false);
      frames.push(sprites(visualization));
      const canvas = visualization._currentParticleSystem?._canvas;
      if (canvas != null) {
        canvases.push([frames.length - 1, canvas.width, canvas.height, canvas.drawn]);
        canvas.drawn = [];
      }
      now += STEP;
    }
  }
  const shore = [...collection.assets].find(([asset]) => asset.startsWith("instance_mask"))?.[1].asset.content;
  const opaque = shore == null ? null : runs(shore);
  return { name, furni, direction, height, seed, steps, frames, canvases, shore: opaque };
};

const runs = (bitmap) => {
  const found = [];
  for (let y = 0; y < bitmap.height; y++) {
    let start = -1;
    for (let x = 0; x <= bitmap.width; x++) {
      const solid = x < bitmap.width && bitmap.getPixel32(x, y) >>> 24 > 0;
      if (solid && start < 0) start = x;
      if (!solid && start >= 0) {
        found.push([y, start, x - start]);
        start = -1;
      }
    }
  }
  return found;
};

const results = CASES.map((input) => legacy.retry(() => run(structuredClone(input))));
writeFileSync(out, `[\n${results.map((result) => JSON.stringify(result)).join(",\n")}\n]\n`);
console.log(results.map((r) => `${r.name}: ${r.frames.length} frames`).join(", "));
