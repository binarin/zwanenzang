# Error codes

Command errors:

| code | meaning |
|---|---|
| `not-a-tracker` | no `zwanenzang.toml` here or above |
| `already-initialized` | `init` in an existing tracker or anywhere inside one |
| `branch-exists` | `init` target branch already on the remote, or created while the init ran |
| `fetch-failed`, `push-failed` | `init` could not read the remote, or its initial push failed; the local tracker is kept and the message names the retry push command |
| `config` | `zwanenzang.toml`, the writer id in the clone's git configuration or `zwanenzang.useGitIdentity` is invalid, or `init` got a bad prefix, name or `--actor-name`; among them a retired status that is one of the fixed statuses, and a name in the obsolete `statuses` key that is neither fixed nor retired (the message names it: add it to `retired_statuses`) |
| `git-identity-missing` | `zwanenzang.useGitIdentity` is on but git has no identity: set `user.name` and `user.email`, or turn the switch off; nothing was written, and `init` left nothing behind |
| `actor-required` | a write that changes something names no identity: no `--actor-name` and no `zwanenzang.defaultActor` in the clone; nothing was written |
| `unknown-actor` | `--actor-name` or `zwanenzang.defaultActor` names an identity the tracker does not accept; nothing was written |
| `actors-not-configured` | `zwanenzang.toml` has no `actors` list, so no identity but `import` is accepted; add one, such as `actors = ["alice", "agent"]`, and commit it; nothing was written |
| `unknown-ticket`, `ambiguous-ticket` | a ticket reference did not resolve to one ticket |
| `unknown-document` | `doc get` of a document the ticket does not have |
| `missing-blob` | a blob to read is missing |
| `invalid-argument` | an argument is malformed, such as `--base` |
| `invalid-source` | an import source file cannot be read as a ticket: frontmatter outside the supported subset, a field of the wrong shape, a duplicate id |
| `undeclared-repo` | an import would use repository aliases that `zwanenzang.toml` does not declare |
| `doc-conflict` | an import would overwrite a file in `docs/` that has different content |
| `not-a-repository` | a write in a tracker that is not the top of a git work tree |
| `inside-repository` | `init` in a directory inside another git work tree |
| `inside-tracker` | `render` into a directory inside the tracker clone |
| `render-conflict` | `render` would overwrite a file, or write through a symlink, that it did not generate |
| `git` | a git command failed unexpectedly |
| `io` | a file could not be read or written |

Rejections: returned as the error code when a write is refused, and as
`skipped[].code` in lint when replay skips an event.

| code | meaning |
|---|---|
| `malformed` | the line is not a valid event envelope (replay only) |
| `invalid-data` | the operation's data does not parse or is out of range |
| `unknown-op` | an operation this build does not know (replay only) |
| `actor-mismatch` | the event's writer (`actor`) is not the log it was found in (replay only) |
| `duplicate-id` | different lines share one id (replay only) |
| `id-not-after-parent` | the id does not sort after the event's parent |
| `id-out-of-range` | the id's time is more than 1000 years after the newest id before it; such a line also does not count as seen |
| `unknown-entity` | the ticket does not exist |
| `entity-exists`, `create-id-mismatch` | a `create` that does not create a new entity named by its own id |
| `wrong-entity` | a ticket operation on the tracker root, or `actor`/`config` on a ticket |
| `tombstoned` | the ticket is tombstoned |
| `invalid-title`, `invalid-tag`, `invalid-name`, `invalid-comment` | a value has the wrong format; for `invalid-comment` this includes a heading line in a new comment (write only; replay accepts it) |
| `status-not-in-vocabulary`, `kind-not-in-vocabulary` | not in the tracker's vocabulary |
| `retired-status` | `create`, `status` or an `apply` change names a status in `retired_statuses`, even the ticket's current one (write only; replay accepts it) |
| `invalid-priority` | outside the configured live range or not a native Org priority value |
| `invalid-timestamp` | a `scheduled` value outside the timestamp form, or an impossible date or time (write only; replay keeps any string) |
| `unknown-target`, `target-tombstoned` | a parent, relation or dependency target is missing or tombstoned |
| `parent-cycle`, `self-relation` | the parent chain would loop, or a ticket relates to itself |
| `dependency-cycle` | a dependency self-edge (write/replay), or an added edge would close a cycle (write only) |
| `proj-hierarchy` | `create`, `status` or `apply` would change the status of a ticket tagged `PROJ` while a live descendant is unfinished, or to anything but `done` or `cncl` once none is; reopening from `done` or `cncl` to an unfinished status is always accepted; judged on the state after the whole write (write only) |
| `stale-doc-base` | `doc set` with a base that is not the current version (write only) |
| `missing-blob` | a `doc` or `comment` names a blob that does not exist |
| `number-not-unique`, `number-not-greater`, `already-numbered` | number assignment rules |

