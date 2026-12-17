use crate::wire::{Reader, WireError, WireResult, Writer};

pub const LABEL_DEFAULT_COLOR: i32 = 4278912;
pub const LABEL_VISIBILITY_EVERYONE: i32 = 0;
pub const LABEL_VISIBILITY_WIRED_INSPECTORS: i32 = 1;
const TYPE_LABEL: i32 = 0;
const TYPE_REGION: i32 = 1;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FurnitureLabel {
    pub furniture_id: i32,
    pub text: String,
    pub bubble_color: i32,
    pub visibility: i32,
    pub always_open: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RegionArea {
    pub x: i32,
    pub y: i32,
    pub width: i32,
    pub height: i32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FurnitureRegion {
    pub furniture_id: i32,
    pub title: String,
    pub description: String,
    pub x_offset: i32,
    pub y_offset: i32,
    pub min_width: i32,
    pub min_height: i32,
    pub color: String,
    pub areas: Vec<RegionArea>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LabelEntry {
    Label(FurnitureLabel),
    Region(FurnitureRegion),
}

impl LabelEntry {
    pub fn furniture_id(&self) -> i32 {
        match self {
            Self::Label(l) => l.furniture_id,
            Self::Region(r) => r.furniture_id,
        }
    }

    fn parse(r: &mut Reader) -> WireResult<Self> {
        let kind = r.int()?;
        let furniture_id = r.int()?;
        let text = r.string()?;
        match kind {
            TYPE_LABEL => Ok(Self::Label(FurnitureLabel {
                furniture_id,
                text,
                bubble_color: r.int()?,
                visibility: r.int()?,
                always_open: r.bool()?,
            })),
            TYPE_REGION => {
                let description = r.string()?;
                let (x_offset, y_offset, min_width, min_height) = (r.int()?, r.int()?, r.int()?, r.int()?);
                let color = r.string()?;
                let areas = counted(r, |r| Ok(RegionArea { x: r.int()?, y: r.int()?, width: r.int()?, height: r.int()? }))?;
                Ok(Self::Region(FurnitureRegion {
                    furniture_id,
                    title: text,
                    description,
                    x_offset,
                    y_offset,
                    min_width,
                    min_height,
                    color,
                    areas,
                }))
            }
            other => Err(WireError::BadLength(i64::from(other))),
        }
    }

    pub fn write(&self, w: &mut Writer) {
        match self {
            Self::Label(l) => {
                w.int(TYPE_LABEL).int(l.furniture_id).str(&l.text).int(l.bubble_color).int(l.visibility).bool(l.always_open);
            }
            Self::Region(g) => {
                w.int(TYPE_REGION).int(g.furniture_id).str(&g.title).str(&g.description);
                w.int(g.x_offset).int(g.y_offset).int(g.min_width).int(g.min_height).str(&g.color);
                w.int(g.areas.len() as i32);
                for a in &g.areas {
                    w.int(a.x).int(a.y).int(a.width).int(a.height);
                }
            }
        }
    }
}

fn counted<T>(r: &mut Reader, mut item: impl FnMut(&mut Reader) -> WireResult<T>) -> WireResult<Vec<T>> {
    let n = r.int()?;
    let n = usize::try_from(n).map_err(|_| WireError::BadLength(i64::from(n)))?;
    let mut out = Vec::with_capacity(n.min(r.remaining() / 4));
    for _ in 0..n {
        out.push(item(r)?);
    }
    Ok(out)
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct FurnitureLabelsUpdate {
    pub added_or_updated: Vec<LabelEntry>,
    pub removed: Vec<i32>,
}

pub fn parse_furniture_labels_and_regions(r: &mut Reader) -> WireResult<Vec<LabelEntry>> {
    counted(r, LabelEntry::parse)
}

pub fn parse_furniture_labels_and_regions_update(r: &mut Reader) -> WireResult<FurnitureLabelsUpdate> {
    let added_or_updated = counted(r, LabelEntry::parse)?;
    let removed = counted(r, |r| r.int())?;
    Ok(FurnitureLabelsUpdate { added_or_updated, removed })
}

impl FurnitureLabelsUpdate {
    pub fn write(&self, w: &mut Writer) {
        w.int(self.added_or_updated.len() as i32);
        for e in &self.added_or_updated {
            e.write(w);
        }
        super::write_ints(w, &self.removed);
    }
}
