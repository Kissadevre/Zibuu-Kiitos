//! Release helper: `cargo xtask release --channel beta|stable [--bump auto|major|minor|patch] [--write]`.
//!
//! Computes the next version following docs/RELEASES.md:
//! `<YY>W<ww><letter>-<SemVer>` in `VERSION`, SemVer in the workspace
//! `Cargo.toml` (and therefore the installer and updater).

use std::process::{Command, ExitCode};

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
struct SemVer {
    major: u64,
    minor: u64,
    patch: u64,
    beta: Option<u64>,
}

impl SemVer {
    fn parse(s: &str) -> Option<Self> {
        let (core, pre) = match s.split_once('-') {
            Some((c, p)) => (c, Some(p)),
            None => (s, None),
        };
        let mut it = core.split('.').map(|p| p.parse::<u64>().ok());
        let (major, minor, patch) = (it.next()??, it.next()??, it.next()??);
        let beta = match pre {
            Some(p) => Some(p.strip_prefix("beta.")?.parse().ok()?),
            None => None,
        };
        Some(Self {
            major,
            minor,
            patch,
            beta,
        })
    }

    fn base(&self) -> String {
        format!("{}.{}.{}", self.major, self.minor, self.patch)
    }
}

impl std::fmt::Display for SemVer {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self.beta {
            Some(b) => write!(f, "{}-beta.{b}", self.base()),
            None => f.write_str(&self.base()),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Bump {
    Major,
    Minor,
    Patch,
}

/// Bump from Conventional Commit subjects/bodies.
fn bump_from_commits(log: &str, pre1: bool) -> Bump {
    let breaking = log.lines().any(|l| {
        let l = l.trim();
        l.starts_with("BREAKING CHANGE") || l.split(':').next().is_some_and(|h| h.ends_with('!'))
    });
    let feat = log.lines().any(|l| l.trim().starts_with("feat"));
    match (breaking, feat, pre1) {
        (true, _, false) => Bump::Major,
        (true, _, true) | (false, true, _) => Bump::Minor,
        _ => Bump::Patch,
    }
}

fn bumped(cur: &SemVer, bump: Bump) -> SemVer {
    match bump {
        Bump::Major => SemVer {
            major: cur.major + 1,
            minor: 0,
            patch: 0,
            beta: None,
        },
        Bump::Minor => SemVer {
            major: cur.major,
            minor: cur.minor + 1,
            patch: 0,
            beta: None,
        },
        Bump::Patch => SemVer {
            major: cur.major,
            minor: cur.minor,
            patch: cur.patch + 1,
            beta: None,
        },
    }
}

/// Next SemVer for a channel. A beta series keeps its base and bumps N;
/// a stable release drops the suffix of the current beta.
fn next_semver(cur: &SemVer, released: bool, channel: &str, bump: Bump) -> SemVer {
    match (channel, cur.beta) {
        ("beta", Some(n)) if !released => SemVer {
            beta: Some(n),
            ..cur.clone()
        },
        ("beta", Some(n)) => SemVer {
            beta: Some(n + 1),
            ..cur.clone()
        },
        ("beta", None) => SemVer {
            beta: Some(1),
            ..bumped(cur, bump)
        },
        (_, Some(_)) => SemVer {
            beta: None,
            ..cur.clone()
        },
        (_, None) if !released => cur.clone(),
        (_, None) => bumped(cur, bump),
    }
}

/// Spreadsheet-style letters: 1 → A, 26 → Z, 27 → AA.
fn letters(mut n: u32) -> String {
    let mut out = Vec::new();
    while n > 0 {
        n -= 1;
        out.push(char::from(b'A' + u8::try_from(n % 26).unwrap_or(0)));
        n /= 26;
    }
    out.iter().rev().collect()
}

fn letter_index(s: &str) -> u32 {
    s.bytes()
        .fold(0, |acc, b| acc * 26 + u32::from(b - b'A' + 1))
}

/// `26W52` for the ISO week of `date`.
fn week_code(year: i32, week: u32) -> String {
    format!("{:02}W{week:02}", year.rem_euclid(100))
}

fn next_prefix(prev: Option<&str>, week: &str) -> String {
    let next_letter = match prev {
        Some(p) if p.len() > 5 && &p[..5] == week => {
            let l: String = p[5..]
                .chars()
                .take_while(char::is_ascii_uppercase)
                .collect();
            letters(letter_index(&l) + 1)
        }
        _ => "A".to_string(),
    };
    format!("{week}{next_letter}")
}

fn git(args: &[&str]) -> String {
    Command::new("git")
        .args(args)
        .output()
        .map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string())
        .unwrap_or_default()
}

fn replace_version_in_cargo(text: &str, new: &str) -> Option<String> {
    let mut in_ws = false;
    let mut done = false;
    let out: Vec<String> = text
        .lines()
        .map(|l| {
            if l.trim_start().starts_with('[') {
                in_ws = l.trim() == "[workspace.package]";
            }
            if in_ws && !done && l.trim_start().starts_with("version") {
                done = true;
                return format!("version = \"{new}\"");
            }
            l.to_string()
        })
        .collect();
    done.then(|| out.join("\n") + "\n")
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.first().map(String::as_str) != Some("release") {
        eprintln!(
            "usage: cargo xtask release --channel beta|stable [--bump auto|major|minor|patch] [--write]"
        );
        return ExitCode::FAILURE;
    }
    let get = |flag: &str| {
        args.iter()
            .position(|a| a == flag)
            .and_then(|i| args.get(i + 1))
            .cloned()
    };
    let channel = get("--channel").unwrap_or_else(|| "beta".into());
    if channel != "beta" && channel != "stable" {
        eprintln!("--channel must be beta or stable");
        return ExitCode::FAILURE;
    }
    let write = args.iter().any(|a| a == "--write");
    let root = git(&["rev-parse", "--show-toplevel"]);
    let cargo_path = format!("{root}/Cargo.toml");
    let Ok(cargo) = std::fs::read_to_string(&cargo_path) else {
        eprintln!("cannot read {cargo_path}");
        return ExitCode::FAILURE;
    };
    let cur_str = cargo
        .lines()
        .skip_while(|l| l.trim() != "[workspace.package]")
        .find_map(|l| {
            l.trim()
                .strip_prefix("version = ")
                .map(|v| v.trim_matches('"').to_string())
        })
        .unwrap_or_default();
    let Some(cur) = SemVer::parse(&cur_str) else {
        eprintln!("invalid workspace version {cur_str}");
        return ExitCode::FAILURE;
    };
    let prev = std::fs::read_to_string(format!("{root}/VERSION"))
        .ok()
        .map(|s| s.trim().to_string());
    // The current version counts as released if VERSION already names it.
    let released = prev.as_deref().is_some_and(|p| {
        p.split_once('-')
            .is_some_and(|(_, sem)| sem == cur.to_string())
    });
    let last_tag = prev.clone().unwrap_or_default();
    let range = if last_tag.is_empty() {
        "HEAD".to_string()
    } else {
        format!("{last_tag}..HEAD")
    };
    let log = git(&["log", "--format=%s%n%b", &range]);
    let bump = match get("--bump").as_deref() {
        Some("major") => Bump::Major,
        Some("minor") => Bump::Minor,
        Some("patch") => Bump::Patch,
        _ => bump_from_commits(&log, cur.major == 0),
    };
    let next = next_semver(&cur, released, &channel, bump);
    let now = jiff::ZonedDateTime::now();
    let today = now.date();
    let iso = now.iso_week_date();
    let week = u32::try_from(iso.week()).unwrap_or(1);
    let prefix = next_prefix(prev.as_deref(), &week_code(i32::from(iso.year()), week));
    let version_line = format!("{prefix}-{next}");
    println!("{version_line}");
    if write {
        let Some(new_cargo) = replace_version_in_cargo(&cargo, &next.to_string()) else {
            eprintln!("workspace version line not found");
            return ExitCode::FAILURE;
        };
        if std::fs::write(&cargo_path, new_cargo).is_err()
            || std::fs::write(format!("{root}/VERSION"), format!("{version_line}\n")).is_err()
        {
            eprintln!("cannot write files");
            return ExitCode::FAILURE;
        }
        let changelog = format!("{root}/docs/CHANGELOG.md");
        if let Ok(text) = std::fs::read_to_string(&changelog) {
            let header = format!("## {version_line} ({today})");
            // The pending section becomes the release section.
            let updated = if let Some(i) = text.find("## Sin versión") {
                let end = text[i..].find('\n').map_or(text.len(), |e| i + e);
                format!("{}{header}{}", &text[..i], &text[end..])
            } else {
                text.replacen(
                    "\n## ",
                    &format!("\n{header}\n\n- Sin cambios registrados.\n\n## "),
                    1,
                )
            };
            let _ = std::fs::write(&changelog, updated);
        }
        eprintln!(
            "updated Cargo.toml, VERSION and docs/CHANGELOG.md; run cargo update -w and commit `chore(release): {version_line}`"
        );
    }
    ExitCode::SUCCESS
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn letters_roundtrip() {
        assert_eq!(letters(1), "A");
        assert_eq!(letters(26), "Z");
        assert_eq!(letters(27), "AA");
        assert_eq!(letters(33), "AG");
        assert_eq!(letter_index("AG"), 33);
    }

    #[test]
    fn prefixes() {
        assert_eq!(next_prefix(None, "26W52"), "26W52A");
        assert_eq!(next_prefix(Some("26W52A-0.1.0"), "26W52"), "26W52B");
        assert_eq!(next_prefix(Some("26W52Z-0.1.0"), "26W52"), "26W52AA");
        assert_eq!(next_prefix(Some("26W51C-0.1.0"), "26W52"), "26W52A");
        assert_eq!(week_code(2026, 52), "26W52");
    }

    #[test]
    fn semver_flow() {
        let v = SemVer::parse("0.1.0-beta.1").unwrap();
        assert_eq!(v.to_string(), "0.1.0-beta.1");
        // First beta not yet released keeps its number.
        assert_eq!(
            next_semver(&v, false, "beta", Bump::Patch).to_string(),
            "0.1.0-beta.1"
        );
        assert_eq!(
            next_semver(&v, true, "beta", Bump::Patch).to_string(),
            "0.1.0-beta.2"
        );
        assert_eq!(
            next_semver(&v, true, "stable", Bump::Patch).to_string(),
            "0.1.0"
        );
        let s = SemVer::parse("0.1.0").unwrap();
        assert_eq!(
            next_semver(&s, true, "beta", Bump::Minor).to_string(),
            "0.2.0-beta.1"
        );
        assert_eq!(
            next_semver(&s, true, "stable", Bump::Patch).to_string(),
            "0.1.1"
        );
        assert!(SemVer::parse("1.0.0-rc.1").is_none());
    }

    #[test]
    fn commit_bumps() {
        assert_eq!(bump_from_commits("fix: a\nfeat(ssh): b", true), Bump::Minor);
        assert_eq!(bump_from_commits("feat!: change", false), Bump::Major);
        assert_eq!(bump_from_commits("feat!: change", true), Bump::Minor);
        assert_eq!(bump_from_commits("docs: x\nchore: y", false), Bump::Patch);
    }

    #[test]
    fn cargo_version_replacement() {
        let t = "[workspace]\nmembers = []\n\n[workspace.package]\nversion = \"0.1.0\"\nedition = \"2024\"\n\n[dependencies]\nversion = \"x\"\n";
        let r = replace_version_in_cargo(t, "0.2.0-beta.1").unwrap();
        assert!(r.contains("version = \"0.2.0-beta.1\"\nedition"));
        assert!(r.contains("version = \"x\""));
    }
}
