//! What `--version` prints after the program name: the change number and
//! time from the repository's `version.nix`, which the package's wrapper
//! sets at run time as `ZWANENZANG_CHANGE_NUMBER` and
//! `ZWANENZANG_CHANGE_TIMESTAMP`. They are not compiled in, so a bump alone
//! does not rebuild the executable.

use std::sync::LazyLock;

static VERSION: LazyLock<String> = LazyLock::new(|| {
    let var = |name| std::env::var(name).ok().filter(|v: &String| !v.is_empty());
    describe(
        var("ZWANENZANG_CHANGE_NUMBER").as_deref(),
        var("ZWANENZANG_CHANGE_TIMESTAMP").as_deref(),
    )
});

/// `change 12 (2026-12-12T10:31:52Z)`, or `(unknown)` without the
/// wrapper's values (a cargo build run directly).
pub fn text() -> &'static str {
    VERSION.as_str()
}

fn describe(number: Option<&str>, timestamp: Option<&str>) -> String {
    match (number, timestamp) {
        (Some(number), Some(timestamp)) => format!("change {number} ({timestamp})"),
        (Some(number), None) => format!("change {number}"),
        (None, _) => "(unknown)".to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::describe;

    #[test]
    fn describe_names_the_change_number_and_time() {
        assert_eq!(
            describe(Some("12"), Some("2026-12-12T10:31:52Z")),
            "change 12 (2026-12-12T10:31:52Z)"
        );
        assert_eq!(describe(Some("12"), None), "change 12");
        assert_eq!(describe(None, Some("2026-12-12T10:31:52Z")), "(unknown)");
        assert_eq!(describe(None, None), "(unknown)");
    }
}
