//! Snippets, automations (steps, targets, schedule) and their run history.

use std::collections::HashSet;

use serde::{Deserialize, Serialize};
use sqlx::FromRow;
use ts_rs::TS;

use crate::{CoreError, Db, Result, new_id, now_ms};

#[derive(Debug, Clone, Serialize, Deserialize, TS, PartialEq)]
#[ts(export)]
pub struct Variable {
    pub name: String,
    pub default: String,
    /// Ask for the value when running.
    pub prompt: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct Snippet {
    pub id: String,
    pub name: String,
    pub script: String,
    pub shell: String,
    pub variables: Vec<Variable>,
    pub tags: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct SnippetInput {
    pub name: String,
    pub script: String,
    pub shell: String,
    pub variables: Vec<Variable>,
    pub tags: Vec<String>,
}

/// Hosts, groups and tags an automation runs on.
#[derive(Debug, Clone, Default, Serialize, Deserialize, TS, PartialEq)]
#[serde(default)]
#[ts(export)]
pub struct Targets {
    pub host_ids: Vec<String>,
    pub group_ids: Vec<String>,
    pub tags: Vec<String>,
}

/// One step. Configuration per kind:
/// - `run`: `{ "command": "…" }`
/// - `script`: `{ "script": "…", "shell": "bash" }`
/// - `upload`: `{ "local_path": "…", "remote_path": "…" }`
/// - `download`: `{ "remote_path": "…", "local_dir": "…" }`
/// - `wait`: `{ "seconds": 5 }`
/// - `condition`: `{ "on": "exit_code"|"output", "equals": "0", "contains": "…", "else": "stop"|"skip_next"|"continue" }`
#[derive(Debug, Clone, Serialize, Deserialize, TS, PartialEq)]
#[ts(export)]
pub struct Step {
    pub kind: String,
    #[ts(type = "Record<string, unknown>")]
    pub config: serde_json::Value,
}

#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct Automation {
    pub id: String,
    pub name: String,
    pub description: String,
    pub targets: Targets,
    pub variables: Vec<Variable>,
    pub steps: Vec<Step>,
    pub schedule: Option<String>,
    /// `skip` or `run_once`.
    pub missed_run_policy: String,
    pub concurrency: i64,
    pub stop_on_error: bool,
    /// `always`, `errors` or `never`.
    pub notify: String,
    pub enabled: bool,
    pub last_scheduled_at: Option<i64>,
}

#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct AutomationInput {
    pub name: String,
    pub description: String,
    pub targets: Targets,
    pub variables: Vec<Variable>,
    pub steps: Vec<Step>,
    pub schedule: Option<String>,
    pub missed_run_policy: String,
    pub concurrency: i64,
    pub stop_on_error: bool,
    pub notify: String,
    pub enabled: bool,
}

#[derive(Debug, Clone, Serialize, FromRow, TS)]
#[ts(export)]
pub struct AutomationRun {
    pub id: String,
    pub automation_id: String,
    pub trigger_kind: String,
    pub status: String,
    pub started_at: i64,
    pub finished_at: Option<i64>,
}

#[derive(Debug, Clone, Serialize, FromRow, TS)]
#[ts(export)]
pub struct RunHost {
    pub run_id: String,
    pub host_id: String,
    pub host_name: String,
    pub status: String,
    pub exit_code: Option<i64>,
    pub output: String,
    pub started_at: Option<i64>,
    pub finished_at: Option<i64>,
}

const STEP_KINDS: &[&str] = &["run", "script", "upload", "download", "wait", "condition"];

fn json<T: Serialize>(v: &T) -> Result<String> {
    Ok(serde_json::to_string(v)?)
}

impl Db {
    // ------------------------------------------------------------ snippets

    pub async fn list_snippets(&self) -> Result<Vec<Snippet>> {
        let rows: Vec<(String, String, String, String, String, String)> = sqlx::query_as(
            "SELECT id, name, script, shell, variables, tags FROM snippet ORDER BY name COLLATE NOCASE",
        )
        .fetch_all(self.pool())
        .await?;
        Ok(rows
            .into_iter()
            .map(|(id, name, script, shell, vars, tags)| Snippet {
                id,
                name,
                script,
                shell,
                variables: serde_json::from_str(&vars).unwrap_or_default(),
                tags: serde_json::from_str(&tags).unwrap_or_default(),
            })
            .collect())
    }

