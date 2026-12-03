//! Decode PresentationML motion paths and sample them at a constant distance per unit time.

use std::fmt::Write as _;
use std::iter::Peekable;
use std::str::CharIndices;

type Point = (f64, f64);
const MAX_CHARACTERS: usize = 1_000_000;
const MAX_TOKENS: usize = 100_000;
const MAX_VERTICES: usize = 20_000;
const CURVE_STEPS: usize = 16;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct MotionPath {
    /// Polyline vertices in slide fractions, relative to the shape.
    pub points: Vec<Point>,
    distances: Vec<f64>,
}

#[derive(Clone, Copy)]
enum Token {
    Command(char),
    Coordinate(f64),
}

struct Reader<'a> {
    source: &'a str,
    chars: Peekable<CharIndices<'a>>,
    remaining: usize,
}

impl<'a> Reader<'a> {
    fn new(source: &'a str) -> Self {
        let bounded = source
            .char_indices()
            .nth(MAX_CHARACTERS)
            .map_or(source, |(end, _)| &source[..end]);
        Self {
            source: bounded,
            chars: bounded.char_indices().peekable(),
            remaining: MAX_TOKENS,
        }
    }

    fn take_digits(&mut self) {
        while self.chars.next_if(|(_, c)| c.is_ascii_digit()).is_some() {}
    }

    fn coordinate(&mut self, start: usize, first: char) -> Token {
        self.take_digits();
        if first != '.' && self.chars.next_if(|(_, c)| *c == '.').is_some() {
            self.take_digits();
        }
        // E by itself ends the path. Treat it as an exponent only when a digit follows.
        let mut exponent = self.chars.clone();
        if exponent.next_if(|(_, c)| matches!(c, 'E' | 'e')).is_some() {
            exponent.next_if(|(_, c)| matches!(c, '+' | '-'));
            if exponent.peek().is_some_and(|(_, c)| c.is_ascii_digit()) {
                self.chars = exponent;
                self.take_digits();
            }
        }
        let end = self
            .chars
            .peek()
            .map_or(self.source.len(), |(offset, _)| *offset);
        match self.source[start..end].parse::<f64>() {
            Ok(value) if value.is_finite() => Token::Coordinate(value),
            _ => Token::Command('?'),
        }
    }
}

impl Iterator for Reader<'_> {
    type Item = Token;

    fn next(&mut self) -> Option<Token> {
        if self.remaining == 0 {
            return None;
        }
        let (offset, ch) = self.chars.find(|(_, c)| !c.is_whitespace() && *c != ',')?;
        self.remaining -= 1;
        Some(match ch {
            '0'..='9' | '+' | '-' | '.' => self.coordinate(offset, ch),
            _ => Token::Command(ch),
        })
    }
}

#[derive(Default)]
struct Polyline {
    points: Vec<Point>,
    current: Point,
    start: Point,
}

impl Polyline {
    fn push(&mut self, point: Point) {
        if self.points.len() < MAX_VERTICES {
            self.points.push(point);
        }
    }

    fn draw(&mut self, command: char, values: [f64; 6]) {
        let [x, y, x2, y2, x3, y3] = values;
        let (cx, cy) = self.current;
        let (ox, oy) = if command.is_ascii_lowercase() {
            self.current
        } else {
            (0.0, 0.0)
        };
        let first = (ox + x, oy + y);
        let second = (ox + x2, oy + y2);
        let third = (ox + x3, oy + y3);
        let command = command.to_ascii_uppercase();
        if command != 'M' && self.points.is_empty() {
            self.push(self.current);
        }
        self.current = match command {
            'M' => {
                self.start = first;
                first
            }
            'H' => (first.0, cy),
            'V' => (cx, oy + x),
            'C' | 'Q' => {
                self.add_curve(command, first, second, third);
                return;
            }
            _ => first,
        };
        self.push(self.current);
    }

