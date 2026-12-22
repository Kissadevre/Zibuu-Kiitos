//! Computes the display version `<YY>W<ww><L>-<BRANCH>-<SemVer>-<commit>`
//! from `VERSION` plus the Git branch and commit (docs/RELEASES.md).

use std::path::{Path, PathBuf};

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn git_dir(root: &Path) -> Option<PathBuf> {
    let g = root.join(".git");
    if g.is_dir() {
        return Some(g);
    }
    // Worktrees: `.git` is a file with `gitdir: <path>`.
    let text = std::fs::read_to_string(&g).ok()?;
    text.strip_prefix("gitdir:")
        .map(|p| PathBuf::from(p.trim()))
}

fn branch_and_commit(root: &Path) -> (Option<String>, Option<String>) {
    // CI provides these explicitly.
    let env_branch = std::env::var("KIITOS_BRANCH")
        .ok()
        .filter(|s| !s.is_empty());
    let env_commit = std::env::var("KIITOS_COMMIT")
        .ok()
        .filter(|s| !s.is_empty());
    if env_branch.is_some() || env_commit.is_some() {
        return (env_branch, env_commit.map(|c| c.chars().take(7).collect()));
    }
    let Some(git) = git_dir(root) else {
        return (None, None);
    };
    println!("cargo:rerun-if-changed={}", git.join("HEAD").display());
    let head = std::fs::read_to_string(git.join("HEAD")).unwrap_or_default();
    let head = head.trim();
    if let Some(r) = head.strip_prefix("ref: ") {
        let branch = r.rsplit('/').next().map(str::to_string);
        // Look for the ref in the common dir (worktrees) or packed-refs.
        let common = std::fs::read_to_string(git.join("commondir"))
            .map(|c| git.join(c.trim()))
            .unwrap_or_else(|_| git.clone());
        println!("cargo:rerun-if-changed={}", common.join(r).display());
        let commit = std::fs::read_to_string(common.join(r))
            .ok()
            .map(|s| s.trim().to_string())
            .or_else(|| {
                let packed = std::fs::read_to_string(common.join("packed-refs")).ok()?;
                packed
                    .lines()
                    .find(|l| l.ends_with(r))
                    .map(|l| l.split_whitespace().next().unwrap_or("").to_string())
            });
        (branch, commit.map(|c| c.chars().take(7).collect()))
    } else {
        (None, Some(head.chars().take(7).collect()))
    }
}

fn main() {
    let root = root();
    let version_file = root.join("VERSION");
    println!("cargo:rerun-if-changed={}", version_file.display());
    println!("cargo:rerun-if-env-changed=KIITOS_BRANCH");
    println!("cargo:rerun-if-env-changed=KIITOS_COMMIT");
    let semver = env!("CARGO_PKG_VERSION");
    let base = std::fs::read_to_string(&version_file)
        .ok()
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty());
    let (branch, commit) = branch_and_commit(&root);
    let display = match base.as_deref().and_then(|b| b.split_once('-')) {
        Some((week, sem)) => {
            let mut v = week.to_string();
            if let Some(b) = &branch {
                v.push('-');
                v.push_str(&b.to_uppercase());
            }
            v.push('-');
            v.push_str(sem);
            if let Some(c) = &commit {
                v.push('-');
                v.push_str(c);
            }
            v
        }
        None => format!(
            "dev-{semver}{}",
            commit.map(|c| format!("-{c}")).unwrap_or_default()
        ),
    };
    println!("cargo:rustc-env=KIITOS_VERSION={display}");
    tauri_build::build();
}