    pub async fn save_snippet(&self, id: Option<&str>, input: SnippetInput) -> Result<Snippet> {
        if input.name.trim().is_empty() || input.script.trim().is_empty() {
            return Err(CoreError::Invalid("name and script are required".into()));
        }
        let sid = id.map(str::to_string).unwrap_or_else(new_id);
        let now = now_ms();
        sqlx::query(
            "INSERT INTO snippet(id, name, script, shell, variables, tags, created_at, updated_at) VALUES(?,?,?,?,?,?,?,?)
             ON CONFLICT(id) DO UPDATE SET name=excluded.name, script=excluded.script, shell=excluded.shell,
             variables=excluded.variables, tags=excluded.tags, updated_at=excluded.updated_at",
        )
        .bind(&sid)
        .bind(input.name.trim())
        .bind(&input.script)
        .bind(&input.shell)
        .bind(json(&input.variables)?)
        .bind(json(&input.tags)?)
        .bind(now)
        .bind(now)
        .execute(self.pool())
        .await?;
        self.list_snippets()
            .await?
            .into_iter()
            .find(|s| s.id == sid)
            .ok_or_else(|| CoreError::NotFound(sid.clone()))
    }

    pub async fn delete_snippet(&self, id: &str) -> Result<()> {
        sqlx::query("DELETE FROM snippet WHERE id = ?")
            .bind(id)
            .execute(self.pool())
            .await?;
        Ok(())
    }

    // ------------------------------------------------------------ automations

    async fn steps(&self, automation_id: &str) -> Result<Vec<Step>> {
        let rows: Vec<(String, String)> = sqlx::query_as(
            "SELECT kind, config FROM automation_step WHERE automation_id = ? ORDER BY position",
        )
        .bind(automation_id)
        .fetch_all(self.pool())
        .await?;
        Ok(rows
            .into_iter()
            .map(|(kind, config)| Step {
                kind,
                config: serde_json::from_str(&config).unwrap_or_default(),
            })
            .collect())
    }

    pub async fn list_automations(&self) -> Result<Vec<Automation>> {
        #[allow(clippy::type_complexity)]
        let rows: Vec<(
            String,
            String,
            String,
            String,
            String,
            Option<String>,
            String,
            i64,
            bool,
            String,
            bool,
            Option<i64>,
        )> = sqlx::query_as(
            "SELECT id, name, description, targets, variables, schedule, missed_run_policy, concurrency, stop_on_error,
             notify, enabled, last_scheduled_at FROM automation ORDER BY name COLLATE NOCASE",
        )
        .fetch_all(self.pool())
        .await?;
        let mut out = Vec::new();
        for (
            id,
            name,
            description,
            targets,
            variables,
            schedule,
            missed,
            concurrency,
            stop,
            notify,
            enabled,
            last,
        ) in rows
        {
            let steps = self.steps(&id).await?;
            out.push(Automation {
                id,
                name,
                description,
                targets: serde_json::from_str(&targets).unwrap_or_default(),
                variables: serde_json::from_str(&variables).unwrap_or_default(),
                steps,
                schedule,
                missed_run_policy: missed,
                concurrency,
                stop_on_error: stop,
                notify,
                enabled,
                last_scheduled_at: last,
            });
        }
        Ok(out)
    }

    pub async fn get_automation(&self, id: &str) -> Result<Automation> {
        self.list_automations()
            .await?
            .into_iter()
            .find(|a| a.id == id)
            .ok_or_else(|| CoreError::NotFound(format!("automation {id}")))
    }

