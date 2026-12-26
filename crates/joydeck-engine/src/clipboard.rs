//! Document-local link references on data received from the system clipboard.
use crate::{
    Command, media_refs, text, text_resources,
    transfer::{self, MAX_GROUP_DEPTH, PASTE_OFFSET, Resource, Transfer},
};
use joydeck_model::{
    Presentation, Shape, ShapeKind, TextBody, Xfrm,
    text::{Action, Hyperlink, RunProps, safe_url},
};
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;

/// Insert an external formatted fragment as a new canvas text box in one transaction.
pub fn text_box(body: TextBody) -> Command {
    text_box_with_resources(body, vec![])
}

fn text_box_with_resources(mut body: TextBody, media: Vec<Resource>) -> Command {
    for paragraph in &mut body.paragraphs {
        paragraph
            .def_props
            .font
            .get_or_insert_with(|| "Arial".into());
        paragraph.def_props.size.get_or_insert(24.);
    }
    Command::PasteObjects {
        transfer: Box::new(Transfer {
            joydeck_objects: 1,
            shapes: vec![Shape {
                name: "Text".into(),
                xfrm: Some(Xfrm::new(
                    80. - PASTE_OFFSET,
                    100. - PASTE_OFFSET,
                    400.,
                    80.,
                )),
                text: Some(body),
                text_box: true,
                ..Default::default()
            }],
            media,
        }),
    }
}

struct LinkScope<'a> {
    document: Option<&'a Presentation>,
    transfer_media: bool,
    adjusted: bool,
}

impl LinkScope<'_> {
    fn link(&mut self, slot: &mut Option<Hyperlink>) {
        let Some(link) = slot else { return };
        let valid = match &link.action {
            Action::Slide { slide } => self.document.is_some_and(|doc| doc.slide(*slide).is_some()),
            Action::CustomShow { name, .. } => self
                .document
                .is_some_and(|doc| doc.custom_shows.iter().any(|show| show.name == *name)),
            Action::PlayMedia => self.document.is_some(),
            Action::Url { url } => safe_url(url) && !url.chars().any(char::is_control),
            Action::Program { .. } => false,
            Action::NextSlide
            | Action::PreviousSlide
            | Action::FirstSlide
            | Action::LastSlide
            | Action::EndShow
            | Action::LastViewed => true,
        };
        if !valid {
            *slot = None;
            self.adjusted = true;
            return;
        }
        if let Some(slide) = link.zoom_return
            && !self.document.is_some_and(|doc| doc.slide(slide).is_some())
        {
            link.zoom_return = None;
            self.adjusted = true;
        }
        if !self.transfer_media
            && let Some(sound) = link.sound
            && !self.document.is_some_and(|doc| doc.media(sound).is_some())
        {
            link.sound = None;
            self.adjusted = true;
        }
    }

    fn run(&mut self, props: &mut RunProps) {
        self.link(&mut props.link);
        self.link(&mut props.hover);
    }

    fn text(&mut self, body: &mut TextBody) {
        for level in body.list_style.levels.iter_mut().flatten() {
            self.run(&mut level.run);
        }
        for paragraph in &mut body.paragraphs {
            self.run(&mut paragraph.def_props);
            self.run(&mut paragraph.end_props);
            for run in &mut paragraph.runs {
                self.run(&mut run.props);
            }
        }
    }

    fn objects(&mut self, shapes: &mut [Shape], depth: usize) {
        for shape in shapes {
            self.link(&mut shape.click);
            self.link(&mut shape.hover);
            if let Some(body) = &mut shape.text {
                self.text(body);
            }
            match &mut shape.kind {
                ShapeKind::Table(table) => {
                    for cell in table.rows.iter_mut().flat_map(|row| &mut row.cells) {
                        self.text(&mut cell.text);
                    }
                }
                ShapeKind::Group { children, .. } if depth < MAX_GROUP_DEPTH => {
                    self.objects(children, depth + 1);
                }
                _ => {}
            }
        }
    }
}

fn scope_links(body: &mut TextBody, document: Option<&Presentation>) -> bool {
    let mut scope = LinkScope {
        document,
        transfer_media: false,
        adjusted: false,
    };
    scope.text(body);
    scope.adjusted
}

