# Tickets and documents

## Ticket object

`show` returns, and every mutation object embeds:

```json
{"id": "<ULID>", "short_id": "01JC3V5N0T", "number": 42 | null,
 "display": "ZZ-42" | "<short_id>",
 "title": "...", "status": "agnt", "kind": "bug" | null,
 "priority": 65 | null,
 "scheduled": "2026-12-03 10:00 +1w" | null,
 "parent": "<ULID>" | null, "children": ["<ULID>", ...], "related": ["<ULID>", ...],
 "tags": ["..."], "branches": [{"repo": "app", "name": "..."}],
 "mrs": [{"repo": "app", "url": "..."}],
 "archived": false, "tombstoned": false,
 "created": {"id": "<ULID>", "actor": "<ULID>", "identity": "agent" | null, "ts": "..."},
 "last_event": "<ULID>",
 "activity": {"id": "<ULID>", "actor": "<ULID>", "identity": "agent" | null, "ts": "..."},
 "tag_since": {"example": {"id": "<ULID>", "actor": "<ULID>", "identity": "agent" | null, "ts": "..."}},
 "documents": {"description": {"current": "<version id>" | null, "blob": "<sha256>" | null,
                               "versions": [{"id", "actor", "identity", "ts", "blob", "base", "lost"}]}},
 "comments": [{"id", "actor", "identity", "ts", "text", "blob", "link"}]}
```

- `short_id` is the shortest unique prefix of the id among all entities, at
  least 10 characters. `display` is the number when there is one.
- `actor` is the writer's id; `identity` is the identity resolved as
  described under Identities in
  `zz agent-hooks show-document cli-json/invocation`.
- `priority` is an explicit native Org value: 0–64 means numeric cookies,
  65–90 means A–Z. Null means no cookie, not an explicit default. Effective
  priority uses `[priority].default` in `zwanenzang.toml`; `highest`, `lowest`
  and `default` are configurable integers with `0 <= highest <= default <=
  lowest <= 90`, defaulting to 65/67/66. Live priority writes outside that
  range return `invalid-priority`. Replay accepts any native value 0–90,
  so changing settings does not invalidate old events. `read.tracker.priority`
  exposes the three settings. Clearing priority never materializes a default.
- `scheduled` is the Org SCHEDULED date in its normalised form (see
  `schedule` in `zz agent-hooks show-document cli-json/commands`),
  floating local time, or null. Replay keeps any
  string a log holds, so a reader should expect a value outside that
  form from a newer build.
- `children` and `related` leave out tombstoned tickets. `parent` is the
  field's value even if that ticket is tombstoned.
- `last_event` is the id of the latest accepted event whose entity is this
  ticket. Changes made from the other side (a relation, a child's parent)
  do not move it.
- `activity` references the same event as `last_event`, including its original
  wall-clock `ts`. It includes accepted replay no-ops and lost document versions,
  not rejected events. Live no-ops write nothing. It is not a sync/freshness time;
  timestamps may be skewed and must not be inferred from ULID bits or Git dates.
- `tag_since` maps each currently present tag to the accepted event that began
  its current uninterrupted membership interval. Duplicate additions do not
  reset it; removal clears it; readdition starts a new interval. Ordinary
  activity does not reset it. Both fields are derived by full replay, including
  late-arriving older events; they are not writable metadata.
- `documents.*.versions` is the full history in replay order. `lost: true`
  marks a version written against a stale base; it never became current.
- `comments.*.text` is always the comment's text, read from its blob when it
  has one; `blob` is `null` for inline comments. `comments` holds every
  comment, oldest first, or the latest `N` with `show --comments N`.

## Summary

A summary (in `list`, and in `query --summary`) has the fields `id`, `short_id`, `number`, `display`,
`title`, `status`, `kind`, `priority`, `scheduled`, `parent`, `tags`, `depends_on`, `blocks`, `archived`,
`tombstoned`, `last_event`, `activity` and `tag_since`. Full ticket objects include these fields too.
`depends_on` contains prerequisite ULIDs; `blocks` contains dependent ULIDs,
computed from forward edges. Both arrays are sorted, include archived and
tombstoned endpoints, and contain no cross-tracker identities.

## Brief forms

With `--brief`, `list` and `query` (with or without `--summary`) print
`{"tickets": [brief summary, ...]}`, and `show` a brief ticket. Tickets
are named by their `display`, or by their full id when the clone does not
know them.

```json
{"display": "ZZ-42", "status": "agnt", "kind": "bug" | null,
 "priority": 65 | null, "tags": ["..."], "title": "...",
 "parent": "ZZ-7"}
```

A brief summary has `parent` only when the ticket has one. A brief ticket
has the brief summary's fields and, each only when set or non-empty:

```json
{"scheduled": "2026-12-03 10:00 +1w",
 "children": ["ZZ-43"], "related": ["ZZ-9"],
 "depends_on": ["ZZ-8"], "blocks": ["ZZ-44"],
 "branches": [{"repo": "app", "name": "..."}],
 "mrs": [{"repo": "app", "url": "..."}],
 "documents": {"brief": "<current version id>"},
 "comments": {"count": 3,
              "last": [{"identity": "agent" | null, "ts": "...",
                        "text": "...", "link": "..."}]}}
```

Relations hold the same tickets as the full object's, as names. `count`
counts every comment; `last` holds the latest one, oldest first, or the
latest `N` or all with `--comments`, each with its whole text and with
`link` only when it has one. Events, activity and document histories are
left out.

## Document object

```json
{"ticket": "<ULID>", "display": "...", "name": "description",
 "version": "<version id>", "blob": "<sha256>", "actor": "<ULID>",
 "identity": "agent" | null, "ts": "...",
 "text": "..."}
```

To change a document, pass the `version` you read as `--base` to `doc set`.
A first version uses `--base none`. If this clone knows of a version written
since, the write fails with `stale-doc-base`: read again, merge, and write
against the new version. A concurrent version the clone has not fetched yet
is not refused; once both are known, the one with the lower id stays current
and the other is marked `lost` in `versions`.

`doc get --brief` prints `{"display": "ZZ-42", "version": "<version id>",
"text": "..."}`, and `doc get --text` the text alone.

