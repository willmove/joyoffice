use super::*;
use crate::install::{Channel, Installation};
use std::{fs, io::Write, path::Path};
use zip::{ZipWriter, write::SimpleFileOptions};

fn build(product: Product, target: Target, version: &str) -> String {
    serde_json::json!({
        "version":version, "target":target.triple, "profile":"release", "sourceSnapshotVerified":true,
        "packageRoots":[product.id(), format!("{}-cli", product.id())]
    }).to_string()
}

fn fixture(root: &Path, product: Product, target: Target) -> Installation {
    let here = Installation {
        product,
        target,
        root: root.to_owned(),
        channel: Channel::Portable,
    };
    let (gui, cli) = here.executables();
    for name in [gui.as_str(), &cli, "SBOM.spdx.json", "SOURCE-HASHES.json"] {
        fs::write(root.join(name), "old").unwrap();
    }
    fs::write(
        root.join("BUILD-INFO.json"),
        build(product, target, CURRENT),
    )
    .unwrap();
    assert_eq!(
        Installation::at(product, target, &root.join(gui)).unwrap(),
        here
    );
    here
}

fn archive(here: &Installation, version: &str, extra: &str) -> std::path::PathBuf {
    let path = here.root.join("package.zip");
    let mut zip = ZipWriter::new(fs::File::create(&path).unwrap());
    let (gui, cli) = here.executables();
    let root = if here.product == Product::Word {
        String::new()
    } else {
        format!(
            "{}-{version}-{}-{}-release/",
            here.product.id(),
            here.target.os,
            here.target.arch
        )
    };
    zip.add_directory(format!("{root}docs/"), SimpleFileOptions::default())
        .unwrap();
    for name in [
        &gui,
        &cli,
        "BUILD-INFO.json",
        "SBOM.spdx.json",
        "SOURCE-HASHES.json",
        extra,
    ] {
        zip.start_file(
            format!("{root}{name}"),
            SimpleFileOptions::default().unix_permissions(0o755),
        )
        .unwrap();
        if name == "BUILD-INFO.json" {
            zip.write_all(build(here.product, here.target, version).as_bytes())
                .unwrap();
        } else {
            zip.write_all(b"new").unwrap();
        }
    }
    zip.finish().unwrap();
    path
}

#[test]
#[cfg(all(
    target_os = "linux",
    target_env = "gnu",
    any(
        target_arch = "loongarch64",
        target_arch = "aarch64",
        target_arch = "x86_64",
        target_arch = "riscv64",
        all(target_arch = "powerpc64", target_endian = "little")
    )
))]
fn packaged_linux_target_matches_running_architecture() {
    let target = Target::host().unwrap();
    let arch = match std::env::consts::ARCH {
        "riscv64" => "riscv64gc",
        "powerpc64" => "powerpc64le",
        arch => arch,
    };
    assert_eq!(target.triple, format!("{arch}-unknown-linux-gnu"));
    assert_eq!(target.arch, arch);
}

#[test]
fn portable_replaces_only_packaged_files_and_keeps_rollback() {
    for product in [Product::Word, Product::Deck, Product::Sheet] {
        for os in ["windows", "linux"] {
            let dir = tempfile::tempdir().unwrap();
            let here = fixture(dir.path(), product, Target::resolve(os, "aarch64").unwrap());
            fs::write(dir.path().join("user.docx"), b"mine").unwrap();
            let file = archive(&here, "10.0.1", "user.docx");
            portable::install(&here, &file, "10.0.1").unwrap();
            assert_eq!(fs::read(dir.path().join("user.docx")).unwrap(), b"mine");
            let (gui, cli) = here.executables();
            assert_eq!(fs::read(dir.path().join(&gui)).unwrap(), b"new");
            assert_eq!(fs::read(dir.path().join(cli)).unwrap(), b"new");
            let backup = fs::read_dir(dir.path())
                .unwrap()
                .flatten()
                .find(|e| {
                    e.file_name()
                        .to_string_lossy()
                        .starts_with(".joyoffice-previous-")
                })
                .unwrap();
            assert_eq!(fs::read(backup.path().join(gui)).unwrap(), b"old");
        }
    }
}

#[test]
fn traversal_duplicate_and_wrong_metadata_are_rejected_before_publication() {
    let dir = tempfile::tempdir().unwrap();
    let here = fixture(
        dir.path(),
        Product::Word,
        Target::resolve("windows", "x86_64").unwrap(),
    );
    for (name, expected) in [
        ("../outside", "10.0.1"),
        ("JOYWORD.EXE", "10.0.1"),
        ("other", "10.0.2"),
    ] {
        let file = archive(&here, "10.0.1", name);
        assert!(portable::install(&here, &file, expected).is_err());
        assert_eq!(fs::read(dir.path().join("joyword.exe")).unwrap(), b"old");
    }
}

