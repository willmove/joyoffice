//! The DrawingML custom geometry codec for PowerPoint shapes.
//!
//! A shape may paint several paths in order. Each path can establish its own dimensions and is
//! evaluated with the shape's adjustment and guide lists in that space.

use std::fmt::Write as _;

use joydeck_geom::{PathEl, Point, custom_path, preset::FillMode};
use joydeck_model::CustomPath;
use joyoffice_drawingml::{
    arc,
    guide::{Guides, finite},
};

use crate::xml::{A, El, W};

const PATH_LIMIT: usize = 1000;
const COMMAND_LIMIT: usize = 100_000;
const GUIDES_PER_LIST: usize = 5000;
const FILLS: [(&str, FillMode); 6] = [
    ("norm", FillMode::Norm),
    ("none", FillMode::None),
    ("lighten", FillMode::Lighten),
    ("lightenLess", FillMode::LightenLess),
    ("darken", FillMode::Darken),
    ("darkenLess", FillMode::DarkenLess),
];

pub(crate) fn read(geometry: &El, shape: [f64; 2]) -> Vec<CustomPath> {
    let Some(paths) = geometry.child("pathLst") else {
        return Vec::new();
    };
    let guide_lists = [geometry.child("avLst"), geometry.child("gdLst")];
    let mut space = None;
    let mut guides = Guides::new(0.0, 0.0);
    let mut output = Vec::new();
    for path in paths.children_named("path").take(PATH_LIMIT) {
        let extent = ["w", "h"].map(|key| path.f64(key).unwrap_or_default());
        let local_space = extent.iter().any(|&side| side > 0.0);
        let extent_for_guides = if local_space { extent } else { shape };
        if space != Some(extent_for_guides) {
            space = Some(extent_for_guides);
            guides = Guides::new(extent_for_guides[0], extent_for_guides[1]);
            for list in guide_lists.into_iter().flatten() {
                for guide in list.children_named("gd").take(GUIDES_PER_LIST) {
                    if let Some((name, formula)) = guide.attr("name").zip(guide.attr("fmla")) {
                        guides.set(name, guides.eval(formula));
                    }
                }
            }
        }
        let [w, h] = if local_space {
            extent
        } else {
            shape.map(|side| side.max(1.0))
        };
        let fill_name = path.attr("fill");
        let fill = FILLS
            .iter()
            .find_map(|&(name, mode)| (fill_name == Some(name)).then_some(mode));
        output.push(CustomPath {
            w,
            h,
            d: Outline::read(path, &guides),
            fill: fill.unwrap_or(FillMode::Norm),
            stroke: path.bool("stroke").unwrap_or(true),
        });
    }
    output
}

#[derive(Default)]
struct Outline {
    text: String,
    start: Point,
    current: Point,
}

impl Outline {
    fn read(path: &El, guides: &Guides) -> String {
        let mut outline = Self::default();
        for node in path.elements().take(COMMAND_LIMIT) {
            if node.is("arcTo") {
                let value = |key| guides.get(node.attr(key).unwrap_or_default());
                let point = |[x, y]: [f64; 2]| Point::new(x, y);
                arc::cubics(
                    [outline.current.x, outline.current.y],
                    [value("wR"), value("hR")],
                    [value("stAng"), value("swAng")],
                    |[a, b, end]| outline.push(PathEl::CurveTo(point(a), point(b), point(end))),
                );
            } else if let Some(segment) = read_segment(node, guides) {
                outline.push(segment);
            }
        }
        outline.text
    }

    fn push(&mut self, segment: PathEl) {
        self.current = match segment {
            PathEl::MoveTo(point) => {
                self.start = point;
                point
            }
            PathEl::LineTo(end) | PathEl::QuadTo(_, end) | PathEl::CurveTo(_, _, end) => end,
            PathEl::ClosePath => self.start,
        };
        if !self.text.is_empty() {
            self.text.push(' ');
        }
        encode(segment, |_, letter, points| {
            self.text.push(letter);
            for point in points {
                for coordinate in [point.x, point.y] {
                    // Keep the native outline's existing three-decimal coordinate precision.
                    let rounded = (finite(coordinate) * 1000.0).round() / 1000.0;
                    if rounded == rounded.trunc() {
                        let _ = write!(self.text, " {}", rounded as i64);
                    } else {
                        let _ = write!(self.text, " {rounded}");
                    }
                }
            }
        });
    }
}

fn read_segment(node: &El, guides: &Guides) -> Option<PathEl> {
    let mut vertices = node.children_named("pt").map(|point| {
        let value = |key| guides.get(point.attr(key).unwrap_or_default());
        Point::new(value("x"), value("y"))
    });
    let command = match node.local() {
        "moveTo" => PathEl::MoveTo(vertices.next()?),
        "lnTo" => PathEl::LineTo(vertices.next()?),
        "quadBezTo" => PathEl::QuadTo(vertices.next()?, vertices.next()?),
        "cubicBezTo" => PathEl::CurveTo(vertices.next()?, vertices.next()?, vertices.next()?),
        "close" => return Some(PathEl::ClosePath),
        _ => return None,
    };
    vertices.next().is_none().then_some(command)
}

