//! Remote desktops (VNC) and saved mosaics (docs/modulos/escritorios.md).

use kiitos_vault::UnlockedVault;
use serde::{Deserialize, Serialize};
use sqlx::FromRow;
use ts_rs::TS;

use crate::{CoreError, Db, Result, new_id, now_ms, secrets::kind};

/// Desktops a mosaic can hold.
pub const MOSAIC_LIMIT: usize = 16;

#[derive(Debug, Clone, Serialize, FromRow, TS)]
#[ts(export)]
pub struct VncDesktop {
    pub id: String,
    pub name: String,
    pub host_id: Option<String>,
    /// `ssh` (tunnel through the host) or `direct`.
    pub mode: String,
    pub vnc_host: String,
    pub vnc_port: i64,
    #[serde(skip)]
    #[ts(skip)]
    pub password_secret_id: Option<String>,
    /// Large view quality and compression (0-9).
    pub quality: i64,
    pub compression: i64,
    pub created_at: i64,
    pub updated_at: i64,
}

impl VncDesktop {
    pub fn has_password(&self) -> bool {
        self.password_secret_id.is_some()
    }
}

#[derive(Debug, Clone, Deserialize, TS)]
#[ts(export)]
pub struct VncDesktopInput {
    pub name: String,
    pub host_id: Option<String>,
    pub mode: String,
    pub vnc_host: String,
    pub vnc_port: i64,
    /// `None` keeps the current password; `Some("")` removes it.
    pub password: Option<String>,
    pub quality: i64,
    pub compression: i64,
}

#[derive(Debug, Clone, Serialize, TS)]
#[ts(export)]
pub struct VncMosaic {
    pub id: String,
    pub name: String,
    /// 0: automatic grid.
    pub columns: i64,
    pub quality: i64,
    pub compression: i64,
    /// Desktop ids in display order.
    pub desktops: Vec<String>,
    pub created_at: i64,
    pub updated_at: i64,
}

#[derive(Debug, Clone, Deserialize, TS)]
#[ts(export)]
pub struct VncMosaicInput {
    pub name: String,
    pub columns: i64,
    pub quality: i64,
    pub compression: i64,
    pub desktops: Vec<String>,
}

fn level(v: i64, what: &str) -> Result<()> {
    if (0..=9).contains(&v) {
        Ok(())
    } else {
        Err(CoreError::Invalid(format!(
            "{what} must be between 0 and 9"
        )))
    }
}

/// The classic VNC password uses at most 8 bytes of UTF-8 (more are
/// ignored by servers; Kiitos refuses them so nothing is silently cut).
pub const VNC_PASSWORD_MAX: usize = 8;

impl VncDesktopInput {
    /// Checks everything that does not need the database.
    pub fn validate(&self) -> Result<()> {
        if self.name.trim().is_empty() {
            return Err(CoreError::Invalid("name is required".into()));
        }
        if !matches!(self.mode.as_str(), "ssh" | "direct") {
            return Err(CoreError::Invalid("mode must be ssh or direct".into()));
        }
        if self.mode == "ssh" && self.host_id.is_none() {
            return Err(CoreError::Invalid("an SSH tunnel needs a host".into()));
        }
        if !(1..=65535).contains(&self.vnc_port) || self.vnc_host.trim().is_empty() {
            return Err(CoreError::Invalid("invalid VNC address".into()));
        }
        level(self.quality, "quality")?;
        level(self.compression, "compression")?;
        if let Some(pw) = &self.password
            && (pw.len() > VNC_PASSWORD_MAX || pw.contains('\0'))
        {
            return Err(CoreError::Invalid(format!(
                "the VNC password has at most {VNC_PASSWORD_MAX} bytes (accented letters count as two)"
            )));
        }
        Ok(())
    }
}

impl VncMosaicInput {
    /// Checks everything that does not need the database.
    pub fn validate(&self) -> Result<()> {
        if self.name.trim().is_empty() {
            return Err(CoreError::Invalid("name is required".into()));
        }
        if !(0..=8).contains(&self.columns) {
            return Err(CoreError::Invalid("columns must be between 0 and 8".into()));
        }
        level(self.quality, "quality")?;
        level(self.compression, "compression")?;
        let mut seen = std::collections::HashSet::new();
        if !self.desktops.iter().all(|d| seen.insert(d.as_str())) {
            return Err(CoreError::Invalid("a desktop appears twice".into()));
        }
        if self.desktops.len() > MOSAIC_LIMIT {
            return Err(CoreError::Invalid(format!(
                "a mosaic holds at most {MOSAIC_LIMIT} desktops"
            )));
        }
        Ok(())
    }
}