    pub async fn save_automation(
        &self,
        id: Option<&str>,
        input: AutomationInput,
    ) -> Result<Automation> {
        if input.name.trim().is_empty() {
            return Err(CoreError::Invalid("name is required".into()));
        }
        if let Some(bad) = input
            .steps
            .iter()
            .find(|s| !STEP_KINDS.contains(&s.kind.as_str()))
        {
            return Err(CoreError::Invalid(format!("step kind {}", bad.kind)));
        }
        if !matches!(input.missed_run_policy.as_str(), "skip" | "run_once") {
            return Err(CoreError::Invalid("missed_run_policy".into()));
        }
        let aid = id.map(str::to_string).unwrap_or_else(new_id);
        let now = now_ms();
        let mut tx = self.pool().begin().await?;
        sqlx::query(
            "INSERT INTO automation(id, name, description, targets, variables, schedule, missed_run_policy, concurrency,
             stop_on_error, notify, enabled, created_at, updated_at) VALUES(?,?,?,?,?,?,?,?,?,?,?,?,?)
             ON CONFLICT(id) DO UPDATE SET name=excluded.name, description=excluded.description, targets=excluded.targets,
             variables=excluded.variables, schedule=excluded.schedule, missed_run_policy=excluded.missed_run_policy,
             concurrency=excluded.concurrency, stop_on_error=excluded.stop_on_error, notify=excluded.notify,
             enabled=excluded.enabled, updated_at=excluded.updated_at",
        )
        .bind(&aid)
        .bind(input.name.trim())
        .bind(&input.description)
        .bind(json(&input.targets)?)
        .bind(json(&input.variables)?)
        .bind(input.schedule.as_deref().map(str::trim).filter(|s| !s.is_empty()))
        .bind(&input.missed_run_policy)
        .bind(input.concurrency.clamp(1, 64))
        .bind(input.stop_on_error)
        .bind(&input.notify)
        .bind(input.enabled)
        .bind(now)
        .bind(now)
        .execute(&mut *tx)
        .await?;
        sqlx::query("DELETE FROM automation_step WHERE automation_id = ?")
            .bind(&aid)
            .execute(&mut *tx)
            .await?;
        for (i, s) in input.steps.iter().enumerate() {
            sqlx::query("INSERT INTO automation_step(id, automation_id, position, kind, config) VALUES(?,?,?,?,?)")
                .bind(new_id())
                .bind(&aid)
                .bind(i64::try_from(i).unwrap_or(0))
                .bind(&s.kind)
                .bind(json(&s.config)?)
                .execute(&mut *tx)
                .await?;
        }
        tx.commit().await?;
        self.get_automation(&aid).await
    }

    pub async fn delete_automation(&self, id: &str) -> Result<()> {
        sqlx::query("DELETE FROM automation WHERE id = ?")
            .bind(id)
            .execute(self.pool())
            .await?;
        Ok(())
    }

    pub async fn set_last_scheduled(&self, id: &str, ts: i64) -> Result<()> {
        sqlx::query("UPDATE automation SET last_scheduled_at = ? WHERE id = ?")
            .bind(ts)
            .bind(id)
            .execute(self.pool())
            .await?;
        Ok(())
    }

    /// Expands targets into host ids (groups include subgroups), deduplicated.
    pub async fn resolve_targets(&self, t: &Targets) -> Result<Vec<String>> {
        let mut out: Vec<String> = Vec::new();
        let mut seen = HashSet::new();
        let mut push = |id: String, out: &mut Vec<String>| {
            if seen.insert(id.clone()) {
                out.push(id);
            }
        };
        for h in &t.host_ids {
            push(h.clone(), &mut out);
        }
        for g in &t.group_ids {
            let rows: Vec<(String,)> = sqlx::query_as(
                "WITH RECURSIVE sub(id) AS (SELECT ? UNION ALL SELECT g.id FROM host_group g JOIN sub ON g.parent_id = sub.id)
                 SELECT id FROM host WHERE group_id IN (SELECT id FROM sub) ORDER BY name COLLATE NOCASE",
            )
            .bind(g)
            .fetch_all(self.pool())
            .await?;
            for (id,) in rows {
                push(id, &mut out);
            }
        }
        for tag in &t.tags {
            let rows: Vec<(String,)> = sqlx::query_as(
                "SELECT h.id FROM host h JOIN host_tag ht ON ht.host_id = h.id JOIN tag t ON t.id = ht.tag_id
                 WHERE t.name = ? COLLATE NOCASE ORDER BY h.name COLLATE NOCASE",
            )
            .bind(tag)
            .fetch_all(self.pool())
            .await?;
            for (id,) in rows {
                push(id, &mut out);
            }
        }
        Ok(out)
    }

    // ------------------------------------------------------------ runs

    pub async fn start_run(&self, automation_id: &str, trigger: &str) -> Result<String> {
        let id = new_id();
        sqlx::query(
            "INSERT INTO automation_run(id, automation_id, trigger_kind, status, started_at) VALUES(?,?,?, 'running', ?)",
        )
        .bind(&id)
        .bind(automation_id)
        .bind(trigger)
        .bind(now_ms())
        .execute(self.pool())
        .await?;
        Ok(id)
    }

    pub async fn finish_run(&self, run_id: &str, status: &str) -> Result<()> {
        sqlx::query("UPDATE automation_run SET status = ?, finished_at = ? WHERE id = ?")
            .bind(status)
            .bind(now_ms())
            .bind(run_id)
            .execute(self.pool())
            .await?;
        Ok(())
    }

    /// Closes as cancelled the runs a previous execution of the app left
    /// unfinished. Call it at startup, before any run begins.
    pub async fn close_interrupted_runs(&self) -> Result<u64> {
        let now = now_ms();
        let mut tx = self.pool().begin().await?;
        sqlx::query(
            "UPDATE automation_run_host SET status = 'cancelled', finished_at = ? WHERE status = 'running'",
        )
        .bind(now)
        .execute(&mut *tx)
        .await?;
        let runs = sqlx::query(
            "UPDATE automation_run SET status = 'cancelled', finished_at = ? WHERE status = 'running'",
        )
        .bind(now)
        .execute(&mut *tx)
        .await?;
        tx.commit().await?;
        Ok(runs.rows_affected())
    }

    /// Records a run that did not happen (app closed at the scheduled time).
    pub async fn record_missed_run(&self, automation_id: &str, at: i64) -> Result<()> {
        sqlx::query(
            "INSERT INTO automation_run(id, automation_id, trigger_kind, status, started_at, finished_at)
             VALUES(?,?, 'missed', 'missed', ?, ?)",
        )
        .bind(new_id())
        .bind(automation_id)
        .bind(at)
        .bind(at)
        .execute(self.pool())
        .await?;
        Ok(())
    }

    #[allow(clippy::too_many_arguments)]
    pub async fn upsert_run_host(
        &self,
        run_id: &str,
        host_id: &str,
        host_name: &str,
        status: &str,
        exit_code: Option<i64>,
        output: &str,
        started_at: Option<i64>,
        finished_at: Option<i64>,
    ) -> Result<()> {
        sqlx::query(
            "INSERT INTO automation_run_host(run_id, host_id, host_name, status, exit_code, output, started_at, finished_at)
             VALUES(?,?,?,?,?,?,?,?) ON CONFLICT(run_id, host_id) DO UPDATE SET status=excluded.status,
             exit_code=excluded.exit_code, output=excluded.output, started_at=COALESCE(started_at, excluded.started_at),
             finished_at=excluded.finished_at",
        )
        .bind(run_id)
        .bind(host_id)
        .bind(host_name)
        .bind(status)
        .bind(exit_code)
        .bind(output)
        .bind(started_at)
        .bind(finished_at)
        .execute(self.pool())
        .await?;
        Ok(())
    }

    pub async fn list_runs(
        &self,
        automation_id: Option<&str>,
        limit: i64,
    ) -> Result<Vec<AutomationRun>> {
        let q = match automation_id {
            Some(a) => sqlx::query_as::<_, AutomationRun>(
                "SELECT id, automation_id, trigger_kind, status, started_at, finished_at FROM automation_run
                 WHERE automation_id = ? ORDER BY started_at DESC LIMIT ?",
            )
            .bind(a)
            .bind(limit),
            None => sqlx::query_as::<_, AutomationRun>(
                "SELECT id, automation_id, trigger_kind, status, started_at, finished_at FROM automation_run
                 ORDER BY started_at DESC LIMIT ?",
            )
            .bind(limit),
        };
        Ok(q.fetch_all(self.pool()).await?)
    }

    pub async fn run_hosts(&self, run_id: &str) -> Result<Vec<RunHost>> {
        Ok(sqlx::query_as::<_, RunHost>(
            "SELECT run_id, host_id, host_name, status, exit_code, output, started_at, finished_at
             FROM automation_run_host WHERE run_id = ? ORDER BY host_name COLLATE NOCASE",
        )
        .bind(run_id)
        .fetch_all(self.pool())
        .await?)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::hosts::{GroupInput, HostInput};
    use kiitos_vault::KdfParams;

    #[tokio::test]
    async fn automations_targets_and_runs() {
        let db = Db::memory().await.unwrap();
        let v = db
            .create_vault(b"pw", KdfParams::insecure_for_tests())
            .await
            .unwrap();
        let g = db
            .create_group(GroupInput {
                name: "Prod".into(),
                ..Default::default()
            })
            .await
            .unwrap();
        let sub = db
            .create_group(GroupInput {
                name: "Web".into(),
                parent_id: Some(g.id.clone()),
                ..Default::default()
            })
            .await
            .unwrap();
        let h1 = db
            .save_host(
                &v,
                None,
                HostInput {
                    name: "web-01".into(),
                    address: "a".into(),
                    group_id: Some(sub.id.clone()),
                    tags: vec!["web".into()],
                    ..Default::default()
                },
            )
            .await
            .unwrap();
        let h2 = db
            .save_host(
                &v,
                None,
                HostInput {
                    name: "db-01".into(),
                    address: "b".into(),
                    tags: vec!["web".into()],
                    ..Default::default()
                },
            )
            .await
            .unwrap();
        let targets = Targets {
            host_ids: vec![h1.id.clone()],
            group_ids: vec![g.id.clone()],
            tags: vec!["WEB".into()],
        };
        assert_eq!(
            db.resolve_targets(&targets).await.unwrap(),
            vec![h1.id.clone(), h2.id.clone()]
        );

        let input = AutomationInput {
            name: "Desplegar web".into(),
            description: String::new(),
            targets,
            variables: vec![Variable {
                name: "version".into(),
                default: "1.0".into(),
                prompt: true,
            }],
            steps: vec![
                Step {
                    kind: "run".into(),
                    config: serde_json::json!({"command": "systemctl is-active nginx"}),
                },
                Step {
                    kind: "wait".into(),
                    config: serde_json::json!({"seconds": 1}),
                },
            ],
            schedule: Some("0 2 * * *".into()),
            missed_run_policy: "skip".into(),
            concurrency: 2,
            stop_on_error: true,
            notify: "errors".into(),
            enabled: true,
        };
        let a = db.save_automation(None, input.clone()).await.unwrap();
        assert_eq!(a.steps.len(), 2);
        let bad = AutomationInput {
            steps: vec![Step {
                kind: "rm".into(),
                config: serde_json::json!({}),
            }],
            ..input
        };
        assert!(db.save_automation(Some(&a.id), bad).await.is_err());

        let run = db.start_run(&a.id, "manual").await.unwrap();
        db.upsert_run_host(&run, &h1.id, "web-01", "running", None, "", Some(1), None)
            .await
            .unwrap();
        db.upsert_run_host(
            &run,
            &h1.id,
            "web-01",
            "ok",
            Some(0),
            "active",
            None,
            Some(2),
        )
        .await
        .unwrap();
        db.finish_run(&run, "ok").await.unwrap();
        db.record_missed_run(&a.id, 5).await.unwrap();
        assert_eq!(db.list_runs(Some(&a.id), 10).await.unwrap().len(), 2);
        let hosts = db.run_hosts(&run).await.unwrap();
        assert_eq!(
            (hosts[0].status.as_str(), hosts[0].started_at),
            ("ok", Some(1))
        );

        // A run cut by closing the app does not stay "running" for ever.
        let cut = db.start_run(&a.id, "manual").await.unwrap();
        db.upsert_run_host(&cut, &h1.id, "web-01", "running", None, "", Some(1), None)
            .await
            .unwrap();
        assert_eq!(db.close_interrupted_runs().await.unwrap(), 1);
        assert_eq!(db.run_hosts(&cut).await.unwrap()[0].status, "cancelled");
        assert_eq!(db.run_hosts(&run).await.unwrap()[0].status, "ok");
        let runs = db.list_runs(Some(&a.id), 10).await.unwrap();
        assert!(runs.iter().all(|r| r.status != "running"));
        assert_eq!(db.close_interrupted_runs().await.unwrap(), 0);

        let s = db
            .save_snippet(
                None,
                SnippetInput {
                    name: "uptime".into(),
                    script: "uptime".into(),
                    shell: "sh".into(),
                    variables: vec![],
                    tags: vec![],
                },
            )
            .await
            .unwrap();
        assert_eq!(db.list_snippets().await.unwrap()[0].id, s.id);
    }
}
