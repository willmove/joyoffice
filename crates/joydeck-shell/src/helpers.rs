//! Owned helper discovery and scratch lifetime, adapted from JoyOffice platform helpers/playback.
use std::{path::PathBuf, process::Command};

pub enum Adapter {
    Media,
    Print,
    Video,
}

impl Adapter {
    fn name(&self) -> &'static str {
        match self {
            Self::Media => "media",
            Self::Print => "print",
            Self::Video => "video",
        }
    }

    #[cfg(windows)]
    fn embedded(&self) -> &'static [u8] {
        match self {
            Self::Media => include_bytes!(concat!(env!("OUT_DIR"), "/joydeck-media-windows.exe")),
            Self::Print => include_bytes!(concat!(env!("OUT_DIR"), "/joydeck-print-windows.exe")),
            Self::Video => include_bytes!(concat!(env!("OUT_DIR"), "/joydeck-video-windows.exe")),
        }
    }
}

// xtask builds the Swift binaries next to the product. Cargo may place
// tests in deps/ or in build/joydeck-shell/<unit hash>/out/. Only accept
// those layouts; never walk arbitrary executable ancestors for a helper.
#[cfg(any(not(windows), test))]
fn cargo_test_profile(parent: &std::path::Path) -> Option<&std::path::Path> {
    use std::ffi::OsStr;
    match parent.file_name()?.to_str()? {
        "deps" => parent.parent(),
        "out" => {
            let unit = parent.parent()?;
            let hash = unit.file_name()?.to_str()?;
            let package = unit.parent()?;
            let build = package.parent()?;
            if hash.len() != 16
                || !hash.bytes().all(|c| c.is_ascii_hexdigit())
                || package.file_name()? != OsStr::new("joydeck-shell")
                || build.file_name()? != OsStr::new("build")
            {
                return None;
            }
            build.parent()
        }
        _ => None,
    }
}

#[test]
fn macos_helper_profile_matches_only_known_cargo_test_layouts() {
    use std::path::Path;
    let profile = Path::new("target/aarch64-apple-darwin/debug");
    for subdir in ["deps", "build/joydeck-shell/b97b4c3f9849c49c/out"] {
        assert_eq!(cargo_test_profile(&profile.join(subdir)), Some(profile));
    }
    for subdir in [
        "JoyDeck.app/Contents/MacOS",
        "out",
        "build/joydeck-shell/invalid/out",
        "build/unrelated/b97b4c3f9849c49c/out",
        "other/joydeck-shell/b97b4c3f9849c49c/out",
    ] {
        assert_eq!(cargo_test_profile(&profile.join(subdir)), None);
    }
}

#[cfg(not(windows))]
fn find_macos_adapter(adapter: Adapter) -> Result<PathBuf, String> {
    let kind = adapter.name();
    if !cfg!(target_os = "macos") || matches!(adapter, Adapter::Print) {
        return Err(format!("{kind} adapter is unavailable on this platform"));
    }
    let exe = std::env::current_exe().map_err(|e| e.to_string())?;
    let parent = exe.parent().ok_or("executable directory missing")?;
    let name = format!("joydeck-{kind}-macos");
    let path = parent.join(&name);
    if path.is_file() {
        return Ok(path);
    }
    if let Some(profile_dir) = cargo_test_profile(parent) {
        let sibling = profile_dir.join(&name);
        if sibling.is_file() {
            return Ok(sibling);
        }
    }
    Err(format!(
        "missing adapter {}: build native helpers or use the complete development package",
        path.display()
    ))
}
fn command(path: impl AsRef<std::ffi::OsStr>) -> Command {
    let command = Command::new(path);
    #[cfg(windows)]
    let command = {
        use std::os::windows::process::CommandExt;
        let mut command = command;
        command.creation_flags(0x08000000);
        command
    };
    command
}
/// .NET Framework/WinRT media APIs reject Rust's canonical `\\?\` file prefix.
/// These paths already refer to our owned scratch directory; retain that canonical path for cleanup.
pub fn native_path(path: &std::path::Path) -> Result<PathBuf, String> {
    let text = path
        .to_str()
        .ok_or("native adapter requires a Unicode path")?;
    Ok(if let Some(unc) = text.strip_prefix("\\\\?\\UNC\\") {
        PathBuf::from(format!("\\\\{unc}"))
    } else {
        PathBuf::from(text.strip_prefix("\\\\?\\").unwrap_or(text))
    })
}
pub struct Scratch(pub PathBuf);
impl Scratch {
    pub fn new() -> Result<Self, String> {
        let mut bytes = [0u8; 16];
        getrandom::fill(&mut bytes).map_err(|e| e.to_string())?;
        let suffix = bytes.iter().map(|b| format!("{b:02x}")).collect::<String>();
        let parent = std::env::temp_dir()
            .canonicalize()
            .map_err(|e| e.to_string())?;
        let path = parent.join(format!("joydeck-{}-{suffix}", std::process::id()));
        std::fs::create_dir(&path).map_err(|e| e.to_string())?;
        Ok(Self(path))
    }

    pub fn adapter_command(&self, adapter: Adapter) -> Result<Command, String> {
        #[cfg(windows)]
        {
            use std::io::Write;

            let kind = adapter.name();
            let path = self.0.join(format!("joydeck-{kind}-windows.exe"));
            std::fs::File::create_new(&path)
                .and_then(|mut file| file.write_all(adapter.embedded()))
                .map_err(|error| {
                    format!("Cannot prepare the built-in Windows {kind} adapter: {error}")
                })?;
            let mut command = command(&path);
            command.current_dir(&self.0);
            Ok(command)
        }
        #[cfg(not(windows))]
        {
            find_macos_adapter(adapter).map(command)
        }
    }
}
impl Drop for Scratch {
    fn drop(&mut self) {
        // Fresh random directory; refuse cleanup after a link/parent substitution.
        if let (Ok(parent), Ok(target)) =
            (std::env::temp_dir().canonicalize(), self.0.canonicalize())
            && target.parent() == Some(parent.as_path())
            && target == self.0
        {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }
}

#[cfg(all(test, windows))]
mod tests {
    use super::*;

    #[test]
    fn windows_adapters_are_staged_inside_the_owned_scratch_directory() -> Result<(), String> {
        let scratch = Scratch::new()?;
        let directory = scratch.0.clone();
        for adapter in [Adapter::Media, Adapter::Print, Adapter::Video] {
            let command = scratch.adapter_command(adapter)?;
            let executable = std::path::Path::new(command.get_program());
            assert_eq!(executable.parent(), Some(directory.as_path()));
            assert_eq!(command.get_current_dir(), Some(directory.as_path()));
            let bytes = std::fs::read(executable).map_err(|error| error.to_string())?;
            assert!(bytes.starts_with(b"MZ"));
        }
        drop(scratch);
        assert!(!directory.exists());
        Ok(())
    }
}
