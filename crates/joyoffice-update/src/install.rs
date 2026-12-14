use crate::{CURRENT, Product, Target, invalid, portable};
use std::{
    fs::File,
    io::{self, Read},
    path::{Path, PathBuf},
    process::Command,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Channel {
    Portable,
    Bundle,
    AppDir,
    Setup,
    Deb,
    Rpm,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Installation {
    pub product: Product,
    pub target: Target,
    pub channel: Channel,
    pub root: PathBuf,
}

impl Installation {
    pub fn detect(product: Product, target: Target) -> io::Result<Self> {
        Self::at(product, target, &std::env::current_exe()?)
    }

    pub fn at(product: Product, target: Target, exe: &Path) -> io::Result<Self> {
        let parent = exe
            .parent()
            .ok_or_else(|| invalid("no installation root"))?;
        let mut here = Self {
            product,
            target,
            channel: Channel::Portable,
            root: parent.to_owned(),
        };
        let id = product.id();
        let (gui, cli) = here.executables();
        let metadata = if target.os == "macos" && parent.ends_with("Contents/MacOS") {
            let dir = parent
                .ancestors()
                .nth(2)
                .ok_or_else(|| invalid("invalid bundle"))?;
            let binary = if product == Product::Deck {
                "JoyDeck"
            } else {
                id
            };
            if !dir.ends_with(product.bundle()) || !exe.ends_with(binary) {
                return Err(invalid("wrong application bundle"));
            }
            here.root = dir.to_owned();
            here.channel = Channel::Bundle;
            dir.join("Contents/Resources/BUILD-INFO.json")
        } else {
            if !exe.ends_with(&gui) || !parent.join(cli).is_file() {
                return Err(invalid("missing packaged GUI/CLI pair"));
            }
            if target.os == "linux" && parent == Path::new("/usr/bin") {
                here.channel = system_channel(id, CURRENT)?;
                Path::new("/usr/share/doc").join(id).join("BUILD-INFO.json")
            } else if target.os == "linux"
                && product == Product::Sheet
                && parent.ends_with("Joysheet.AppDir/usr/bin")
            {
                here.root = parent
                    .ancestors()
                    .nth(2)
                    .ok_or_else(|| invalid("invalid AppDir"))?
                    .to_owned();
                here.channel = Channel::AppDir;
                here.root.join("usr/share/doc/joysheet/BUILD-INFO.json")
            } else {
                if target.os == "windows" && parent.join("INSTALLER-INFO.json").try_exists()? {
                    let setup = metadata_json(&parent.join("INSTALLER-INFO.json"))?;
                    if setup["product"] != id
                        || setup["version"] != CURRENT
                        || setup["target"] != target.triple
                        || !parent.join("Uninstall.exe").is_file()
                    {
                        return Err(invalid("inconsistent Windows installation"));
                    }
                    here.channel = Channel::Setup;
                }
                parent.join("BUILD-INFO.json")
            }
        };
        here.validate_build(&metadata, CURRENT)?;
        Ok(here)
    }

    pub fn executables(&self) -> (String, String) {
        let ext = if self.target.os == "windows" {
            ".exe"
        } else {
            ""
        };
        let id = self.product.id();
        (format!("{id}{ext}"), format!("{id}-cli{ext}"))
    }

    pub fn validate_build(&self, path: &Path, version: &str) -> io::Result<()> {
        let info = metadata_json(path)?;
        let id = self.product.id();
        if info["version"] != version
            || info["target"] != self.target.triple
            || info["profile"] != "release"
            || info["sourceSnapshotVerified"] != true
            || !info["packageRoots"].as_array().is_some_and(|roots| {
                roots.len() == 2
                    && roots.iter().any(|r| r == id)
                    && roots.iter().any(|r| r == &format!("{id}-cli"))
            })
        {
            return Err(invalid("wrong product, target, build or version"));
        }
        Ok(())
    }

    pub fn apply(&self, file: &Path, version: &str) -> io::Result<()> {
        // A second process may have upgraded since the availability check.
        let lock = File::open(match self.channel {
            Channel::Bundle => self.root.join("Contents/Resources/BUILD-INFO.json"),
            Channel::AppDir => self.root.join("usr/share/doc/joysheet/BUILD-INFO.json"),
            Channel::Deb | Channel::Rpm => return self.install_system(file, version),
            Channel::Setup | Channel::Portable => self.root.join(self.executables().0),
        })?;
        lock.try_lock()?;
        if Self::detect(self.product, self.target)? != *self {
            return Err(invalid("installation changed during download"));
        }
        match self.channel {
            Channel::Setup => self.install_setup(file, version),
            _ => portable::install(self, file, version),
        }
    }

    fn install_system(&self, file: &Path, version: &str) -> io::Result<()> {
        if Self::detect(self.product, self.target)? != *self {
            return Err(invalid("system package changed during download"));
        }
        let args = match self.channel {
            Channel::Deb => ["/usr/bin/dpkg", "--refuse-downgrade", "--install"],
            Channel::Rpm => ["/usr/bin/rpm", "--upgrade", "--verbose"],
            _ => return Err(invalid("unknown system installer")),
        };
        let status = Command::new("/usr/bin/pkexec")
            .args(args)
            .arg(file)
            .status()?;
        if !status.success() || system_channel(self.product.id(), version)? != self.channel {
            return Err(io::Error::other("package installation cancelled or failed"));
        }
        Ok(())
    }

    #[cfg(windows)]
    fn install_setup(&self, file: &Path, version: &str) -> io::Result<()> {
        use std::os::windows::process::CommandExt;
        // NSIS /D has to be last and unquoted, even for paths with spaces.
        let path = self
            .root
            .to_str()
            .ok_or_else(|| invalid("invalid setup path"))?;
        let path = path.strip_prefix(r"\\?\").unwrap_or(path);
        if path.as_bytes().get(1) != Some(&b':') || path.contains(['"', '\r', '\n']) {
            return Err(invalid("setup requires a local installation directory"));
        }
        let (gui, cli) = self.executables();
        let mut locked = vec![
            cli,
            "BUILD-INFO.json".into(),
            "INSTALLER-INFO.json".into(),
            "Uninstall.exe".into(),
            gui,
        ];
        let info = metadata_json(&self.root.join("INSTALLER-INFO.json"))?;
        let runtime = info["appLocalRuntime"]["sha256"]
            .as_object()
            .ok_or_else(|| invalid("missing installer runtime inventory"))?;
        for name in runtime.keys() {
            let lower = name.to_ascii_lowercase();
            if !lower.ends_with(".dll")
                || !lower
                    .bytes()
                    .all(|b| b.is_ascii_alphanumeric() || b"._-".contains(&b))
                || !["vcruntime", "msvcp", "concrt", "vccorlib"]
                    .iter()
                    .any(|s| lower.starts_with(s))
            {
                return Err(invalid("invalid installer runtime name"));
            }
            locked.push(name.clone());
        }
        portable::replace(&self.root, &locked, || {
            let mut setup = Command::new(file);
            setup.arg("/S");
            // An isolated installer smoke test must never register the application.
            if cfg!(test)
                || self
                    .root
                    .join(format!(".{}-install-smoke", self.product.id()))
                    .exists()
            {
                setup.arg("/TEST");
            }
            let status = setup.raw_arg(format!("/D={path}")).status()?;
            if !status.success() {
                return Err(io::Error::other("Windows Setup failed"));
            }
            self.validate_build(&self.root.join("BUILD-INFO.json"), version)
        })
    }

    #[cfg(not(windows))]
    fn install_setup(&self, _: &Path, _: &str) -> io::Result<()> {
        Err(invalid("Setup requires Windows"))
    }
}

fn metadata_json(path: &Path) -> io::Result<serde_json::Value> {
    let mut data = Vec::new();
    File::open(path)?.take(65537).read_to_end(&mut data)?;
    if data.len() > 65536 {
        return Err(invalid("oversized installation metadata"));
    }
    Ok(serde_json::from_slice(&data)?)
}

// Match both ownership and version. The presence of rpm or dpkg alone is
// ambiguous on systems with more than one package manager.
fn system_channel(id: &str, version: &str) -> io::Result<Channel> {
    let matches = |tool: &str, args: &[&str], expected: String| {
        Command::new(tool).args(args).output().is_ok_and(|out| {
            out.status.success() && String::from_utf8_lossy(&out.stdout).trim() == expected
        })
    };
    let binary = format!("/usr/bin/{id}");
    if matches(
        "/usr/bin/dpkg-query",
        &["-S", &binary],
        format!("{id}: {binary}"),
    ) && matches(
        "/usr/bin/dpkg-query",
        &["-W", "-f=${Status} ${Version}", id],
        format!("install ok installed {version}"),
    ) {
        Ok(Channel::Deb)
    } else if matches(
        "/usr/bin/rpm",
        &["-qf", &binary, "--qf", "%{NAME} %{VERSION}"],
        format!("{id} {version}"),
    ) {
        Ok(Channel::Rpm)
    } else {
        Err(invalid("unrecognized system package"))
    }
}
