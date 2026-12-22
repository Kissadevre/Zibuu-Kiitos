//! Platform directories (`net.zibuu.kiitos`).

use std::path::PathBuf;

pub struct Dirs {
    pub data: PathBuf,
    pub logs: PathBuf,
}

pub fn dirs() -> Dirs {
    // `KIITOS_DATA_DIR` moves everything (database and logs).
    let data = std::env::var_os("KIITOS_DATA_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(|| {
            directories::ProjectDirs::from("net", "zibuu", "kiitos")
                .map(|p| p.data_dir().to_path_buf())
                .unwrap_or_else(|| std::env::temp_dir().join("kiitos"))
        });
    let logs = data.join("logs");
    Dirs { data, logs }
}

/// Database path; `KIITOS_DATA_DIR` overrides the location (tests, portable use).
pub fn database() -> PathBuf {
    dirs().data.join("kiitos.db")
}

/// Keeps the data folder and the database private to the user (the database
/// holds encrypted secrets, host names and history).
#[cfg(unix)]
pub fn restrict(dir: &std::path::Path, db: &std::path::Path) {
    use std::os::unix::fs::PermissionsExt;
    let _ = std::fs::set_permissions(dir, std::fs::Permissions::from_mode(0o700));
    for suffix in ["", "-wal", "-shm"] {
        let mut p = db.as_os_str().to_owned();
        p.push(suffix);
        let _ = std::fs::set_permissions(PathBuf::from(p), std::fs::Permissions::from_mode(0o600));
    }
}

#[cfg(not(unix))]
pub fn restrict(_dir: &std::path::Path, _db: &std::path::Path) {}