    fn add_curve(&mut self, command: char, a: Point, b: Point, c: Point) {
        let start = self.current;
        self.current = if command == 'C' { c } else { b };
        let final_step = CURVE_STEPS.min(MAX_VERTICES.saturating_sub(self.points.len()));
        for i in 1..=final_step {
            let t = i as f64 / CURVE_STEPS as f64;
            let s = 1.0 - t;
            let point = if command == 'C' {
                let w0 = s * s * s;
                let w1 = 3.0 * s * s * t;
                let w2 = 3.0 * s * t * t;
                let w3 = t * t * t;
                (
                    w0 * start.0 + w1 * a.0 + w2 * b.0 + w3 * c.0,
                    w0 * start.1 + w1 * a.1 + w2 * b.1 + w3 * c.1,
                )
            } else {
                (
                    s * s * start.0 + 2.0 * s * t * a.0 + t * t * b.0,
                    s * s * start.1 + 2.0 * s * t * a.1 + t * t * b.1,
                )
            };
            self.push(point);
        }
    }
}

impl MotionPath {
    /// Recover the valid path prefix when coordinates are missing or malformed.
    pub fn parse(path: &str) -> Self {
        let mut source = Reader::new(path).peekable();
        let mut line = Polyline::default();
        let mut command = 'M';
        let mut width = 2;
        while let Some(token) = source.peek().copied() {
            if let Token::Command(ch) = token {
                source.next();
                command = ch;
                width = match ch.to_ascii_uppercase() {
                    'M' | 'L' => 2,
                    'H' | 'V' => 1,
                    'C' => 6,
                    'Q' => 4,
                    'Z' => {
                        line.current = line.start;
                        line.push(line.start);
                        0
                    }
                    _ => break,
                };
                continue;
            }
            if width == 0 {
                break;
            }
            let mut coordinates = [0.0; 6];
            let mut read = 0;
            for slot in coordinates.iter_mut().take(width) {
                let Some(Token::Coordinate(value)) = source.next() else {
                    break;
                };
                *slot = value;
                read += 1;
            }
            if read != width {
                break;
            }
            line.draw(command, coordinates);
            if command.eq_ignore_ascii_case(&'M') {
                command = if command.is_ascii_lowercase() {
                    'l'
                } else {
                    'L'
                };
            }
            if line.points.len() >= MAX_VERTICES {
                break;
            }
        }
        line.points.retain(|p| p.0.is_finite() && p.1.is_finite());
        let mut total = 0.0;
        let distances = std::iter::once(0.0)
            .chain(line.points.windows(2).map(|pair| {
                let dx = pair[1].0 - pair[0].0;
                let dy = pair[1].1 - pair[0].1;
                let length = (dx * dx + dy * dy).sqrt();
                if length.is_finite() {
                    total += length;
                }
                total
            }))
            .take(line.points.len())
            .collect();
        Self {
            points: line.points,
            distances,
        }
    }

    pub fn length(&self) -> f64 {
        self.distances.last().copied().unwrap_or_default()
    }

    pub fn at(&self, fraction: f64) -> Point {
        let origin = self.points.first().copied().unwrap_or_default();
        let total = self.length();
        if total <= 0.0 || !total.is_finite() {
            return origin;
        }
        let target = crate::clampf(fraction, 0.0, 1.0, 0.0) * total;
        let index = self
            .distances
            .partition_point(|distance| *distance < target);
        if index == 0 {
            return origin;
        }
        let Some(points) = self.points.get(index - 1..=index) else {
            return self.points.last().copied().unwrap_or(origin);
        };
        let a = points[0];
        let b = points[1];
        let start = self.distances[index - 1];
        let end = self.distances[index];
        let t = if end > start {
            (target - start) / (end - start)
        } else {
            0.0
        };
        (a.0 + (b.0 - a.0) * t, a.1 + (b.1 - a.1) * t)
    }
}

fn segments(start: &str, points: impl IntoIterator<Item = (Option<char>, Point)>) -> String {
    let mut output = String::from(start);
    for (command, (x, y)) in points {
        if let Some(command) = command {
            let _ = write!(output, " {command}");
        }
        let _ = write!(output, " {x:.4} {y:.4}");
    }
    output.push_str(" E");
    output
}

