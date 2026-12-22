export const FIGURES = {
  plain: "hd-180-1.hr-100-40.ch-3030-66.lg-280-90.sh-300-91",
  gown: "hd-620-10.hr-3044-34.ch-3528-110-66.lg-715-91.sh-907-66",
  hat: "hr-3012-61.hd-3091-1372.ch-3015-110.lg-3006-1325-67.sh-3027-67-1409.ha-3440-0",
  helmet: "hr-3025-35.hd-3536-8-14.ch-3529-90-91.lg-3201-66-90.sh-3068-91-66.ha-3452-0.he-1609-90",
  loaded: "ch-4218-90.hd-5316-12-1.hr-3322-36.lg-3116-91-66.sh-3115-66-91.ha-3409-90-66.he-3324-91-90.ea-3388-66-90.fa-3378-90-91.ca-3702-66-91.wa-3427-91-66.cc-3509-91-90.cp-3119-66.pt-6266-90.mc-3360-91",
  coat: "hd-190-14.hr-3357-31.ch-3498-91.lg-3364-66-90.sh-3338-90.cc-3448-0.cp-5873-91.wa-3074-90-66.ca-3423-90-91",
  cape: "hd-3096-21.hr-3056-1394.ch-3199-67.lg-3019-110.sh-3035-1325.cc-4305-0.ca-3151-110-67.ea-3148-1325-110.wa-3212-67-110",
  dress: "hd-626-10.hr-6508.ch-5071-0.lg-3355-90-91.sh-740-90.fa-3471-0.ea-1404-91.he-3645.mc-5895-0",
  mask: "hd-4015-8.hr-3811-40.ch-3446-0.lg-3864-0.sh-5032-0.fa-6232-90.ea-6330-90-91.pt-6069-0.mc-6562-66",
  bare: "hd-6157-1-8.lg-4312.wa-5123-66.ea-3639.fa-5492-90-91.ha-3298-66-90",
  odd: "hr-3025.hd-180-99999.ch-3030-66-90.lg-1-90.sh-300-.zz-5-1.ha-1010-x-91.wa-2012",
};

const EIGHT = [0, 1, 2, 3, 4, 5, 6, 7];
const cross = (base, ...axes) => axes.reduce((all, axis) => all.flatMap((test) => axis.map((extra) => ({ ...test, ...extra }))), [base]);
const each = (key, values) => values.map((value) => ({ [key]: value }));

const POSTURES = each("posture", ["std", "mv", "sit", "lay"]);
const ACTS = [
  { expression: 1 },
  { expression: 2 },
  { expression: 3 },
  { expression: 4 },
  { expression: 5 },
  { expression: 6 },
  { expression: 7 },
  { expression: 67 },
  { gesture: 1 },
  { gesture: 2 },
  { gesture: 3 },
  { gesture: 4 },
  { talk: true },
  { sleep: true },
  { sign: 3 },
  { sign: 14 },
  { carry: 1 },
  { carry: 5, use: true },
  { carry: 1000 },
  { dance: 1 },
  { dance: 2 },
  { dance: 3 },
  { dance: 4 },
];
const MIXED = [
  { posture: "mv", carry: 3, talk: true, gesture: 1 },
  { posture: "sit", expression: 1, carry: 2 },
  { posture: "lay", sleep: true },
  { posture: "lay", talk: true, gesture: 2 },
  { posture: "mv", dance: 3 },
  { posture: "sit", dance: 1 },
  { expression: 1, dance: 2 },
  { talk: true, sleep: true, sign: 1 },
  { posture: "sit", expression: 3 },
];
const OVERRIDDEN = [
  { fx: 97, expression: 8 },
  { fx: 97, expression: 9 },
  { fx: 77, expression: 10 },
  { fx: 101, expression: 1 },
  { fx: 107, sign: 2 },
  { fx: 107, sign: 2, posture: "sit" },
  { fx: 170, posture: "lay" },
];
const TURNED = each("dir", [[2, 3], [2, 1], [4, 5], [6, 7], [0, 7], [3, 4]]);

const SAMPLED = [2, 3, 5, 6, 11, 13, 17, 19, 24, 29, 77, 97, 101, 107, 134, 170, 186, 229, 248];
export const CASES = (figures, effectmap, cached, full = process.env.AVATAR_CASES === "full") => {
  const names = Object.keys(figures);
  const looks = full ? names : ["loaded", "helmet"];
  const effects = [...effectmap].filter(([id, libs]) => /^\d+$/.test(id) && libs.every((lib) => cached.has(lib))).map(([id]) => Number(id));
  const shown = full ? effects : SAMPLED.filter((id) => effects.includes(id));
  const wide = full ? EIGHT : [1, 2, 4, 7];
  const frames = each("frame", full ? [1, 2, 3, 4, 7, 12] : [1, 3]);
  return [
    ...cross({}, each("figure", names), each("dir", EIGHT)),
    ...cross({}, each("figure", looks), POSTURES, each("dir", EIGHT), each("scale", ["h", "sh"]), full ? frames : each("frame", [2])),
    ...cross({}, each("figure", full ? looks : ["loaded"]), ACTS, each("dir", wide), frames),
    ...cross({}, each("figure", ["coat"]), MIXED, [...each("dir", wide), ...TURNED], full ? frames : each("frame", [2])),
    ...cross({}, each("figure", ["plain"]), [{}, { talk: true }, { sleep: true }, { expression: 3 }], TURNED),
    ...cross({}, each("figure", full ? ["loaded", "dress", "hat"] : ["coat"]), each("fx", shown), each("dir", wide), frames),
    ...cross({}, each("figure", ["plain"]), each("fx", shown), [{ posture: "mv" }, { posture: "sit" }, { carry: 1 }, { dir: [2, 3] }, { scale: "sh" }]),
    ...cross({}, each("figure", ["coat"]), OVERRIDDEN, each("dir", wide)),
  ];
};
