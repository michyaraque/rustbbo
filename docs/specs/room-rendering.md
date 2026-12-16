# Room rendering spec (from reference/html5)

## Projection (room/utils/RoomGeometry.js)
Scale S = 64 (32 zoomed out). Direction (-135, 30, 0). Basis X=(0.70711,-0.70711,0), Y=(-0.35355,-0.35355,0.86603), depth D=(-0.707080,-0.707080,-0.0087265).
```
sx = S/2 * ((x-Lx) - (y-Ly))
sy = S/4 * ((x-Lx) + (y-Ly)) - S/2 * z      (+ constant from Lz)
depth = -0.707080*((x-Lx)+(y-Ly)) - 0.0087265*(0.816497*z - Lz)
```
Smaller depth = nearer. Tile (x,y) is the tile centre. Door tile gets displacement (-2000,0,0) for dir 90 or (0,-2000,0) for dir 180 on depth only.

## Heightmap → planes (game/room/object/RoomPlaneParser.js)
TILE_BLOCKED -110, TILE_HOLE -100, floor/wall thickness 0.25×mult, wall height default 3.6 (fixed+3.6 if fixed ≠ -1), max extra 20.
Door: tile with up/left/down blocked → (x+0.5,y) dir 90; up/left/right blocked → (x,y+0.5) dir 180.
Stairs: addTileTypes mask (8 NW|N|W==h+1, 4 NE|N|E, 2 SW|S|W, 1 SE|S|E, 15→0); expand to 4×4 subcells in quarter heights, corners raised by 3 on masked sides, borders interpolated, inner l+1 or l+2.
extractPlanes: greedy rectangles of equal subcell value p; rectangle cols u..m rows _..v: loc=(u/4-0.5+(m-u)/4, _/4-0.5+(v-_)/4, p/4), left=(-(m-u)/4,0,0), right=(0,-(v-_)/4,0); thickness faces where neighbour differs.
Walls: walk outline from (minX, firstY-1) with top/right/bottom/left extractors (port L446-619 literally). Wall end loc=(corner, b)+normal*0.5-dir*0.5+dir*len, left=dir*-len, right=(0,0,wallHeight+min(20,floorHeight)-b). Each wall also adds a landscape plane with the same geometry; caps of thickness 0.25×mult.

## Planes
normal = cross(left,right); cull if cos(directionAxis, normal) > -0.001.
Floor colour: top 0xFFFFFF, +x face 0xBBBBBB, +y face 0xDDDDDD. Wall: p.y>0 0xFFFFFF (right wall), p.y==0 0xCCCCCC (left wall), else/top 0x999999.
Depth: max corner depth − origin depth; floor −(loc.z+min(0,left.z,right.z))*8; landscape +0.02; relativeDepth floor +1000.1, wall +1000.5.
Texture: rasterized axis-aligned W×H then mapped C→B (−left) along u and C→D (−right) along v. Floor W = 32·|left| px at 64, H = 32·|right|; wall W = 32·|left|, H = 32·height. Floor texture offset frac(loc.x+left.x+0.5)·32, frac(loc.y+right.y+0.5)·32.
Material cell matrix chosen by plane normal in camera coords: floor (0,0.866,-0.5), left wall (0.707,-0.354,-0.612), right wall (-0.707,-0.354,-0.612). Default types floor "111", wall "201", landscape "1"; fallback "default". Layer colour multiplies. Sprite colour × room background.

## Sprites
Object screen pos: project loc, round x/y; non-integer x/y use the depth of the rounded tile. depth = s.z + |s.x|·12e-8. px = s.x + W/2 + offsetX, py = s.y + H/2 + offsetY. sortZ = depth + relativeDepth + 37e-12·index; draw largest sortZ first.
Furni layer relativeDepth (z/-1000 - i·0.001)·√0.5; shadow 1; avatar −0.01 (lay −0.409); avatar shadow 1; planes ≥1000.
Furni update every 41 ms; avatar frames every 2 ticks.

## Avatar
offsetX = trunc(-S/2 + off.x - (imgW - S)/2), offsetY = trunc(-imgH + S/4 + off.y + (sit|lay ? S/2 : 0)). Shadow h_std_sd_1_0_0 at (-17, 10) alpha 50.
Walk: 500 ms linear from current to target per UserUpdate. Direction index = trunc(((deg + 22.5) % 360)/45) where deg = dir·45.

## Picking
Hit sprites front to back, pixel alpha ≥128, ignoreMouse layers never. Floor tile: invert projection on plane; tile = trunc(P + 0.499). Closed form at S=64 for height h: x−y = (sx−cx)/32, x+y = (sy−cy+32h)/16.

## Camera
World origin at (W/2, H/2) + screen offset; centre room if it fits, else follow own avatar with dead zones; eased at 8 px/frame.
