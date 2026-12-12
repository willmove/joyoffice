use joyword_shell::reader::Reader;
use std::sync::atomic::AtomicBool;
include!("../../joyoffice-opc/tests/support/save_contract.rs");
const EXT: &str = "docx";
type Doc = Reader;
fn blank(_: &Path) -> TestResult<Doc> {
    Ok(Reader::blank(&AtomicBool::new(false))?)
}
fn open(path: &Path) -> TestResult<Doc> {
    Ok(Reader::open(path, &AtomicBool::new(false))?)
}
fn edit(d: &mut Doc, text: &str) -> TestResult {
    d.edit_command("select.all", &serde_json::json!({}))?;
    d.replace_text(None, text)?;
    Ok(())
}
fn content(d: &Doc) -> TestResult<String> {
    Ok(d.body_text())
}
fn dirty(d: &Doc) -> bool {
    d.is_dirty()
}
fn save(d: &mut Doc, path: &Path, copy: bool) -> TestResult {
    let job = d.save_job(path.to_owned(), copy)?;
    let receipt = job.confirm_original().run()?;
    d.apply_save(receipt);
    Ok(())
}
