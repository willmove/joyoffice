//! Print selected pages from the current presentation snapshot.
use crate::reader::{RasterScene, Reader};
use serde_json::json;

#[derive(Clone)]
pub struct PrintJob {
    scene: RasterScene,
    pages: Vec<usize>,
}

impl Reader {
    fn print_scene(&self) -> RasterScene {
        let mut scene = self.scene();
        if scene.options.display.marks
            || self.engine().view.read_mode
            || self.engine().view.mode != joyword_layout::ViewMode::Print
            || joyword_layout::has_output_page_references(&scene.doc)
        {
            // Output uses print pagination and resolves page references after it settles.
            scene.layout = self
                .engine()
                .export_layout_with(scene.options.display.markup);
        }
        scene
    }

    pub fn print_preview_job(&self) -> Result<(PrintJob, usize), String> {
        if self.is_composing() {
            return Err("Finish or cancel the composition before previewing".into());
        }
        let mut scene = self.print_scene();
        // Match the PDF display list, not the editor's dimming, marks or prompts.
        scene.options.display = joyword_layout::display::DisplayOptions {
            markup: scene.options.display.markup,
            dim_header: false,
            ..Default::default()
        };
        let engine = self.engine();
        let page = scene
            .layout
            .caret_on(&engine.sel.focus, engine.page_hint)
            .map_or(0, |caret| caret.page);
        let pages = (0..scene.layout.pages.len()).collect();
        Ok((PrintJob { scene, pages }, page))
    }

    pub fn print_job(&self, pages: &str) -> Result<PrintJob, String> {
        if self.is_composing() {
            return Err("Finish or cancel the composition before printing".into());
        }
        let scene = self.print_scene();
        let plan =
            joyword_engine::print::plan(&json!({"pages":pages}), scene.layout.pages.len(), (0, 0))
                .map_err(|e| e.to_string())?;
        if plan.chosen > 32 {
            return Err("Select at most 32 pages per system print job".into());
        }
        Ok(PrintJob {
            scene,
            pages: plan.pages,
        })
    }
}

impl PrintJob {
    pub fn page_count(&self) -> usize {
        self.pages.len()
    }

    #[cfg(not(windows))]
    pub fn preview_png(&self, index: usize) -> Result<Vec<u8>, String> {
        let page = *self.pages.get(index).ok_or("Page is out of range")?;
        // RasterScene enforces the same per-page pixel budget as the editor.
        Ok(self.scene.raster(page, 1.5)?.to_png())
    }

    #[cfg(windows)]
    pub fn preview_png(&self, index: usize) -> Result<Vec<u8>, String> {
        use std::fs;
        let page = *self.pages.get(index).ok_or("Page is out of range")?;
        let one = Self {
            scene: self.scene.clone(),
            pages: vec![page],
        };
        let dir = tempfile::tempdir().map_err(|e| e.to_string())?;
        let pdf = dir.path().join("document.pdf");
        fs::write(&pdf, one.pdf(false)?).map_err(|e| e.to_string())?;
        render_windows_pdf(&pdf, 1).map_err(|e| e.to_string())?;
        fs::read(dir.path().join("page-1.png")).map_err(|e| e.to_string())
    }

    pub fn pdf(&self, links: bool) -> Result<Vec<u8>, String> {
        let bytes = joyword_pdf::export_layout(
            &self.scene.doc,
            &self.scene.layout,
            &joyword_pdf::PdfOptions {
                pages: Some(self.pages.clone()),
                include_markup: self.scene.options.display.markup,
                links,
                ..Default::default()
            },
        )
        .map_err(|error| error.to_string())?;
        if bytes.len() > 256 << 20 {
            return Err("Print PDF exceeds 256 MiB".into());
        }
        Ok(bytes)
    }

    #[cfg(windows)]
    pub fn dialog(&self) -> Result<bool, String> {
        use std::{fs, os::windows::process::CommandExt, process::Command};
        let dir = tempfile::tempdir().map_err(|e| e.to_string())?;
        let pdf = dir.path().join("document.pdf");
        fs::write(&pdf, self.pdf(false)?).map_err(|e| e.to_string())?;
        render_windows_pdf(&pdf, self.pages.len() as u32).map_err(|e| e.to_string())?;
        let script = dir.path().join("print.ps1");
        fs::write(
            &script,
            include_str!("../../../scripts/joysheet/native-print.ps1"),
        )
        .map_err(|e| e.to_string())?;
        let mut command = Command::new("pwsh.exe");
        command
            .env_remove("JOYWORD_CONTROL_KEY")
            .args(["-NoProfile", "-STA", "-File"])
            .arg(script)
            .arg("-Directory")
            .arg(dir.path())
            .args([
                "-OwnerProcessId",
                &std::process::id().to_string(),
                "-JobName",
                "JoyWord",
            ])
            .creation_flags(0x08000000);
        // Includes time spent in the native dialog. No automatic retry: a
        // timeout after submission cannot establish that the queue is empty.
        let output =
            crate::print_process::run(&mut command, std::time::Duration::from_secs(15 * 60))?;
        decode_dialog_result(
            output.status.success(),
            &output.stdout,
            &output.stderr,
            self.pages.len(),
        )
    }
}

