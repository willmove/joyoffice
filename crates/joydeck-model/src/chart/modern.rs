//! Office 2013 chart styles and their independent theme palettes (MS-ODRAWXML §2.8).
use super::{Chart, ChartType, ColorRef};
use crate::{ColorTransform, SchemeSlot};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum ChartDesign {
    /// Default for earlier .joydeck files, classic charts, and unrecognized sidecars.
    #[default]
    Original,
    /// Explicit removal of a recognized pair. The original parts stay in ChartKept for undo.
    Classic,
    Modern(ModernChartStyle),
}

impl ChartDesign {
    pub fn is_original(&self) -> bool {
        *self == Self::Original
    }

    pub fn modern(self) -> Option<ModernChartStyle> {
        match self {
            Self::Modern(style) => Some(style),
            _ => None,
        }
    }
}

impl Chart {
    pub fn has_style_parts(&self) -> bool {
        self.kept.rels.iter().any(|r| {
            r.rel_type.ends_with("/chartStyle") || r.rel_type.ends_with("/chartColorStyle")
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ModernChartStyle {
    pub style: u32,
    pub color: u32,
    /// WPS uses 100ths of a point per unit, PowerPoint uses 133.
    #[serde(default)]
    pub compact: bool,
}

impl ModernChartStyle {
    pub const PALETTES: [u32; 3] = [10, 11, 13];

    pub fn styles(kind: ChartType) -> &'static [u32] {
        match kind {
            ChartType::Column => &[201, 202],
            ChartType::Line => &[227],
            ChartType::Pie => &[251],
            _ => &[],
        }
    }

    pub fn supported(self, kind: ChartType) -> bool {
        Self::styles(kind).contains(&self.style)
            && (Self::PALETTES.contains(&self.color) || self.color == 2)
    }

    pub fn size(self, units: u32) -> u32 {
        units * if self.compact { 100 } else { 133 }
    }

    pub fn title_size(self) -> u32 {
        self.size(if self.style == 202 { 16 } else { 14 })
    }

    pub fn accents(self) -> &'static [SchemeSlot] {
        use SchemeSlot::*;
        match self.color {
            11 => &[Accent1, Accent3, Accent5],
            13 => &[Accent6, Accent5, Accent4],
            _ => &[Accent1, Accent2, Accent3, Accent4, Accent5, Accent6],
        }
    }

    /// Cycle through all accents before advancing to the next luminance variation.
    pub const VARIATIONS: [(i32, i32); 9] = [
        (100000, 0),
        (60000, 0),
        (80000, 20000),
        (80000, 0),
        (60000, 40000),
        (50000, 0),
        (70000, 30000),
        (70000, 0),
        (50000, 50000),
    ];

    pub fn series(self, index: usize) -> ColorRef {
        let accents = self.accents();
        let mut result = ColorRef::scheme(accents[index % accents.len()]);
        let cycle = index / accents.len();
        if self.color != 2 {
            let (scale, offset) = Self::VARIATIONS[cycle % Self::VARIATIONS.len()];
            if scale != 100000 {
                result.mods.push(ColorTransform::LumMod(scale));
            }
            if offset > 0 {
                result.mods.push(ColorTransform::LumOff(offset));
            }
        }
        result
    }
}
