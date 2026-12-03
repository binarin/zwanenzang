//! Agent instructions bundled with the executable, served by logical name.
//! The table is generated from `docs/agent-hooks/` by `build.rs`; lookups
//! never touch the filesystem, so a name cannot reach anything outside it.

include!(concat!(env!("OUT_DIR"), "/agent_hooks.rs"));

/// The command an agent runs to read a bundled document.
pub const SHOW: &str = "zz agent-hooks show-document";

/// The text of the document `name`, if the bundle has one.
pub fn document(name: &str) -> Option<&'static str> {
    DOCUMENTS
        .iter()
        .find(|(n, _)| *n == name)
        .map(|(_, text)| *text)
}

/// Every document name, sorted.
pub fn names() -> impl Iterator<Item = &'static str> {
    DOCUMENTS.iter().map(|(n, _)| *n)
}

/// The group of the document `name`: the part before its first `/`, so
/// `cli-json` and `cli-json/sync` are both in `cli-json`.
fn group(name: &str) -> &str {
    name.split('/').next().unwrap_or(name)
}

/// The document `name`, or a message listing the documents of its group
/// (every document but `overview` when the group has none).
pub fn show(name: &str) -> Result<&'static str, String> {
    if let Some(text) = document(name) {
        return Ok(text);
    }
    let g = group(name);
    let in_group: Vec<&str> = names().filter(|n| group(n) == g).collect();
    let mut message = format!("no agent document named {name:?}; ");
    let listed = if g.is_empty() || in_group.is_empty() {
        message.push_str(&format!("start with `{SHOW} overview`, or a topic:\n"));
        names().filter(|n| *n != "overview").collect()
    } else {
        message.push_str(&format!("topics under {g:?}:\n"));
        in_group
    };
    for n in listed {
        message.push_str(&format!("  {SHOW} {n}\n"));
    }
    Err(message)
}

/// The paragraph a project pastes into its agent instructions. It names the
/// tracker's prefix and the entry point, nothing machine-local.
pub fn bootstrap(prefix: &str) -> String {
    let lower = prefix.to_ascii_lowercase();
    format!(
        "This project's tickets are kept in a zwanenzang tracker. A ticket id is\n\
         the prefix `{prefix}`, a hyphen and a number, such as `{prefix}-42`; letter\n\
         case and leading zeros do not matter, so `{lower}-0042` is the same ticket.\n\
         Before reading or changing tickets, including when a task mentions such\n\
         an id, run `{SHOW} overview` and follow it.\n"
    )
}

#[cfg(test)]
mod tests {
    use super::*;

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
    fn documents_have_their_pinned_names() {
        // `overview` is the stable entry point the bootstrap names, and
        // the revw warning in `write.rs` names `tickets/statuses`.
        for name in [
            "overview",
            "selection",
            "tickets/commands",
            "tickets/statuses",
            "tickets/prose",
            "tickets/conflicts",
            "cli-json",
            "cli-json/sync",
        ] {
            assert!(document(name).is_some(), "{name}");
        }
        for missing in [
            "tickets",
            "tickets/overview",
            "tickets/reading",
            "tickets/statuses.md",
            "cli-json/overview",
            "overview.md",
            "",
            "/overview",
            "../overview",
            "tickets/../overview",
            "./overview",
        ] {
            assert!(document(missing).is_none(), "{missing}");
        }
    }

    #[test]
    fn unknown_names_list_their_group() {
        let e = show("tickets/nope").unwrap_err();
        assert!(e.contains("\"tickets\""), "{e}");
        assert!(e.contains(&format!("{SHOW} tickets/conflicts\n")), "{e}");
        assert!(!e.contains("cli-json"), "{e}");
        // `cli-json` itself is in its group.
        let e = show("cli-json/nope").unwrap_err();
        assert!(e.contains(&format!("{SHOW} cli-json\n")), "{e}");
        assert!(e.contains(&format!("{SHOW} cli-json/sync\n")), "{e}");
        assert!(!e.contains("tickets/"), "{e}");
        for other in ["nope", "../../etc/passwd", "/etc/passwd", "nope/tickets"] {
            let e = show(other).unwrap_err();
            assert!(e.contains(&format!("start with `{SHOW} overview`")), "{e}");
            for name in names().filter(|n| *n != "overview") {
                assert!(e.contains(&format!("{SHOW} {name}\n")), "{e}");
            }
        }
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

    #[test]
    fn bootstrap_names_prefix_and_entry_point_only() {
        let b = bootstrap("ZZ");
        assert!(b.contains("`ZZ-42`") && b.contains("`zz-0042`"));
        assert!(b.contains("zz agent-hooks show-document overview"));
        // No path of any kind: nothing machine-local or store-bound.
        assert!(!b.contains('/'), "{b}");
    }
}