#[test]
fn failed_swap_restores_all_originals() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    for name in ["gui", "cli"] {
        fs::write(root.join(name), b"before").unwrap();
    }
    let result = portable::replace(root, &["gui".into(), "cli".into()], || {
        fs::write(root.join("gui"), b"partial")?;
        Err(invalid("injected publish failure"))
    });
    assert!(result.is_err());
    for name in ["gui", "cli"] {
        assert_eq!(fs::read(root.join(name)).unwrap(), b"before");
    }
}

#[test]
fn auto_install_requires_explicit_persistent_opt_in() {
    let dir = tempfile::tempdir().unwrap();
    assert_eq!(Policy::load(dir.path()), Policy::Notify);
    for policy in [Policy::Automatic, Policy::Manual, Policy::Notify] {
        policy.save(dir.path()).unwrap();
        assert_eq!(Policy::load(dir.path()), policy);
    }
    fs::write(dir.path().join("updates.conf"), "unknown").unwrap();
    assert_eq!(Policy::load(dir.path()), Policy::Manual);
}

#[test]
fn update_self_contained_app_directories_as_a_unit() {
    for (os, product) in [
        ("linux", Product::Sheet),
        ("macos", Product::Word),
        ("macos", Product::Deck),
        ("macos", Product::Sheet),
    ] {
        // A synthetic bundle has no real Mach-O signature.
        if cfg!(target_os = "macos") && os == "macos" {
            continue;
        }
        let dir = tempfile::tempdir().unwrap();
        let target = Target::resolve(os, "aarch64").unwrap();
        let id = product.id();
        let (app, bin, metadata, gui, extra) = if os == "macos" {
            (
                product.bundle(),
                "Contents/MacOS",
                "Contents/Resources/BUILD-INFO.json",
                if product == Product::Deck {
                    "JoyDeck"
                } else {
                    id
                },
                "Contents/Info.plist",
            )
        } else {
            (
                "Joysheet.AppDir",
                "usr/bin",
                "usr/share/doc/joysheet/BUILD-INFO.json",
                id,
                "AppRun",
            )
        };
        let root = dir.path().join(app);
        let exe = root.join(bin).join(gui);
        let cli = root.join(bin).join(format!("{id}-cli"));
        fs::create_dir_all(root.join(bin)).unwrap();
        fs::create_dir_all(root.join(metadata).parent().unwrap()).unwrap();
        fs::write(root.join(metadata), build(product, target, CURRENT)).unwrap();
        fs::write(&exe, "old").unwrap();
        fs::write(&cli, "old").unwrap();
        let here = Installation::at(product, target, &exe).unwrap();
        let path = dir.path().join("update.zip");
        let mut zip = ZipWriter::new(fs::File::create(&path).unwrap());
        let prefix = if product == Product::Word {
            String::new()
        } else {
            format!("{id}-10.0.1-{os}-aarch64-release/")
        };
        for name in [
            "BUILD-INFO.json".into(),
            format!("{app}/{metadata}"),
            format!("{app}/{extra}"),
            format!("{app}/{bin}/{gui}"),
            format!("{app}/{bin}/{id}-cli"),
        ] {
            zip.start_file(
                format!("{prefix}{name}"),
                SimpleFileOptions::default().unix_permissions(0o755),
            )
            .unwrap();
            if name.ends_with("BUILD-INFO.json") {
                zip.write_all(build(product, target, "10.0.1").as_bytes())
                    .unwrap();
            } else {
                zip.write_all(b"new").unwrap();
            }
        }
        zip.finish().unwrap();
        portable::install(&here, &path, "10.0.1").unwrap();
        assert_eq!(fs::read(&exe).unwrap(), b"new");
        assert_eq!(fs::read(&cli).unwrap(), b"new");
        assert!(root.join(extra).exists());
    }
}

