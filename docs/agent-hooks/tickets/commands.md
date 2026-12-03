# Ticket commands

What the overview's command list leaves out. Writes take `--actor-name
agent` as always; the examples leave it out.

## Reading

`list` covers tickets that are neither archived nor tombstoned; `--all`
adds those. Repeated `--status` and `--kind` match any of their values,
repeated `--tag` requires all. `query` takes the same filters and ticket
references, plus `--parent T|none`, `--under T` (descendants at any
depth), `--repo ALIAS` and `--title TEXT` (a substring, ignoring case).
Without `--brief` or `--summary` it prints full tickets, as `show` does.

`zz read` returns many tickets at once with their current document text
and history, for one JSON request on stdin; see
`zz agent-hooks show-document cli-json/read`.

Status and kind names, and the repository aliases that `branch` and `mr`
take, are in the clone's `zwanenzang.toml`.

## Writing

```sh
zz title ZZ-42 "A new title"
zz kind ZZ-42 bug                # or --clear
zz priority ZZ-42 65             # Org [#A]; or --clear
zz schedule ZZ-42 2026-12-03     # or --clear
zz parent ZZ-43 ZZ-42            # or --clear
zz branch ZZ-42 REPO_ALIAS BRANCH_NAME
zz archive ZZ-42                 # unarchive, tombstone
```

An unknown status or kind is refused, and so is a status the tracker
retired (`retired-status`: old tickets may still show it, but pick a
current one). An unknown repository alias is written anyway and only
`lint` reports it.

Priority is separate from tags and title. Native Org values are numeric
0–64 or letters 65–90 (A–Z). An unset priority ranks as the tracker's
default without storing it.

`schedule T VALUE` sets the ticket's Org SCHEDULED date, which reaches
the human's Org agenda. `VALUE` is a date `2026-12-03`, optionally with a
time `10:00` or `10:00-11:30`, a repeater `+1w` and a delay `-2d`, or a
relative date `today`, `tomorrow`, `+3d`, `+2w`, `+1m`, `+1y`, optionally
with a time. Relative dates are resolved against the local date where the
command runs. The result's `message` echoes the date with its weekday;
check it. Impossible dates are refused with `invalid-timestamp`.

When a comment or document says to check back on a date ("look again
once the upstream fix is released, around 2027-01-15"), also run
`schedule` for that date, so it shows on the human's agenda. When the
prose names a date, schedule that absolute date. Nothing clears the date
by itself, not even `done`.

## Links between tickets

Record links with these commands, not in comment text. `depend T P`
records that T cannot be finished without P; use it only then. For any
other connection use `relate T U`, which has no direction. Both take
`--remove`. A dependency never vetoes a status change. Self-edges and
local cycles are refused (`dependency-cycle`); cycles formed concurrently
survive sync and `lint` reports them.

A ticket tagged `PROJ` is a project; its subtree (children, their
children and so on) is its work. While any of them is unfinished (not
`done` or `cncl`), every status change of the project is refused with
`proj-hierarchy`; once all are, it may only become `done` or `cncl`.
Reopening a finished project to an unfinished status is always allowed.
This binds every writer. Finish the subtree first, or in the same
`apply`. Tombstoned tickets do not count; archived ones count by their
status. Reopening a child or adding one under a finished project is not
refused, and `lint` reports it.

## What a write reports

Every write commits and then syncs. `"written": false` means the write
would change nothing: no event was written and no sync ran. A write whose
`sync.error` is set still succeeded, but only in this clone; see
`zz agent-hooks show-document tickets/conflicts`. Several changes, such as
a status with its tag, can go in one `zz apply` batch, written all or
none; see `zz agent-hooks show-document cli-json/apply`.
