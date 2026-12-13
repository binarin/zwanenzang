//! `agent-hooks`: plain-text instructions served from the executable, and the
//! bootstrap that names the selected tracker's prefix.

mod common;

use common::*;
use sha2::{Digest, Sha256};
use std::path::Path;
use std::process::Command;
use zwanenzang::agent_hooks::{DOCUMENTS, SHOW, document, names};

struct Text {
    code: i32,
    stdout: String,
    stderr: String,
}

/// Runs the binary in `cwd` with `home` as its only data location, no
/// network-reachable origin and no git configuration beyond the repository's.
fn hooks(cwd: &Path, home: &Path, args: &[&str]) -> Text {
    assert_opens_disposable(cwd);
    assert_disposable(home);
    let out = Command::new(env!("CARGO_BIN_EXE_zwanenzang"))
        .current_dir(cwd)
        .env("HOME", home)
        .env("XDG_DATA_HOME", home)
        .env("GIT_CONFIG_NOSYSTEM", "1")
        .env("GIT_CONFIG_GLOBAL", GIT_CONFIG_GLOBAL)
        .env_remove("GIT_DIR")
        .env_remove("GIT_WORK_TREE")
        .args(args)
        .output()
        .unwrap();
    Text {
        code: out.status.code().unwrap(),
        stdout: String::from_utf8(out.stdout).unwrap(),
        stderr: String::from_utf8(out.stderr).unwrap(),
    }
}

fn entries(dir: &Path) -> Vec<String> {
    assert_disposable(dir);
    let mut v: Vec<String> = walk(dir);
    v.sort();
    v
}

fn walk(dir: &Path) -> Vec<String> {
    let mut v = Vec::new();
    for e in std::fs::read_dir(dir).unwrap() {
        let p = e.unwrap().path();
        v.push(p.display().to_string());
        if p.is_dir() && !p.is_symlink() {
            v.extend(walk(&p));
        }
    }
    v
}

#[test]
fn show_document_needs_no_tracker_git_or_storage() {
    let cwd = disposable_dir();
    let home = disposable_dir();
    let before = entries(cwd.path());
    for (name, heading) in [
        ("overview", "# Using a zwanenzang tracker\n"),
        ("tickets/statuses", "# Statuses and workflow tags\n"),
        ("tickets/conflicts", "# Concurrent changes\n"),
        ("cli-json", "# CLI JSON contract\n"),
        ("cli-json/sync", "# Sync object\n"),
    ] {
        let o = hooks(
            cwd.path(),
            home.path(),
            &["agent-hooks", "show-document", name],
        );
        assert_eq!(o.code, 0, "{name}: {}", o.stderr);
        assert!(o.stdout.starts_with(heading), "{name}: {}", o.stdout);
        assert!(o.stderr.is_empty());
    }
    // Selection flags are ignored, so an unreachable URL is never cloned.
    let o = hooks(
        cwd.path(),
        home.path(),
        &[
            "--tracker-url",
            "https://example.invalid/tracker",
            "agent-hooks",
            "show-document",
            "overview",
        ],
    );
    assert_eq!(o.code, 0, "{}", o.stderr);
    assert_eq!(entries(cwd.path()), before);
    assert!(entries(home.path()).is_empty());
}

#[test]
fn unknown_documents_fail_with_nearby_topics() {
    let cwd = disposable_dir();
    let home = disposable_dir();
    let show = |name: &str| {
        hooks(
            cwd.path(),
            home.path(),
            &["agent-hooks", "show-document", name],
        )
    };
    let o = show("tickets/missing");
    assert_eq!(o.code, 1);
    assert!(o.stdout.is_empty());
    assert!(
        o.stderr
            .contains("zz agent-hooks show-document tickets/conflicts\n"),
        "{}",
        o.stderr
    );
    assert!(!o.stderr.contains("cli-json"), "{}", o.stderr);
    for name in [
        "missing",
        "../Cargo.toml",
        "/etc/passwd",
        "tickets/overview",
        "overview.md",
    ] {
        let o = show(name);
        assert_eq!(o.code, 1, "{name}");
        assert!(o.stdout.is_empty(), "{name}");
        assert!(!o.stderr.contains("root:"), "{name}");
    }
    let o = show("missing");
    assert!(
        o.stderr
            .contains("zz agent-hooks show-document tickets/statuses\n"),
        "{}",
        o.stderr
    );
    assert!(
        o.stderr.contains("zz agent-hooks show-document cli-json\n"),
        "{}",
        o.stderr
    );
}

