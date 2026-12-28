//! Alert channels sent from the app: webhook and Telegram.
//! Native notifications are shown by the app itself.

use std::time::Duration;

use serde::{Deserialize, Serialize};
use ts_rs::TS;

/// One alert.
#[derive(Debug, Clone, Serialize, TS)]
#[ts(export)]
pub struct Alert {
    pub monitor: String,
    pub target: String,
    pub status: String,
    pub previous: Option<String>,
    pub message: String,
    pub timestamp: String,
}

impl Alert {
    /// Name of the status in the current language.
    pub fn label(&self) -> String {
        match self.status.as_str() {
            "up" => kiitos_i18n::t!("monitor.up"),
            "degraded" => kiitos_i18n::t!("monitor.degraded"),
            _ => kiitos_i18n::t!("monitor.down"),
        }
    }

    pub fn text(&self) -> String {
        let icon = match self.status.as_str() {
            "up" => "✅",
            "degraded" => "⚠️",
            _ => "🔴",
        };
        let label = self.label();
        format!(
            "{icon} {} — {label}\n{}\n{}",
            self.monitor, self.target, self.message
        )
    }
}

/// Non-secret part of a channel configuration.
#[derive(Debug, Clone, Default, Serialize, Deserialize, TS)]
#[serde(default)]
#[ts(export)]
pub struct ChannelConfig {
    /// Telegram chat id.
    pub chat_id: String,
    /// Webhook: optional JSON body template with `{{monitor}}`, `{{status}}`,
    /// `{{message}}`, `{{target}}`, `{{timestamp}}`, `{{text}}`.
    pub template: Option<String>,
}

fn client() -> reqwest::Result<reqwest::Client> {
    reqwest::Client::builder()
        .timeout(Duration::from_secs(15))
        .user_agent(concat!("Kiitos/", env!("CARGO_PKG_VERSION")))
        .build()
}

fn json_escape(s: &str) -> String {
    serde_json::to_string(s)
        .map(|j| j[1..j.len() - 1].to_string())
        .unwrap_or_default()
}

pub fn render_template(tpl: &str, a: &Alert) -> String {
    tpl.replace("{{monitor}}", &json_escape(&a.monitor))
        .replace("{{status}}", &json_escape(&a.status))
        .replace("{{message}}", &json_escape(&a.message))
        .replace("{{target}}", &json_escape(&a.target))
        .replace("{{timestamp}}", &json_escape(&a.timestamp))
        .replace("{{text}}", &json_escape(&a.text()))
}

/// POSTs the alert to a webhook URL (the URL itself is the secret).
pub async fn webhook(url: &str, cfg: &ChannelConfig, alert: &Alert) -> Result<(), String> {
    let body = match cfg.template.as_deref().filter(|t| !t.trim().is_empty()) {
        Some(t) => render_template(t, alert),
        None => serde_json::json!({ "text": alert.text(), "alert": alert }).to_string(),
    };
    let resp = client()
        .map_err(|e| e.to_string())?
        .post(url)
        .header("content-type", "application/json")
        .body(body)
        .send()
        .await
        .map_err(|e| e.without_url().to_string())?;
    if resp.status().is_success() {
        Ok(())
    } else {
        Err(format!("HTTP {}", resp.status().as_u16()))
    }
}

/// Sends a Telegram message with a bot token (the secret) to `chat_id`.
pub async fn telegram(token: &str, cfg: &ChannelConfig, text: &str) -> Result<(), String> {
    let url = format!("https://api.telegram.org/bot{token}/sendMessage");
    let resp = client()
        .map_err(|e| e.to_string())?
        .post(url)
        .json(&serde_json::json!({ "chat_id": cfg.chat_id, "text": text, "disable_web_page_preview": true }))
        .send()
        .await
        .map_err(|e| e.without_url().to_string().replace(token, "***"))?;
    if resp.status().is_success() {
        Ok(())
    } else {
        Err(format!("Telegram HTTP {}", resp.status().as_u16()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn template_escapes_json() {
        let a = Alert {
            monitor: "Web \"principal\"".into(),
            target: "https://example.com".into(),
            status: "down".into(),
            previous: Some("up".into()),
            message: "HTTP 503".into(),
            timestamp: "2026-12-21T10:00:00Z".into(),
        };
        let body = render_template(r#"{"m":"{{monitor}}","s":"{{status}}"}"#, &a);
        let v: serde_json::Value = serde_json::from_str(&body).unwrap();
        assert_eq!(v["m"], "Web \"principal\"");
        assert!(a.text().contains("Caído"));
    }
}
