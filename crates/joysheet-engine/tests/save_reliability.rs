use joysheet_engine::{Session, core::CellRef};
use serde_json::json;
include!("../../joyoffice-opc/tests/support/save_contract.rs");
const EXT: &str = "xlsx";
type Doc = Session;
fn blank(_: &Path) -> TestResult<Doc> {
    let mut d = Session::new();
    d.new_workbook();
    Ok(d)
}
fn open(path: &Path) -> TestResult<Doc> {
    let mut d = Session::new();
    d.execute("file.open", json!({"path":path}))?;
    Ok(d)
}
fn edit(d: &mut Doc, text: &str) -> TestResult {
    d.execute("cell.set", json!({"cell":"A1","input":text}))?;
    Ok(())
}
fn content(d: &Doc) -> TestResult<String> {
    Ok(d.doc()?.wb.active().ok_or("no sheet")?.value(CellRef::new(0, 0)).display())
}
fn dirty(d: &Doc) -> bool {
    d.active().is_some_and(|d| d.is_dirty())
}
fn save(d: &mut Doc, path: &Path, copy: bool) -> TestResult {
    if copy {
        d.execute("file.saveAs", json!({"path":path}))?;
    } else {
        assert_eq!(d.doc()?.path.as_deref(), path.to_str());
        d.execute("file.save", json!({}))?;
    }
    Ok(())
}
