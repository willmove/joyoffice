use joydeck_engine::{Command, TextTarget};
use joydeck_model::TextBody;
use joydeck_shell::{Cancellation, editor::Editor};
include!("../../joyoffice-opc/tests/support/save_contract.rs");
const EXT: &str = "pptx";
type Doc = Editor;
fn blank(root: &Path) -> TestResult<Doc> {
    Ok(Editor::new(root.join("recovery"))?)
}
fn open(path: &Path) -> TestResult<Doc> {
    Ok(Editor::prepare_open(
        path,
        path.with_extension("recovery"),
        &Cancellation::default(),
    )?)
}
fn edit(d: &mut Doc, text: &str) -> TestResult {
    d.session.execute(Command::SetText {
        target: TextTarget::Notes,
        body: Box::new(TextBody::from_text(text)),
    })?;
    Ok(())
}
fn content(d: &Doc) -> TestResult<String> {
    Ok(d.session
        .model()
        .slides
        .first()
        .ok_or("no slide")?
        .notes
        .text())
}
fn dirty(d: &Doc) -> bool {
    d.session.dirty()
}
fn save(d: &mut Doc, path: &Path, _copy: bool) -> TestResult {
    let result = d.save_job(path.to_owned())?.run()?;
    d.apply_saved(result);
    Ok(())
}