fn encode(segment: PathEl, write: impl FnOnce(&'static str, char, &[Point])) {
    match segment {
        PathEl::MoveTo(point) => write("a:moveTo", 'M', &[point]),
        PathEl::LineTo(point) => write("a:lnTo", 'L', &[point]),
        PathEl::QuadTo(control, end) => write("a:quadBezTo", 'Q', &[control, end]),
        PathEl::CurveTo(a, b, end) => write("a:cubicBezTo", 'C', &[a, b, end]),
        PathEl::ClosePath => write("a:close", 'Z', &[]),
    }
}

pub(crate) fn write(xml: &mut W, paths: &[CustomPath]) {
    xml.open0("a:custGeom");
    for tag in ["a:avLst", "a:gdLst", "a:ahLst", "a:cxnLst"] {
        xml.empty0(tag);
    }
    xml.empty(
        "a:rect",
        A::new().a("l", "l").a("t", "t").a("r", "r").a("b", "b"),
    );
    xml.open0("a:pathLst");
    for path in paths {
        write_path(xml, path);
    }
    xml.close("a:pathLst");
    xml.close("a:custGeom");
}

fn write_path(xml: &mut W, path: &CustomPath) {
    let [width, height] = [path.w, path.h].map(|value| finite(value).abs());
    let side = width.max(height);
    let scale = if side > 0.0 && side < 20_000.0 {
        100_000.0 / side
    } else {
        1.0
    };
    // DrawingML path points are integer coordinates. Enlarge small spaces before quantizing.
    let quantize = |value: f64| (finite(value) * scale).round().clamp(-2.0e9, 2.0e9) as i64;
    let fill = FILLS
        .iter()
        .find_map(|&(name, mode)| (mode != FillMode::Norm && path.fill == mode).then_some(name));
    xml.open(
        "a:path",
        A::new()
            .a("w", quantize(width))
            .a("h", quantize(height))
            .o("fill", fill)
            .o("stroke", (!path.stroke).then_some("0")),
    );
    for segment in custom_path::segments(&path.d) {
        encode(segment, |tag, _, points| {
            if points.is_empty() {
                xml.empty0(tag);
            } else {
                xml.open0(tag);
                for point in points {
                    xml.empty(
                        "a:pt",
                        A::new().a("x", quantize(point.x)).a("y", quantize(point.y)),
                    );
                }
                xml.close(tag);
            }
        });
    }
    xml.close("a:path");
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::xml::parse;

    #[test]
    fn ordered_guides_and_arcs_use_each_paths_coordinate_space() -> Result<(), crate::PptxError> {
        let geometry = parse(
            br#"<a:custGeom xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main">
            <a:avLst><a:gd name="divisor" fmla="val 2"/></a:avLst>
            <a:gdLst><a:gd name="mid" fmla="*/ w 1 divisor"/></a:gdLst>
            <a:pathLst>
              <a:path w="160" h="90" fill="lightenLess" stroke="0">
                <a:moveTo><a:pt x="mid" y="h"/></a:moveTo>
                <a:lnTo><a:pt x="150" y="60"/></a:lnTo><a:close/>
                <a:arcTo wR="20" hR="30" stAng="0" swAng="-5400000"/>
              </a:path>
              <a:path fill="none">
                <a:moveTo><a:pt x="mid" y="h"/></a:moveTo>
                <a:lnTo><a:pt x="w" y="0"/><a:pt x="0" y="h"/></a:lnTo>
                <a:quadBezTo><a:pt x="4" y="5"/><a:pt x="6" y="7"/></a:quadBezTo>
              </a:path>
            </a:pathLst>
          </a:custGeom>"#,
        )?;
        let paths = read(&geometry.root, [400.0, 180.0]);
        assert_eq!(paths.len(), 2);
        let first = &paths[0];
        assert_eq!([first.w, first.h], [160.0, 90.0]);
        assert_eq!(first.fill, FillMode::LightenLess);
        assert!(!first.stroke);
        assert!(first.d.starts_with("M 80 90 L 150 60 Z C "));
        assert!(first.d.ends_with(" 60 60"));
        let second = &paths[1];
        assert_eq!([second.w, second.h], [400.0, 180.0]);
        assert_eq!(second.fill, FillMode::None);
        assert!(second.stroke);
        assert_eq!(second.d, "M 200 180 Q 4 5 6 7");
        Ok(())
    }

    #[test]
    fn a_compact_native_outline_regenerates_as_regular_drawingml() -> Result<(), crate::PptxError> {
        let mut output = W::frag();
        let source = CustomPath {
            w: 100.0,
            h: 50.0,
            d: "M0,0 100-1 c100,10 90,50 50,50 q0,50 0,0 z".into(),
            fill: FillMode::Darken,
            stroke: false,
        };
        write(&mut output, &[source]);
        let xml = parse(output.s.as_bytes())?;
        let paths = read(&xml.root, [1.0, 1.0]);
        assert_eq!(paths.len(), 1);
        assert_eq!([paths[0].w, paths[0].h], [100_000.0, 50_000.0]);
        assert_eq!(
            paths[0].d,
            "M 0 0 L 100000 -1000 C 100000 10000 90000 50000 50000 50000 Q 0 50000 0 0 Z"
        );
        assert_eq!(paths[0].fill, FillMode::Darken);
        assert!(!paths[0].stroke);
        Ok(())
    }
}