pub fn default_path(effect: &str, option: &str) -> String {
    let turn = |(x, y): Point| match option {
        "up" => (x, -y),
        "right" => (y, x),
        "left" => (-y, x),
        _ => (x, y),
    };
    let path = |points: &[(Option<char>, Point)]| {
        segments(
            "M 0 0",
            points
                .iter()
                .map(|&(command, point)| (command, turn(point))),
        )
    };
    match effect {
        "lines" => path(&[(Some('L'), (0.0, 0.25))]),
        "arcs" => path(&[(Some('C'), (0.1, 0.05)), (None, (0.1, 0.2)), (None, (0.0, 0.25))]),
        "turns" => path(&[(Some('L'), (0.0, 0.12)), (Some('C'), (0.0, 0.2)),
                          (None, (0.05, 0.25)), (None, (0.12, 0.25))]),
        "shapes" => match option {
            "triangle" => regular_shape(3, 0.0),
            "diamond" => regular_shape(4, 0.0),
            "square" => regular_shape(4, std::f64::consts::FRAC_PI_4),
            "pentagon" => regular_shape(5, 0.0),
            "hexagon" => regular_shape(6, 0.0),
            "octagon" => regular_shape(8, 0.0),
            "trapezoid" => "M 0 0 L 0.1 0 L 0.15 0.15 L -0.05 0.15 Z E".into(),
            "parallelogram" => "M 0 0 L 0.15 0 L 0.1 0.15 L -0.05 0.15 Z E".into(),
            _ => "M 0 0 C 0.0552 0 0.1 0.0448 0.1 0.1 C 0.1 0.1552 0.0552 0.2 0 0.2 C -0.0552 0.2 -0.1 0.1552 -0.1 0.1 C -0.1 0.0448 -0.0552 0 0 0 Z E".into(),
        },
        "loops" => "M 0 0 C 0.08 -0.1 0.16 0 0.08 0.05 C 0 0.1 -0.08 0.1 -0.08 0 C -0.08 -0.1 0 -0.05 0 0 E".into(),
        id => joydeck_model::anim::preset_path(id).unwrap_or_default(),
    }
}

fn regular_shape(sides: usize, rotation: f64) -> String {
    let radius = 0.1;
    let base = rotation - std::f64::consts::FRAC_PI_2;
    let circle = |angle: f64| (radius * angle.cos(), radius + radius * angle.sin());
    let (x, y) = circle(base);
    segments(
        "M 0 0",
        (1..=sides).map(|step| {
            let (a, b) = circle(base + std::f64::consts::TAU * step as f64 / sides as f64);
            (Some('L'), (a - x, b - y))
        }),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn decodes_compact_commands_and_separates_exponent_from_end() {
        let path = MotionPath::parse("M .1-.2 l .2,3e-1 h.2 V0E 17 18");
        assert_eq!(path.points.len(), 4);
        assert_eq!(path.at(0.0), (0.1, -0.2));
        assert_eq!(path.at(1.0), (0.5, 0.0));
        assert_eq!(
            MotionPath::parse("M0 0 L1 2 L3 E").points,
            [(0.0, 0.0), (1.0, 2.0)]
        );
    }
}

#[cfg(test)]
#[allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    reason = "Test assertions"
)]
mod preset_path_tests {
    use super::*;

    #[test]
    fn every_extra_motion_path_preset_starts_at_its_shape_and_moves() {
        use joydeck_model::anim::{ANIMATIONS, AnimClass, preset_path};
        let extra: Vec<_> = ANIMATIONS
            .iter()
            .filter(|a| a.2 == AnimClass::Path && preset_path(a.0).is_some())
            .collect();
        assert!(extra.len() >= 30);
        for a in extra {
            assert_eq!(default_path(a.0, ""), preset_path(a.0).unwrap_or_default());
            let mp = MotionPath::parse(&default_path(a.0, ""));
            let (x, y) = mp.at(0.0);
            assert!(
                x.abs() < 1e-9 && y.abs() < 1e-9,
                "{} starts at its shape",
                a.0
            );
            let far = mp
                .points
                .iter()
                .map(|p| p.0.abs() + p.1.abs())
                .fold(0.0, f64::max);
            assert!(far > 0.05, "{} moves", a.0);
            assert!(
                mp.points.iter().all(|p| p.0.abs() < 0.5 && p.1.abs() < 0.5),
                "{} stays near its shape",
                a.0
            );
        }
    }
}
