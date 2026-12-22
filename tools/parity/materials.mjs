import { writeFileSync } from "node:fs";
import { join } from "node:path";
import { Legacy } from "./autoload.mjs";
import { Surface, pixi } from "./surface.mjs";

const [root, out] = process.argv.slice(2);
const legacy = new Legacy(join(root, "code"), pixi);

const SIZES = { sky: [16, 40], hill_a: [30, 21], hill_b: [26, 17], tree_item: [7, 9], rock_item: [12, 5], brick: [8, 6], trim: [8, 3], tall: [8, 13] };
const cell = (id, extra = "") => `<materialCell textureId="${id}">${extra}</materialCell>`;
const column = (width, cells, mode) => `<materialCellColumn width="${width}"${mode ? ` repeatMode="${mode}"` : ""}>${cells}</materialCellColumn>`;
const matrix = (columns, attributes = "") => `<materialCellMatrix ${attributes}>${columns}</materialCellMatrix>`;
const material = (id, content) => `<material id="${id}">${content}</material>`;
const offsets = [[3, 1], [10, 4], [17, -3], [24, 9], [28, 12], [5, 15]].map(([x, y], i) => `<offset id="${i}" x="${x}" y="${y}"/>`).join("");
const extra = (names, limit) =>
  `<extraItemData${limit == null ? "" : ` limitMax="${limit}"`}><extraItemTypes>${names.map((name) => `<extraItemType assetName="${name}"/>`).join("")}</extraItemTypes><offsets>${offsets}</offsets></extraItemData>`;
const hills = (flip) => column(30, cell("hill_a", extra(["tree_item", `rock_item${flip}`], 4)), "none") + column(26, cell("hill_b"), "none");
const bricks = cell("trim") + cell("brick") + cell("tall");

const MATERIALS = [
  material("sky", matrix(column(16, cell("sky")))),
  material("hills", matrix(hills(""), 'repeatMode="random" align="bottom" normalMinX="0"') + matrix(hills("_flipH"), 'repeatMode="random" align="bottom" normalMaxX="0"')),
  material("all", matrix(column(8, bricks) + column(5, cell("brick")))),
  ...["borders", "center", "first", "last"].map((mode) => material(mode, matrix(column(8, bricks, mode) + column(8, cell("tall"), "none") + column(6, cell("brick")), `repeatMode="${mode}"`))),
  material("one_side", matrix(column(8, cell("brick")), 'normalMinX="0"')),
  material("even", matrix(column(8, bricks + cell("trim"), "center") + column(7, cell("sky")), 'repeatMode="center"')),
].join("");
const PLANES = {
  hills: [["", "0x84CEEF"], ["sky", "0xFFFFFF"], ["hills", "0x99CC66"]],
  bricks: [["all", "0xFFFFFF"]],
  ...Object.fromEntries(["borders", "center", "first", "last", "even"].map((mode) => [mode, [[mode, "0xFFFFFF"]]])),
  one_side: [["sky", "0xFFFFFF"], ["one_side", "0x336699"]],
};
const layers = (list) => list.map(([id, color]) => `<visualizationLayer color="${color}"${id ? ` materialId="${id}"` : ""}/>`).join("");
const planes = Object.entries(PLANES).map(([id, list]) => `<landscape id="${id}"><animatedVisualization size="64">${layers(list)}</animatedVisualization></landscape>`).join("");
const names = Object.keys(SIZES).filter((name) => !name.endsWith("item"));
const textures = names.map((name) => `<texture id="${name}"><bitmap assetName="${name}" normalMinX="0"/><bitmap assetName="${name}_flipH" normalMaxX="0"/></texture>`).join("");
const xml = `<visualizationData><landscapeData><landscapes>${planes}</landscapes><materials>${MATERIALS}</materials><textures>${textures}</textures></landscapeData></visualizationData>`;
const assetsXml = `<assets>${Object.keys(SIZES).map((name) => `<asset name="${name}"/><asset name="${name}_flipH" source="${name}" flipH="1"/>`).join("")}</assets>`;

const assets = new Map();
Object.entries(SIZES).forEach(([name, size], index) => {
  const surface = Surface.asset(index, size, name.endsWith("item"));
  const [width, height] = size;
  const graphic = (flipH) => ({ flipH, flipV: false, width, height, offsetX: flipH ? -width : 0, offsetY: 0, nativeTexture: surface, asset: { content: surface } });
  assets.set(name, graphic(false));
  assets.set(`${name}_flipH`, graphic(true));
});

const CASES = [
  ...["hills", "one_side"].flatMap((id) => [[id, 160, 58, 0.7, 11, 0], [id, 96, 51, -0.7, 991, 37]]),
  ["hills", 224, 115, 0.7, -77215, 5], ["bricks", 60, 47, 0.7, 3, 0], ["bricks", 33, 50, -0.7, 3, 3],
  ...["borders", "center", "first", "last", "even"].flatMap((id) => [[id, 70, 61, 0.7, 5, 0], [id, 25, 20, -0.7, 5, 0]]),
];
const rasterizer = legacy.retry(() => {
  const created = new (legacy.get("LandscapeRasterizer"))();
  created.initialize(legacy.xml(xml).child("landscapeData").toArray()[0]);
  created.initializeAssetCollection({ getAsset: (name) => assets.get(name) ?? null });
  return created;
});
const results = CASES.map(([id, width, height, x, seed, offset]) => {
  const normal = new (legacy.get("Vector3d"))(x, -0.35, -0.61);
  const drawn = legacy.retry(() => legacy.get("Randomizer").setSeed(seed) ?? rasterizer.render(null, id, width * 2, height * 2, 64, normal, true, offset / 32, 0, 10, 5, 0));
  return { id, width, height, x, seed, offset, rows: drawn.texture.rows() };
});
writeFileSync(out, `${JSON.stringify({ xml, assets: assetsXml, sizes: Object.entries(SIZES), cases: results }, null, 1)}\n`);
console.log(`${results.length} planes`);
