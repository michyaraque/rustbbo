use std::sync::Arc;

use glam::DVec3;

use super::drawing::Randomizer;
use super::{Cell, Column, Matrix, Repeat, RoomAssets, RoomMaterials, Section, VisualLayer};
use crate::planes::PlaneKind;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Area {
    pub x: i32,
    pub y: i32,
    pub width: i32,
    pub height: i32,
}

impl Area {
    pub fn new(x: i32, y: i32, width: i32, height: i32) -> Self {
        Self { x, y, width, height }
    }

    pub fn intersection(self, other: Self) -> Option<Self> {
        let (x, y) = (self.x.max(other.x), self.y.max(other.y));
        let (right, bottom) = ((self.x + self.width).min(other.x + other.width), (self.y + self.height).min(other.y + other.height));
        (x < right && y < bottom).then(|| Self::new(x, y, right - x, bottom - y))
    }

    pub fn union(self, other: Self) -> Self {
        let (x, y) = (self.x.min(other.x), self.y.min(other.y));
        let (right, bottom) = ((self.x + self.width).max(other.x + other.width), (self.y + self.height).max(other.y + other.height));
        Self::new(x, y, right - x, bottom - y)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Texture {
    pub source: Arc<str>,
    pub size: (i32, i32),
    pub flip: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Piece {
    pub texture: Option<Texture>,
    pub color: u32,
    pub area: Area,
    pub from: (i32, i32),
}

impl Piece {
    pub fn within(&self, bounds: Area) -> Option<Self> {
        let area = self.area.intersection(bounds)?;
        let from = (self.from.0 + area.x - self.area.x, self.from.1 + area.y - self.area.y);
        Some(Self { texture: self.texture.clone(), color: self.color, area, from })
    }

    pub fn moved(&self, x: i32, y: i32) -> Self {
        let area = Area { x: self.area.x + x, y: self.area.y + y, ..self.area };
        Self { texture: self.texture.clone(), area, ..*self }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PlaneTexture<'a> {
    pub kind: PlaneKind,
    pub type_id: &'a str,
    pub scale: u16,
    pub normal: DVec3,
    pub size: (i32, i32),
    pub offset: (i32, i32),
    pub seed: i32,
    pub textured: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MissingTexture;

struct Strip {
    width: i32,
    height: i32,
    pieces: Vec<Piece>,
}

struct Rasterizer<'a, S> {
    section: &'a Section,
    assets: &'a RoomAssets,
    normal: DVec3,
    offset: (i32, i32),
    color: u32,
    random: Randomizer,
    sizes: S,
}

impl<S: FnMut(&Arc<str>) -> Option<(i32, i32)>> Rasterizer<'_, S> {
    fn texture(&mut self, name: &Arc<str>) -> Result<Texture, MissingTexture> {
        let asset = self.assets.resolve(name);
        let size = (self.sizes)(&asset.source).ok_or(MissingTexture)?;
        Ok(Texture { source: asset.source, size, flip: asset.flip })
    }

    fn cell_texture(&mut self, cell: &Cell) -> Result<Option<Texture>, MissingTexture> {
        let section = self.section;
        section.bitmap(&cell.texture, self.normal).map(|name| self.texture(name)).transpose()
    }

    fn cell_height(&mut self, cell: &Cell) -> Result<i32, MissingTexture> {
        Ok(self.cell_texture(cell)?.map_or(0, |texture| texture.size.1))
    }

    fn cells_height(&mut self, cells: &[Cell]) -> Result<i32, MissingTexture> {
        cells.iter().map(|cell| self.cell_height(cell)).sum()
    }

    fn cell(&mut self, cell: &Cell, from: (i32, i32)) -> Result<Option<Strip>, MissingTexture> {
        let Some(texture) = self.cell_texture(cell)? else { return Ok(None) };
        let (width, height) = texture.size;
        let from = (from.0 % width.max(1), from.1 % height.max(1));
        let mut pieces = vec![Piece { texture: Some(texture), color: self.color, area: Area::new(0, 0, width, height), from }];
        let mut bounds = pieces[0].area;
        if cell.extra_count > 0 && !cell.extras.is_empty() {
            let picked = self.random.distinct(cell.extra_count, cell.extra_count.max(cell.offsets.len()));
            for (index, name) in cell.extras.iter().cycle().take(cell.extra_count.min(cell.offsets.len())).enumerate() {
                let Some(&(x, y)) = picked.get(index).and_then(|&at| cell.offsets.get(at)) else { continue };
                let extra = self.texture(name)?;
                let registration = self.assets.resolve(name).registration;
                let shift = if extra.flip { extra.size.0 } else { 0 };
                let left = ((x - registration.0 + shift) >> 1 << 1) - shift;
                let area = Area::new(left, y - registration.1, extra.size.0, extra.size.1);
                bounds = bounds.union(area);
                pieces.push(Piece { texture: Some(extra), color: self.color, area, from: (0, 0) });
            }
        }
        Ok(Some(Strip { width: bounds.width, height: bounds.height, pieces }))
    }

    fn stack<'c>(
        &mut self,
        strip: &mut Strip,
        cells: impl Iterator<Item = &'c Cell>,
        mut at: i32,
        down: bool,
        from: (i32, i32),
    ) -> Result<i32, MissingTexture> {
        let bounds = Area::new(0, 0, strip.width, strip.height);
        for cell in cells {
            let Some(drawn) = self.cell(cell, from)? else { continue };
            if !down {
                at -= drawn.height;
            }
            strip.pieces.extend(drawn.pieces.iter().filter_map(|piece| piece.moved(0, at).within(bounds)));
            if down {
                at += drawn.height;
            }
            if (down && at >= strip.height) || (!down && at <= 0) {
                break;
            }
        }
        Ok(at)
    }

    fn fill(&mut self, strip: &mut Strip, cell: Option<&Cell>, mut at: i32, end: i32) -> Result<(), MissingTexture> {
        while at < end {
            let next = self.stack(strip, cell.into_iter(), at, true, (0, 0))?;
            if next == at {
                break;
            }
            at = next;
        }
        Ok(())
    }

    fn column(&mut self, column: &Column, height: i32) -> Result<Strip, MissingTexture> {
        let cells = column.cells.as_slice();
        let height = if column.repeat == Repeat::Once { self.cells_height(cells)?.max(1) } else { height };
        let mut strip = Strip { width: column.width, height, pieces: Vec::new() };
        let (first, last) = (cells.first(), cells.last());
        match column.repeat {
            Repeat::Once => {
                self.stack(&mut strip, cells.iter(), 0, true, (0, 0))?;
            }
            Repeat::Borders => {
                let middle = if cells.len() > 1 { &cells[1..cells.len() - 1] } else { &[] };
                let bottom = last.map_or(Ok(0), |cell| self.cell_height(cell))?;
                let at = self.stack(&mut strip, middle.iter(), 0, true, (0, 0))?;
                self.fill(&mut strip, first, at, height - bottom)?;
                if bottom > 0 {
                    self.stack(&mut strip, last.into_iter(), height - bottom, true, (0, 0))?;
                }
            }
            Repeat::Center => self.centre(&mut strip, cells)?,
            Repeat::First => {
                let at = self.stack(&mut strip, cells.iter(), 0, true, (0, 0))?;
                self.fill(&mut strip, first, at, height)?;
            }
            Repeat::Last => {
                let mut at = self.stack(&mut strip, cells.iter().rev(), height, false, (0, 0))?;
                while at > 0 {
                    let next = self.stack(&mut strip, last.into_iter(), at, false, (0, 0))?;
                    if next == at {
                        break;
                    }
                    at = next;
                }
            }
            Repeat::All | Repeat::Random => {
                let mut at = 0;
                while at < height {
                    let next = self.stack(&mut strip, cells.iter(), at, true, self.offset)?;
                    if next == at {
                        break;
                    }
                    at = next;
                }
            }
        }
        Ok(strip)
    }

    fn centre(&mut self, strip: &mut Strip, cells: &[Cell]) -> Result<(), MissingTexture> {
        let half = cells.len() / 2;
        let middle = if cells.len() % 2 == 1 { &cells[half..=half] } else { &[] };
        let top = self.stack(strip, cells[..half].iter(), 0, true, (0, 0))?;
        let below = cells.get(half + 1..).unwrap_or_default();
        let bottom = self.stack(strip, below.iter().rev(), strip.height, false, (0, 0))?;
        let (free, tall) = (bottom - top, self.cells_height(middle)?);
        if tall > 0 && free > 0 {
            let count = (free + tall - 1) / tall;
            let mut at = top + ((free - count * tall).div_euclid(2)).max(0);
            for _ in 0..count.max(1) {
                at = self.stack(strip, middle.iter(), at, true, (0, 0))?;
            }
        }
        Ok(())
    }

    fn matrix(&mut self, matrix: &Matrix, (width, height): (i32, i32), out: &mut Vec<Piece>) -> Result<(), MissingTexture> {
        let strips = matrix.columns.iter().map(|column| self.column(column, height)).collect::<Result<Vec<Strip>, _>>()?;
        if strips.is_empty() {
            return Ok(());
        }
        let bounds = Area::new(0, 0, width, height);
        let mut place = |strip: &Strip, x: i32| {
            let y = if matrix.bottom_aligned { height - strip.height } else { 0 };
            out.extend(strip.pieces.iter().filter_map(|piece| piece.moved(x, y).within(bounds)));
        };
        let total = |strips: &[Strip]| strips.iter().map(|strip| strip.width).sum::<i32>();
        let mut rightwards = |strips: &mut dyn Iterator<Item = &Strip>, mut x: i32| {
            for strip in strips {
                place(strip, x);
                x += strip.width;
            }
            x
        };
        let count = strips.len();
        match matrix.repeat {
            Repeat::Random => {
                let mut x = 0;
                while x < width {
                    x = rightwards(&mut strips.get(self.random.column(count)).into_iter(), x);
                }
            }
            Repeat::Borders if count > 2 => {
                let middle = &strips[1..count - 1];
                let start = ((width - total(middle)) / 2).max(0);
                let mut right = rightwards(&mut middle.iter(), start);
                let mut left = start;
                while left > 0 {
                    left -= strips[0].width;
                    rightwards(&mut strips[..1].iter(), left);
                }
                while right < width {
                    right = rightwards(&mut strips[count - 1..].iter(), right);
                }
            }
            Repeat::Center => {
                let half = count / 2;
                let (left, right) = (&strips[..half], &strips[half + count % 2..]);
                let middle = &strips[half..half + count % 2];
                let free = width - total(left) - total(right);
                let start = total(left) + ((free - total(middle)).div_euclid(2)).max(0);
                rightwards(&mut left.iter(), 0);
                let mut x = start;
                while x < start + free && !middle.is_empty() {
                    x = rightwards(&mut middle.iter(), x);
                }
                rightwards(&mut right.iter(), width - total(right));
            }
            Repeat::First => {
                let mut x = rightwards(&mut strips.iter(), 0);
                while x < width {
                    x = rightwards(&mut strips[..1].iter(), x);
                }
            }
            Repeat::Last => {
                let mut x = width - total(&strips);
                rightwards(&mut strips.iter(), x);
                while x > 0 {
                    x -= strips[count - 1].width;
                    rightwards(&mut strips[count - 1..].iter(), x);
                }
            }
            Repeat::All | Repeat::Once | Repeat::Borders => {
                let mut x = 0;
                while x < width {
                    x = rightwards(&mut strips.iter(), x);
                }
            }
        }
        Ok(())
    }

    fn layer(&mut self, layer: &VisualLayer, size: (i32, i32), textured: bool, out: &mut Vec<Piece>) -> Result<(), MissingTexture> {
        self.color = layer.color;
        let whole = Piece { texture: None, color: layer.color, area: Area::new(0, 0, size.0, size.1), from: (0, 0) };
        let Some(id) = layer.material.as_deref().filter(|id| self.section.materials.contains_key(*id)) else {
            out.push(whole);
            return Ok(());
        };
        let section = self.section;
        let Some(matrix) = section.matrix(id, self.normal) else { return Ok(()) };
        if !textured {
            out.push(whole);
            return Ok(());
        }
        self.matrix(matrix, size, out)
    }
}

impl RoomMaterials {
    pub fn pieces(
        &self,
        plane: PlaneTexture,
        assets: &RoomAssets,
        sizes: impl FnMut(&Arc<str>) -> Option<(i32, i32)>,
    ) -> Result<Vec<Piece>, MissingTexture> {
        let section = self.section(plane.kind);
        let size = (plane.size.0.max(1), plane.size.1.max(1));
        let random = Randomizer::new(plane.seed);
        let mut rasterizer = Rasterizer { section, assets, normal: plane.normal, offset: plane.offset, color: 0, random, sizes };
        let mut pieces = Vec::new();
        for layer in section.visual_layers(plane.type_id, plane.scale) {
            rasterizer.offset = (plane.offset.0, plane.offset.1 + layer.offset);
            rasterizer.layer(layer, size, plane.textured, &mut pieces)?;
        }
        Ok(pieces)
    }
}
