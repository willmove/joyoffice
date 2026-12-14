//! Stable, product-scoped updates for packaged JoyOffice desktops.
//! The trust root is the fixed repository over TLS, including its API asset
//! digests. No downloaded URL, command line or version string is executed.
use std::io;

mod install;
mod portable;
mod preferences;
mod releases;
pub use preferences::Policy;
pub use releases::{Download, Update, check};

pub const CURRENT: &str = env!("CARGO_PKG_VERSION");

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Product {
    Word,
    Deck,
    Sheet,
}

impl Product {
    fn id(self) -> &'static str {
        match self {
            Self::Word => "joyword",
            Self::Deck => "joydeck",
            Self::Sheet => "joysheet",
        }
    }

    pub fn title(self) -> &'static str {
        match self {
            Self::Word => "JoyWord",
            Self::Deck => "JoyDeck",
            Self::Sheet => "JoySheet",
        }
    }

    fn bundle(self) -> &'static str {
        match self {
            Self::Word => "JoyWord.app",
            Self::Deck => "JoyDeck.app",
            Self::Sheet => "Joysheet.app",
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
struct Target {
    os: &'static str,
    arch: &'static str,
    triple: &'static str,
}

impl Target {
    fn host() -> io::Result<Self> {
        let os = std::env::consts::OS;
        let arch = match std::env::consts::ARCH {
            "riscv64" => "riscv64gc",
            "powerpc64" if cfg!(target_endian = "little") => "powerpc64le",
            arch => arch,
        };
        if os == "linux" && !cfg!(target_env = "gnu")
            || os == "windows" && !cfg!(target_env = "msvc")
        {
            return Err(invalid("unsupported ABI"));
        }
        Self::resolve(os, arch)
    }

    fn resolve(os: &'static str, arch: &'static str) -> io::Result<Self> {
        let triple = match (os, arch) {
            ("windows", "x86_64") => "x86_64-pc-windows-msvc",
            ("windows", "aarch64") => "aarch64-pc-windows-msvc",
            ("macos", "x86_64") => "x86_64-apple-darwin",
            ("macos", "aarch64") => "aarch64-apple-darwin",
            ("linux", "x86_64") => "x86_64-unknown-linux-gnu",
            ("linux", "aarch64") => "aarch64-unknown-linux-gnu",
            ("linux", "loongarch64") => "loongarch64-unknown-linux-gnu",
            ("linux", "riscv64gc") => "riscv64gc-unknown-linux-gnu",
            ("linux", "powerpc64le") => "powerpc64le-unknown-linux-gnu",
            _ => return Err(invalid("unsupported platform")),
        };
        Ok(Self { os, arch, triple })
    }
}

fn invalid(message: &'static str) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, message)
}

#[cfg(test)]
mod tests;
