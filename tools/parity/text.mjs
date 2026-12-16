import { readFileSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { gzipSync } from "node:zlib";
import vm from "node:vm";

const [root, out] = process.argv.slice(2);
const lib = join(root, "code/lib");
const fonts = join(root, "assets/window-manager-com");

const context = vm.createContext({ console, atob, __name: (f) => f });
for (const file of [
  "roundTiesEven.js",
  "air32ComponentMaskInverse.js",
  "float32BitsView.js",
  "float32FromBitsView.js",
  "fround.js",
  "oneThirdBias.js",
  "csmTable0.js",
  "rasterizeAir32NormalImp1.js",
  "defaultQuadraticFlatness.js",
  "defaultNormalTextOptions.js",
  "glyphAdvanceCache.js",
  "layoutNativeText.js",
  "nativeFontBundleFormat.js",
  "Air32NativeTextRenderer.js",
]) {
  vm.runInContext(readFileSync(join(lib, file), "utf8"), context, { filename: file });
}

const renderers = new Map();
const renderer = (asset) => {
  if (!renderers.has(asset)) {
    const bundle = JSON.parse(readFileSync(join(fonts, `${asset}_air51.bin`), "utf8"));
    const font = context.prepareAir32NativeBundle(bundle);
    renderers.set(asset, new context.Air32NativeTextRenderer(font));
  }
  return renderers.get(asset);
};

const STRINGS = ["Click here to chat...", "Navigator", "Aquamarine Double Bed", "Ignore", "0123456789"];
const SIZES = [9, 11, 12, 13];
const PROFILES = [
  { asset: "ubuntu_regular", antiAliasType: "advanced", sharpness: 80, thickness: -15 },
  { asset: "ubuntu_bold", antiAliasType: "advanced", sharpness: 80, thickness: -15 },
  { asset: "volter", antiAliasType: "normal", stageQuality: "low" },
  { asset: "volterb", antiAliasType: "normal", stageQuality: "low" },
];
const EXTRA = [
  { asset: "ubuntu_regular", antiAliasType: "advanced", text: "Navigator", size: 12, color: 0xffffff },
  { asset: "ubuntu_bold", antiAliasType: "advanced", text: "Ignore", size: 11, sharpness: 0, thickness: 0 },
  { asset: "ubuntu_regular", antiAliasType: "advanced", text: "Aquamarine Double Bed", size: 11, textAlign: "center" },
  { asset: "volter", antiAliasType: "advanced", text: "Click here to chat...", size: 9 },
  { asset: "volter", antiAliasType: "normal", stageQuality: "high", text: "Navigator", size: 9 },
  { asset: "ubuntu_bold", antiAliasType: "advanced", text: "Room info", size: 12, color: 0x3366cc },
  { asset: "ubuntu_regular", antiAliasType: "advanced", text: "Pick up", size: 11, underline: true, sharpness: 80, thickness: -15 },
  { asset: "volterb", antiAliasType: "advanced", text: "Habbo Club", size: 9, color: 0xffffff },
];

const cases = [];
for (const profile of PROFILES)
  for (const size of SIZES) for (const text of STRINGS) cases.push({ ...profile, size, text });
cases.push(...EXTRA);

const result = cases.map((c) => {
  const options = {
    size: c.size,
    color: c.color ?? 0,
    antiAliasType: c.antiAliasType,
    gridFitType: "pixel",
    thickness: c.thickness ?? 0,
    sharpness: c.sharpness ?? 0,
    kerning: true,
    letterSpacing: 0,
    textAlign: c.textAlign ?? "left",
    fontStyle: "normal",
    stageQuality: c.stageQuality ?? "high",
    renderingPipeline: "habbo-retained",
    textDecoration: c.underline ? "underline" : null,
    rasterCache: { entries: new Map(), bytes: 0 },
  };
  const r = renderer(c.asset).render(c.text, options);
  return {
    asset: c.asset,
    text: c.text,
    size: c.size,
    color: options.color,
    antiAliasType: c.antiAliasType,
    stageQuality: options.stageQuality,
    sharpness: options.sharpness,
    thickness: options.thickness,
    textAlign: options.textAlign,
    underline: c.underline ?? false,
    width: r.width,
    height: r.height,
    baseline: r.baseline,
    ascent: r.ascent,
    descent: r.descent,
    textWidth: r.textWidth,
    fieldWidth: r.fieldWidth,
    pixels: Buffer.from(r.retainedPixels).toString("base64"),
  };
});
writeFileSync(out, gzipSync(JSON.stringify(result), { level: 9 }));
console.log(`${result.length} cases`);
