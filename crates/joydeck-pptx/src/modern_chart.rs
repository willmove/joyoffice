//! Relationship-driven classic chart styles. Unknown parts stay in ChartKept.
mod formatting;
mod parts;

use crate::PptxError;
use crate::chart_style_parts::{PALETTE_REL, STYLE_REL};
use crate::opc;
use crate::xml::{self, El, Node};
use joydeck_model::Chart;
use joydeck_model::chart::{ChartDesign, ModernChartStyle};

const STYLE_TYPE: &str = "application/vnd.ms-office.chartstyle+xml";
const PALETTE_TYPE: &str = "application/vnd.ms-office.chartcolorstyle+xml";

fn part(chart: &Chart, kind: &str, mime: &str) -> Option<El> {
    let mut links = chart.kept.rels.iter().filter(|r| r.rel_type == kind);
    let edge = links.next()?;
    if edge.external
        || links.next().is_some()
        || chart.kept.rels.iter().filter(|r| r.id == edge.id).count() != 1
    {
        return None;
    }
    let key = opc::norm(&edge.part);
    let rels = opc::norm(&opc::rels_path(&edge.part));
    let mut payloads = chart
        .kept
        .parts
        .iter()
        .filter(|p| opc::norm(&p.name) == key);
    let payload = payloads.next()?;
    if payload.content_type != mime
        || payload.bytes.len() > 65536
        || payloads.next().is_some()
        || chart.kept.parts.iter().any(|p| opc::norm(&p.name) == rels)
    {
        return None;
    }
    Some(xml::parse(&payload.bytes).ok()?.root)
}

/// Attribute order and pretty-printing are immaterial. All role names,
/// namespaces, attributes, color transforms, extensions and their order matter.
fn equivalent(mut actual: El, mut expected: El) -> bool {
    fn normalize(node: &mut El) {
        node.attrs.sort_unstable();
        node.children
            .retain(|child| !matches!(child, Node::Text(t) if t.trim().is_empty()));
        for child in node.elements_mut() {
            normalize(child);
        }
    }
    normalize(&mut actual);
    normalize(&mut expected);
    actual == expected
}

pub(super) fn recognized(chart: &Chart) -> Option<ModernChartStyle> {
    if chart.kind.is_chartex()
        || chart
            .kept
            .rels
            .iter()
            .filter(|r| {
                r.rel_type.ends_with("/chartStyle") || r.rel_type.ends_with("/chartColorStyle")
            })
            .count()
            != 2
    {
        return None;
    }
    let style = part(chart, STYLE_REL, STYLE_TYPE)?;
    let colors = part(chart, PALETTE_REL, PALETTE_TYPE)?;
    let design = ModernChartStyle {
        style: style.u32("id")?,
        color: colors.u32("id")?,
        compact: style.path(&["title", "defRPr"])?.u32("sz")? <= 1600,
    };
    // The chart may have changed family after the user explicitly reverted to
    // classic. Validate its original pair independently from the new family.
    let supported = if chart.design == ChartDesign::Classic {
        use joydeck_model::chart::ChartType;
        [ChartType::Column, ChartType::Line, ChartType::Pie]
            .into_iter()
            .any(|kind| design.supported(kind))
    } else {
        design.supported(chart.kind)
    };
    if !supported || !equivalent(colors, xml::parse(&parts::palette(design)).ok()?.root) {
        return None;
    }
    // WPS rounds PowerPoint's hundredths of a point to the nearest 1/20 pt on save.
    // Match that complete set of sizes, not an arbitrary tolerance per attribute.
    let mut expected = xml::parse(&parts::style(design)).ok()?.root;
    if matches!(
        style.path(&["title", "defRPr"])?.u32("sz"),
        Some(1860 | 2130)
    ) {
        for role in expected.elements_mut() {
            if let Some(run) = role.elements_mut().find(|e| e.is("defRPr"))
                && let Some(size) = run.u32("sz")
            {
                run.set_attr("sz", &rounded_size(size).to_string());
            }
        }
    }
    equivalent(style, expected).then_some(design)
}

fn rounded_size(size: u32) -> u32 {
    (size + 2) / 5 * 5
}