#[test]
fn setup_and_bundle_must_match_running_application() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    let target = Target::resolve("windows", "x86_64").unwrap();
    let product = Product::Word;
    fixture(root, product, target);
    let exe = root.join("joyword.exe");
    fs::write(
        root.join("INSTALLER-INFO.json"),
        serde_json::json!({"product":"joyword","version":CURRENT,"target":target.triple})
            .to_string(),
    )
    .unwrap();
    assert!(Installation::at(product, target, &exe).is_err());
    fs::write(root.join("Uninstall.exe"), "nsis").unwrap();
    assert_eq!(
        Installation::at(product, target, &exe).unwrap().channel,
        Channel::Setup
    );
    let target = Target::resolve("macos", "aarch64").unwrap();
    for product in [Product::Word, Product::Deck, Product::Sheet] {
        let bundle = root.join(product.bundle());
        fs::create_dir_all(bundle.join("Contents/Resources")).unwrap();
        fs::write(
            bundle.join("Contents/Resources/BUILD-INFO.json"),
            build(product, target, CURRENT),
        )
        .unwrap();
        let exe = bundle
            .join("Contents/MacOS")
            .join(if product == Product::Deck {
                "JoyDeck"
            } else {
                product.id()
            });
        let install = Installation::at(product, target, &exe).unwrap();
        assert_eq!(install.channel, Channel::Bundle);
        assert_eq!(install.root, bundle);
    }
}

// Run the real replacement code from the executable being upgraded. The child
// is isolated in a throwaway package; no external service is used.
#[test]
fn update_running_executable() {
    if std::env::var_os("JOYOFFICE_UPDATE_TEST_CHILD").is_some() {
        let exe = std::env::current_exe().unwrap();
        let here = Installation::detect(Product::Word, Target::host().unwrap()).unwrap();
        let archive = archive(&here, "10.0.1", "sample");
        here.apply(&archive, "10.0.1").unwrap();
        assert_eq!(fs::read(exe).unwrap(), b"new");
        return;
    }
    let Ok(target) = Target::host() else { return };
    let dir = tempfile::tempdir().unwrap();
    let here = fixture(dir.path(), Product::Word, target);
    let exe = dir.path().join(here.executables().0);
    fs::copy(std::env::current_exe().unwrap(), &exe).unwrap();
    let status = std::process::Command::new(exe)
        .args(["--exact", "tests::update_running_executable"])
        .env("JOYOFFICE_UPDATE_TEST_CHILD", "1")
        .status()
        .unwrap();
    assert!(status.success());
    assert_eq!(
        fs::read(dir.path().join(here.executables().0)).unwrap(),
        b"new"
    );
}

#[cfg(windows)]
#[test]
#[ignore = "requires NSIS 3.11 and the matching Visual Studio redistributables"]
fn upgrade_running_setup_in_isolated_directory() {
    use std::{os::windows::process::CommandExt, process::Command};
    if std::env::var_os("JOYOFFICE_NSIS_TEST_CHILD").is_some() {
        let here = Installation::detect(Product::Word, Target::host().unwrap()).unwrap();
        assert_eq!(here.channel, Channel::Setup);
        assert!(here.root.join(".joyword-install-smoke").is_file());
        let setup = here.root.parent().unwrap().join("next.exe");
        here.apply(&setup, "10.0.1").unwrap();
        assert_eq!(fs::read(here.root.join("user.txt")).unwrap(), b"preserved");
        assert!(here.root.join("Uninstall.exe").is_file());
        return;
    }
    let target = Target::host().unwrap();
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().join("测试 JoyWord");
    let payload = dir.path().join("payload");
    fs::create_dir(&payload).unwrap();
    fs::write(payload.join("LICENSE"), "test").unwrap();
    for exe in ["joyword.exe", "joyword-cli.exe"] {
        fs::copy(std::env::current_exe().unwrap(), payload.join(exe)).unwrap();
    }
    for (version, file) in [(CURRENT, "first.exe"), ("10.0.1", "next.exe")] {
        fs::write(
            payload.join("BUILD-INFO.json"),
            build(Product::Word, target, version),
        )
        .unwrap();
        let script = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../scripts/package_windows.py");
        assert!(
            Command::new("python")
                .arg(script)
                .args(["--product", "joyword", "--directory"])
                .arg(&payload)
                .arg("--output")
                .arg(dir.path().join(file))
                .status()
                .unwrap()
                .success()
        );
    }
    assert!(
        Command::new(dir.path().join("first.exe"))
            .args(["/S", "/TEST"])
            .raw_arg(format!("/D={}", root.display()))
            .status()
            .unwrap()
            .success()
    );
    fs::write(root.join("user.txt"), b"preserved").unwrap();
    assert!(
        Command::new(root.join("joyword.exe"))
            .args([
                "--ignored",
                "--exact",
                "tests::upgrade_running_setup_in_isolated_directory"
            ])
            .env("JOYOFFICE_NSIS_TEST_CHILD", "1")
            .status()
            .unwrap()
            .success()
    );
    let info: serde_json::Value =
        serde_json::from_slice(&fs::read(root.join("INSTALLER-INFO.json")).unwrap()).unwrap();
    assert_eq!(info["version"], "10.0.1");
}