#[test]
fn init_prints_the_prefix_bootstrap_and_writes_nothing() {
    let t = disposable_dir();
    init_tracker(t.path(), "QX");
    ok(t.path(), &["create", "One"]);
    let home = disposable_dir();
    let logs_before = logs(t.path());
    let head = git(t.path(), &["rev-parse", "HEAD"]);
    let o = hooks(
        t.path(),
        home.path(),
        &["-C", t.path().to_str().unwrap(), "agent-hooks", "init"],
    );
    assert_eq!(o.code, 0, "{}", o.stderr);
    assert!(o.stderr.is_empty());
    assert!(o.stdout.contains("`QX-42`"), "{}", o.stdout);
    assert!(o.stdout.contains("`qx-0042`"), "{}", o.stdout);
    assert!(o.stdout.contains("`zz agent-hooks show-document overview`"));
    assert!(!o.stdout.contains('/'), "{}", o.stdout);
    assert!(!o.stdout.contains("# Using"), "not the overview itself");
    assert_eq!(logs(t.path()), logs_before);
    assert_eq!(git(t.path(), &["rev-parse", "HEAD"]), head);
    assert!(git(t.path(), &["status", "--porcelain"]).is_empty());
    assert!(entries(home.path()).is_empty());
    // The enclosing tracker is found without -C as well.
    let o2 = hooks(t.path(), home.path(), &["agent-hooks", "init"]);
    assert_eq!(o2.stdout, o.stdout);
}

#[test]
fn init_follows_url_selection() {
    let t = disposable_dir();
    init_tracker(t.path(), "UR");
    let url = "https://example.invalid/url-tracker";
    git(t.path(), &["remote", "set-url", "origin", url]);
    // The URL's storage slot is a link to the marked clone, so the real
    // resolver runs without creating unmarked repositories.
    let home = disposable_dir();
    let slots = home.path().join("zwanenzang/trackers");
    std::fs::create_dir_all(&slots).unwrap();
    std::os::unix::fs::symlink(
        t.path(),
        slots.join(format!("{:x}", Sha256::digest(url.as_bytes()))),
    )
    .unwrap();
    let project = disposable_dir();
    git(project.path(), &["init"]);
    git(
        project.path(),
        &["config", "--local", "zwanenzang.trackerUrl", url],
    );
    let head = git(t.path(), &["rev-parse", "HEAD"]);
    for args in [
        &["agent-hooks", "init"][..],
        &["--tracker-url", url, "agent-hooks", "init"][..],
    ] {
        let o = hooks(project.path(), home.path(), args);
        assert_eq!(o.code, 0, "{args:?}: {}", o.stderr);
        assert!(o.stdout.contains("`UR-42`"), "{}", o.stdout);
    }
    assert_eq!(git(t.path(), &["rev-parse", "HEAD"]), head);
    // Conflicting selectors are a usage error, as for every command.
    let o = hooks(
        project.path(),
        home.path(),
        &[
            "-C",
            t.path().to_str().unwrap(),
            "--tracker-url",
            url,
            "agent-hooks",
            "init",
        ],
    );
    assert_eq!(o.code, 2);
    assert!(o.stdout.is_empty());
}

#[test]
fn init_without_a_usable_tracker_prints_no_bootstrap() {
    let cwd = disposable_dir();
    let home = disposable_dir();
    let o = hooks(cwd.path(), home.path(), &["agent-hooks", "init"]);
    assert_eq!(o.code, 1);
    assert!(o.stdout.is_empty(), "{}", o.stdout);
    assert!(o.stderr.contains("not-a-tracker"), "{}", o.stderr);

    let broken = disposable_dir();
    write_file(broken.path(), "zwanenzang.toml", "name = \"x\"\n");
    let o = hooks(broken.path(), home.path(), &["agent-hooks", "init"]);
    assert_eq!(o.code, 1);
    assert!(o.stdout.is_empty(), "{}", o.stdout);
    assert!(o.stderr.contains("(config)"), "{}", o.stderr);

    // A clone that cannot be provisioned fails without inventing a prefix.
    let missing = cwd.path().join("absent-test-repo");
    let o = hooks(
        cwd.path(),
        home.path(),
        &[
            "--tracker-url",
            missing.to_str().unwrap(),
            "agent-hooks",
            "init",
        ],
    );
    assert_eq!(o.code, 1);
    assert!(o.stdout.is_empty(), "{}", o.stdout);
    assert!(o.stderr.contains("(git)"), "{}", o.stderr);
    assert!(!missing.exists());
}

