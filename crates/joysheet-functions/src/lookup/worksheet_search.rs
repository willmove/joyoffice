//! Locate keys and return results from borrowed worksheet arrays.

use joysheet_core::{Array, CellError, Value};

use super::{Keys, bsearch_approx, cell_result, find_exact, needle, xsearch};
use crate::criteria::LookupMatcher;
use crate::util::{R, arg, array_val, has, int, num, opt_bool, opt_int, opt_num};
use crate::{Arg, Ctx};

#[derive(Clone, Copy)]
pub(super) enum Direction {
    Down,
    Across,
}

impl Direction {
    fn coordinates(self, along: usize, across: usize) -> (usize, usize) {
        match self {
            Self::Down => (along, across),
            Self::Across => (across, along),
        }
    }
}

#[derive(Clone, Copy)]
pub(super) struct Table<'a> {
    cells: &'a [Value],
    rows: usize,
    cols: usize,
}

impl<'a> Table<'a> {
    pub(super) fn from_array(array: &'a Array) -> Self {
        Self { cells: &array.data, rows: array.rows, cols: array.cols }
    }

    fn argument(args: &'a [Arg], index: usize) -> R<Self> {
        match &arg(args, index)?.value {
            Value::Array(array) => Ok(Self::from_array(array)),
            Value::Error(error) => Err(*error),
            single => Ok(Self { cells: std::slice::from_ref(single), rows: 1, cols: 1 }),
        }
    }

    fn size(self, direction: Direction) -> (usize, usize) {
        direction.coordinates(self.rows, self.cols)
    }

    pub(super) fn vector(self) -> Option<&'a [Value]> {
        (self.rows == 1 || self.cols == 1).then_some(self.cells)
    }

    pub(super) fn keys(self, direction: Direction) -> Keys<'a> {
        let stride = match direction {
            Direction::Down => self.cols,
            Direction::Across => 1,
        };
        Keys { values: if self.rows != 0 && self.cols != 0 { self.cells } else { &[] }, count: self.size(direction).0, stride }
    }

    fn get(self, direction: Direction, along: usize, across: usize) -> Option<&'a Value> {
        let (row, col) = direction.coordinates(along, across);
        if row >= self.rows || col >= self.cols {
            return None;
        }
        self.cells.get(row.checked_mul(self.cols)?.checked_add(col)?)
    }

    fn scalar(self, direction: Direction, along: usize, across: usize) -> Value {
        cell_result(self.get(direction, along, across).cloned().unwrap_or(Value::Empty))
    }

    fn lookup_result(self, direction: Direction, position: usize) -> R<Value> {
        let width = self.size(direction).1;
        if width == 1 {
            return Ok(self.scalar(direction, position, 0));
        }
        let (columns, rows) = direction.coordinates(width, 1);
        let values = (0..width).map(|index| self.get(direction, position, index).cloned().unwrap_or(Value::Empty)).collect();
        array_val(rows, columns, values)
    }
}

fn table_lookup(args: &[Arg], direction: Direction) -> R<Value> {
    let key = needle(args, 0)?;
    let table = Table::argument(args, 1)?;
    let field = num(args, 2)?;
    if field.is_nan() || field < 1.0 {
        return Err(CellError::Value);
    }
    let field = (field as usize).saturating_sub(1);
    let approximate = opt_bool(args, 3, true)?;
    if field >= table.size(direction).1 {
        return Err(CellError::Ref);
    }
    let keys = table.keys(direction);
    let matched = if approximate {
        bsearch_approx(&key, keys, false)
    } else {
        let matcher = LookupMatcher::new(&key, true);
        (0..keys.count).find(|&row| keys.get(row).is_some_and(|value| matcher.matches(value)))
    };
    Ok(table.scalar(direction, matched.ok_or(CellError::NA)?, field))
}

pub(super) fn vlookup(args: &[Arg], _context: &mut dyn Ctx) -> R<Value> {
    table_lookup(args, Direction::Down)
}

pub(super) fn hlookup(args: &[Arg], _context: &mut dyn Ctx) -> R<Value> {
    table_lookup(args, Direction::Across)
}

pub(super) fn lookup(args: &[Arg], _context: &mut dyn Ctx) -> R<Value> {
    let key = needle(args, 0)?;
    let table = Table::argument(args, 1)?;
    if args.len() >= 3 {
        let keys = table.vector().map_or_else(|| table.keys(Direction::Down), Keys::slice);
        let position = bsearch_approx(&key, keys, false).ok_or(CellError::NA)?;
        let result = Table::argument(args, 2)?;
        let value = match result.vector() {
            Some(vector) => vector.get(position),
            None if result.rows >= keys.count => result.get(Direction::Down, position, 0),
            None => None,
        };
        return value.cloned().map(cell_result).ok_or(CellError::NA);
    }

    let direction = if table.cols > table.rows { Direction::Across } else { Direction::Down };
    let position = bsearch_approx(&key, table.keys(direction), false).ok_or(CellError::NA)?;
    let field = table.size(direction).1.saturating_sub(1);
    Ok(table.scalar(direction, position, field))
}

fn position_value(index: Option<usize>) -> R<Value> {
    index.map(|i| Value::Number((i + 1) as f64)).ok_or(CellError::NA)
}

pub(super) fn match_fn(args: &[Arg], _context: &mut dyn Ctx) -> R<Value> {
    let key = needle(args, 0)?;
    let values = Table::argument(args, 1)?.vector().ok_or(CellError::NA)?;
    let mode = opt_num(args, 2, 1.0)?;
    position_value(if mode == 0.0 {
        find_exact(&key, values, true, false)
    } else {
        bsearch_approx(&key, Keys::slice(values), mode <= 0.0 || mode.is_nan())
    })
}

pub(super) fn xlookup(args: &[Arg], _context: &mut dyn Ctx) -> R<Value> {
    let key = needle(args, 0)?;
    let keys = Table::argument(args, 1)?;
    let result = Table::argument(args, 2)?;
    let values = keys.vector().ok_or(CellError::Value)?;

    let down = if keys.rows == 1 && keys.cols == 1 { result.rows == 1 || result.cols != 1 } else { keys.cols == 1 };
    let direction = if down { Direction::Down } else { Direction::Across };
    if result.size(direction).0 != keys.size(direction).0 {
        return Err(CellError::Value);
    }
    let match_mode = if has(args, 4) { opt_int(args, 4, 0)? } else { 0 };
    let search_mode = if has(args, 5) { opt_int(args, 5, 1)? } else { 1 };
    match xsearch(&key, values, match_mode, search_mode)? {
        Some(position) => result.lookup_result(direction, position),
        None if has(args, 3) => Ok(arg(args, 3)?.value.clone()),
        None => Err(CellError::NA),
    }
}

pub(super) fn xmatch(args: &[Arg], _context: &mut dyn Ctx) -> R<Value> {
    let key = needle(args, 0)?;
    let values = Table::argument(args, 1)?.vector().ok_or(CellError::Value)?;
    let match_mode = if has(args, 2) { int(args, 2)? } else { 0 };
    let search_mode = if has(args, 3) { int(args, 3)? } else { 1 };
    position_value(xsearch(&key, values, match_mode, search_mode)?)
}
