//! Automations: variable rendering, step execution per host and cron
//! scheduling with missed-run detection. Host operations (SSH, SFTP) are
//! provided by the app through [`HostOps`].

use std::collections::BTreeMap;
use std::future::Future;
use std::pin::Pin;
use std::str::FromStr;

use kiitos_core::automations::{Step, Variable};

/// Replaces `{{name}}` with variable values; unknown names are left as is.
pub fn render(template: &str, vars: &BTreeMap<String, String>) -> String {
    let mut out = String::with_capacity(template.len());
    let mut rest = template;
    while let Some(start) = rest.find("{{") {
        out.push_str(&rest[..start]);
        match rest[start + 2..].find("}}") {
            Some(end) => {
                let name = rest[start + 2..start + 2 + end].trim();
                match vars.get(name) {
                    Some(v) => out.push_str(v),
                    None => out.push_str(&rest[start..start + 4 + end]),
                }
                rest = &rest[start + 4 + end..];
            }
            None => {
                out.push_str(&rest[start..]);
                rest = "";
            }
        }
    }
    out.push_str(rest);
    out
}

/// Variable values: defaults overridden by those given at run time.
pub fn resolve_vars(
    defs: &[Variable],
    given: &BTreeMap<String, String>,
) -> BTreeMap<String, String> {
    let mut out: BTreeMap<String, String> = defs
        .iter()
        .map(|v| (v.name.clone(), v.default.clone()))
        .collect();
    for (k, v) in given {
        out.insert(k.clone(), v.clone());
    }
    out
}

type OpFuture<'a, T> = Pin<Box<dyn Future<Output = Result<T, String>> + Send + 'a>>;

/// What a step needs from a host.
pub trait HostOps: Send + Sync {
    /// Runs a command (optionally feeding `stdin`), streaming output; returns the exit code.
    fn exec<'a>(
        &'a self,
        command: &'a str,
        stdin: Option<Vec<u8>>,
        out: &'a (dyn Fn(&str) + Send + Sync),
    ) -> OpFuture<'a, Option<u32>>;
    fn upload<'a>(&'a self, local_path: &'a str, remote_path: &'a str) -> OpFuture<'a, ()>;
    fn download<'a>(&'a self, remote_path: &'a str, local_dir: &'a str) -> OpFuture<'a, String>;
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum HostOutcome {
    Ok,
    Failed {
        exit_code: Option<u32>,
        step: usize,
        reason: String,
    },
}

fn cfg_str(step: &Step, key: &str) -> String {
    step.config
        .get(key)
        .and_then(|v| v.as_str())
        .unwrap_or_default()
        .to_string()
}

/// Shell for scripts: `bash`, `sh`, `zsh`… (only simple names allowed).
fn shell_of(step: &Step) -> String {
    let s = cfg_str(step, "shell");
    if !s.is_empty()
        && s.chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
    {
        s
    } else {
        "sh".into()
    }
}

/// Human description of a step with variables resolved (for dry runs).
pub fn describe(step: &Step, vars: &BTreeMap<String, String>) -> String {
    match step.kind.as_str() {
        "run" => format!("$ {}", render(&cfg_str(step, "command"), vars)),
        "script" => format!(
            "{} <<script\n{}\nscript",
            shell_of(step),
            render(&cfg_str(step, "script"), vars)
        ),
        "upload" => format!(
            "subir {} → {}",
            render(&cfg_str(step, "local_path"), vars),
            render(&cfg_str(step, "remote_path"), vars)
        ),
        "download" => format!(
            "descargar {} → {}",
            render(&cfg_str(step, "remote_path"), vars),
            render(&cfg_str(step, "local_dir"), vars)
        ),
        "wait" => kiitos_i18n::t!(
            "step.wait",
            seconds = step
                .config
                .get("seconds")
                .and_then(serde_json::Value::as_u64)
                .unwrap_or(0)
        ),
        "condition" => format!(
            "si {} {} → continuar; si no: {}",
            cfg_str(step, "on"),
            if cfg_str(step, "contains").is_empty() {
                format!("= {}", cfg_str(step, "equals"))
            } else {
                kiitos_i18n::t!("step.contains", text = cfg_str(step, "contains"))
            },
            cfg_str(step, "else")
        ),
        other => other.to_string(),
    }
}

