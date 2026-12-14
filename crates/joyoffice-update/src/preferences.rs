use std::{
    fs,
    io::{self, Write},
    path::Path,
};

/// Downloads that can change the installation always require consent, either
/// per version or via an explicit opt-in for this product.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum Policy {
    Manual,
    #[default]
    Notify,
    Automatic,
}

impl Policy {
    pub fn load(dir: &Path) -> Self {
        let path = dir.join("updates.conf");
        if let Ok(info) = path.symlink_metadata()
            && (!info.is_file() || info.len() > 64)
        {
            return Self::Manual;
        }
        match fs::read_to_string(path) {
            Ok(value) if value.trim() == "automatic" => Self::Automatic,
            Ok(value) if value.trim() == "notify" => Self::Notify,
            Err(e) if e.kind() == io::ErrorKind::NotFound => Self::Notify,
            _ => Self::Manual,
        }
    }

    pub fn save(self, dir: &Path) -> io::Result<()> {
        fs::create_dir_all(dir)?;
        let mut file = tempfile::NamedTempFile::new_in(dir)?;
        file.write_all(match self {
            Self::Manual => b"manual\n",
            Self::Notify => b"notify\n",
            Self::Automatic => b"automatic\n",
        })?;
        file.persist(dir.join("updates.conf"))?;
        Ok(())
    }
}
