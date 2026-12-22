import { readFileSync, readdirSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { gzipSync } from "node:zlib";
import { DOMParser, Element } from "./dom.mjs";
import { loadClasses } from "./legacy.mjs";
import { CASES, FIGURES } from "./avatar_cases.mjs";

const [root, data, out] = process.argv.slice(2);
if (out == null) {
  console.error(`usage: node avatars.mjs <reference code folder> <data folder> <out.json.gz>
data folder: figuredata.json, figuremap.xml, effectmap.xml and HabboAvatarActions.xml of the public gamedata,
             libs/<library>.json with the document of every figure and effect library the cases wear
AVATAR_CASES=full compares every effect, look and direction; read it with AVATAR_GOLDEN=<file> cargo test -p avatar`);
  process.exit(1);
}
const read = (name) => readFileSync(join(data, name), "utf8");

const FILES = [
  "other/flash/geom/FlashPoint.js",
  "other/flash/geom/FlashRectangle.js",
  "other/flash/geom/ColorTransform.js",
  "other/flash/geom/FlashMatrix.js",
  "other/flash/utils/FlashProxy.js",
  "core/utils/HabboMap.js",
  ..."toXmlElement getXmlAttribute getXmlIntAttribute getXmlFloatAttribute getXmlBooleanAttribute getXmlChildren getFirstXmlChild getXmlDescendants getXmlText joinXmlAttributes escapeXmlAttribute withXmlDeclaration"
    .split(" ")
    .map((name) => `other/runtime/xml/${name}.js`),
  ..."buildEffectFramePartXml buildEffectFrameXml buildEffectAnimationXml".split(" ").map((name) => `other/runtime/assets/${name}.js`),
  "other/runtime/util/TypeCast.js",
  ..."GeometryType AvatarDirectionAngle AvatarAction AvatarFigurePartType AvatarBodyPartType AvatarScaleType AvatarSetType".split(" ").map((name) => `game/avatar/enum/${name}.js`),
  ..."Vector3D Matrix4x4 Node3D GeometryItem GeometryBodyPart AvatarSet AvatarModelGeometry".split(" ").map((name) => `game/avatar/geometry/${name}.js`),
  ..."animation/AnimationFrame animation/AnimationActionPart animation/AnimationAction AnimationData AvatarCanvas figure/PartColor figure/Palette figure/FigurePart figure/FigurePartSet figure/SetType FigureSetData parts/ActivePartSet parts/PartDefinition PartSetsData appendJsonChildElement appendJsonObjectToXmlElement figureDataJsonToXml parseFigureData"
    .split(" ")
    .map((name) => `game/avatar/structure/${name}.js`),
  ..."ActionType ActiveActionData AvatarActionDefinition AvatarActionManager".split(" ").map((name) => `game/avatar/actions/${name}.js`),
  ..."AddDataContainer AnimationLayerData AvatarDataContainer DirectionDataContainer SpriteDataContainer AvatarAnimation AnimationManager"
    .split(" ")
    .map((name) => `game/avatar/animation/${name}.js`),
  ..."AvatarImageActionCache AvatarImageBodyPartCache AvatarImageData AvatarImageDirectionCache AvatarImageCache".split(" ").map((name) => `game/avatar/cache/${name}.js`),
  "game/avatar/alias/AssetAlias.js",
  "game/avatar/alias/AssetAliasCollection.js",
  ..."createDefaultAvatarActionsXml AvatarFigureContainer AvatarImageBodyPartContainer AvatarImagePartContainer AvatarStructure AvatarImage".split(" ").map((name) => `game/avatar/${name}.js`),
  "other/flash/display/BlendMode.js",
  "game/room/object/visualization/avatar/AvatarVisualization.js",
];

const PRELUDE = `
var getTimer = () => 0;
var ByteStringBuffer = class { constructor() { this.parts = []; } set length(n) { this.parts = []; } appendStringArray(a) { this.parts.push(...a); } toString() { return this.parts.join(""); } };
var EventDispatcherWrapper = class { constructor() { this.disposed = false; } dispose() { this.disposed = true; } };
var BitmapData = class BitmapData {
  constructor(width, height) { this.width = width; this.height = height; this.leaves = []; }
  get rect() { return new FlashRectangle(0, 0, this.width, this.height); }
  get transparent() { return true; }
  lock() {} unlock() {} dispose() {} copyChannel() { this.green = true; }
  fillRect() { this.leaves = []; }
  clone() { return Object.assign(new BitmapData(this.width, this.height), { leaves: [...this.leaves], green: this.green, map: this.map }); }
  place(source, x, y, flip, tint) {
    for (const leaf of source.leaves) this.leaves.push({ ...leaf, x: x + (flip ? source.width - leaf.x - leaf.w : leaf.x), y: y + leaf.y, flip: leaf.flip !== flip, tint: tint ?? leaf.tint });
  }
  copyPixels(source, rect, at) { this.place(source, (at.x | 0) - (rect.x | 0), (at.y | 0) - (rect.y | 0), false, null); this.green ||= source.green; this.map ??= source.map; }
  draw(source, matrix, tint) {
    const flip = matrix.a === -1;
    this.place(source, flip ? matrix.tx - source.width : matrix.tx, matrix.ty, flip, tint);
  }
  applyFilter() {}
  paletteMap(source, rect, at, reds) { this.map = reds; }
};
var BitmapDataAsset = class { };
var RoomObjectSpriteVisualization = class { };
var FlashColorMatrixFilter = class { };
var GlowFilter = class { };
var VariableFxStackController = class { };
var FurnitureHighlightComposite = class { };
var FurniHighlightType = { OUTLINE: 0 };
var RoomObjectSpriteType = { AVATAR: 0, AVATAR_OWN: 1 };
var AlphaTolerance = { MATCH_NOTHING: 0, MATCH_OPAQUE_PIXELS: 1 };
var TypingBubble = class { };
var RoomObjectVariableEnum = {};
var StackedAdditions = class { };
`;

const ctx = loadClasses(root, FILES, { Element, DOMParser, WeakMap, Set, Uint32Array, Symbol, Error, Reflect, parseInt, Date }, PRELUDE);
const xml = (text) => new DOMParser().parseFromString(text).documentElement;
const lib = (name) => readFileSync(join(root, "../assets/avatar-render-lib", `${name}.xml`), "utf8");

const figuremap = new Map();
for (const library of xml(read("figuremap.xml")).getElementsByTagName("lib"))
  for (const part of library.getElementsByTagName("part")) {
    const key = `${part.getAttribute("type")}:${part.getAttribute("id")}`;
    figuremap.set(key, [...(figuremap.get(key) ?? []), library.getAttribute("id")]);
  }
const effectmap = new Map();
for (const effect of xml(read("effectmap.xml")).getElementsByTagName("effect")) {
  const id = effect.getAttribute("id");
  effectmap.set(id, [...(effectmap.get(id) ?? []), effect.getAttribute("lib")]);
}
const cached = new Set(readdirSync(join(data, "libs")).map((name) => name.slice(0, -5)));
const libraries = new Map();
for (const name of ["Dance1", "Dance2", "Dance3", "Dance4"]) {
  libraries.set(name, JSON.parse(readFileSync(join(root, `../include/${name}/${name}.json.json`), "utf8")));
  cached.add(name);
}
const library = (name) => {
  if (!libraries.has(name)) libraries.set(name, cached.has(name) ? JSON.parse(read(`libs/${name}.json`)) : null);
  return libraries.get(name);
};

const used = new Map();
const spriteOf = (doc, name) => {
  let source = name;
  while (doc.assets[source]?.source) source = doc.assets[source].source;
  const frames = doc.spritesheet.frames;
  return frames[`${doc.name}_${source}`] ?? frames[source] ?? frames[`${doc.spritesheet.meta.image.replace(/\.png$/, "")}_${source}`];
};

class Assets {
  constructor(names) {
    this.libraries = names.map((name) => [name, library(name)]).filter(([, doc]) => doc != null);
    this.found = new Map();
  }
  hasAsset(name) {
    return name === "action_offset_lay" || name === "action_offset_swim";
  }
  getAssetByName(name) {
    if (this.hasAsset(name)) return { content: xml(lib(name)) };
    const real = name.replace(/^sh_/, "h_");
    for (const [owner, doc] of this.libraries) {
      const def = doc.assets?.[real];
      const frame = def && spriteOf(doc, real);
      if (frame == null) continue;
      const key = `${owner}/${real}`;
      const trim = frame.trimmed ? frame.spriteSourceSize : { x: 0, y: 0 };
      const size = frame.trimmed ? frame.sourceSize : frame.frame;
      used.set(key, { lib: owner, name: real, w: frame.frame.w, h: frame.frame.h, x: Math.trunc(def.x ?? 0) - trim.x, y: Math.trunc(def.y ?? 0) - trim.y });
      const content = new ctx.BitmapData(size.w, size.h);
      content.leaves.push({ key, x: trim.x, y: trim.y, w: frame.frame.w, h: frame.frame.h, flip: false, tint: null });
      return Object.assign(new ctx.BitmapDataAsset(), {
        content,
        nativeTexture: { width: size.w, height: size.h, key, trim },
        rectangle: new ctx.FlashRectangle(0, 0, size.w, size.h),
        offset: new ctx.FlashPoint(Math.trunc(def.x ?? 0), Math.trunc(def.y ?? 0)),
      });
    }
    return null;
  }
}

const figureData = new ctx.FigureSetData();
figureData.parse(xml(lib("HabboAvatarFigure")));
figureData.appendXML(ctx.parseFigureData(read("figuredata.json")));
const structureOf = () => {
  const structure = new ctx.AvatarStructure(null);
  structure.initGeometry(xml(lib("HabboAvatarGeometry")));
  structure.initPartSets(xml(lib("HabboAvatarPartSets")));
  structure.initActions(new Assets([]), ctx.createDefaultAvatarActionsXml());
  structure.initAnimation(xml(lib("HabboAvatarAnimation")));
  structure._figureData = figureData;
  structure.updateActions(xml(read("HabboAvatarActions.xml")));
  structure.registerAnimation(xml(lib("dance_sixseven_animation")));
  return structure;
};
let shared = structureOf();

const librariesOf = (figure, extra) => {
  const names = new Set(["hh_human_body", "hh_human_item"]);
  for (const kind of figure.getPartTypeIds())
    for (const part of shared.figureData.getSetType(kind)?.getPartSet(figure.getPartSetId(kind))?.parts ?? [])
      for (const name of figuremap.get(`${part.type}:${part.id}`) ?? []) names.add(name);
  for (const name of extra) names.add(name);
  return [...names];
};

const effects = {};
const registerEffects = (names) => {
  for (const name of names) {
    const doc = library(name);
    if (doc?.animations == null) continue;
    effects[name] = doc.animations;
    shared.registerAnimation(xml(ctx.buildEffectAnimationXml(doc)));
  }
};

const missing = new Set();
const sprite = () => ({ visible: false });
const run = (test) => {
  shared = structureOf();
  const extra = [];
  if (test.fx) extra.push(...(effectmap.get(String(test.fx)) ?? []));
  const dance = test.dance ?? (test.expression === 6 ? 2 : 0);
  if (dance) extra.push(...(effectmap.get(`dance.${dance}`) ?? []));
  for (const name of extra) if (!cached.has(name)) missing.add(name);
  registerEffects(extra);
  const figure = new ctx.AvatarFigureContainer(FIGURES[test.figure]);
  const assets = new Assets(librariesOf(figure, extra));
  const aliases = new ctx.AssetAliasCollection(null, assets);
  for (const [, doc] of assets.libraries) for (const [name, alias] of Object.entries(doc.aliases ?? {})) aliases.addAlias(name, alias.link, alias.flipH, alias.flipV);
  if (test.scale === "sh") for (const [name, alias] of [...aliases._aliases]) if (name.startsWith("h_")) aliases.addAlias(`s${name}`, alias.link);
  const image = new ctx.AvatarImage(shared, aliases, figure, test.scale ?? "h", null, null);
  const scale = test.scale === "sh" ? 32 : 64;
  const sprites = Array.from({ length: 32 }, sprite);
  const view = Object.assign(Object.create(ctx.AvatarVisualization.prototype), {
    _activeAvatarImage: image,
    _posture: test.posture ?? "std",
    _postureParameter: "",
    _gesture: test.gesture ?? 0,
    _danceStyle: test.dance ?? 0,
    _signType: test.sign ?? -1,
    _carryObject: test.carry ?? 0,
    _useObject: test.use ? test.carry : 0,
    _isTalking: test.talk ?? false,
    _isSleeping: test.sleep ?? false,
    _expressionType: test.expression ?? 0,
    _effectType: test.fx ?? 0,
    _alphaMultiplier: 1,
    _wiredAlphaMultiplier: 1,
    _baseY: 0,
    getSprite: (i) => sprites[i],
    createSprites: () => {},
    object: { getAvatarLibraryAssetName: () => "avatar" },
  });
  Object.defineProperty(view, "spriteCount", { get: () => view._extraSpritesStartIndex });
  view.getAddition = () => null;
  view.validateActions(scale);
  const [body, head = body] = [].concat(test.dir ?? 2);
  for (let pass = 0; pass < 2; pass++) {
    image.setDirectionAngle("full", body * 45);
    if (head !== body) image.setDirectionAngle("head", head * 45);
    view.updateActions(image);
  }
  image.updateAnimationByFrames(test.frame ?? 1);
  view.updateAvatarSprite(scale);
  view.updateAvatarExtraSprites(scale);
  const full = image._image;
  const canvas = sprites[0];
  const crop = image._imageTopCropY;
  const parts = full.leaves.map((leaf) => [leaf.key, leaf.x, leaf.y, leaf.flip ? 1 : 0, ...tintOf(leaf.tint)]);
  const extras = sprites
    .slice(2)
    .filter((s) => s.visible && s.nativeTexture != null)
    .map((s) => [s.nativeTexture.key, s.offsetX + s.nativeTexture.trim.x, s.offsetY + s.nativeTexture.trim.y, Math.round(s.relativeDepth * 1e6), s.blendMode === ctx.BlendMode.ADD ? 1 : 0]);
  return {
    ...test,
    at: [canvas.offsetX, canvas.offsetY - crop, full.width, full.height, crop, Math.round(canvas.relativeDepth * 1e6)],
    ...(full.green ? { ghost: 1 } : {}),
    ...(full.map ? { map: [full.map[0], full.map[128], full.map[255]] } : {}),
    animating: view._avatarVisualizationIsAnimating ? 1 : 0,
    parts,
    ...(extras.length ? { extras } : {}),
  };
};
const tintOf = (t) => {
  if (t == null) return [];
  const byte = (v) => Math.round(v * 255);
  const color = (byte(t.redMultiplier) << 16) | (byte(t.greenMultiplier) << 8) | byte(t.blueMultiplier);
  return t.alphaMultiplier === 1 ? [color] : [color, byte(t.alphaMultiplier)];
};

const results = CASES(FIGURES, effectmap, cached).map((test) => {
  try {
    return run(test);
  } catch (error) {
    error.message += ` in ${JSON.stringify(test)}`;
    throw error;
  }
});
if (missing.size > 0) console.warn(`libraries not at hand: ${[...missing].join(", ")}`);

const settypes = JSON.parse(read("figuredata.json")).figuredata;
const list = (value) => (value == null ? [] : Array.isArray(value) ? value : [value]);
const worn = Object.values(FIGURES).flatMap((figure) => figure.split(".").map((entry) => entry.split("-")));
const palettes = new Map(settypes.sets.settype.map((type) => [type.type, type.paletteid]));
const figuredata = {
  colors: {
    palette: settypes.colors.palette.map((palette) => ({
      id: palette.id,
      color: list(palette.color).filter((c) => worn.some(([kind, , ...ids]) => palettes.get(kind) === palette.id && ids.includes(String(c.id)))).map(({ id, content }) => ({ id, content })),
    })),
  },
  sets: {
    settype: settypes.sets.settype.map((type) => ({
      type: type.type,
      paletteid: type.paletteid,
      set: list(type.set)
        .filter((set) => worn.some(([kind, id]) => kind === type.type && id === String(set.id)))
        .map(({ id, part, hiddenlayers }) => ({ id, part, hiddenlayers })),
    })),
  },
};
const mapped = {};
for (const type of figuredata.sets.settype)
  for (const set of type.set)
    for (const part of list(set.part)) if (figuremap.has(`${part.type}:${part.id}`)) mapped[`${part.type}:${part.id}`] = figuremap.get(`${part.type}:${part.id}`);
const assetsList = [...used.values()].sort((a, b) => (a.lib + a.name < b.lib + b.name ? -1 : 1));
const index = new Map(assetsList.map((asset, i) => [`${asset.lib}/${asset.name}`, i]));
const names = [...new Set(assetsList.map((asset) => asset.lib))];
const aliasesOf = {};
const follow = (aliases, name) => (aliases[name] ? follow(aliases, aliases[name].link) : name);
for (const name of names) {
  const aliases = library(name).aliases;
  if (aliases) aliasesOf[name] = Object.fromEntries(Object.entries(aliases).map(([key]) => [key, follow(aliases, key)]).filter(([, link]) => index.has(`${name}/${link}`)));
}
for (const result of results) {
  for (const part of result.parts) part[0] = index.get(part[0]);
  for (const part of result.extras ?? []) part[0] = index.get(part[0]);
}
const golden = {
  structure: {
    actions: read("HabboAvatarActions.xml"),
    partsets: lib("HabboAvatarPartSets"),
    geometry: lib("HabboAvatarGeometry"),
    animation: lib("HabboAvatarAnimation"),
    sixseven: lib("dance_sixseven_animation"),
    lay: lib("action_offset_lay"),
    swim: lib("action_offset_swim"),
  },
  builtin: lib("HabboAvatarFigure"),
  figures: FIGURES,
  figuredata,
  figuremap: mapped,
  effectmap: Object.fromEntries([...effectmap].filter(([, libs]) => libs.some((name) => effects[name]))),
  effects,
  libraries: names,
  aliases: aliasesOf,
  assets: assetsList.map((a) => [names.indexOf(a.lib), a.name, a.w, a.h, a.x, a.y]),
  cases: results,
};
const packed = gzipSync(JSON.stringify(golden), { level: 9 });
writeFileSync(out, packed);
console.log(`${results.length} cases, ${results.reduce((n, r) => n + r.parts.length, 0)} parts, ${assetsList.length} assets, ${packed.length} bytes`);
