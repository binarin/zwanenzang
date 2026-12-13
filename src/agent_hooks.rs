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
    fn bootstrap_names_prefix_and_entry_point_only() {
        let b = bootstrap("ZZ");
        assert!(b.contains("`ZZ-42`") && b.contains("`zz-0042`"));
        assert!(b.contains("zz agent-hooks show-document overview"));
        // No path of any kind: nothing machine-local or store-bound.
        assert!(!b.contains('/'), "{b}");
    }
}
