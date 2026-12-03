# Lint and render

## Lint report

```json
{"ok": false, "events": 123,
 "skipped": [{"log", "line", "id", "op", "code", "message", "raw"}],
 "concurrent": [{"entity", "field", "earlier", "earlier_value", "later", "later_value", "won"}],
 "lost_documents": [{"entity", "name", "event", "actor", "base", "current"}],
 "dependency_cycles": [{"ticket", "to"}],
 "proj_open_descendants": [{"ticket", "status", "unfinished"}],
 "dangling_repos": [{"event", "entity", "op", "repo"}],
 "unnamed_actors": [{"actor", "events"}],
 "unknown_identities": [{"event", "actor", "as", "op"}],
 "obsolete_config_keys": ["statuses"]}
```

- `skipped`: lines replay did not apply, with the reason `code` (see
  `zz agent-hooks show-document cli-json/errors`)
  and the line as found (a lossy rendering when the line is not valid
  UTF-8, which is skipped as `malformed`). `log` is the log file name without `.jsonl`,
  `line` is 1-based; `id` and `op` are `null` when they could not be read.
- `concurrent`: two changes by different writers to the same field (`title`,
  `status`, `kind`, `priority`, `scheduled`, `parent`) of one ticket where the later writer had not
  seen the earlier change, with different values. The later one won.
  Directed dependency add/remove disagreements on the same edge use field
  `depends_on` and values `{to: <prerequisite ULID>, present: boolean}`.
  Edits on distinct edges do not conflict; no-op writes express no intent
  against unseen changes.
- `lost_documents`: document versions written against a stale base;
  `current` is the version that was current when the lost one was replayed.
- `dependency_cycles`: every current edge participating in a dependency cycle,
  sorted by dependent (`ticket`) then prerequisite (`to`). Tombstoned endpoints
  are included. This is a current-graph diagnostic, not skipped history;
  removing edges can clear it. A nonempty array makes lint exit 1.
- `proj_open_descendants`: every live ticket tagged `PROJ` whose status is
  `done` or `cncl` while live descendants are not, with those descendants'
  ids in `unfinished`, sorted. Writes that reopen or add a child, re-parent,
  or race through sync leave this behind; the live rule does not refuse
  them; reopening the project clears it. A nonempty array makes lint exit 1.
- `dangling_repos`: `branch` and `mr` events naming a repository alias that
  `zwanenzang.toml` does not declare.
- `unnamed_actors`: writers with accepted events that resolve to no
  identity: events without `as`, by a writer with no `actor` declaration.
  `events` counts those events.
- `unknown_identities`: accepted events whose `as` the tracker does not
  accept (not in `actors`, or not in the name format when the key is
  absent). Replay keeps them.
- `obsolete_config_keys`: keys of `zwanenzang.toml` nothing reads any
  more. The only one is `statuses`, from before the statuses were fixed;
  remove it. A name it lists that is neither a fixed status nor in
  `retired_statuses` is a `config` error for every command instead.

## Render object

```json
{"render": {"dir": "/abs/out", "assets": null,
  "files": ["app.js", "data.js", "files/notes.org", "index.html", "style.css"],
  "removed": [],
  "counts": {"tickets": 3, "archived": 1, "documents": 2, "comments": 2,
             "attachments": 1}}}
```

`render` writes a static HTML site of the tracker into `DIR`, which must
lie outside the tracker clone (`inside-tracker`). It reads the tracker only.
`dir` is the canonical output directory; `assets` is the `--assets`
directory, or null for the page embedded in the executable. `files` lists
the generated files, relative to `dir`; `removed` lists files an earlier
run generated that this one deleted. `counts` covers what went into the
site: tickets (tombstoned ones never do), of them archived, current
documents, comments and attachments copied under `files/`. A file in the
way that render did not generate fails with `render-conflict` before
anything is written. The output layout and the `data.js` format are
described in the design note on the static site, not part of this contract.