// Also compiled in non-Windows tests; it never launches a process or queue.
#[cfg(any(windows, test))]
fn decode_dialog_result(
    success: bool,
    stdout: &[u8],
    stderr: &[u8],
    selected_pages: usize,
) -> Result<bool, String> {
    if !success {
        let message: String = String::from_utf8_lossy(stderr)
            .trim()
            .chars()
            .take(2000)
            .collect();
        return Err(if message.is_empty() {
            "Print dialog process failed".into()
        } else {
            message
        });
    }
    #[derive(serde::Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Reply {
        outcome: String,
        #[serde(rename = "queueSubmitted")]
        queue_submitted: bool,
        pages: Option<usize>,
    }
    let invalid = || "Invalid print dialog result".to_string();
    if stdout.len() > 4096 || !(1..=32).contains(&selected_pages) {
        return Err(invalid());
    }
    let reply: Reply = serde_json::from_slice(stdout).map_err(|_| invalid())?;
    match (reply.outcome.as_str(), reply.queue_submitted, reply.pages) {
        ("submitted", true, Some(pages)) if (1..=selected_pages).contains(&pages) => Ok(true),
        ("cancelled", false, None) => Ok(false),
        _ => Err(invalid()),
    }
}

#[cfg(windows)]
fn render_windows_pdf(path: &std::path::Path, count: u32) -> windows::core::Result<()> {
    use windows::{
        Data::Pdf::{PdfDocument, PdfPageRenderOptions},
        Storage::{
            StorageFile,
            Streams::{DataReader, InMemoryRandomAccessStream},
        },
        core::{Error, HRESULT, HSTRING},
    };
    let invalid = |message| Error::new(HRESULT(0x80070057u32 as i32), message);
    let file = StorageFile::GetFileFromPathAsync(&HSTRING::from(path.as_os_str()))?.join()?;
    let pdf = PdfDocument::LoadFromFileAsync(&file)?.join()?;
    if pdf.PageCount()? != count || !(1..=32).contains(&count) {
        return Err(invalid("Unexpected print PDF page count"));
    }
    let mut total = 0;
    for i in 0..count {
        let page = pdf.GetPage(i)?;
        let size = page.Size()?;
        if !size.Width.is_finite()
            || !size.Height.is_finite()
            || size.Width <= 0.0
            || size.Height <= 0.0
        {
            return Err(invalid("Invalid PDF page geometry"));
        }
        let scale = (1500.0 / size.Width).min(2400.0 / size.Height);
        let render = |scale: f32| -> windows::core::Result<Option<Vec<u8>>> {
            let options = PdfPageRenderOptions::new()?;
            options.SetDestinationWidth((size.Width * scale).round().max(1.0) as u32)?;
            options.SetDestinationHeight((size.Height * scale).round().max(1.0) as u32)?;
            let stream = InMemoryRandomAccessStream::new()?;
            page.RenderWithOptionsToStreamAsync(&stream, &options)?
                .join()?;
            let length = stream.Size()?;
            if length > 16 << 20 {
                return Ok(None);
            }
            let reader = DataReader::CreateDataReader(&stream.GetInputStreamAt(0)?)?;
            reader.LoadAsync(length as u32)?.join()?;
            let mut bytes = vec![0; length as usize];
            reader.ReadBytes(&mut bytes)?;
            // WinRT takes DIPs. Check encoded pixel geometry before handing the
            // bitmap to the native paginator, including on scaled displays.
            let image = joyword_geom::picture::probe(&bytes)
                .map_err(|_| invalid("Invalid print bitmap"))?;
            Ok((u64::from(image.width) * u64::from(image.height) <= 4_000_000).then_some(bytes))
        };
        let bytes = match render(scale)? {
            Some(bytes) => bytes,
            None => render(scale * 0.5)?.ok_or_else(|| invalid("Print bitmap budget exceeded"))?,
        };
        total += bytes.len();
        if total > 128 << 20 {
            return Err(invalid("Print bitmap budget exceeded"));
        }
        std::fs::write(path.with_file_name(format!("page-{}.png", i + 1)), bytes)?;
        page.Close()?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::AtomicBool;

    #[test]
    fn print_range_uses_unsaved_pages_and_keeps_the_edit_revision() -> Result<(), String> {
        let mut reader = Reader::blank(&AtomicBool::new(false))?;
        reader.execute("text.insert", &json!({"text":"First page"}))?;
        reader.execute("text.pageBreak", &json!({}))?;
        reader.execute("text.insert", &json!({"text":"Second page"}))?;
        let version = reader.engine().rev();
        assert!(reader.print_job("3").is_err());
        let job = reader.print_job("2")?;
        assert_eq!(job.pages, [1]);
        assert!(job.pdf(true)?.starts_with(b"%PDF-"));
        assert_eq!(reader.engine().rev(), version);
        Ok(())
    }

    #[test]
    fn printing_resolves_body_page_references_without_editing_the_session() -> Result<(), String> {
        use joyword_engine::doc::{Document, InlineObject, Path, Pos, StoryRef};
        use joyword_layout::{DocLayout, Placed};

        let mut doc = Document::from_text("See page \nTarget");
        doc.insert_object(
            &Pos::body(0, "See page ".len()),
            InlineObject::Field {
                instr: "PAGEREF Target".into(),
                result: "99".into(),
                locked: false,
                dirty: false,
                code: false,
                form: String::new(),
            },
            &Default::default(),
        )
        .map_err(|err| err.to_string())?;
        doc.para_mut(StoryRef::Body, &Path::top(1))
            .map_err(|err| err.to_string())?
            .props
            .page_break_before = Some(true);
        doc.insert_object(
            &Pos::body(1, 0),
            InlineObject::BookmarkStart {
                name: "Target".into(),
            },
            &Default::default(),
        )
        .map_err(|err| err.to_string())?;
        let bytes = joyword_docx::write(&doc).map_err(|err| err.to_string())?;
        let reader = Reader::from_bytes("Page reference", &bytes, &AtomicBool::new(false))?;
        let field_results = |layout: &DocLayout| {
            layout.pages[0]
                .items
                .iter()
                .filter_map(|item| match item {
                    Placed::Lines { para, .. } => Some(&para.shown),
                    _ => None,
                })
                .flatten()
                .map(|entry| entry.1.clone())
                .collect::<Vec<_>>()
        };
        let revision = reader.engine().rev();
        assert_eq!(field_results(reader.geometry()), ["99"]);
        let job = reader.print_job("1")?;
        assert_eq!(job.pages, [0]);
        assert_eq!(field_results(&job.scene.layout), ["2"]);
        assert!(job.pdf(false)?.starts_with(b"%PDF-"));
        assert_eq!(field_results(reader.geometry()), ["99"]);
        assert_eq!(reader.engine().rev(), revision);
        Ok(())
    }

    #[test]
    fn native_reply_distinguishes_submission_cancellation_and_process_failure() {
        assert_eq!(
            decode_dialog_result(
                true,
                br#"{"outcome":"submitted","queueSubmitted":true,"pages":2}"#,
                b"",
                3
            ),
            Ok(true)
        );
        assert_eq!(
            decode_dialog_result(
                true,
                br#"{"outcome":"cancelled","queueSubmitted":false}"#,
                b"",
                3
            ),
            Ok(false)
        );
        // Process failure wins even if stdout claims cancellation or success.
        for outcome in [
            br#"{"outcome":"cancelled","queueSubmitted":false}"#.as_slice(),
            br#"{"outcome":"submitted","queueSubmitted":true,"pages":1}"#,
        ] {
            assert!(decode_dialog_result(false, outcome, b"", 1).is_err());
        }
        assert_eq!(
            decode_dialog_result(false, b"", b"  synthetic failure  ", 1),
            Err("synthetic failure".into())
        );
    }

    #[test]
    fn native_reply_rejects_inconsistent_or_malformed_queue_claims() {
        for reply in [
            r#"{"outcome":"submitted","queueSubmitted":false,"pages":1}"#,
            r#"{"outcome":"cancelled","queueSubmitted":true}"#,
            r#"{"outcome":"cancelled","queueSubmitted":false,"pages":1}"#,
            r#"{"outcome":"submitted","queueSubmitted":true}"#,
            r#"{"outcome":"submitted","queueSubmitted":true,"pages":0}"#,
            r#"{"outcome":"submitted","queueSubmitted":true,"pages":3}"#,
            r#"{"outcome":"submitted","queueSubmitted":true,"pages":-1}"#,
            r#"{"outcome":"submitted","queueSubmitted":true,"pages":1.5}"#,
            r#"{"outcome":"submitted","queueSubmitted":true,"queueSubmitted":false,"pages":1}"#,
            r#"{"outcome":"validated","queueSubmitted":false}"#,
            r#"{"outcome":"cancelled","queueSubmitted":false} trailing"#,
            r#"{"outcome":"cancelled","queueSubmitted":"false"}"#,
        ] {
            assert!(
                decode_dialog_result(true, reply.as_bytes(), b"", 2).is_err(),
                "{reply}"
            );
        }
        assert!(decode_dialog_result(true, &[b' '; 4097], b"", 2).is_err());
        assert!(decode_dialog_result(true, &[255], b"", 2).is_err());
    }

    #[test]
    fn print_snapshot_is_stable_after_edit_and_formatting_marks_do_not_change_pdf()
    -> Result<(), String> {
        // Blank documents otherwise use the export clock for PDF dates/IDs.
        // Fix the input metadata so full-byte assertions test content, not time.
        let mut document = joyword_engine::blank_document(&Default::default());
        document.core.created = "2026-01-01T00:00:00Z".into();
        let source = joyword_docx::write(&document).map_err(|e| e.to_string())?;
        let mut reader = Reader::from_bytes("print snapshot", &source, &AtomicBool::new(false))?;
        reader.execute("text.insert", &json!({"text":"Unpublished print snapshot"}))?;
        let job = reader.print_job("")?;
        let before = job.pdf(false)?;
        std::thread::sleep(std::time::Duration::from_millis(1100));
        let revision = reader.engine().rev();
        reader.execute("view.marks", &json!({"value":true}))?;
        assert_eq!(reader.print_job("")?.pdf(false)?, before);
        assert_eq!(reader.engine().rev(), revision);
        reader.execute("text.insert", &json!({"text":" later edit"}))?;
        assert_eq!(job.pdf(false)?, before);
        assert_ne!(reader.print_job("")?.pdf(false)?, before);
        Ok(())
    }

    #[test]
    fn preview_uses_current_page_and_a_stable_print_snapshot() -> Result<(), String> {
        let mut reader = Reader::blank(&AtomicBool::new(false))?;
        reader.execute("text.insert", &json!({"text":"First page"}))?;
        reader.execute("text.pageBreak", &json!({}))?;
        reader.execute("text.insert", &json!({"text":"Second page"}))?;
        let (preview, page) = reader.print_preview_job()?;
        assert_eq!((preview.page_count(), page), (2, 1));
        let first = preview.preview_png(0)?;
        let second = preview.preview_png(1)?;
        assert_ne!(first, second);
        assert!(joyword_geom::picture::probe(&second).is_ok());
        assert!(preview.preview_png(2).is_err());
        let revision = reader.engine().rev();
        reader.execute("view.marks", &json!({"value":true}))?;
        assert_eq!(reader.engine().rev(), revision);
        assert!(reader.scene().options.display.marks);
        assert_eq!(reader.print_preview_job()?.0.preview_png(1)?, second);
        reader.execute("text.insert", &json!({"text":" later edit"}))?;
        assert_eq!(preview.preview_png(1)?, second);
        assert_ne!(reader.print_preview_job()?.0.preview_png(1)?, second);
        Ok(())
    }

    #[cfg(windows)]
    #[test]
    fn windows_print_pipeline_validates_the_selected_page_without_a_queue() -> Result<(), String> {
        use std::{fs, process::Command};
        let mut reader = Reader::blank(&AtomicBool::new(false))?;
        reader.execute("text.insert", &json!({"text":"First page"}))?;
        reader.execute("text.pageBreak", &json!({}))?;
        reader.execute("text.insert", &json!({"text":"Second page"}))?;
        let dir = tempfile::tempdir().map_err(|e| e.to_string())?;
        let pdf = dir.path().join("document.pdf");
        fs::write(&pdf, reader.print_job("2")?.pdf(false)?).map_err(|e| e.to_string())?;
        render_windows_pdf(&pdf, 1).map_err(|e| e.to_string())?;
        let script = dir.path().join("print.ps1");
        fs::write(
            &script,
            include_str!("../../../scripts/joysheet/native-print.ps1"),
        )
        .map_err(|e| e.to_string())?;
        let run = |page: &str| {
            Command::new("pwsh.exe")
                .args(["-NoProfile", "-STA", "-File"])
                .arg(&script)
                .arg("-Directory")
                .arg(dir.path())
                .args(["-Validate", "-FromPage", page])
                .output()
                .map_err(|e| e.to_string())
        };
        let output = run("1")?;
        if !output.status.success() {
            return Err(String::from_utf8_lossy(&output.stderr).into());
        }
        let report: serde_json::Value =
            serde_json::from_slice(&output.stdout).map_err(|e| e.to_string())?;
        assert_eq!(report["pages"], 1);
        assert_eq!(report["queueSubmitted"], false);
        assert!(!run("2")?.status.success());
        Ok(())
    }
}