/// Scope a fragment without portable media to a verified open document.
pub fn scope_text(body: &mut TextBody, document: Option<&Presentation>) -> Result<bool, String> {
    let adjusted = scope_links(body, document);
    let mut missing = false;
    media_refs::visit::text(body, &mut |id| {
        missing |= !document.is_some_and(|doc| doc.media(*id).is_some());
    });
    if missing {
        return Err("此富文字引用源文稿的图片。可在源文稿内粘贴，或复制整个对象以携带图片".into());
    }
    Ok(adjusted)
}

/// Version 1 text metadata. Older copies have no document token or embedded
/// images. A numeric slide/media id alone cannot establish document identity.
#[derive(Deserialize, Serialize)]
pub struct TextFragment {
    #[serde(rename = "joydeck-text")]
    version: u32,
    #[serde(default)]
    document: Option<[u8; 16]>,
    pub body: TextBody,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    images: Vec<Resource>,
}

impl TextFragment {
    pub const MAX_METADATA: usize = 1024 * 1024;

    pub fn external(body: TextBody) -> Self {
        Self {
            version: 1,
            document: None,
            body,
            images: vec![],
        }
    }

    pub fn capture(
        body: TextBody,
        model: &Presentation,
        token: Option<[u8; 16]>,
    ) -> Result<Self, String> {
        // Keep local actions for another view of this document. Only transfer
        // embedded images that remain referenced after scoping foreign links.
        let mut portable = body.clone();
        scope_links(&mut portable, None);
        let images = text_resources::capture(model, &portable)?;
        if images.iter().map(|image| image.data.len()).sum::<usize>() > Self::MAX_METADATA {
            return Err("富文字图片超过剪贴板上限，请复制整个对象".into());
        }
        Ok(Self {
            version: 1,
            document: token,
            body,
            images,
        })
    }

    pub fn supported(&self) -> bool {
        self.version == 1
    }

    /// A matching token grants access only to references still live in the
    /// destination. Foreign image resources must exactly cover the fragment.
    pub fn prepare(
        mut self,
        model: &Presentation,
        local: Option<[u8; 16]>,
    ) -> Result<PreparedText, String> {
        if !self.supported() || self.body.is_empty() {
            return Err("剪贴板富文字不可用".into());
        }
        text::validate(&self.body)?;
        let same_document = self.document.is_some() && self.document == local;
        let adjusted = if same_document {
            // Undo followed by a different edit can reuse a media id even
            // within the same session. Never substitute new bytes silently.
            if self.images.iter().any(|image| {
                !model.media(image.id).is_some_and(|item| {
                    item.link.is_none()
                        && item.content_type == image.content_type
                        && item.data.as_ref() == &image.data
                })
            }) {
                return Err("原文稿图片已更改，请重新复制".into());
            }
            self.images.clear();
            scope_text(&mut self.body, Some(model))?
        } else if self.images.is_empty() {
            scope_text(&mut self.body, None)?
        } else {
            let adjusted = scope_links(&mut self.body, None);
            text_resources::validate(&self.body, &self.images)?;
            adjusted
        };
        Ok(PreparedText {
            body: self.body,
            images: self.images,
            adjusted,
        })
    }
}

pub struct PreparedText {
    pub body: TextBody,
    pub images: Vec<Resource>,
    pub adjusted: bool,
}

impl PreparedText {
    pub fn on_canvas(self, model: &Presentation) -> Result<Command, String> {
        let resources = if self.images.is_empty() {
            // Local pictures and sounds use the same remapping and byte-based
            // deduplication path as object paste.
            transfer::capture_resources(model, text_resources::refs(&self.body))?
        } else {
            self.images
        };
        Ok(text_box_with_resources(self.body, resources))
    }
}

/// Object transfers carry their own media and the engine remaps it at insertion.
pub fn scope_objects(transfer: &mut Transfer, document: Option<&Presentation>) -> bool {
    let mut scope = LinkScope {
        document,
        transfer_media: true,
        adjusted: false,
    };
    scope.objects(&mut transfer.shapes, 0);
    if scope.adjusted {
        let mut retained = BTreeSet::new();
        media_refs::visit::shapes(&transfer.shapes, &mut |id| {
            retained.insert(*id);
        });
        transfer.media.retain(|part| retained.contains(&part.id));
    }
    scope.adjusted
}

/// Reject incoming draft links whose meaning cannot be established without a
/// verified source document. Do not strip or silently retarget user content.
pub(crate) fn validate_foreign_text_links(body: &TextBody) -> Result<(), String> {
    let mut checked = body.clone();
    if scope_links(&mut checked, None) {
        return Err(
            "incoming text has unsafe or document-local links; scope them before paste".into(),
        );
    }
    Ok(())
}
