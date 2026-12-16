use ahash::AHashMap;
use serde::Deserialize;

use crate::Error;
use crate::imp1::{Imp1, decode_base64};

const FORMAT: &str = "air32-native-font-bundle-v1";

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct BundleJson {
    schema_version: u32,
    format: String,
    font_key: String,
    native_profile: ProfileJson,
    swf_font: SwfFontJson,
}

#[derive(Deserialize)]
struct ProfileJson {
    glyphs: Vec<NativeGlyphJson>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct NativeGlyphJson {
    codepoint: u32,
    imp1_base64: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct SwfFontJson {
    em_square: i64,
    metrics: MetricsJson,
    alignment_zones: Option<ZonesJson>,
    flags: Option<FlagsJson>,
    glyphs: Vec<SwfGlyphJson>,
    kerning: Vec<KerningJson>,
}

#[derive(Deserialize)]
struct MetricsJson {
    ascent: f64,
    descent: f64,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct ZonesJson {
    csm_table_hint: Option<usize>,
}

#[derive(Deserialize)]
struct FlagsJson {
    #[serde(default)]
    italic: bool,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct SwfGlyphJson {
    code: u32,
    advance: Option<i64>,
    has_ink: Option<bool>,
    bounds: Option<BoundsJson>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct BoundsJson {
    x_min: f64,
    x_max: f64,
    y_min: f64,
    y_max: f64,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct KerningJson {
    left_code: u32,
    right_code: u32,
    adjustment: i64,
}

#[derive(Debug, Clone, Copy)]
pub struct Metric {
    pub advance: Option<i64>,
    pub has_ink: bool,
}

#[derive(Debug)]
pub struct Font {
    pub key: String,
    pub em_square: i64,
    pub ascent: f64,
    pub descent: f64,
    pub csm_table: Option<usize>,
    pub italic: bool,
    metrics: AHashMap<u32, Metric>,
    outlines: AHashMap<u32, Imp1>,
    kerning: AHashMap<(u32, u32), i64>,
}

impl Font {
    pub fn parse(json: &[u8]) -> Result<Self, Error> {
        let bundle: BundleJson = serde_json::from_slice(json).map_err(|e| Error::Json(e.to_string()))?;
        if bundle.schema_version != 1 || bundle.format != FORMAT || bundle.font_key.is_empty() {
            return Err(Error::Bundle("not an air32 native font bundle"));
        }
        let mut outlines = AHashMap::with_capacity(bundle.native_profile.glyphs.len());
        for glyph in &bundle.native_profile.glyphs {
            let imp1 = Imp1::parse(&decode_base64(&glyph.imp1_base64)?)?;
            if imp1.user_id != glyph.codepoint || outlines.insert(glyph.codepoint, imp1).is_some() {
                return Err(Error::Bundle("invalid or duplicate native glyph"));
            }
        }
        let swf = bundle.swf_font;
        let metrics: AHashMap<u32, Metric> = swf
            .glyphs
            .iter()
            .map(|g| {
                let spread = g.bounds.as_ref().is_some_and(|b| b.x_min != b.x_max || b.y_min != b.y_max);
                let has_ink = g.has_ink.unwrap_or(outlines.contains_key(&g.code) || spread);
                (g.code, Metric { advance: g.advance.map(|a| a & 0xFFFF), has_ink })
            })
            .collect();
        if outlines.keys().any(|c| !metrics.contains_key(c)) {
            return Err(Error::Bundle("native glyph without DefineFont3 metrics"));
        }
        Ok(Self {
            key: bundle.font_key,
            em_square: swf.em_square,
            ascent: swf.metrics.ascent,
            descent: swf.metrics.descent,
            csm_table: swf.alignment_zones.map(|z| z.csm_table_hint.unwrap_or(0)),
            italic: swf.flags.is_some_and(|f| f.italic),
            metrics,
            outlines,
            kerning: swf.kerning.iter().map(|k| ((k.left_code, k.right_code), k.adjustment)).collect(),
        })
    }

    pub fn zoned(&self) -> bool {
        self.csm_table.is_some()
    }

    pub fn metric(&self, code: u32) -> Option<Metric> {
        self.metrics.get(&code).copied()
    }

    pub fn outline(&self, code: u32) -> Option<&Imp1> {
        self.outlines.get(&code)
    }

    pub fn kerning(&self, left: u32, right: u32) -> i64 {
        self.kerning.get(&(left, right)).copied().unwrap_or(0)
    }

    pub fn supports(&self, code: u32) -> bool {
        self.metric(code).is_some_and(|m| m.advance.is_some() && (!m.has_ink || self.outlines.contains_key(&code)))
    }
}
