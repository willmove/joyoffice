use crate::{
    Product,
    install::{Channel, Installation},
    invalid,
};
use std::{
    collections::HashSet,
    fs::{self, File},
    io::{self, Read},
    path::Path,
};

pub(super) fn install(here: &Installation, package: &Path, version: &str) -> io::Result<()> {
    let directory = match here.channel {
        Channel::Bundle => Some(here.product.bundle()),
        Channel::AppDir => Some("Joysheet.AppDir"),
        _ => None,
    };
    let root = if directory.is_some() {
        here.root
            .parent()
            .ok_or_else(|| invalid("missing application directory"))?
    } else {
        &here.root
    };
    let stage = tempfile::Builder::new()
        .prefix(".joyoffice-stage-")
        .tempdir_in(root)?;
    let (gui, cli) = here.executables();
    // A flat ZIP may be unpacked into a user's working directory. Only manage
    // the runtime pair and build records; never replace sample or user files.
    let mut names = vec![
        cli.clone(),
        "BUILD-INFO.json".into(),
        "SBOM.spdx.json".into(),
        "SOURCE-HASHES.json".into(),
        gui.clone(),
    ];
    if here.product == Product::Deck && here.target.os == "macos" {
        names.extend(["joydeck-video-macos".into(), "joydeck-media-macos".into()]);
    }
    let prefix = if here.product == Product::Word {
        String::new()
    } else {
        format!(
            "{}-{version}-{}-{}-release/",
            here.product.id(),
            here.target.os,
            here.target.arch
        )
    };
    let mut archive = zip::ZipArchive::new(File::open(package)?)?;
    if archive.len() > 32768 {
        return Err(invalid("too many package members"));
    }
    let mut budget = 2_u64 * 1024 * 1024 * 1024;
    let mut seen = HashSet::new();
    for index in 0..archive.len() {
        let mut entry = archive.by_index(index)?;
        let name = entry.name()?.into_owned();
        let member = name
            .strip_prefix(&prefix)
            .ok_or_else(|| invalid("wrong ZIP root"))?;
        let relative = member.strip_suffix('/').unwrap_or(member);
        let root_entry = !prefix.is_empty() && member.is_empty() && entry.is_dir();
        let key = if here.target.os == "linux" {
            relative.to_owned()
        } else {
            relative.to_lowercase()
        };
        if relative.contains(['\\', ':'])
            || relative.chars().any(char::is_control)
            || (!root_entry && relative.split('/').any(|s| matches!(s, "." | ".." | "")))
            || entry.is_symlink()
            || entry.is_dir() != name.ends_with('/')
            || entry.enclosed_name().is_none()
            || !seen.insert(key)
        {
            return Err(invalid("unsafe or duplicate archive path"));
        }
        // Directories are implicit in the selected files' parent paths.
        if entry.is_dir() {
            continue;
        }
        let selected = match directory {
            Some(dir) => relative.starts_with(&format!("{dir}/")) || relative == "BUILD-INFO.json",
            None => names.iter().any(|s| s == relative),
        };
        if !selected {
            continue;
        }
        let path = stage.path().join(relative);
        fs::create_dir_all(
            path.parent()
                .ok_or_else(|| invalid("invalid archive path"))?,
        )?;
        let mut file = File::create_new(path)?;
        let size = entry.size();
        budget = budget
            .checked_sub(size)
            .ok_or_else(|| invalid("archive exceeds extraction budget"))?;
        if io::copy(&mut entry.by_ref().take(size + 1), &mut file)? != size {
            return Err(invalid("invalid archive length"));
        }
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let executable = entry.unix_mode().is_some_and(|mode| mode & 0o111 != 0);
            file.set_permissions(fs::Permissions::from_mode(if executable {
                0o755
            } else {
                0o644
            }))?;
        }
    }
    here.validate_build(&stage.path().join("BUILD-INFO.json"), version)?;
    let mut executable = gui;
    let bin = if let Some(dir) = directory {
        names = vec![dir.to_owned()];
        let app = stage.path().join(dir);
        if here.channel == Channel::Bundle {
            if here.product == Product::Deck {
                executable = "JoyDeck".into();
            }
            here.validate_build(&app.join("Contents/Resources/BUILD-INFO.json"), version)?;
            if !app.join("Contents/Info.plist").is_file() {
                return Err(invalid("missing Info.plist"));
            }
            #[cfg(target_os = "macos")]
            if !std::process::Command::new("/usr/bin/codesign")
                .args(["--verify", "--deep", "--strict"])
                .arg(&app)
                .status()?
                .success()
            {
                return Err(invalid("macOS bundle signature check failed"));
            }
            app.join("Contents/MacOS")
        } else {
            here.validate_build(&app.join("usr/share/doc/joysheet/BUILD-INFO.json"), version)?;
            app.join("usr/bin")
        }
    } else {
        stage.path().to_owned()
    };
    for name in [executable, cli] {
        let meta = bin.join(name).metadata()?;
        if !meta.is_file() || meta.len() == 0 {
            return Err(invalid("missing executable"));
        }
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            if meta.permissions().mode() & 0o111 == 0 {
                return Err(invalid("missing executable mode"));
            }
        }
    }
    for name in &names {
        stage.path().join(name).metadata()?;
    }
    replace(root, &names, || {
        for name in &names {
            fs::rename(stage.path().join(name), root.join(name))?;
        }
        Ok(())
    })
}

/// Keep a same-volume backup until every rename succeeds. Moving a running
/// Windows image is allowed even when opening it for writing is denied.
pub(super) fn replace(
    root: &Path,
    names: &[String],
    publish: impl FnOnce() -> io::Result<()>,
) -> io::Result<()> {
    let backup = tempfile::Builder::new()
        .prefix(".joyoffice-previous-")
        .tempdir_in(root)?;
    let mut moved = Vec::new();
    let result = (|| {
        for name in names {
            let original = root.join(name);
            let kind = original.symlink_metadata()?.file_type();
            if !(kind.is_file()
                || (kind.is_dir() && (name.ends_with(".app") || name == "Joysheet.AppDir")))
            {
                return Err(invalid("unexpected installation file type"));
            }
            let saved = backup.path().join(name);
            fs::rename(&original, &saved)?;
            moved.push((original, saved));
        }
        publish()
    })();
    if let Err(error) = result {
        let mut failed = false;
        for (original, saved) in moved.into_iter().rev() {
            if original.exists() && fs::rename(&original, saved.with_extension("failed")).is_err() {
                failed = true;
                continue;
            }
            if fs::rename(saved, original).is_err() {
                failed = true;
            }
        }
        if failed {
            return Err(io::Error::other(format!(
                "preserved original files in {}",
                backup.keep().display()
            )));
        }
        return Err(error);
    }
    // Preserve the previous version for manual recovery, including any files
    // a user added inside an AppDir. The running image may still be mapped.
    let _ = backup.keep();
    Ok(())
}
