//! SpreadsheetML data cells and references for regenerated PresentationML charts.

use std::borrow::Cow;

use joydeck_model::chart::{Chart, ChartType, Series};
use joyoffice_opc::{Method, write_archive};

use crate::PptxError;
use crate::chart_cache::format_number;
use crate::opc::{self, NS_R, PackageOut, RelsOut};
use crate::xml::{A, W};

const MAX_SERIES: usize = 64;
const MAX_ROWS: usize = 4096;
const MAX_CELLS: usize = 65_536;
const MAX_SHEET_BYTES: usize = 8 << 20;
const SHEET: &str = "Sheet1";
const NS_SHEET: &str = "http://schemas.openxmlformats.org/spreadsheetml/2006/main";
const CONTENT_TYPE: &str = "application/vnd.openxmlformats-officedocument.spreadsheetml.sheet";
const PACKAGE_REL: &str =
    "http://schemas.openxmlformats.org/officeDocument/2006/relationships/package";
const TYPES: &str = r#"<Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types"><Default Extension="rels" ContentType="application/vnd.openxmlformats-package.relationships+xml"/><Default Extension="xml" ContentType="application/xml"/><Override PartName="/xl/workbook.xml" ContentType="application/vnd.openxmlformats-officedocument.spreadsheetml.sheet.main+xml"/><Override PartName="/xl/worksheets/sheet1.xml" ContentType="application/vnd.openxmlformats-officedocument.spreadsheetml.worksheet+xml"/></Types>"#;
const ROOT_RELS: &str = r#"<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/officeDocument" Target="xl/workbook.xml"/></Relationships>"#;
const WORKBOOK_RELS: &str = r#"<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/worksheet" Target="worksheets/sheet1.xml"/></Relationships>"#;

#[derive(Clone, Copy)]
enum Values<'a> {
    Text(&'a [String]),
    Numbers(&'a [Option<f64>]),
    CategoryDates(&'a [String]),
    Ordinal(usize),
    Ones(usize),
}

impl Values<'_> {
    fn len(self) -> usize {
        match self {
            Self::Text(items) | Self::CategoryDates(items) => items.len(),
            Self::Numbers(items) => items.len(),
            Self::Ordinal(n) | Self::Ones(n) => n,
        }
    }

    fn number(self, index: usize) -> Option<f64> {
        match self {
            Self::Numbers(items) => items.get(index).copied().flatten(),
            Self::CategoryDates(items) => items.get(index)?.trim().parse().ok(),
            Self::Ordinal(n) if index < n => Some((index + 1) as f64),
            Self::Ones(n) if index < n => Some(1.0),
            _ => None,
        }
        .filter(|value| value.is_finite())
    }
}

struct Column<'a> {
    title: &'a str,
    values: Values<'a>,
    formatted: bool,
}

#[derive(Clone, Copy)]
pub(super) struct SeriesColumns {
    pub(super) values: usize,
    pub(super) x: Option<usize>,
    pub(super) size: Option<usize>,
}

/// A shared mapping for both the formulas in the chart and the cells in its workbook.
pub(super) struct ChartWorkbook<'a> {
    columns: Vec<Column<'a>>,
    series: Vec<SeriesColumns>,
    category_columns: usize,
    rows: usize,
    date_1904: bool,
    number_code: Option<&'a str>,
}

impl<'a> ChartWorkbook<'a> {
    pub(super) fn new(chart: &'a Chart, extended: bool, series_count: usize) -> Option<Self> {
        if series_count == 0 || series_count > MAX_SERIES {
            return None;
        }
        let mut sheet = Self {
            columns: Vec::new(),
            series: Vec::new(),
            category_columns: 0,
            rows: 0,
            date_1904: chart.date_1904,
            number_code: None,
        };
        if extended {
            for level in chart
                .category_levels
                .iter()
                .take(joydeck_model::chart::MAX_LEVELS)
                .rev()
            {
                sheet.push("Group", Values::Text(level));
            }
        }
        let numeric_categories = !extended && chart.category_serials().is_some();
        let xy = matches!(chart.kind, ChartType::Scatter | ChartType::Bubble);
        let categories = if numeric_categories {
            Values::CategoryDates(&chart.categories)
        } else {
            Values::Text(&chart.categories)
        };
        let category = sheet.push("Category", categories);
        sheet.number_code = if numeric_categories {
            Some(chart.x_format.as_deref().unwrap_or("m/d/yy"))
        } else if xy {
            chart.x_format.as_deref()
        } else {
            None
        };
        sheet.columns[category].formatted = numeric_categories;
        sheet.category_columns = sheet.columns.len();
        for item in chart.series.iter().take(series_count) {
            let values = sheet.push(&item.name, Values::Numbers(&item.values));
            let x = xy.then(|| {
                let column = sheet.push("X", x_values(item));
                sheet.columns[column].formatted = sheet.number_code.is_some();
                column
            });
            let size =
                (chart.kind == ChartType::Bubble).then(|| sheet.push("Size", bubble_sizes(item)));
            sheet.series.push(SeriesColumns { values, x, size });
        }
        // Count each potential cell so blanks cannot bypass the worksheet budget.
        (sheet.rows <= MAX_ROWS
            && (sheet.rows + 1).saturating_mul(sheet.columns.len()) <= MAX_CELLS)
            .then_some(sheet)
    }

