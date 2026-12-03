# Concurrent changes

Clones write independently and meet on sync. Nothing is merged by hand:
the event log keeps every write, and replay decides what is current. Most
concurrent changes need no action; the three cases below do. Never reset,
reclone or edit the clone's git state to get past one of them: that loses
unpublished events.

## Refused document write: stale-doc-base

`doc set` failed with code `stale-doc-base`: the `--base` given is not the
document's current version in this clone. Nothing was written.

1. `zz --actor-name agent sync --brief`, so the clone has everything
   published.
2. `zz doc get --brief TICKET NAME` and read the new text.
3. Merge your change into it, keeping what the other writer added.
4. `zz --actor-name agent doc set TICKET NAME --base VERSION --file FILE`,
   with the `version` just read.

Do not retry with the old base or overwrite the newer text unread.

## Lost document version

The base check only sees what the clone has. A write that raced a version
from another clone exits 0 all the same, and when the two meet, the one
with the lower id stays current and the other is marked `lost: true`.

After `doc set`, compare `event.id` with `ticket.documents.NAME.current`
in the output. If they differ, treat it as a stale base, as above.

This can still happen after a successful write, when another clone's
earlier offline version arrives in a later sync. `zz lint` lists these
under `lost_documents`, with the lost version's `event` and the `current`
version it lost to. If the lost version was yours, merge your change into
the current text in the same way.

## Write not published

A write exited 0 but its `sync.error` is set: the remote could not be
reached, the rebase conflicted or the push failed. The events are
committed in this clone only, and a new ticket has no number yet: cite
its `display`.

Run `zz --actor-name agent sync --brief` once the cause is fixed:
publishing numbers is a write, so it needs the name like any other. It
exits 1 while the problem persists, with `sync.error` saying why. The
next write that changes something also retries.
