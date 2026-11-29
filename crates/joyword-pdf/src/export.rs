use super::exporter::Exporter;
use super::metadata::metadata;
use super::options::{PdfError, PdfOptions};
use super::paint::{clamp_side, ok};
use super::{
    DocLayout, Document, HashMap, HashSet, KrillaError, LayoutCache, LayoutOptions, Page,
    PageSettings, Size, Transform, WriteError, Writer, krilla, write,
};
use joyword_layout::layout_for_output;

/// Lay out `doc` and write it as PDF. Without markup the layout is the final text: tracked
/// deletions are left out, as in Word's "No Markup" view. With `comments` each page carries the
/// markup area with the comment balloons.
pub fn export(doc: &Document, opts: &PdfOptions) -> Result<Vec<u8>, PdfError> {
    export_document(doc, opts, None)
}

/// Archive the final document using the standard page layout and strict font embedding.
pub fn export_archival(doc: &Document, year: u16) -> Result<Vec<u8>, PdfError> {
    if !(1..=9999).contains(&year) {
        return Err(PdfError::Write("invalid archive year".into()));
    }
    export_document(
        doc,
        &PdfOptions::default(),
        Some(Fixed {
            archive_year: Some(year),
        }),
    )
}

fn export_document(
    doc: &Document,
    opts: &PdfOptions,
    fixed: Option<Fixed>,
) -> Result<Vec<u8>, PdfError> {
    write::guard(|| {
        let lo = LayoutOptions {
            hide_deleted: !opts.include_markup,
            comment_balloons: opts.comments,
            numeral: opts.numeral,
            ..Default::default()
        };
        let lay = layout_for_output(doc, &mut LayoutCache::new(), &lo);
        export_layout_inner(doc, &lay, opts, fixed)
    })
}

/// Write an existing layout of `doc` as PDF.
pub fn export_layout(
    doc: &Document,
    lay: &DocLayout,
    opts: &PdfOptions,
) -> Result<Vec<u8>, PdfError> {
    write::guard(|| export_layout_inner(doc, lay, opts, None))
}

/// Export with strict font embedding and deterministic metadata. An archive year
/// selects PDF/A-2b and provides the archive's explicit creation date.
pub fn export_fixed_layout(
    doc: &Document,
    lay: &DocLayout,
    opts: &PdfOptions,
    archive_year: Option<u16>,
) -> Result<Vec<u8>, PdfError> {
    if archive_year.is_some_and(|year| !(1..=9999).contains(&year)) {
        return Err(PdfError::Write("invalid archive year".into()));
    }
    write::guard(|| export_layout_inner(doc, lay, opts, Some(Fixed { archive_year })))
}

#[derive(Clone, Copy)]
struct Fixed {
    archive_year: Option<u16>,
}

fn export_layout_inner(
    doc: &Document,
    lay: &DocLayout,
    opts: &PdfOptions,
    fixed: Option<Fixed>,
) -> Result<Vec<u8>, PdfError> {
    let pages: Vec<usize> = match &opts.pages {
        Some(v) => {
            if let Some(bad) = v.iter().find(|p| **p >= lay.pages.len()) {
                return Err(PdfError::BadPage(bad.saturating_add(1)));
            }
            v.clone()
        }
        None => (0..lay.pages.len()).collect(),
    };
    if pages.is_empty() {
        return Err(PdfError::NoPages);
    }
    // krilla subsets fonts only when the document is finished, so one font it can't subset fails
    // the whole export. Draw that font's glyphs as outlines instead and write the document again.
    let mut outlined = HashSet::new();
    loop {
        match write_attempt(doc, lay, opts, &pages, &outlined, fixed)? {
            Attempt::Done(bytes) => return Ok(bytes),
            Attempt::BadFont(id, msg)
                if fixed.is_none()
                    && outlined.len() < MAX_OUTLINED_FONTS
                    && outlined.insert(id) =>
            {
                log::warn!("PDF: {msg}; its text is drawn as outlines");
            }
            Attempt::BadFont(_, msg) => return Err(PdfError::Write(msg)),
        }
    }
}

/// How many unsubsettable fonts we fall back to outlines for before giving up.
const MAX_OUTLINED_FONTS: usize = 32;

/// One try at writing the PDF.
enum Attempt {
    Done(Vec<u8>),
    /// The face with this id could not be embedded (and why).
    BadFont(u32, String),
}