    fn push(&mut self, title: &'a str, values: Values<'a>) -> usize {
        let index = self.columns.len();
        self.rows = self.rows.max(values.len());
        self.columns.push(Column {
            title,
            values,
            formatted: false,
        });
        index
    }

    pub(super) fn columns(&self, series: usize) -> Option<SeriesColumns> {
        self.series.get(series).copied()
    }

    pub(super) fn categories(&self, count: usize) -> String {
        range(0, self.category_columns - 1, count)
    }

    fn pack(&self) -> Result<Vec<u8>, PptxError> {
        let mut book = W::new();
        book.open("workbook", A::new().a("xmlns", NS_SHEET).a("xmlns:r", NS_R));
        if self.date_1904 {
            book.empty("workbookPr", A::new().a("date1904", 1));
        }
        book.open0("sheets");
        book.empty(
            "sheet",
            A::new().a("name", SHEET).a("sheetId", 1).a("r:id", "rId1"),
        );
        book.close("sheets");
        book.close("workbook");
        let book = book.finish();

        let names: Vec<_> = (0..self.columns.len()).map(column).collect();
        let mut sheet = W::new();
        sheet.open("worksheet", A::new().a("xmlns", NS_SHEET));
        if self.number_code.is_some() {
            sheet.open0("cols");
            for (index, column) in self.columns.iter().enumerate() {
                if column.formatted {
                    sheet.empty(
                        "col",
                        A::new()
                            .a("min", index + 1)
                            .a("max", index + 1)
                            .a("width", 22)
                            .a("customWidth", 1),
                    );
                }
            }
            sheet.close("cols");
        }
        sheet.open0("sheetData");
        sheet.open("row", A::new().a("r", 1));
        for (label, column) in names.iter().zip(&self.columns) {
            text_cell(&mut sheet, &format!("{label}1"), column.title);
            check_size(&sheet)?;
        }
        sheet.close("row");
        for row in 0..self.rows {
            let number = row + 2;
            sheet.open("row", A::new().a("r", number));
            for (label, column) in names.iter().zip(&self.columns) {
                if let Values::Text(items) = column.values {
                    if let Some(value) = items.get(row) {
                        text_cell(&mut sheet, &format!("{label}{number}"), value);
                    }
                } else if let Some(value) = column.values.number(row) {
                    sheet.open(
                        "c",
                        A::new()
                            .a("r", format!("{label}{number}"))
                            .o("s", column.formatted.then_some(1)),
                    );
                    sheet.elt("v", &format_number(value));
                    sheet.close("c");
                }
                check_size(&sheet)?;
            }
            sheet.close("row");
        }
        sheet.close("sheetData");
        sheet.close("worksheet");
        let sheet = sheet.finish();
        let styles = self.number_code.map(number_styles);
        let mut types = Cow::Borrowed(TYPES);
        let mut relations = Cow::Borrowed(WORKBOOK_RELS);
        if styles.is_some() {
            types = Cow::Owned(TYPES.replace(
                "</Types>",
                r#"<Override PartName="/xl/styles.xml" ContentType="application/vnd.openxmlformats-officedocument.spreadsheetml.styles+xml"/></Types>"#,
            ));
            relations = Cow::Owned(WORKBOOK_RELS.replace(
                "</Relationships>",
                r#"<Relationship Id="rId2" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/styles" Target="styles.xml"/></Relationships>"#,
            ));
        }
        let mut entries = vec![
            ("[Content_Types].xml", types.as_bytes(), Method::Deflated),
            ("_rels/.rels", ROOT_RELS.as_bytes(), Method::Deflated),
            ("xl/workbook.xml", book.as_slice(), Method::Deflated),
            (
                "xl/_rels/workbook.xml.rels",
                relations.as_bytes(),
                Method::Deflated,
            ),
            (
                "xl/worksheets/sheet1.xml",
                sheet.as_slice(),
                Method::Deflated,
            ),
        ];
        if let Some(styles) = &styles {
            entries.push(("xl/styles.xml", styles.as_slice(), Method::Deflated));
        }
        write_archive(&entries).map_err(|error| PptxError::Write(error.to_string()))
    }

