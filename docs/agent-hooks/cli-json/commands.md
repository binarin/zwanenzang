# Commands

What the commands in the table of `zz agent-hooks show-document cli-json`
do beyond printing their output object.

`comment` reads its text from the argument, from `--file`, or from stdin.
Text up to 2048 bytes is stored inline; longer text goes to a blob. Text that
is empty or only whitespace is refused with `invalid-comment` whichever way it
would be stored. So is text with a line Org reads as a heading: one or more
`*` at the start of the line followed by a blank or the end of the line. The
message names the first such line. Indented `*` and `*bold*` at the start of
a line are not headings. The rule holds for `comment`, `apply` and `import`,
on live writes only: replay and `lint` accept older comments with headings.
Documents may hold headings. `doc set` reads the new text from `--file` or
stdin.

`doc get --text` prints the current version's text as it is, with no JSON
around it and nothing added, even with `--brief`. A refused `doc get
--text` still prints the JSON error on stdout and exits 1.

`show --comments N` keeps only the latest `N` comments in the output, and
`--comments all` every one. Without the flag `show` prints all comments,
and `show --brief` the latest one.

`schedule` sets or clears the ticket's Org SCHEDULED date. `VALUE` is one
argument or several, joined by blanks, so `schedule ZZ-42 2026-12-03 10:00
+1w` needs no quotes; values starting with `-` are taken as they are. It is
one of:

- An absolute date: `YYYY-MM-DD`, then optionally a time `HH:MM` (`H:MM`
  too) or a time range `HH:MM-HH:MM`, a repeater (`+`, `++` or `.+`, a
  count and a unit of `h d w m y`, optionally `/` and a second count and
  unit) and a delay (`-` or `--`, a count and a unit). A pasted Org
  timestamp such as `<2026-12-03 Thu 10:00>` is accepted: the brackets
  and the weekday, in any language, are dropped. The weekday is every
  word after the date before the first one starting with a digit, `+`,
  `-` or `.` (so `T5` or `Aso Tof` too), and is not checked against the
  date. Any white space separates words. A word holding `+`, `-` or a
  time, such as `Thu+1w`, is refused, not dropped.
- A relative date: `today` or `.`, `tomorrow`, or `+N` with a unit `d`,
  `w`, `m` or `y`, optionally followed by a time or time range, but no
  repeater or delay. It is relative only as the first token: `+1w` after
  a date is a repeater. It is resolved when the command runs, against
  the local date where the CLI runs (its `TZ`), and only the absolute
  date is stored. Months and years count calendar months, clamped to the
  month's end: `+1m` from 01-31 is 02-28 (02-29 in a leap year).

The stored value is normalised: `YYYY-MM-DD[ HH:MM[-HH:MM]][ REPEATER][
DELAY]`, no brackets and no weekday, two-digit hours, the repeater before
the delay. An inactive `[...]` timestamp, a range `<a>--<b>`, a diary sexp,
an impossible date or time (`2026-02-30`, `25:00`) or anything else is
refused with `invalid-timestamp`. The mutation object's `message` echoes
the result in words, such as `"ZZ-42 scheduled 2026-12-03 Thu 10:00"`
(English weekday) or `"ZZ-42 not scheduled"`. The date is tracking data:
nothing reminds, sorts or filters by it, and `done` or `cncl` does not
clear it.

`archive` and `unarchive` change only the `archived` flag, never `status`.
Archiving an archived ticket or unarchiving one that is not archived writes
nothing and reports `"written": false`. Both are refused on a tombstoned
ticket with `tombstoned`.

`depend T P` records that T depends on P (all prerequisites, not any-of).
It never changes or restricts status. Self-edges and added edges closing a
cycle are refused with `dependency-cycle`; targets must exist and new edges
require a live target. Existing edges survive archive/tombstone and can still
be removed with `--remove`. An existing addition or absent removal is a
no-op. Concurrent valid edges may form a cycle after sync; replay keeps them
and lint reports the cycle rather than silently dropping an edge.

`list` shows tickets that are neither archived nor tombstoned unless `--all`
is given. Repeated `--status` and `--kind` match any of the values; repeated
`--tag` requires all of them. Tickets are ordered by id, which is creation
order.

`query` returns full ticket objects, as `show` does, for every ticket that
matches all of the filters given; `--summary` returns summaries instead,
and `--brief` brief summaries, also with `--summary`.
Ticket arguments limit the result to those tickets and, unlike the other
filters, include them even when archived or tombstoned; otherwise those are
left out unless `--all` is given. `--status`, `--kind` and `--repo` match any
of their values and `--tag` requires all, as in `list`. `--parent T` keeps
direct children of `T`, `--parent none` tickets without a parent, `--under
T` descendants of `T` at any depth (not `T` itself). `--repo` matches a
branch or merge request in that repository alias, and `--title` a substring
of the title, ignoring case. Tickets are ordered by id. An unknown or
ambiguous ticket reference anywhere fails the whole query.

`query` reads derived state only. `read` supplies events after per-ticket
cursors and document text for a whole scope in one call.

Read-only commands (`show`, `list`, `query`, `read`, `doc get`, `lint`) take no lock,
write nothing, do not fetch and do not need git.

Every command that writes events commits them, as one commit holding only
the files it wrote, and then syncs: fetch the branch's upstream, rebase,
give every unnumbered live ticket the next number, push. A clone whose
branch has no upstream is the whole tracker and numbers new tickets at
once. When the remote cannot be reached, the rebase conflicts or the push
fails, the command still succeeds with its events committed locally, and
its `sync` object says what went wrong; the next write or `sync` pushes
them. `sync` runs the same steps without a write and exits 1 when they
fail. Edits to `docs/` and `zwanenzang.toml` are never committed by the
tool.