/// Runs all steps on one host. `log` receives output and progress lines.
pub async fn run_steps(
    ops: &dyn HostOps,
    steps: &[Step],
    vars: &BTreeMap<String, String>,
    log: &(dyn Fn(&str) + Send + Sync),
) -> HostOutcome {
    let mut last_code: Option<u32> = Some(0);
    let mut last_output = String::new();
    let mut i = 0;
    while i < steps.len() {
        let step = &steps[i];
        log(&format!(
            "\n[{}/{}] {}\n",
            i + 1,
            steps.len(),
            describe(step, vars).lines().next().unwrap_or_default()
        ));
        let captured = std::sync::Mutex::new(String::new());
        let sink = |s: &str| {
            log(s);
            if let Ok(mut c) = captured.lock()
                && c.len() < 64 * 1024
            {
                c.push_str(s);
            }
        };
        let result: Result<Option<u32>, String> = match step.kind.as_str() {
            "run" => {
                ops.exec(&render(&cfg_str(step, "command"), vars), None, &sink)
                    .await
            }
            "script" => {
                let script = render(&cfg_str(step, "script"), vars);
                ops.exec(&shell_of(step), Some(script.into_bytes()), &sink)
                    .await
            }
            "upload" => ops
                .upload(
                    &render(&cfg_str(step, "local_path"), vars),
                    &render(&cfg_str(step, "remote_path"), vars),
                )
                .await
                .map(|()| Some(0)),
            "download" => ops
                .download(
                    &render(&cfg_str(step, "remote_path"), vars),
                    &render(&cfg_str(step, "local_dir"), vars),
                )
                .await
                .map(|p| {
                    sink(&format!("→ {p}\n"));
                    Some(0)
                }),
            "wait" => {
                let secs = step
                    .config
                    .get("seconds")
                    .and_then(serde_json::Value::as_u64)
                    .unwrap_or(0)
                    .min(3600);
                tokio::time::sleep(std::time::Duration::from_secs(secs)).await;
                Ok(last_code)
            }
            "condition" => {
                let on_output = cfg_str(step, "on") == "output";
                let equals = cfg_str(step, "equals");
                let contains = cfg_str(step, "contains");
                let pass = if on_output {
                    if contains.is_empty() {
                        last_output.trim() == equals.trim()
                    } else {
                        last_output.contains(&contains)
                    }
                } else {
                    let want: u32 = equals.trim().parse().unwrap_or(0);
                    last_code == Some(want)
                };
                if pass {
                    log(&format!("{}\n", kiitos_i18n::t!("step.met")));
                } else {
                    match cfg_str(step, "else").as_str() {
                        "skip_next" => {
                            log(&format!("{}\n", kiitos_i18n::t!("step.skip")));
                            i += 2;
                            continue;
                        }
                        "continue" => log(&format!("{}\n", kiitos_i18n::t!("step.continue"))),
                        _ => {
                            return HostOutcome::Failed {
                                exit_code: last_code,
                                step: i,
                                reason: kiitos_i18n::t!("step.not_met"),
                            };
                        }
                    }
                }
                i += 1;
                continue;
            }
            other => Err(kiitos_i18n::t!("step.unknown", kind = other)),
        };
        match result {
            Ok(code) => {
                last_code = code;
                last_output = captured.into_inner().unwrap_or_default();
                let is_last = i + 1 == steps.len();
                let next_is_condition = steps.get(i + 1).is_some_and(|s| s.kind == "condition");
                // A non-zero exit fails the host unless a condition handles it.
                if code != Some(0)
                    && !next_is_condition
                    && matches!(step.kind.as_str(), "run" | "script")
                {
                    return HostOutcome::Failed {
                        exit_code: code,
                        step: i,
                        reason: kiitos_i18n::t!(
                            "step.exit",
                            code = code.map_or("?".into(), |c| c.to_string())
                        ),
                    };
                }
                let _ = is_last;
            }
            Err(e) => {
                log(&format!("error: {e}\n"));
                return HostOutcome::Failed {
                    exit_code: None,
                    step: i,
                    reason: e,
                };
            }
        }
        i += 1;
    }
    HostOutcome::Ok
}