const COLUMNS: &str = "id, name, host_id, mode, vnc_host, vnc_port, password_secret_id, quality, compression, created_at, updated_at";

type MosaicRow = (String, String, i64, i64, i64, i64, i64);

impl Db {
    pub async fn vnc_desktops(&self) -> Result<Vec<VncDesktop>> {
        Ok(sqlx::query_as(sqlx::AssertSqlSafe(format!(
            "SELECT {COLUMNS} FROM vnc_desktop ORDER BY name COLLATE NOCASE"
        )))
        .fetch_all(self.pool())
        .await?)
    }

    pub async fn vnc_desktop(&self, id: &str) -> Result<VncDesktop> {
        sqlx::query_as(sqlx::AssertSqlSafe(format!(
            "SELECT {COLUMNS} FROM vnc_desktop WHERE id = ?"
        )))
        .bind(id)
        .fetch_optional(self.pool())
        .await?
        .ok_or_else(|| CoreError::NotFound(format!("vnc desktop {id}")))
    }

    pub async fn save_vnc_desktop(
        &self,
        vault: &UnlockedVault,
        id: Option<&str>,
        input: VncDesktopInput,
    ) -> Result<VncDesktop> {
        input.validate()?;
        let name = input.name.trim();
        let existing = match id {
            Some(id) => Some(self.vnc_desktop(id).await?),
            None => None,
        };
        // A new password is stored first as a new secret; the row and the
        // swap happen in one transaction, and a failed save deletes it.
        let staged = match input.password.as_deref() {
            Some(pw) if !pw.is_empty() => Some(
                self.put_secret(vault, kind::PASSWORD, pw.as_bytes())
                    .await?,
            ),
            _ => None,
        };
        let remove = matches!(input.password.as_deref(), Some(""));
        let now = now_ms();
        let saved: Result<String> = async {
            let mut tx = self.pool().begin().await?;
            let id = match &existing {
                Some(e) => {
                    sqlx::query(
                        "UPDATE vnc_desktop SET name=?, host_id=?, mode=?, vnc_host=?, vnc_port=?,
                         quality=?, compression=?, updated_at=? WHERE id=?",
                    )
                    .bind(name)
                    .bind(&input.host_id)
                    .bind(&input.mode)
                    .bind(input.vnc_host.trim())
                    .bind(input.vnc_port)
                    .bind(input.quality)
                    .bind(input.compression)
                    .bind(now)
                    .bind(&e.id)
                    .execute(&mut *tx)
                    .await?;
                    if staged.is_some() || remove {
                        let (old,): (Option<String>,) = sqlx::query_as(
                            "SELECT password_secret_id FROM vnc_desktop WHERE id = ?",
                        )
                        .bind(&e.id)
                        .fetch_one(&mut *tx)
                        .await?;
                        sqlx::query("UPDATE vnc_desktop SET password_secret_id = ? WHERE id = ?")
                            .bind(&staged)
                            .bind(&e.id)
                            .execute(&mut *tx)
                            .await?;
                        if let Some(old) = old.filter(|o| Some(o) != staged.as_ref()) {
                            sqlx::query("DELETE FROM secret WHERE id = ?")
                                .bind(old)
                                .execute(&mut *tx)
                                .await?;
                        }
                    }
                    e.id.clone()
                }
                None => {
                    let id = new_id();
                    sqlx::query(
                        "INSERT INTO vnc_desktop(id, name, host_id, mode, vnc_host, vnc_port, password_secret_id,
                         quality, compression, created_at, updated_at) VALUES(?,?,?,?,?,?,?,?,?,?,?)",
                    )
                    .bind(&id)
                    .bind(name)
                    .bind(&input.host_id)
                    .bind(&input.mode)
                    .bind(input.vnc_host.trim())
                    .bind(input.vnc_port)
                    .bind(&staged)
                    .bind(input.quality)
                    .bind(input.compression)
                    .bind(now)
                    .bind(now)
                    .execute(&mut *tx)
                    .await?;
                    id
                }
            };
            tx.commit().await?;
            Ok(id)
        }
        .await;
        let id = match saved {
            Ok(id) => id,
            Err(e) => {
                if let Some(new) = &staged {
                    let _ = self.delete_secret(new).await;
                }
                return Err(e);
            }
        };
        self.vnc_desktop(&id).await
    }

    pub async fn delete_vnc_desktop(&self, id: &str) -> Result<()> {
        self.vnc_desktop(id).await?;
        // The password read is the one of the row deleted (one transaction).
        let mut tx = self.pool().begin().await?;
        let (secret,): (Option<String>,) =
            sqlx::query_as("SELECT password_secret_id FROM vnc_desktop WHERE id = ?")
                .bind(id)
                .fetch_one(&mut *tx)
                .await?;
        sqlx::query("DELETE FROM vnc_desktop WHERE id = ?")
            .bind(id)
            .execute(&mut *tx)
            .await?;
        if let Some(sid) = secret {
            sqlx::query("DELETE FROM secret WHERE id = ?")
                .bind(sid)
                .execute(&mut *tx)
                .await?;
        }
        tx.commit().await?;
        Ok(())
    }

    async fn mosaic_from(&self, row: MosaicRow) -> Result<VncMosaic> {
        let (id, name, columns, quality, compression, created_at, updated_at) = row;
        let desktops: Vec<(String,)> = sqlx::query_as(
            "SELECT desktop_id FROM vnc_mosaic_item WHERE mosaic_id = ? ORDER BY position",
        )
        .bind(&id)
        .fetch_all(self.pool())
        .await?;
        Ok(VncMosaic {
            id,
            name,
            columns,
            quality,
            compression,
            desktops: desktops.into_iter().map(|(d,)| d).collect(),
            created_at,
            updated_at,
        })
    }

    pub async fn vnc_mosaics(&self) -> Result<Vec<VncMosaic>> {
        let rows: Vec<MosaicRow> = sqlx::query_as(
            "SELECT id, name, columns, quality, compression, created_at, updated_at
             FROM vnc_mosaic ORDER BY name COLLATE NOCASE",
        )
        .fetch_all(self.pool())
        .await?;
        let mut out = Vec::with_capacity(rows.len());
        for r in rows {
            out.push(self.mosaic_from(r).await?);
        }
        Ok(out)
    }

    pub async fn vnc_mosaic(&self, id: &str) -> Result<VncMosaic> {
        let row: MosaicRow = sqlx::query_as(
            "SELECT id, name, columns, quality, compression, created_at, updated_at
             FROM vnc_mosaic WHERE id = ?",
        )
        .bind(id)
        .fetch_optional(self.pool())
        .await?
        .ok_or_else(|| CoreError::NotFound(format!("vnc mosaic {id}")))?;
        self.mosaic_from(row).await
    }

    pub async fn save_vnc_mosaic(
        &self,
        id: Option<&str>,
        input: VncMosaicInput,
    ) -> Result<VncMosaic> {
        input.validate()?;
        let name = input.name.trim();
        if let Some(id) = id {
            self.vnc_mosaic(id).await?;
        }
        let now = now_ms();
        let mut tx = self.pool().begin().await?;
        let id = match id {
            Some(id) => {
                sqlx::query(
                    "UPDATE vnc_mosaic SET name=?, columns=?, quality=?, compression=?, updated_at=? WHERE id=?",
                )
                .bind(name)
                .bind(input.columns)
                .bind(input.quality)
                .bind(input.compression)
                .bind(now)
                .bind(id)
                .execute(&mut *tx)
                .await?;
                sqlx::query("DELETE FROM vnc_mosaic_item WHERE mosaic_id = ?")
                    .bind(id)
                    .execute(&mut *tx)
                    .await?;
                id.to_string()
            }
            None => {
                let id = new_id();
                sqlx::query(
                    "INSERT INTO vnc_mosaic(id, name, columns, quality, compression, created_at, updated_at)
                     VALUES(?,?,?,?,?,?,?)",
                )
                .bind(&id)
                .bind(name)
                .bind(input.columns)
                .bind(input.quality)
                .bind(input.compression)
                .bind(now)
                .bind(now)
                .execute(&mut *tx)
                .await?;
                id
            }
        };
        for (pos, desktop) in input.desktops.iter().enumerate() {
            sqlx::query(
                "INSERT INTO vnc_mosaic_item(id, mosaic_id, desktop_id, position) VALUES(?,?,?,?)",
            )
            .bind(new_id())
            .bind(&id)
            .bind(desktop)
            .bind(pos as i64)
            .execute(&mut *tx)
            .await
            .map_err(|e| match e {
                sqlx::Error::Database(d) if d.is_foreign_key_violation() => {
                    CoreError::Invalid(format!("unknown desktop {desktop}"))
                }
                e => e.into(),
            })?;
        }
        tx.commit().await?;
        self.vnc_mosaic(&id).await
    }

    pub async fn delete_vnc_mosaic(&self, id: &str) -> Result<()> {
        self.vnc_mosaic(id).await?;
        sqlx::query("DELETE FROM vnc_mosaic WHERE id = ?")
            .bind(id)
            .execute(self.pool())
            .await?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use kiitos_vault::KdfParams;

    fn desktop(pw: Option<&str>) -> VncDesktopInput {
        VncDesktopInput {
            name: "Oficina".into(),
            host_id: Some("h1".into()),
            mode: "ssh".into(),
            vnc_host: "127.0.0.1".into(),
            vnc_port: 5901,
            password: pw.map(Into::into),
            quality: 6,
            compression: 2,
        }
    }

    async fn setup() -> (Db, UnlockedVault) {
        let db = Db::memory().await.unwrap();
        let v = db
            .create_vault(b"pw", KdfParams::insecure_for_tests())
            .await
            .unwrap();
        sqlx::query(
            "INSERT INTO host(id, name, address, created_at, updated_at) VALUES('h1', 'paimon', 'paimon', 0, 0)",
        )
        .execute(db.pool())
        .await
        .unwrap();
        (db, v)
    }

    #[tokio::test]
    async fn desktops_and_passwords() {
        let (db, v) = setup().await;
        let d = db
            .save_vnc_desktop(&v, None, desktop(Some("vnc-1")))
            .await
            .unwrap();
        let sid = d.password_secret_id.clone().unwrap();
        assert_eq!(db.get_secret(&v, &sid).await.unwrap().as_slice(), b"vnc-1");
        // Too long for the classic VNC password.
        assert!(
            db.save_vnc_desktop(&v, Some(&d.id), desktop(Some("123456789")))
                .await
                .is_err()
        );
        // Keep, then replace, then remove.
        let d = db
            .save_vnc_desktop(&v, Some(&d.id), desktop(None))
            .await
            .unwrap();
        assert_eq!(d.password_secret_id.as_deref(), Some(sid.as_str()));
        let d = db
            .save_vnc_desktop(&v, Some(&d.id), desktop(Some("vnc-2")))
            .await
            .unwrap();
        let sid2 = d.password_secret_id.clone().unwrap();
        assert_ne!(sid, sid2);
        assert!(
            db.get_secret(&v, &sid).await.is_err(),
            "the old secret goes"
        );
        // A failed update keeps the stored password.
        let mut broken = desktop(Some("vnc-3"));
        broken.host_id = Some("missing".into());
        assert!(db.save_vnc_desktop(&v, Some(&d.id), broken).await.is_err());
        assert_eq!(db.get_secret(&v, &sid2).await.unwrap().as_slice(), b"vnc-2");
        let d = db
            .save_vnc_desktop(&v, Some(&d.id), desktop(Some("")))
            .await
            .unwrap();
        assert!(!d.has_password());
        assert!(db.get_secret(&v, &sid2).await.is_err());
        // Direct mode needs no host; SSH does.
        let mut direct = desktop(None);
        direct.host_id = None;
        assert!(db.save_vnc_desktop(&v, None, direct.clone()).await.is_err());
        direct.mode = "direct".into();
        db.save_vnc_desktop(&v, None, direct).await.unwrap();
    }

    #[tokio::test]
    async fn mosaics_keep_order_and_follow_deletions() {
        let (db, v) = setup().await;
        let a = db
            .save_vnc_desktop(&v, None, desktop(Some("a")))
            .await
            .unwrap();
        let b = db.save_vnc_desktop(&v, None, desktop(None)).await.unwrap();
        let input = |ds: Vec<String>| VncMosaicInput {
            name: "Oficina".into(),
            columns: 0,
            quality: 2,
            compression: 9,
            desktops: ds,
        };
        let m = db
            .save_vnc_mosaic(None, input(vec![b.id.clone(), a.id.clone()]))
            .await
            .unwrap();
        assert_eq!(m.desktops, [b.id.clone(), a.id.clone()]);
        assert!(
            db.save_vnc_mosaic(None, input(vec![a.id.clone(), a.id.clone()]))
                .await
                .is_err()
        );
        assert!(
            db.save_vnc_mosaic(None, input(vec!["nope".into()]))
                .await
                .is_err()
        );
        let m = db
            .save_vnc_mosaic(Some(&m.id), input(vec![a.id.clone(), b.id.clone()]))
            .await
            .unwrap();
        assert_eq!(m.desktops, [a.id.clone(), b.id.clone()]);
        db.delete_vnc_desktop(&b.id).await.unwrap();
        assert_eq!(
            db.vnc_mosaic(&m.id).await.unwrap().desktops,
            std::slice::from_ref(&a.id)
        );
        // Deleting the host removes its desktops and their passwords.
        let sid = a.password_secret_id.clone().unwrap();
        db.delete_host("h1").await.unwrap();
        assert!(db.vnc_desktops().await.unwrap().is_empty());
        assert!(db.get_secret(&v, &sid).await.is_err());
        assert!(db.vnc_mosaic(&m.id).await.unwrap().desktops.is_empty());
        db.delete_vnc_mosaic(&m.id).await.unwrap();
        assert!(db.vnc_mosaics().await.unwrap().is_empty());
    }
}
