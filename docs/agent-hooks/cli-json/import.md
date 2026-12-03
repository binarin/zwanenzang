# Import

`import ai-workflow` reads the frozen ai-workflow tracker at `SOURCE` (a
checkout holding `tickets/` and `docs/`, or its `tickets/` directory) and
never writes there. `--exclude` takes comma-separated entries;
`--exclude-file` a file with one entry per line, `#` starting a comment.
Both repeat and add up. An entry is a ticket id (`AIWF-0005`), which leaves
that ticket out, or a path pattern starting with `docs/`
(`docs/*-review.md`), which leaves matching supporting files uncopied;
`*` matches any characters and `?` one character, neither crossing a
`/`, and the pattern must match the whole path. `--repo-alias FROM=TO`
imports the source's repository alias `FROM` as `TO`. Every alias the imported branches and merge requests
use must be declared in `zwanenzang.toml` first. The import is written by a
new writer as the identity `import`, which `actors` need not list; the
clone's own writer numbers the imported tickets in the sync afterwards, as
`import` too. `--actor-name` and `zwanenzang.defaultActor` play no part. All
of it is written or none of it; `--dry-run` validates everything and
writes nothing. Running it again imports only tickets not imported yet.
Which events each imported ticket becomes is an importer detail, not part
of this contract.

## Import report

```json
{"dry_run": false,
 "source": {"root": "/path", "tickets": "/path/tickets", "revision": "<commit>" | null},
 "actor": "<the import writer's ULID>" | null,
 "identity": "import" | null,
 "events": 183,
 "imported": [{"source": "AIWF-0003", "file": "tickets/AIWF-0003-x.md", "id": "<ULID>" | null,
               "title": "...", "status": "todo", "tags": ["needs_human"],
               "source_status": "needs-plan" | null,
               "kept_fields": ["handoff"]}],
 "already_imported": [{"source": "AIWF-0001", "id": "<ULID>"}],
 "excluded": [{"source": "AIWF-0005", "file": "tickets/AIWF-0005-y.md"}],
 "dropped_references": [{"source": "AIWF-0003", "field": "related" | "original-ticket" | "parent",
                         "target": "AIWF-0005", "reason": "excluded" | "missing" | "self"}],
 "docs": [{"path": "docs/notes.md", "linked_from": ["AIWF-0003"], "existing": false}],
 "dropped_docs": [{"path": "docs/review.md", "linked_from": ["AIWF-0003"], "pattern": "docs/*review*"}],
 "warnings": [{"source": "AIWF-0003" | null, "code": "unknown-status", "message": "..."}],
 "sync": {<sync object>} | null}
```

- `revision` is the source's commit when `SOURCE`'s root is a git
  checkout, read with read-only git commands; otherwise `null`.
- `imported[].tags` are the tags the mapped status implies: `needs_human`
  for `revw` (from `ready-for-review`) and `wait` (from
  `needs-human-input`), otherwise empty.
- `actor`, `identity` and each `imported[].id` are `null` on a dry run and when
  nothing was written. `events` counts the lines written, or that would
  be written on a dry run.
- `already_imported`: tickets an earlier run imported, found by their
  provenance comment; they are left as they are.
- `dropped_references`: references of the imported tickets to tickets
  that are excluded, not in the source, or the ticket itself. Nothing is
  written for them.
- `docs`: supporting files linked from imported descriptions, copied to
  the same path in the tracker. `existing` means the tracker already held
  identical content.
- `dropped_docs`: linked supporting files an exclude pattern left out,
  with the first pattern that matched. The link text in the description
  stays as written; no file and no link comment is written for them.
- Warning codes: `unknown-status` (missing or not in the ai-workflow
  vocabulary; imported as `todo`), `no-title` (no `# ` heading; title
  from the file name), `no-frontmatter`, `unknown-field` (kept as text),
  `missing-doc-file` (a link into `docs/` that does not resolve to a
  file there), `skipped-file` (not a `PREFIX-NNNN-slug.md` file),
  `unknown-exclude` (an excluded id not in the source, or a pattern
  matching no file linked from an imported ticket), `excluded-but-imported`, `imported-twice`,
  `dirty-source`, `no-revision`.

