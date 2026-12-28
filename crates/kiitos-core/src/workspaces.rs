//! Open tabs of the last session and named sets of tabs
//! (docs/modulos/aplicacion.md). Only identifiers, paths and arrangement:
//! never commands, output or secrets.

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::{CoreError, Db, Result, new_id, now_ms};

const MAX_TABS: usize = 200;
const MAX_PANES: usize = 64;
const MAX_TEXT: usize = 4096;
const MAX_NAME: usize = 80;

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct WorkspaceLayout {
    pub tabs: Vec<LayoutTab>,
    /// Position of the active tab.
    pub active: Option<u32>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(tag = "kind", rename_all = "snake_case")]
#[ts(export)]
pub enum LayoutTab {
    /// A screen of the application, such as `hosts` or `docker`.
    Module {
        module: String,
    },
    /// Detail of a host.
    Detail {
        host_id: String,
    },
    Terminal {
        panes: Vec<LayoutPane>,
        direction: LayoutDirection,
    },
    Editor {
        endpoint_id: String,
        path: String,
    },
    Desktop {
        desktop_id: String,
    },
    Mosaic {
        mosaic_id: String,
    },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct LayoutPane {
    /// `None` is a local terminal.
    pub host_id: Option<String>,
    /// Shell inside a container of the host.
    pub docker: Option<LayoutContainer>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct LayoutContainer {
    pub container: String,
    pub sudo: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum LayoutDirection {
    Horizontal,
    Vertical,
}

#[derive(Debug, Clone, Serialize, TS)]
#[ts(export)]
pub struct SavedWorkspace {
    pub id: String,
    pub name: String,
    pub layout: WorkspaceLayout,
    pub created_at: i64,
    pub updated_at: i64,
}

impl WorkspaceLayout {
    fn validate(&self) -> Result<()> {
        let text = |s: &str| !s.is_empty() && s.len() <= MAX_TEXT && !s.contains('\0');
        let valid = self.tabs.len() <= MAX_TABS
            && self.tabs.iter().all(|t| match t {
                LayoutTab::Module { module: s }
                | LayoutTab::Detail { host_id: s }
                | LayoutTab::Desktop { desktop_id: s }
                | LayoutTab::Mosaic { mosaic_id: s } => text(s),
                LayoutTab::Editor { endpoint_id, path } => text(endpoint_id) && text(path),
                LayoutTab::Terminal { panes, .. } => {
                    (1..=MAX_PANES).contains(&panes.len())
                        && panes.iter().all(|p| {
                            p.host_id.as_deref().is_none_or(text)
                                && p.docker
                                    .as_ref()
                                    .is_none_or(|d| p.host_id.is_some() && text(&d.container))
                        })
                }
            });
        if valid {
            Ok(())
        } else {
            Err(CoreError::Invalid("workspace layout".into()))
        }
    }
}

type SavedRow = (String, String, String, i64, i64);

impl Db {
    /// Tabs open when Kiitos was last used. One that can no longer be read
    /// is the same as none.
    pub async fn last_session(&self) -> Result<Option<WorkspaceLayout>> {
        let row: Option<(String,)> = sqlx::query_as("SELECT layout FROM last_session WHERE id = 1")
            .fetch_optional(self.pool())
            .await?;
        Ok(row.and_then(|(json,)| serde_json::from_str(&json).ok()))
    }

    pub async fn save_last_session(&self, layout: &WorkspaceLayout) -> Result<()> {
        layout.validate()?;
        sqlx::query(
            "INSERT INTO last_session(id, layout, updated_at) VALUES(1, ?, ?)
             ON CONFLICT(id) DO UPDATE SET layout = excluded.layout, updated_at = excluded.updated_at",
        )
        .bind(serde_json::to_string(layout)?)
        .bind(now_ms())
        .execute(self.pool())
        .await?;
        Ok(())
    }

    /// Named sets of tabs, by name. The ones that a newer version wrote and
    /// this one cannot read are left out, not deleted.
    pub async fn saved_workspaces(&self) -> Result<Vec<SavedWorkspace>> {
        let rows: Vec<SavedRow> = sqlx::query_as(
            "SELECT id, name, layout, created_at, updated_at FROM saved_workspace
             ORDER BY name COLLATE NOCASE, id",
        )
        .fetch_all(self.pool())
        .await?;
        Ok(rows
            .into_iter()
            .filter_map(|(id, name, layout, created_at, updated_at)| {
                Some(SavedWorkspace {
                    id,
                    name,
                    layout: serde_json::from_str(&layout).ok()?,
                    created_at,
                    updated_at,
                })
            })
            .collect())
    }

    /// Creates a set (`id` is `None`) or changes its name and tabs.
    pub async fn save_workspace(
        &self,
        id: Option<&str>,
        name: &str,
        layout: &WorkspaceLayout,
    ) -> Result<()> {
        let name = name.trim();
        if name.is_empty() || name.chars().count() > MAX_NAME {
            return Err(CoreError::Invalid("workspace name".into()));
        }
        if layout.tabs.is_empty() {
            return Err(CoreError::Invalid("empty workspace".into()));
        }
        layout.validate()?;
        let json = serde_json::to_string(layout)?;
        let now = now_ms();
        if let Some(id) = id {
            let done = sqlx::query(
                "UPDATE saved_workspace SET name = ?, layout = ?, updated_at = ? WHERE id = ?",
            )
            .bind(name)
            .bind(json)
            .bind(now)
            .bind(id)
            .execute(self.pool())
            .await?;
            if done.rows_affected() == 0 {
                return Err(CoreError::NotFound(format!("workspace {id}")));
            }
        } else {
            sqlx::query(
                "INSERT INTO saved_workspace(id, name, layout, created_at, updated_at) VALUES(?, ?, ?, ?, ?)",
            )
            .bind(new_id())
            .bind(name)
            .bind(json)
            .bind(now)
            .bind(now)
            .execute(self.pool())
            .await?;
        }
        Ok(())
    }

    pub async fn delete_workspace(&self, id: &str) -> Result<()> {
        sqlx::query("DELETE FROM saved_workspace WHERE id = ?")
            .bind(id)
            .execute(self.pool())
            .await?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn layout() -> WorkspaceLayout {
        serde_json::from_str(
            r#"{"active":1,"tabs":[
                {"kind":"module","module":"hosts"},
                {"kind":"terminal","direction":"horizontal","panes":[
                    {"host_id":null,"docker":null},
                    {"host_id":"h1","docker":{"container":"web","sudo":true}}]},
                {"kind":"editor","endpoint_id":"h1","path":"/etc/hosts"},
                {"kind":"desktop","desktop_id":"d1"},
                {"kind":"mosaic","mosaic_id":"m1"},
                {"kind":"detail","host_id":"h1"}]}"#,
        )
        .unwrap()
    }

    #[tokio::test]
    async fn the_last_session_is_replaced() {
        let db = Db::memory().await.unwrap();
        assert_eq!(db.last_session().await.unwrap(), None);
        db.save_last_session(&layout()).await.unwrap();
        assert_eq!(db.last_session().await.unwrap(), Some(layout()));
        let empty = WorkspaceLayout::default();
        db.save_last_session(&empty).await.unwrap();
        assert_eq!(db.last_session().await.unwrap(), Some(empty));
        sqlx::query(r#"UPDATE last_session SET layout = '{"tabs":[{"kind":"future"}]}'"#)
            .execute(db.pool())
            .await
            .unwrap();
        assert_eq!(db.last_session().await.unwrap(), None);
    }

    #[tokio::test]
    async fn named_sets_are_saved_renamed_and_deleted() {
        let db = Db::memory().await.unwrap();
        db.save_workspace(None, " Producción ", &layout())
            .await
            .unwrap();
        db.save_workspace(None, "casa", &layout()).await.unwrap();
        let all = db.saved_workspaces().await.unwrap();
        assert_eq!(
            all.iter().map(|w| w.name.as_str()).collect::<Vec<_>>(),
            ["casa", "Producción"]
        );
        db.save_workspace(Some(&all[0].id), "Oficina", &all[0].layout)
            .await
            .unwrap();
        db.delete_workspace(&all[1].id).await.unwrap();
        let all = db.saved_workspaces().await.unwrap();
        assert_eq!((all.len(), all[0].name.as_str()), (1, "Oficina"));
        assert!(
            db.save_workspace(Some("nope"), "x", &layout())
                .await
                .is_err()
        );
        assert!(db.save_workspace(None, "  ", &layout()).await.is_err());
        assert!(
            db.save_workspace(None, "x", &WorkspaceLayout::default())
                .await
                .is_err()
        );
    }

    #[tokio::test]
    async fn rejects_impossible_layouts() {
        let db = Db::memory().await.unwrap();
        let bad = |tab: LayoutTab, n: usize| WorkspaceLayout {
            tabs: vec![tab; n],
            active: None,
        };
        let module = |s: &str| LayoutTab::Module { module: s.into() };
        let terminal = |panes| LayoutTab::Terminal {
            panes,
            direction: LayoutDirection::Vertical,
        };
        for layout in [
            bad(module("hosts"), MAX_TABS + 1),
            bad(module(""), 1),
            bad(terminal(vec![]), 1),
            // A container needs its host.
            bad(
                terminal(vec![LayoutPane {
                    host_id: None,
                    docker: Some(LayoutContainer {
                        container: "web".into(),
                        sudo: false,
                    }),
                }]),
                1,
            ),
        ] {
            assert!(db.save_last_session(&layout).await.is_err());
        }
    }
}
