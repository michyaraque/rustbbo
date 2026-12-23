# Avatar composition spec (from reference/html5, scale "h")

## Data
- Built into the client (fetch from the client assets source): avatar-render-lib/HabboAvatarGeometry.xml, HabboAvatarPartSets.xml, HabboAvatarAnimation.xml, action_offset_lay.xml.
- From the avatar CDN: HabboAvatarActions.xml, figuremap.xml, figure libraries `{lib}.hab`. figuredata from gamedata `figurepartlist` (XML), never from `figurepartlist_json`: that file writes the hex colours that look like numbers as numbers (`1234e5` → `1.234E8`), and their digits are lost.

## Draw order (body parts, paint order back to front), body direction, vertical/sitting
| dir | order |
|---|---|
| 0 | leftarm, petl, bottom, rightitem, leftitem, torso, behind, head, rightarm, petr, top |
| 1 | leftarm, petl, bottom, rightitem, leftitem, behind, torso, head, rightarm, petr, top |
| 2 | bottom, leftarm, petl, behind, torso, head, rightitem, leftitem, rightarm, petr, top |
| 3 | bottom, behind, torso, head, rightitem, leftitem, rightarm, petr, leftarm, petl, top |
| 4 | bottom, rightarm, petr, behind, torso, head, rightitem, leftitem, leftarm, petl, top |
| 5 | rightarm, petr, bottom, rightitem, leftitem, behind, torso, head, leftarm, petl, top |
| 6 | rightarm, petr, bottom, rightitem, leftitem, torso, behind, head, leftarm, petl, top |
| 7 | rightarm, petr, leftarm, petl, bottom, rightitem, leftitem, torso, head, behind, top |
Horizontal (lay) dir 2: leftarm, petl, bottom, torso, head, rightitem, leftitem, rightarm, petr, top; dir 4: rightarm, petr, bottom, torso, head, rightitem, leftitem, leftarm, petl, top.
Derivation: rotate bodypart (x,y,z) about Y by angle [45,90,135,180,225,270,315,0][dir]; z' = x·sin + z·cos; dist = min(|10 − z' − r|, |10 − z' + r|); stable sort ascending; petl before leftarm, petr before rightarm; paint from last to first.

## Items inside a body part (paint order)
- vertical torso: bds, bd, sh, lg, ss, ch, cp, wa, cc, mc, pt, ca
- sitting torso: bds, bd, lg, ch, ss, sh, cp, wa, cc, mc, pt, ca
- horizontal torso: bds, bd, ch, cp, ss, lg, sh, wa, cc, mc, pt, ca
- head: hd, fc, ey, hr, hrb, fa, ea, ha, he
- leftarm: lhs, lh, ls, lc, mcl; rightarm: rhs, rh, rs, rc, mcr; top: mco; bottom: mcu; leftitem: li; rightitem: ri
Head uses the head direction; every other body part the body direction.

## Parts from the figure
Figure `type-set-color-color`. For each type in figure order: settype → palette; set.parts (same type: higher index first); set.hiddenlayers hide types. Part colour = palette.colors[colors[colorindex−1]] when colorindex>0; `ey` never tinted. Multiply tint.
hd sets carry bd/hd/lh/rh/fc/ey so skin reaches body and hands.

## Actions per body part
- std: all body parts std (Default, 8 frames, apd std).
- walk (mv): torso, arms, top, bottom, head use Move (4 frames, apd wlk); items stay std.
- sit: torso/top/bottom use Sit (apd sit); head and arms stay std; geometry sitting.
- lay: everything Lay (apd lay); geometry horizontal; direction forced to 4 if body dir 0 else 2.
Frame = frames[counter % len].number (parts not animated → 0). Counter +1 every 82 ms (2 ticks of 41 ms), runs while standing too.

## Asset names and fallback
`h_{apd}_{type}_{id}_{dir}_{frame}`; aliases ≤6 hops; try (apd,frame), (apd,0), (base,frame), (base,0); base = lay for horizontal else std.
Dir 7 skips fc and ey. Dirs 4,5,6: normal parts use dir 2,1,0 with the flipped-set-type (rh↔lh, rhs↔lhs, rs↔ls, rc↔lc, mcr↔mcl, ptr↔ptl) and are mirrored; exceptions ri, li, cp (and wave/drink/blow/sign arms) keep dir 4-6 unmirrored with x +65.

## Placement in the canvas (vertical 90×130, regPoint (13,0); horizontal 128×80, dx 30, regPoint (32,0))
```
y = R.y + dy + (H − 16) − oy
not flipped:            x = R.x + dx − ox
flipped normal part:    x = R.x + dx + K + ox − w   (mirrored)
flipped exception part: x = R.x + dx + K − 65 − ox
K = 67, or 0 when the body part's apd is lay
```
(ox, oy) = asset x/y from the library JSON.

## Placement in the room
offsetX = trunc(−S/2 + t0 − (W − S)/2), offsetY = trunc(−H + S/4 + t1 + (sit|lay ? S/2 : 0)); W,H canvas size; t = action offsets (lay: h dir 2 [22,17,−0.9], dir 4 [−17,17,−0.9]). Shadow h_std_sd_1_0_0 at (−17, 10) alpha 50 for stand/walk/sit-can-stand. Direction = trunc(((deg − 135 + 22.5 + 360) % 360)/45) with deg the room angle (server dir·45 + 135 makes it the server dir).
