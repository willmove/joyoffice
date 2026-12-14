use crate::{
    CURRENT, Product, Target,
    install::{Channel, Installation},
    invalid,
};
use serde::Deserialize;
use sha2::{Digest, Sha256};
use std::{
    io::{self, Read, Write},
    time::Duration,
};

const API: &str = "https://api.github.com/repos/willmove/joyoffice/releases";
const RELEASES: &str = "https://github.com/willmove/joyoffice/releases";
const MAX_ASSET: u64 = 512 * 1024 * 1024;
const MAX_INDEX: u64 = 8 * 1024 * 1024;
const PAGE: usize = 30;

#[derive(Deserialize)]
struct Release {
    tag_name: String,
    draft: bool,
    prerelease: bool,
    assets: Vec<Asset>,
}

#[derive(Clone, Debug, Deserialize)]
struct Asset {
    name: String,
    size: u64,
    digest: Option<String>,
    state: String,
}

#[derive(Clone, Debug)]
pub struct Update {
    installation: Installation,
    version: String,
    package: Asset,
    checksum: Asset,
}

impl Update {
    pub fn version(&self) -> &str {
        &self.version
    }

    pub fn size(&self) -> u64 {
        self.package.size
    }

    pub fn notes(&self) -> String {
        format!(
            "{RELEASES}/tag/{}-v{}",
            self.installation.product.id(),
            self.version
        )
    }

    pub fn download(&self) -> io::Result<Download> {
        let mut builder = tempfile::Builder::new();
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            builder.permissions(std::fs::Permissions::from_mode(0o700));
        }
        let work = builder.prefix("joyoffice-update-").tempdir()?;
        let file = work.path().join(&self.package.name);
        let base = format!(
            "{RELEASES}/download/{}-v{}",
            self.installation.product.id(),
            self.version
        );
        let mut sidecar = Vec::new();
        self.checksum.download(&base, &mut sidecar)?;
        self.verify_sidecar(&sidecar)?;
        self.package
            .download(&base, std::fs::File::create_new(&file)?)?;
        Ok(Download {
            update: self.clone(),
            work,
        })
    }

    fn verify_sidecar(&self, bytes: &[u8]) -> io::Result<()> {
        let text = std::str::from_utf8(bytes).map_err(|_| invalid("invalid checksum file"))?;
        let mut fields = text.split_ascii_whitespace();
        if fields.next() != Some(self.package.sha()?)
            || fields.next() != Some(&self.package.name)
            || fields.next().is_some()
        {
            return Err(invalid("checksum does not identify this package"));
        }
        Ok(())
    }
}

/// A private temporary package whose size and SHA-256 matched the release.
/// There is no public constructor accepting a caller-supplied path.
pub struct Download {
    update: Update,
    work: tempfile::TempDir,
}

impl Download {
    pub fn install(self) -> io::Result<()> {
        let file = self.work.path().join(&self.update.package.name);
        self.update.installation.apply(&file, &self.update.version)
    }
}

impl Asset {
    fn sha(&self) -> io::Result<&str> {
        self.digest
            .as_deref()
            .and_then(|d| d.strip_prefix("sha256:"))
            .filter(|hash| hash.len() == 64 && hash.bytes().all(|b| b.is_ascii_hexdigit()))
            .ok_or_else(|| invalid("missing GitHub SHA-256 digest"))
    }

    fn download(&self, base: &str, output: impl Write) -> io::Result<()> {
        let mut response = request(&format!("{base}/{}", self.name), true)?;
        let reader = response
            .body_mut()
            .with_config()
            .limit(self.size + 1)
            .reader();
        self.verify(reader, output)
    }

    fn verify(&self, input: impl Read, mut output: impl Write) -> io::Result<()> {
        let mut reader = input.take(self.size + 1);
        let mut calculated = Sha256::new();
        let mut buffer = [0; 65536];
        let mut len = 0;
        loop {
            let n = reader.read(&mut buffer)?;
            if n == 0 {
                break;
            }
            len += n as u64;
            calculated.update(&buffer[..n]);
            output.write_all(&buffer[..n])?;
        }
        if len != self.size || format!("{:x}", calculated.finalize()) != self.sha()? {
            return Err(invalid("GitHub asset length or digest mismatch"));
        }
        output.flush()
    }
}

