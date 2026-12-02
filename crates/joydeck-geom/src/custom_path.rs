//! The persisted JoyDeck outline syntax used by custom shapes.
//!
//! Commands carry absolute coordinates. The decoder also accepts compact numbers and legacy
//! lower-case command letters. PPTX export and rendering consume the same stream.

use crate::{PathEl, Point};

const MAX_SEGMENTS: usize = 1_000_000;

#[derive(Clone, Copy)]
enum Draw {
    Move,
    Line,
    Quadratic,
    Cubic,
}

impl Draw {
    fn segment(self, values: &[f64]) -> Option<PathEl> {
        Some(match (self, values) {
            (Self::Move, &[x, y]) => PathEl::MoveTo(Point::new(x, y)),
            (Self::Line, &[x, y]) => PathEl::LineTo(Point::new(x, y)),
            (Self::Quadratic, &[x1, y1, x2, y2]) => {
                PathEl::QuadTo(Point::new(x1, y1), Point::new(x2, y2))
            }
            (Self::Cubic, &[x1, y1, x2, y2, x3, y3]) => {
                PathEl::CurveTo(Point::new(x1, y1), Point::new(x2, y2), Point::new(x3, y3))
            }
            _ => return None,
        })
    }
}

enum Token {
    Draw(Draw),
    Number(f64),
    Close,
    Reset,
}

/// Decode one outline without allocating a token buffer. Incomplete commands and invalid
/// coordinates are skipped. An initial line establishes the starting point of a contour.
pub fn segments(mut input: &str) -> impl Iterator<Item = PathEl> + '_ {
    let mut active = None;
    let mut coordinates = [0.0; 6];
    let mut used = 0;
    let mut has_origin = false;
    std::iter::from_fn(move || {
        while let Some(token) = next_token(&mut input) {
            match token {
                Token::Draw(command) => {
                    active = Some(command);
                    used = 0;
                }
                Token::Close | Token::Reset => {
                    active = None;
                    used = 0;
                    if matches!(token, Token::Close) && has_origin {
                        return Some(PathEl::ClosePath);
                    }
                }
                Token::Number(value) => {
                    let Some(command) = active else {
                        continue;
                    };
                    coordinates[used] = value;
                    used += 1;
                    let Some(segment) = command.segment(&coordinates[..used]) else {
                        continue;
                    };
                    used = 0;
                    match segment {
                        PathEl::MoveTo(_) => {
                            has_origin = true;
                            active = Some(Draw::Line);
                        }
                        PathEl::LineTo(point) if !has_origin => {
                            has_origin = true;
                            return Some(PathEl::MoveTo(point));
                        }
                        PathEl::QuadTo(..) | PathEl::CurveTo(..) if !has_origin => continue,
                        _ => {}
                    }
                    return Some(segment);
                }
            }
        }
        None
    })
    .take(MAX_SEGMENTS)
}

fn next_token(input: &mut &str) -> Option<Token> {
    *input = input.trim_start_matches(|ch: char| ch.is_whitespace() || ch == ',');
    let first = input.chars().next()?;
    if let Some(len) = number_len(input.as_bytes()) {
        let (literal, rest) = input.split_at(len);
        *input = rest;
        return Some(match literal.parse::<f64>() {
            Ok(value) if value.is_finite() => Token::Number(value),
            _ => Token::Reset,
        });
    }
    *input = &input[first.len_utf8()..];
    Some(match first {
        'M' | 'm' => Token::Draw(Draw::Move),
        'L' | 'l' => Token::Draw(Draw::Line),
        'Q' | 'q' => Token::Draw(Draw::Quadratic),
        'C' | 'c' => Token::Draw(Draw::Cubic),
        'Z' | 'z' => Token::Close,
        // A bare E occurs in older path strings. It ends the operand group.
        _ => Token::Reset,
    })
}

fn digits(bytes: &[u8]) -> usize {
    bytes.iter().take_while(|ch| ch.is_ascii_digit()).count()
}

fn sign(bytes: &[u8]) -> usize {
    usize::from(matches!(bytes.first(), Some(b'+' | b'-')))
}

fn number_len(bytes: &[u8]) -> Option<usize> {
    let sign_len = sign(bytes);
    let integer_len = digits(&bytes[sign_len..]);
    let mut end = sign_len + integer_len;
    let mut fraction_len = 0;
    if bytes.get(end) == Some(&b'.') {
        fraction_len = digits(&bytes[end + 1..]);
        end += 1 + fraction_len;
    }
    if integer_len + fraction_len == 0 {
        return None;
    }
    if matches!(bytes.get(end), Some(b'e' | b'E')) {
        let exponent = &bytes[end + 1..];
        let sign_len = sign(exponent);
        let exponent_len = digits(&exponent[sign_len..]);
        if exponent_len != 0 {
            end += 1 + sign_len + exponent_len;
        }
    }
    Some(end)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn compact_coordinates_keep_exponents_repeats_and_absolute_legacy_letters() {
        assert_eq!(
            segments("M.5,2 10-5 q2E1 4 30+8 C 30 9 4e1 10 50 11z E m1E-5 2").collect::<Vec<_>>(),
            [
                PathEl::MoveTo(Point::new(0.5, 2.0)),
                PathEl::LineTo(Point::new(10.0, -5.0)),
                PathEl::QuadTo(Point::new(20.0, 4.0), Point::new(30.0, 8.0)),
                PathEl::CurveTo(
                    Point::new(30.0, 9.0),
                    Point::new(40.0, 10.0),
                    Point::new(50.0, 11.0)
                ),
                PathEl::ClosePath,
                PathEl::MoveTo(Point::new(1e-5, 2.0)),
            ]
        );
    }

    #[test]
    fn malformed_groups_resume_at_the_next_explicit_command() {
        assert_eq!(
            segments("Z C 1 2 3 4 5 6 L 2 3 Q 1e999 4 5 6 L 8 Z M 7\r\n9 L 8 10")
                .collect::<Vec<_>>(),
            [
                PathEl::MoveTo(Point::new(2.0, 3.0)),
                PathEl::ClosePath,
                PathEl::MoveTo(Point::new(7.0, 9.0)),
                PathEl::LineTo(Point::new(8.0, 10.0)),
            ]
        );
    }
}
