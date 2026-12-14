use super::*;
use std::path::PathBuf;

fn asset(name: &str) -> Asset {
    Asset {
        name: name.to_owned(),
        size: 3,
        state: "uploaded".into(),
        digest: Some(format!("sha256:{:x}", Sha256::digest(b"abc"))),
    }
}

fn release(tag: &str, file: &str) -> Release {
    Release {
        tag_name: tag.into(),
        draft: false,
        prerelease: false,
        assets: vec![asset(file), asset(&format!("{file}.sha256"))],
    }
}

fn word() -> Installation {
    Installation {
        product: Product::Word,
        channel: Channel::Portable,
        target: Target::resolve("windows", "x86_64").unwrap(),
        root: PathBuf::new(),
    }
}

const ZIP: &str = "joyword-10.0.0-windows-x86_64.zip";

#[test]
fn numeric_product_tags_only_and_never_downgrade() {
    let mut draft = release("joyword-v12.0.0", ZIP);
    draft.draft = true;
    let mut preview = release("joyword-v11.0.0", ZIP);
    preview.prerelease = true;
    let mut entries = vec![
        release("joysheet-v99.0.0", ZIP),
        draft,
        preview,
        release("v99.0.0", ZIP),
        release("joyword-v0.0.0", ZIP),
        release(&format!("joyword-v{CURRENT}"), ZIP),
    ];
    for tag in [
        "12.0.0-beta",
        "12.0.0+test",
        "12.00.0",
        "12.0",
        "12.0.0.1",
        "+12.0.0",
    ] {
        entries.push(release(&format!("joyword-v{tag}"), ZIP));
    }
    assert!(select(word(), &entries).unwrap().is_none());
    entries.push(release("joyword-v10.0.0", ZIP));
    entries.push(release("joyword-v9.99.99", "wrong"));
    let update = select(word(), &entries).unwrap().unwrap();
    assert_eq!(update.version(), "10.0.0");
    assert_eq!(
        update.notes(),
        "https://github.com/willmove/joyoffice/releases/tag/joyword-v10.0.0"
    );
}

#[test]
fn release_matrix_routes_each_product_and_channel() {
    for product in [Product::Word, Product::Deck, Product::Sheet] {
        for (os, channel, extension) in [
            ("windows", Channel::Setup, "-setup.exe"),
            ("windows", Channel::Portable, ".zip"),
            ("macos", Channel::Bundle, ".zip"),
            ("linux", Channel::Deb, ".deb"),
            ("linux", Channel::Rpm, ".rpm"),
            ("linux", Channel::Portable, ".zip"),
        ] {
            for arch in [
                "x86_64",
                "aarch64",
                "riscv64gc",
                "loongarch64",
                "powerpc64le",
            ] {
                if os != "linux" && !matches!(arch, "x86_64" | "aarch64") {
                    continue;
                }
                let target = Target::resolve(os, arch).unwrap();
                let here = Installation {
                    product,
                    channel,
                    target,
                    ..word()
                };
                let id = product.id();
                let suffix = if id == "joyword" { "" } else { "-release" };
                let name = format!("{id}-10.0.0-{os}-{arch}{suffix}{extension}");
                let entries = [release(&format!("{id}-v10.0.0"), &name)];
                assert_eq!(select(here, &entries).unwrap().unwrap().package.name, name);
            }
        }
    }
    assert!(Target::resolve("windows", "x86").is_err());
    assert!(Target::resolve("linux", "mips64").is_err());
    assert!(Target::resolve("linux", "powerpc64").is_err());
}

#[test]
fn incomplete_ambiguous_and_wrong_assets_are_rejected() {
    let entry = || release("joyword-v10.0.0", ZIP);
    for i in 0..7 {
        let mut r = entry();
        match i {
            0 => r.assets.clear(),
            1 => r.assets.truncate(1),
            2 => r.assets.push(asset(ZIP)),
            3 => r.assets[0].size = MAX_ASSET + 1,
            4 => r.assets[0].digest = None,
            5 => r.assets[1].state = "new".into(),
            _ => r.assets[0].name = ZIP.replace("x86_64", "aarch64"),
        }
        assert!(select(word(), &[r]).is_err());
    }
}

#[test]
fn bytes_and_checksum_are_bound_to_asset_name_and_digest() {
    let update = select(word(), &[release("joyword-v10.0.0", ZIP)])
        .unwrap()
        .unwrap();
    let sha = update.package.sha().unwrap();
    assert!(
        update
            .verify_sidecar(format!("{sha}  {ZIP}\n").as_bytes())
            .is_ok()
    );
    for line in [
        format!("{sha}  other.zip"),
        format!("{sha}  {ZIP} extra"),
        format!("abc  {ZIP}"),
    ] {
        assert!(update.verify_sidecar(line.as_bytes()).is_err());
    }
    assert!(update.package.verify(&b"abc"[..], io::sink()).is_ok());
    for input in ["ab", "abcd", "xyz"] {
        assert!(update.package.verify(input.as_bytes(), io::sink()).is_err());
    }
}
