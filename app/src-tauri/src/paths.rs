//! Platform directories (`net.zibuu.kiitos`).

use std::path::PathBuf;

pub struct Dirs {
    pub data: PathBuf,
    pub logs: PathBuf,
}

pub fn dirs() -> Dirs {
    let proj = directories::ProjectDirs::from("net", "zibuu", "kiitos");
    let data = proj
        .as_ref()
        .map(|p| p.data_dir().to_path_buf())
        .unwrap_or_else(|| std::env::temp_dir().join("kiitos"));
    let logs = data.join("logs");
    Dirs { data, logs }
}

/// Database path; `KIITOS_DATA_DIR` overrides the location (tests, portable use).
pub fn database() -> PathBuf {
    let base = std::env::var_os("KIITOS_DATA_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(|| dirs().data);
    base.join("kiitos.db")
}