fn request(url: &str, download: bool) -> io::Result<ureq::http::Response<ureq::Body>> {
    let config = ureq::Agent::config_builder()
        .https_only(true)
        .user_agent(concat!("JoyOffice/", env!("CARGO_PKG_VERSION")))
        .timeout_connect(Some(Duration::from_secs(10)))
        .timeout_recv_response(Some(Duration::from_secs(20)))
        .timeout_global(Some(Duration::from_secs(if download { 600 } else { 30 })))
        .max_redirects(if download { 4 } else { 0 })
        .build();
    let resp = ureq::Agent::new_with_config(config)
        .get(url)
        .call()
        .map_err(io::Error::other)?;
    if resp.status() != 200 {
        return Err(invalid("unexpected HTTP status"));
    }
    Ok(resp)
}

fn version(text: &str) -> Option<[u32; 3]> {
    let mut parts = text.split('.');
    let mut numbers = [0; 3];
    for number in &mut numbers {
        let s = parts.next()?;
        *number = s.parse().ok()?;
        if number.to_string() != s {
            return None;
        }
    }
    parts.next().is_none().then_some(numbers)
}

fn select(installation: Installation, releases: &[Release]) -> io::Result<Option<Update>> {
    let product = installation.product.id();
    let prefix = format!("{product}-v");
    let current = version(CURRENT).ok_or_else(|| invalid("invalid current version"))?;
    let Some((_, tag, release)) = releases
        .iter()
        .filter(|r| !r.draft && !r.prerelease)
        .filter_map(|r| {
            let tag = r.tag_name.strip_prefix(&prefix)?;
            Some((version(tag)?, tag, r))
        })
        .filter(|(v, _, _)| *v > current)
        .max_by_key(|(v, _, _)| *v)
    else {
        return Ok(None);
    };
    let target = installation.target;
    let suffix = if product == "joyword" { "" } else { "-release" };
    let extension = match installation.channel {
        Channel::Setup => "-setup.exe",
        Channel::Deb => ".deb",
        Channel::Rpm => ".rpm",
        Channel::Portable | Channel::Bundle | Channel::AppDir => ".zip",
    };
    let name = format!(
        "{product}-{tag}-{}-{}{suffix}{extension}",
        target.os, target.arch
    );
    let asset = |name: &str, limit| {
        let mut matches = release.assets.iter().filter(|a| a.name == name);
        let a = matches
            .next()
            .ok_or_else(|| invalid("no matching package for this installation"))?;
        if matches.next().is_some() || a.state != "uploaded" || a.size == 0 || a.size > limit {
            return Err(invalid("invalid release asset"));
        }
        a.sha()?;
        Ok(a.clone())
    };
    Ok(Some(Update {
        installation,
        version: tag.to_owned(),
        package: asset(&name, MAX_ASSET)?,
        checksum: asset(&format!("{name}.sha256"), 512)?,
    }))
}

/// Stop after a bounded number of pages. Never redirect one product to the
/// repository-wide "latest", or offer an old package when the new one is broken.
pub fn check(product: Product) -> io::Result<Option<Update>> {
    let installation = Installation::detect(product, Target::host()?)?;
    for page in 1..=4 {
        let mut response = request(&format!("{API}?per_page={PAGE}&page={page}"), false)?;
        let bytes = response
            .body_mut()
            .with_config()
            .limit(MAX_INDEX)
            .read_to_vec()
            .map_err(io::Error::other)?;
        let entries: Vec<Release> = serde_json::from_slice(&bytes)?;
        if entries.iter().any(|r| {
            !r.draft
                && !r.prerelease
                && r.tag_name
                    .strip_prefix(&format!("{}-v", product.id()))
                    .and_then(version)
                    .is_some()
        }) {
            return select(installation, &entries);
        }
        if entries.len() < PAGE {
            break;
        }
    }
    Err(invalid("no stable release found"))
}

#[cfg(test)]
#[path = "releases/tests.rs"]
mod tests;
