//! Native save panels for document editors. Only the picker supplies a default
//! extension. Explicit paths still go through the editor's format checks.
use gpui_kit::{App, Task, Window};
use std::path::{Path, PathBuf};

fn default_extension(mut path: PathBuf, extension: &str) -> PathBuf {
    if path.extension().is_none() {
        path.set_extension(extension);
    }
    path
}

/// Each file type is a display label and an extension without the leading dot.
pub fn prompt_for_document_path(
    window: &Window,
    cx: &App,
    directory: &Path,
    suggestion: &str,
    default: (&str, &'static str),
    alternatives: &[(&str, &str)],
) -> Task<Result<Option<PathBuf>, String>> {
    let extension = default.1;
    // GPUI on Windows offers only All files. Use the same native picker as
    // JoySheet so the format selector and the suggested name agree.
    #[cfg(windows)]
    if !cx.is_test() {
        let mut dialog = rfd::AsyncFileDialog::new()
            .set_parent(window)
            .set_directory(directory)
            .set_file_name(suggestion)
            .add_filter(default.0, &[extension]);
        for &(label, ext) in alternatives {
            dialog = dialog.add_filter(label, &[ext]);
        }
        return cx.foreground_executor().spawn(async move {
            Ok(dialog
                .save_file()
                .await
                .map(|file| default_extension(file.path().to_owned(), extension)))
        });
    }
    #[cfg(not(windows))]
    let _ = (window, alternatives);
    let picker = cx.prompt_for_new_path(directory, Some(suggestion));
    cx.foreground_executor().spawn(async move {
        let path = picker
            .await
            .map_err(|e| e.to_string())?
            .map_err(|e| e.to_string())?;
        Ok(path.map(|p| default_extension(p, extension)))
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_supply_the_missing_extension() {
        for extension in ["pptx", "docx"] {
            assert_eq!(
                default_extension("项目简报".into(), extension),
                PathBuf::from(format!("项目简报.{extension}"))
            );
        }
        for name in [
            "季度.v2.PPTX",
            "原生.joydeck",
            "副本.DOCX",
            "拼写错误.pptxx",
        ] {
            assert_eq!(default_extension(name.into(), "pptx"), Path::new(name));
        }
    }
}