pub(super) fn complete_defaults(root: &mut El, chart: &Chart) -> Result<(), PptxError> {
    if let Some(design) = chart.design.modern() {
        formatting::materialize_drawing(root)?;
        formatting::materialize_text(root, design)?;
    }
    Ok(())
}

pub(super) fn import(chart: &mut Chart) {
    if chart.style == 2
        && let Some(design) = recognized(chart)
        && let Some(raw) = chart.raw.as_deref()
        && let Ok(mut doc) = xml::parse(raw.as_bytes())
        && formatting::patch(&mut doc.root, chart, Some(design), None).is_ok()
    {
        crate::read::resolve_mc(&mut doc.root, 0);
        if let Some(mut normalized) = crate::read::chart_from_el(&doc.root) {
            normalized.design = ChartDesign::Modern(design);
            normalized.raw = chart.raw.take();
            normalized.kept = std::mem::take(&mut chart.kept);
            *chart = normalized;
        }
    }
}

pub(super) fn normalize_original(root: &mut El, source: &Chart) -> Result<(), PptxError> {
    if !source.design.is_original()
        && let Some(design) = recognized(source)
    {
        formatting::patch(root, source, Some(design), None)?;
    }
    Ok(())
}

#[derive(Default, Clone, Copy)]
pub(super) struct Change {
    from: Option<ModernChartStyle>,
    to: Option<ModernChartStyle>,
}

impl Change {
    pub(super) fn new(chart: &Chart) -> Result<Self, PptxError> {
        if chart.design.is_original() {
            return Ok(Self::default());
        }
        let from = recognized(chart);
        let to = chart.design.modern();
        if (chart.has_style_parts() && from.is_none())
            || to.is_some_and(|d| !d.supported(chart.kind) || chart.style != 2)
        {
            return Err(PptxError::Write(
                "unsupported chart style or relationship".into(),
            ));
        }
        Ok(Self { from, to })
    }

    pub(super) fn changed(self) -> bool {
        self.from != self.to
    }

    pub(super) fn replaces(self, kind: &str) -> bool {
        match kind {
            STYLE_REL => {
                self.from.map(|d| (d.style, d.compact)) != self.to.map(|d| (d.style, d.compact))
            }
            PALETTE_REL => self.from.map(|d| d.color) != self.to.map(|d| d.color),
            _ => false,
        }
    }

    pub(super) fn additions(
        self,
    ) -> impl Iterator<Item = (&'static str, &'static str, &'static str, Vec<u8>)> {
        let mut parts = Vec::new();
        if let Some(design) = self.to {
            if self.replaces(STYLE_REL) {
                parts.push((STYLE_REL, "style", STYLE_TYPE, parts::style(design)));
            }
            if self.replaces(PALETTE_REL) {
                parts.push((PALETTE_REL, "colors", PALETTE_TYPE, parts::palette(design)));
            }
        }
        parts.into_iter()
    }

    pub(super) fn attach(
        self,
        pkg: &mut opc::PackageOut,
        owner: &str,
        index: u32,
        rels: &mut opc::RelsOut,
    ) {
        for (kind, stem, mime, data) in self.additions() {
            let name = format!("ppt/charts/modern-{stem}-{index}.xml");
            pkg.xml_part(&name, mime, data);
            rels.add_new(kind, &opc::relative(owner, &name), false);
        }
    }

    pub(super) fn apply(self, root: &mut El, chart: &Chart) -> Result<(), PptxError> {
        if self.changed() {
            formatting::patch(root, chart, self.from, self.to)?;
            complete_defaults(root, chart)?;
        }
        Ok(())
    }

    pub(super) fn export(
        self,
        data: Vec<u8>,
        chart: &Chart,
        rebuilt: bool,
    ) -> Result<Vec<u8>, PptxError> {
        let change = if rebuilt {
            Self {
                from: None,
                to: self.to,
            }
        } else {
            self
        };
        if !change.changed() {
            return Ok(data);
        }
        let mut doc = xml::parse(&data)?;
        change.apply(&mut doc.root, chart)?;
        Ok(doc.into_xml())
    }
}