/// Validates a cron expression (5 fields, or 6 with seconds).
/// Only 5-field expressions (minute resolution) are accepted: the
/// scheduler runs on a minute basis.
pub fn parse_cron(expr: &str) -> Result<croner::Cron, String> {
    let fields = expr.split_whitespace().count();
    if fields != 5 && !expr.trim().starts_with('@') {
        return Err(kiitos_i18n::t!("cron.fields", count = fields));
    }
    croner::Cron::from_str(expr.trim()).map_err(|e| e.to_string())
}

fn local(ms: i64) -> Option<jiff::ZonedDateTime> {
    Some(
        jiff::Timestamp::from_millisecond(ms)
            .ok()?
            .to_zoned_datetime(jiff::tz::TimeZone::system()),
    )
}

/// Next run after `after_ms` in local time.
pub fn next_run(expr: &str, after_ms: i64) -> Result<Option<i64>, String> {
    let cron = parse_cron(expr)?;
    let Some(start) = local(after_ms) else {
        return Ok(None);
    };
    Ok(cron
        .find_next_occurrence(&start, false)
        .ok()
        .map(|t: jiff::ZonedDateTime| t.timestamp().as_millisecond()))
}

/// Scheduled times strictly after `last_ms` and up to `now_ms` (capped).
pub fn due_runs(expr: &str, last_ms: i64, now_ms: i64, cap: usize) -> Result<Vec<i64>, String> {
    let cron = parse_cron(expr)?;
    let Some(start) = local(last_ms) else {
        return Ok(Vec::new());
    };
    Ok(cron
        .iter_after(start)
        .map(|t: jiff::ZonedDateTime| t.timestamp().as_millisecond())
        .take_while(|t| *t <= now_ms)
        .take(cap)
        .collect())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Mutex;

    struct Fake {
        codes: Mutex<Vec<u32>>,
        calls: Mutex<Vec<String>>,
    }

    impl HostOps for Fake {
        fn exec<'a>(
            &'a self,
            command: &'a str,
            stdin: Option<Vec<u8>>,
            out: &'a (dyn Fn(&str) + Send + Sync),
        ) -> OpFuture<'a, Option<u32>> {
            Box::pin(async move {
                let label = match stdin {
                    Some(s) => format!("{command}:{}", String::from_utf8_lossy(&s)),
                    None => command.to_string(),
                };
                out(&format!("out of {label}"));
                self.calls.lock().unwrap().push(label);
                Ok(Some(self.codes.lock().unwrap().pop().unwrap_or(0)))
            })
        }
        fn upload<'a>(&'a self, l: &'a str, r: &'a str) -> OpFuture<'a, ()> {
            Box::pin(async move {
                self.calls.lock().unwrap().push(format!("up {l} {r}"));
                Ok(())
            })
        }
        fn download<'a>(&'a self, r: &'a str, d: &'a str) -> OpFuture<'a, String> {
            Box::pin(async move { Ok(format!("{d}/{r}")) })
        }
    }

    fn step(kind: &str, config: serde_json::Value) -> Step {
        Step {
            kind: kind.into(),
            config,
        }
    }

    #[test]
    fn rendering() {
        let mut v = BTreeMap::new();
        v.insert("version".into(), "2.1".into());
        assert_eq!(
            render("deploy {{ version }} {{missing}} {{", &v),
            "deploy 2.1 {{missing}} {{"
        );
        let defs = vec![Variable {
            name: "a".into(),
            default: "1".into(),
            prompt: false,
        }];
        let mut given = BTreeMap::new();
        given.insert("b".into(), "2".into());
        assert_eq!(resolve_vars(&defs, &given).len(), 2);
    }

    #[tokio::test]
    async fn steps_and_conditions() {
        let fake = Fake {
            codes: Mutex::new(vec![]),
            calls: Mutex::new(vec![]),
        };
        let vars: BTreeMap<String, String> = [("v".to_string(), "9".to_string())].into();
        let steps = vec![
            step("run", serde_json::json!({"command": "echo {{v}}"})),
            step(
                "script",
                serde_json::json!({"script": "ls {{v}}", "shell": "bash"}),
            ),
            step(
                "upload",
                serde_json::json!({"local_path": "/a", "remote_path": "/b"}),
            ),
            step(
                "condition",
                serde_json::json!({"on": "exit_code", "equals": "0", "else": "stop"}),
            ),
        ];
        let log = |_: &str| {};
        assert_eq!(run_steps(&fake, &steps, &vars, &log).await, HostOutcome::Ok);
        assert_eq!(
            fake.calls.lock().unwrap().as_slice(),
            ["echo 9", "bash:ls 9", "up /a /b"]
        );

        // Non-zero exit stops, unless a condition follows.
        let fake = Fake {
            codes: Mutex::new(vec![3]),
            calls: Mutex::new(vec![]),
        };
        let steps = vec![
            step("run", serde_json::json!({"command": "false"})),
            step("run", serde_json::json!({"command": "x"})),
        ];
        assert!(matches!(
            run_steps(&fake, &steps, &vars, &log).await,
            HostOutcome::Failed {
                exit_code: Some(3),
                step: 0,
                ..
            }
        ));

        let fake = Fake {
            codes: Mutex::new(vec![1]),
            calls: Mutex::new(vec![]),
        };
        let steps = vec![
            step("run", serde_json::json!({"command": "test -f x"})),
            step(
                "condition",
                serde_json::json!({"on": "exit_code", "equals": "0", "else": "skip_next"}),
            ),
            step("run", serde_json::json!({"command": "skipped"})),
            step("run", serde_json::json!({"command": "after"})),
        ];
        assert_eq!(run_steps(&fake, &steps, &vars, &log).await, HostOutcome::Ok);
        assert_eq!(
            fake.calls.lock().unwrap().as_slice(),
            ["test -f x", "after"]
        );

        let fake = Fake {
            codes: Mutex::new(vec![]),
            calls: Mutex::new(vec![]),
        };
        let steps = vec![
            step("run", serde_json::json!({"command": "status"})),
            step(
                "condition",
                serde_json::json!({"on": "output", "contains": "nope", "else": "stop"}),
            ),
        ];
        assert!(matches!(
            run_steps(&fake, &steps, &vars, &log).await,
            HostOutcome::Failed { step: 1, .. }
        ));
    }

    #[test]
    fn cron_next_and_missed() {
        assert!(parse_cron("not a cron").is_err());
        assert!(parse_cron("*/5 * * * * *").is_err());
        let now = kiitos_core::now_ms();
        let next = next_run("*/5 * * * *", now).unwrap().unwrap();
        assert!(next > now && next - now <= 5 * 60_000);
        let missed = due_runs("0 * * * *", now - 5 * 3_600_000, now, 100).unwrap();
        assert!((4..=5).contains(&missed.len()), "{missed:?}");
        assert_eq!(
            due_runs("0 * * * *", now - 5 * 3_600_000, now, 2)
                .unwrap()
                .len(),
            2
        );
    }
}
