//! Texts written by Rust: tray, notifications, check results and reports.
//! They live in the same `native.json` files as the texts of the interface,
//! embedded at build time. See `docs/IDIOMAS.md`.

use std::collections::HashMap;
use std::sync::LazyLock;
use std::sync::atomic::{AtomicUsize, Ordering};

/// Code and texts of each language; the first one is the reference, used for
/// any text that another language lacks.
const LANGUAGES: &[(&str, &str)] = &[
    (
        "es",
        include_str!("../../../app/src/locales/es/native.json"),
    ),
    (
        "en",
        include_str!("../../../app/src/locales/en/native.json"),
    ),
];
/// Used when the system language is not available.
const INTERNATIONAL: usize = 1;

static CURRENT: AtomicUsize = AtomicUsize::new(0);
static TEXTS: LazyLock<Vec<HashMap<String, String>>> = LazyLock::new(|| {
    LANGUAGES
        .iter()
        .map(|(_, json)| serde_json::from_str(json).unwrap_or_default())
        .collect()
});

fn position(code: &str) -> Option<usize> {
    LANGUAGES.iter().position(|(c, _)| *c == code)
}

/// `setting` is a language code or `system`; `system` is the system locale.
/// Same rules as `resolveLanguage` in `app/src/i18n.ts`.
fn resolve(setting: &str, system: Option<&str>) -> usize {
    if setting != "system" {
        return position(setting).unwrap_or(0);
    }
    let primary = system
        .unwrap_or_default()
        .split(['-', '_', '.', '@'])
        .next()
        .unwrap_or_default()
        .to_lowercase();
    position(&primary).unwrap_or(INTERNATIONAL)
}

/// Changes the language of the texts from now on; returns its code.
pub fn set_language(setting: &str, system: Option<&str>) -> &'static str {
    let i = resolve(setting, system);
    CURRENT.store(i, Ordering::Relaxed);
    LANGUAGES[i].0
}

fn render(language: usize, key: &str, params: &[(&str, String)]) -> String {
    let Some(text) = TEXTS[language].get(key).or_else(|| TEXTS[0].get(key)) else {
        return key.to_string();
    };
    // One pass, so that a value with braces is never replaced again.
    let mut out = String::with_capacity(text.len());
    let mut rest = text.as_str();
    while let Some((before, after)) = rest.split_once('{') {
        out.push_str(before);
        let value = after
            .split_once('}')
            .and_then(|(name, tail)| Some((params.iter().find(|(n, _)| *n == name)?, tail)));
        if let Some(((_, value), tail)) = value {
            out.push_str(value);
            rest = tail;
        } else {
            out.push('{');
            rest = after;
        }
    }
    out.push_str(rest);
    out
}

/// Text in the current language. Prefer the [`t!`] macro.
pub fn translate(key: &str, params: &[(&str, String)]) -> String {
    render(CURRENT.load(Ordering::Relaxed), key, params)
}

/// `t!("key")` or `t!("key", name = value)` for each `{name}` in the text.
#[macro_export]
macro_rules! t {
    ($key:literal $(, $name:ident = $value:expr)* $(,)?) => {
        $crate::translate($key, &[$((stringify!($name), ($value).to_string())),*])
    };
}

#[cfg(test)]
mod tests {
    use super::*;

    // The language is global: these tests do not change it.
    #[test]
    fn resolves_like_the_interface() {
        let code = |s, l| LANGUAGES[resolve(s, l)].0;
        assert_eq!(code("system", Some("es-MX")), "es");
        assert_eq!(code("system", Some("en_US.UTF-8")), "en");
        assert_eq!(code("system", Some("fr-FR")), "en");
        assert_eq!(code("system", None), "en");
        assert_eq!(code("es", Some("en-US")), "es");
        assert_eq!(code("xx", Some("en-US")), "es");
    }

    #[test]
    fn values_with_braces_are_left_alone() {
        let p = [
            ("name", "{detail}".to_string()),
            ("detail", "x".to_string()),
        ];
        assert_eq!(render(0, "missing.key", &p), "missing.key");
        assert_eq!(
            render(0, "automation.ok", &p),
            "Automatización «{detail}» completada"
        );
        assert_eq!(
            render(1, "automation.ok", &p),
            "Automation “{detail}” completed"
        );
    }

    #[test]
    fn every_language_file_is_a_flat_map() {
        for (i, (code, _)) in LANGUAGES.iter().enumerate() {
            assert_eq!(TEXTS[i].len(), TEXTS[0].len(), "{code}");
            assert!(!TEXTS[i].is_empty(), "{code}");
        }
    }
}
