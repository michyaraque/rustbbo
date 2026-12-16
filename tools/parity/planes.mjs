import { writeFileSync } from "node:fs";
import { loadClasses } from "./legacy.mjs";

const [root, out] = process.argv.slice(2);
const ctx = loadClasses(root, [
  "other/flash/geom/FlashPoint.js",
  "room/utils/Vector3d.js",
  "other/flash/utils/FlashProxy.js",
  "core/utils/HabboMap.js",
  "game/room/object/RoomFloorHole.js",
  "game/room/object/RoomPlaneMaskData.js",
  "game/room/object/RoomPlaneData.js",
  "game/room/object/RoomWallData.js",
  "game/room/object/RoomPlaneParser.js",
]);

const MAPS = [
  { name: "square", fixed: -1, map: "xxxxx\rx000x\r0000x\rx000x\rxxxxx\r" },
  { name: "stairs", fixed: -1, map: "xxxxxxxxxxxxx\rxxxx000000000\rxxxx000000000\rxxxx000000000\rxxxx000000000\rxxx0000000000\rxxxx000000000\rxxxx000000000\rxxxx000000000\rxxxx111100000\rxxxx222200000\rxxxx222200000\rxxxxxxxxxxxxx\r" },
  { name: "lshape", fixed: -1, map: "xxxxxxx\rx00000x\rx00000x\r000xxxx\rx00xxxx\rxxxxxxx\r" },
  { name: "holes", fixed: -1, map: "xxxxxxx\rx00000x\rx0x0x0x\r000000x\rx00000x\rxxxxxxx\r" },
  { name: "fixedwalls", fixed: 3, map: "xxxxx\rx111x\r1111x\rx111x\rxxxxx\r" },
  { name: "peninsula", fixed: -1, map: "xxxxxxxx\rx000000x\rx0xxxx0x\r00x00x0x\rx0x00x0x\rx000000x\rxxxxxxxx\r" },
];

const parse = (map) => {
  const rows = map.split("\r");
  if (rows.at(-1) === "") rows.pop();
  const width = Math.max(...rows.map((r) => r.length));
  return { rows, width, height: rows.length };
};

const v = (p) => [p.x, p.y, p.z];
const result = {};
for (const { name, fixed, map } of MAPS) {
  const { rows, width, height } = parse(map);
  const parser = new ctx.RoomPlaneParser();
  parser.initializeTileMap(width, height);
  rows.forEach((row, y) =>
    [...row].forEach((ch, x) => parser.setTileHeight(x, y, ch === "x" || ch === "X" ? -110 : parseInt(ch, 36) || 0)),
  );
  parser.initializeFromTileData(fixed);
  const planes = [];
  for (let i = 0; i < parser.planeCount; i++) {
    planes.push({
      kind: parser.getPlaneType(i),
      loc: v(parser.getPlaneLocation(i)),
      left: v(parser.getPlaneLeftSide(i)),
      right: v(parser.getPlaneRightSide(i)),
      secondary: parser.getPlaneSecondaryNormals(i).map(v),
    });
  }
  result[name] = { map, fixed, planes };
}
writeFileSync(out, JSON.stringify(result, null, 1));
console.log(Object.entries(result).map(([k, r]) => `${k}: ${r.planes.length} planes`).join(", "));
