# Asset spec (from reference/html5)

## .hab container (tools/hab.mjs, runtime/assets/AssetBundleArchive.js)
Little-endian header: "HAB\0", u16 version=1, u16 flags=1, u32 packedIndexLen, u32 indexLen (≤64 MiB), u32 payloadLen; then zlib(index JSON) then payload; total = 20+packed+payload.
Index: `{format:"hab",version,name,manifest?,aliases?[{name,ref,mimeType,params}],entries[{name,mimeType,offset,storedLength,originalLength,compression:"deflate"|"none",params{offset:"x,y"|region:"x,y,w,h"}}]}`. Entry bytes = payload[offset..+stored], zlib-inflate if deflate.
Unpacked source (src/assets/<b>/, src/include/<b>/): bundle.json `{meta, entries[{name,file,mimeType,params}]}` + one file per entry (+ manifest.xml).
URLs ending .swf are rewritten to .hab; local bundles at bundles/<kebab>.hab.

## Furni / figure library JSON (inside .hab with a PNG)
Keys: name, logicType, visualizationType, assets{name:{x,y,source?,flipH?,flipV?,usesPalette?}}, aliases{name:{link,flipH,flipV}}, palettes, logic{model{dimensions{x,y,z,centerZ},directions[deg]}}, visualizations[{size,layerCount,angle,layers{id:{z,alpha,x,y,ink,tag,ignoreMouse}},directions{id:{layers?}},colors{id:{layers{id:{color int}}}},postures,gestures,animations{id:{transitionTo?,transitionFrom?,immediateChangeFrom?,randomStart?,layers{id:{loopCount,frameRepeat,random,frameSequences{id:{loopCount,random,frames{id:{id,x,y,randomX,randomY,offsets}}}}}}}}}], spritesheet{frames{key:{frame{x,y,w,h},sourceSize,spriteSourceSize}},meta{image}}.
All keyed maps are iterated in numeric key order.
Spritesheet lookup for asset K: src = follow .source (≤8 hops); frame key "{json.name}_{src}", then "{imageBase}_{src}", then "{src}". Asset offset after flip: flipH ? w + x : x.
Drawing: offsetX = -x; flipped: offsetX = x - w. Sprite top-left = anchor + offset.

## Visualization semantics
- Size: nearest by ratio; 1 = icon (`{type}_icon_{letter}`).
- Layer defaults: ink normal, alpha 255, x/y/z 0; direction overrides copy defaults.
- relativeDepth = (z/-1000 - layer*0.001)*sqrt(0.5); shadow `sd` depth 1*sqrt(.5), alpha 48. Smaller depth draws in front.
- ink: ADD=1 SUBTRACT=2 DARKEN=3 DIFFERENCE=4 MULTIPLY=5 INVERT=6 SCREEN=7.
- colors[colorId].layers[id] tint 0xRRGGBB; colorId = N from classname `base*N`.
- direction id = trunc(((deg%360+360 + angle/2)%360)/angle); missing → nearest defined.
- Asset name `{type}_{size}_{letter}_{dir}_{frame}`, letter a..z, shadow `sd`; missing asset hides the layer.
- Animation id = state; transitionTo N → 1_000_000+N, transitionFrom N → 2_000_000+N. Tick 41 ms. frame = trunc(tick/frameRepeat) over concatenated sequences; loopCount default 1, ≤0 forever.
- Vis types: furniture_static/_label/_region/_gift_wrapped/_billboard/_background/_stickie static; furniture_animated/_poster/_habbowheel/_bottle/tile_cursor and other furniture_* animated; pet_animated; room.

## URLs
- Furni: `{flash.dynamic.download.url}{flash.dynamic.download.name.template}` with %typeid% (class without *N) and %revision% (furnidata revision); typical `https://images.habbo.com/dcr/hof_furni/<rev>/<class>.hab`. Posters: `poster` + extradata.
- Figure libs: `{flash.dynamic.avatar.download.url}{flash.dynamic.avatar.download.name.template}` (%libname%, %revision%); figuremap from `flash.dynamic.avatar.download.configuration` `<map><lib id revision><part id type/>`. Mandatory hh_human_body, hh_human_item. effectmap.xml, HabboAvatarActions.xml under the avatar URL.
- Gamedata from the hotel site `https://www.habbo.{hotel}`; `{site}/gamedata/hashes2` → `{hashes:[{name,url,hash}]}`, fetch `{url}/{hash}`. Names: external_texts, external_variables, furnidata, productdata, figurepartlist (XML). external_* are key=value lines with ${key} interpolation.
- furnidata JSON: roomitemtypes.furnitype[] / wallitemtypes.furnitype[] with id, classname, revision, name, xdim, ydim, partcolors, …; furnitype may be a single object.

## Avatar
- Figure `hd-195-19.hr-…`: type-set-colors. figuredata settype[type].set[id].part[] (type,id,colorindex); colorindex k uses colors[k-1] from palette[settype.paletteid]; tint is multiply.
- Asset `{h|sh}_{action}_{part}_{id}_{dir}_{frame}`; fallbacks: frame 0, std same frame, std frame 0; aliases ≤6 hops.
- Dirs 4,5,6 use 2,1,0 mirrored (flipped-set-type swaps left/right parts).
- Image top-left = regPoint - offset.
- Built-in XML in src/assets/avatar-render-lib: HabboAvatarGeometry/PartSets/Animation/Figure.

## Room content (src/assets/room-content/room_visualization.xml)
wallData/floorData/landscapeData: walls|floors|landscapes by id (server value, fallback "default") → visualization size → visualizationLayer materialId color offset align; materials → materialCellMatrix (repeatMode, normalMin/MaxX/Y) → materialCellColumn (width, repeatMode) → materialCell textureId; textures → bitmap assetName (+normal ranges). maskData door masks. Ints use parseInt(v,0) (0x hex). Textures `{wall|floor}_texture_{size}_{n}_{name}`.
Images are plain PNG (straight alpha).