fn write_attempt(
    doc: &Document,
    lay: &DocLayout,
    opts: &PdfOptions,
    pages: &[usize],
    outlined: &HashSet<u32>,
    fixed: Option<Fixed>,
) -> Result<Attempt, PdfError> {
    let archive_year = fixed.and_then(|profile| profile.archive_year);
    let configuration = if archive_year.is_some() {
        krilla::configure::ConfigurationBuilder::new()
            .with_archival_validator(krilla::configure::Archival::A2_B)
            .finish()
            .map_err(|error| PdfError::Write(format!("{error:?}")))?
    } else {
        Default::default()
    };
    let settings = krilla::SerializeSettings {
        compress_content_streams: opts.compress,
        enable_tagging: opts.tagged,
        configuration,
        ..Default::default()
    };
    let language = doc
        .styles
        .default_chr
        .lang
        .clone()
        .filter(|l| !l.is_empty() && l.is_ascii());
    let mut metadata = metadata(doc, opts);
    if fixed.is_some() {
        metadata.created = archive_year
            .or_else(|| {
                super::metadata::parse_iso(&doc.core.created)
                    .is_none()
                    .then_some(1970)
            })
            .map(|year| {
                super::DateTime::new(year)
                    .month(1)
                    .day(1)
                    .hour(0)
                    .minute(0)
                    .second(0)
                    .utc_offset_hour(0)
                    .utc_offset_minute(0)
            })
            .or(metadata.created);
    }
    let mut writer = Writer::new_with_language(settings, metadata, language);
    let pdf = writer.document_mut();

    let mut ex = Exporter {
        doc,
        lay,
        opts,
        out_index: pages.iter().enumerate().map(|(o, p)| (*p, o)).collect(),
        fonts: HashMap::new(),
        font_error: None,
        strict_fonts: fixed.is_some(),
        outlined,
        cmaps: HashMap::new(),
        images: HashMap::new(),
        vectors: HashMap::new(),
        tags: Vec::new(),
        tag_index: HashMap::new(),
        links: Vec::new(),
        bookmarks: std::cell::OnceCell::new(),
    };
    if let Some(o) = ex.outline(pages) {
        pdf.set_outline(o);
    }
    for &pi in pages {
        let Some(page) = lay.pages.get(pi) else {
            return Err(PdfError::BadPage(pi.saturating_add(1)));
        };
        if fixed.is_some()
            && (!page.w.is_finite() || !page.h.is_finite() || page.w <= 0.0 || page.h <= 0.0)
        {
            return Err(PdfError::Write(format!(
                "page {} has invalid geometry",
                pi + 1
            )));
        }
        let fit = Fit::of(page, opts.paper);
        let size = Size::from_wh(clamp_side(fit.paper_w), clamp_side(fit.paper_h))
            .ok_or(PdfError::NoPages)?;
        let mut kp = pdf.start_page_with(PageSettings::new(size));
        write::paint_page(&mut kp, |s| {
            ex.links.clear();
            // A page with a markup area is scaled down to fit its paper with the area beside it; a
            // print on other paper is scaled to it and centred.
            let scaled = fit.k != 1.0 || fit.dx != 0.0 || fit.dy != 0.0;
            if scaled {
                s.push_transform(&Transform::from_row(fit.k, 0.0, 0.0, fit.k, fit.dx, fit.dy));
            }
            // `page_w` is the document page's width: the page colour and watermark stay off the markup area.
            ex.page(s, page, clamp_side(fit.page_w), clamp_side(page.h));
            if scaled {
                s.pop();
            }
        })?;
        if opts.links {
            for a in ex.annotations(fit) {
                kp.add_annotation(a);
            }
        }
        kp.finish();
    }
    if opts.tagged {
        pdf.set_tag_tree(ex.tag_tree());
    }
    if let Some(error) = ex.font_error {
        return Err(error);
    }
    match writer.finish() {
        Ok(bytes) => Ok(Attempt::Done(bytes)),
        Err(WriteError::Serialization(error)) => match *error {
            KrillaError::Font(font, msg) => {
                let bad = ex
                    .fonts
                    .iter()
                    .find(|(_, (_, f))| f.as_ref() == Some(&font));
                match bad {
                    Some((id, (face, _))) => Ok(Attempt::BadFont(
                        *id,
                        format!(
                            "font {} {} could not be embedded ({msg})",
                            face.family, face.style
                        ),
                    )),
                    None => Err(PdfError::Write(format!(
                        "a font could not be embedded ({msg})"
                    ))),
                }
            }
            error => Err(PdfError::Write(format!("{error:?}"))),
        },
        Err(error) => Err(error.into()),
    }
}

/// How a layout page maps onto its PDF page: a page with a markup area (Print Markup) is scaled
/// by `k` to its paper width and centred vertically (`dy`). With [`PdfOptions::paper`] that
/// sheet is then scaled to the chosen paper and centred on it (`dx`, `dy`). Any other page is
/// drawn as it is.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Fit {
    /// The PDF page.
    paper_w: f32,
    paper_h: f32,
    /// The document page's width in layout points (without the markup area).
    page_w: f32,
    k: f32,
    dx: f32,
    dy: f32,
}

impl Fit {
    pub(crate) fn of(page: &Page, paper: Option<(f32, f32)>) -> Fit {
        let paper_w = page.w - page.markup;
        let own = if page.markup > 0.0 && ok(page.markup) && ok(page.w) && paper_w > 1.0 {
            let k = paper_w / page.w;
            Fit {
                paper_w,
                paper_h: page.h,
                page_w: paper_w,
                k,
                dx: 0.0,
                dy: page.h * (1.0 - k) / 2.0,
            }
        } else {
            Fit {
                paper_w: page.w,
                paper_h: page.h,
                page_w: page.w,
                k: 1.0,
                dx: 0.0,
                dy: 0.0,
            }
        };
        let Some((w, h)) = paper else { return own };
        let f = joyword_geom::fit_to_paper(own.paper_w, own.paper_h, w, h);
        Fit {
            paper_w: f.paper_w,
            paper_h: f.paper_h,
            page_w: own.page_w,
            k: own.k * f.k,
            dx: f.dx,
            dy: own.dy * f.k + f.dy,
        }
    }

    /// A layout point on the PDF page.
    pub(crate) fn point(self, x: f32, y: f32) -> (f32, f32) {
        (x * self.k + self.dx, y * self.k + self.dy)
    }
}
