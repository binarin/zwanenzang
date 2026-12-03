# Writes and events

## Mutation object

Every command that changes one ticket prints this, with or without
`--brief`:

```json
{"written": true,
 "event": {<the event the command asked for>},
 "events": [{<every line written, in order>}],
 "ticket": {<ticket object after the write>},
 "sync": {<sync object>} | null}
```

- A write that would not change derived state (the same status again, an
  existing tag, `--remove` of a tag the ticket does not have, a document
  version with the text it already has) is not written: `written` is
  `false`, `event` is `null` and `events` is empty.
- The first write by a clone's writer also writes an `actor` event before
  the requested one, declaring the write's identity as the writer's
  display name, so `events` may be longer than one. Every event carries
  the write's `as`.
- For `create`, `event` is the `create` event and `events` also holds the
  `parent` and `tag` events from `--parent` and `--tag`.
- A command writes all of its events or none: if one is refused, nothing is
  written and the error is returned.
- `schedule` adds `message`, the resolved value in words (see
  `schedule` in `zz agent-hooks show-document cli-json/commands`); it is
  there for no-op writes too.
- `sync` is the sync object for the sync after the write, or `null` when
  nothing was written. `ticket` is the state after it, so a ticket can
  already carry its number. The `number` events are in `sync.numbered`,
  not in `events`.

## Event

Each event is one envelope:

```json
{"id": "...", "actor": "...", "as": "agent", "parent": "..." | null, "ts": "2026-11-07T12:34:56Z",
 "entity": "...", "op": "status", "data": {"to": "agnt"}}
```

`actor` is the writer and `as` the identity (see Identities in
`zz agent-hooks show-document cli-json/invocation`). `as` is left
out of events written before identities, and is ignored by builds that
predate it.

Operation data:

| op | data |
|---|---|
| `create` | `{title, status, kind?}` |
| `number` | `{number}` |
| `title`, `status` | `{to}` |
| `kind` | `{to: name \| null}` |
| `priority` | `{to: integer \| null}`; native Org value |
| `scheduled` | `{to: string \| null}`; normalised Org timestamp body |
| `parent` | `{to: ticket id \| null}` |
| `relate`, `unrelate` | `{to: ticket id}` |
| `depend`, `undepend` | `{to: ticket id}`; the prerequisite |
| `branch` | `{repo, name}` |
| `mr` | `{repo, url}` |
| `tag`, `untag` | `{tag}` |
| `archive`, `unarchive`, `tombstone` | `{}` |
| `comment` | `{text}` or `{blob}`, plus optional `{link}` |
| `doc` | `{name, blob, base: version id \| null}` |
| `actor` | `{name}` (the writer's display name) |
| `config` | `{add_statuses?, add_kinds?}` |