    pub(super) fn attach(
        &self,
        package: &mut PackageOut,
        chart_path: &str,
        filename: &str,
        relationships: &mut RelsOut,
    ) -> Result<String, PptxError> {
        let path = format!("ppt/embeddings/{filename}");
        package.binary(&path, CONTENT_TYPE, self.pack()?);
        Ok(crate::chart_sidecars::add_internal(
            relationships,
            PACKAGE_REL,
            &opc::relative(chart_path, &path),
        ))
    }
}

fn number_styles(code: &str) -> Vec<u8> {
    let mut styles = W::new();
    styles.open("styleSheet", A::new().a("xmlns", NS_SHEET));
    styles.open("numFmts", A::new().a("count", 1));
    styles.empty("numFmt", A::new().a("numFmtId", 164).a("formatCode", code));
    styles.close("numFmts");
    styles.raw(r#"<fonts count="1"><font><sz val="11"/><name val="Calibri"/></font></fonts><fills count="2"><fill><patternFill patternType="none"/></fill><fill><patternFill patternType="gray125"/></fill></fills><borders count="1"><border><left/><right/><top/><bottom/><diagonal/></border></borders><cellStyleXfs count="1"><xf numFmtId="0" fontId="0" fillId="0" borderId="0"/></cellStyleXfs><cellXfs count="2"><xf numFmtId="0" fontId="0" fillId="0" borderId="0" xfId="0"/><xf numFmtId="164" fontId="0" fillId="0" borderId="0" xfId="0" applyNumberFormat="1"/></cellXfs><cellStyles count="1"><cellStyle name="Normal" xfId="0" builtinId="0"/></cellStyles>"#);
    styles.close("styleSheet");
    styles.finish()
}

fn check_size(sheet: &W) -> Result<(), PptxError> {
    if sheet.s.len() > MAX_SHEET_BYTES {
        return Err(PptxError::Write(
            "chart workbook exceeds the 8 MiB worksheet budget".into(),
        ));
    }
    Ok(())
}

pub(super) fn x_cache(series: &Series) -> Cow<'_, [Option<f64>]> {
    if series.x_values.is_empty() {
        Cow::Owned(
            (1..=series.values.len())
                .map(|index| Some(index as f64))
                .collect(),
        )
    } else {
        Cow::Borrowed(&series.x_values)
    }
}

pub(super) fn size_cache(series: &Series) -> Cow<'_, [Option<f64>]> {
    if series.sizes.is_empty() {
        Cow::Owned(vec![Some(1.0); series.values.len()])
    } else {
        Cow::Borrowed(&series.sizes)
    }
}

fn x_values(series: &Series) -> Values<'_> {
    if series.x_values.is_empty() {
        Values::Ordinal(series.values.len())
    } else {
        Values::Numbers(&series.x_values)
    }
}

fn bubble_sizes(series: &Series) -> Values<'_> {
    if series.sizes.is_empty() {
        Values::Ones(series.values.len())
    } else {
        Values::Numbers(&series.sizes)
    }
}

pub(super) fn name_cell(column_index: usize) -> String {
    format!("{SHEET}!${}$1", column(column_index))
}

pub(super) fn range(first_column: usize, last_column: usize, count: usize) -> String {
    let first = column(first_column);
    let last = column(last_column);
    let end = count.max(1) + 1;
    format!("{SHEET}!${first}$2:${last}${end}")
}

fn column(index: usize) -> String {
    let mut result = String::new();
    let mut index = index + 1;
    while index > 0 {
        index -= 1;
        result.insert(0, char::from(b'A' + (index % 26) as u8));
        index /= 26;
    }
    result
}

fn text_cell(sheet: &mut W, address: &str, text: &str) {
    sheet.open("c", A::new().a("r", address).a("t", "inlineStr"));
    sheet.open0("is");
    sheet.open("t", A::new().a("xml:space", "preserve"));
    sheet.text(text);
    sheet.close("t");
    sheet.close("is");
    sheet.close("c");
}