// Checks of the bundled documents' text rather than of the code: they fail
// checks.zwanenzang, never the package build.

/// The group of the document `name`: the part before its first `/`.
fn group(name: &str) -> &str {
    name.split('/').next().unwrap_or(name)
}

/// Every `zz agent-hooks show-document NAME` mentioned in `text`, apart
/// from upper-case placeholders such as `NAME`.
fn references(text: &str) -> Vec<&str> {
    let mut out = Vec::new();
    // Commands may be wrapped across a line break inside backquotes.
    let flat: Vec<&str> = text.split_whitespace().collect();
    let words: Vec<&str> = SHOW.split(' ').collect();
    for w in flat.windows(words.len() + 1) {
        let head: Vec<&str> = w[..words.len()]
            .iter()
            .map(|s| s.trim_start_matches('`'))
            .collect();
        if head == words {
            let name = w[words.len()].trim_end_matches(['`', '.', ',', ':', ';', ')']);
            if name.chars().any(|c| c.is_ascii_lowercase()) {
                out.push(name);
            }
        }
    }
    out
}

/// The document names in the overview's routing table: the rows below
/// a header whose last cell is `NAME`, whose last cell is one name.
fn routed(text: &str) -> Vec<&str> {
    fn last_cell(line: &str) -> Option<&str> {
        line.trim_end()
            .strip_suffix('|')
            .and_then(|l| l.rsplit('|').next())
            .map(str::trim)
    }
    let mut out = Vec::new();
    let mut in_table = false;
    for line in text.lines() {
        if !line.starts_with('|') {
            in_table = false;
            continue;
        }
        match last_cell(line) {
            Some("NAME") => in_table = true,
            Some(cell) if in_table && !cell.starts_with('-') => {
                out.push(cell.trim_matches('`'));
            }
            _ => {}
        }
    }
    out
}

#[test]
fn references_resolve_and_reach_every_document() {
    let overview = document("overview").unwrap();
    assert!(!routed(overview).is_empty());
    for r in routed(overview) {
        assert!(document(r).is_some(), "overview routes to unknown {r:?}");
    }
    for (name, text) in DOCUMENTS {
        for r in references(text) {
            assert!(document(r).is_some(), "{name} refers to unknown {r:?}");
        }
    }
    let mut reached = vec!["overview"];
    let mut queue: Vec<&str> = routed(overview);
    queue.extend(references(overview));
    while let Some(name) = queue.pop() {
        if reached.contains(&name) {
            continue;
        }
        reached.push(name);
        queue.extend(references(document(name).unwrap()));
    }
    for name in names() {
        assert!(reached.contains(&name), "nothing leads to {name}");
    }
}

#[test]
fn documents_fit_their_size_caps() {
    // Agents read the overview for most tasks, so it stays small; the
    // JSON contract is split into sections read one at a time.
    for (name, text) in DOCUMENTS {
        let cap = if *name == "overview" {
            3584
        } else if group(name) == "cli-json" {
            8192
        } else {
            5120
        };
        assert!(
            text.len() <= cap,
            "{name} is {} bytes, over {cap}",
            text.len()
        );
    }
}

#[test]
fn bundle_holds_no_paths_versions_or_file_links() {
    for (name, text) in DOCUMENTS {
        for bad in [
            "/nix/store",
            "docs/",
            "design/",
            ".md)",
            "agents.md",
            "AGENTS.md",
            "SKILL",
            "/home/",
            env!("CARGO_PKG_VERSION"),
        ] {
            // `AGENTS.md` may be mentioned in the contract as where a
            // project pastes its bootstrap, never as a link.
            if group(name) == "cli-json" && matches!(bad, "AGENTS.md" | "docs/") {
                continue;
            }
            assert!(!text.contains(bad), "{name} contains {bad:?}");
        }
        let mut rest = *text;
        while let Some(i) = rest.find("](") {
            rest = &rest[i + 2..];
            assert!(
                rest.starts_with('#') || rest.starts_with("http"),
                "{name} links to a file: {}",
                &rest[..rest.len().min(40)]
            );
        }
    }
}
