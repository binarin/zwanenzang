# Comments and documents

The CLI stores whatever text it is given and checks only one of the rules
below: it refuses a comment with a heading line. Following the rest is up
to the writer.

## Comment or document

Comments are append-only: they can be neither edited nor removed, so a
correction is a new comment. Named documents are versioned and can be
rewritten. The shape of the text decides which one it goes in, not where
an instruction says to put it: when the human asks for something "in the
comments", record it on the ticket and choose the form by these rules.

- A comment is a short delta: a decision and what it supersedes, a status
  change and why, an outcome, or a pointer.
- Material with sub-headings or tables, open questions, or anything that
  will be revised goes in a named document. Announce a new or
  substantially changed document with a one-line comment.
- Bulky material that belongs to a code repository, such as research
  notes or a handoff file, lives in that repository. Point to it with
  `zz --actor-name agent comment T "what it is" --link URL`, not with a
  bare path in the text.
- Do not restate in prose what ticket fields already hold: links to other
  tickets, status, tags.

A comment written in a role may start with a plain label line naming it,
such as `Review: ...`, `Plan: ...` or `Outcome: ...`. `zz` refuses a
comment with a line that starts with one or more `*` followed by a blank
or the end of the line (`invalid-comment`, naming that line). Use a label
line or a list for structure. Indented `*` items and `*bold*` at the
start of a line are fine.

## Document names

- `summary`: a short, self-contained statement of the ticket, for readers
  who will not read further.
- `brief`: the current handoff (below). Readers look here first for what
  is current, before treating older comments as instructions. An older
  ticket may hold it as `implementation-brief`; read that when there is
  no `brief`.
- `notes`: research, findings and evidence that support the brief.

Another name is fine when none of these fit; announce it in a comment.

## The brief

The `brief` is agent-owned and holds what a reader needs to act on the
ticket now. Comments and notes may remain as evidence, but must not be the
only place to find the current decisions. Update it before handing off
and after every consequential answer from the human. It covers:

- Goal, confirmed scope and explicit non-goals.
- Confirmed decisions and acceptance criteria, including relevant tests.
- Open decisions for the human, each with a recommendation and the
  condition that unblocks the work; say so explicitly when none remain.
- Technical choices left to the implementation rather than awaiting
  approval.
- The next action and how far work is authorized: investigation only,
  implementation, or waiting on a named decision. Cite the human
  instruction that sets this; the brief cannot grant authority by itself.
- Earlier proposals or restrictions it supersedes, and why, so that an
  obsolete "do not implement" is not left ambiguous.

Keep it concise and self-contained: link detailed research, typically in
`notes`, rather than accumulating a chronological transcript. When
blocked, record the blocker and its unblock condition, and update the
brief and the status together when it resolves.

## Writing

Org lists start with `-`, which the argument parser rejects as a comment
argument, so pass prose with `--file` or on stdin. A document write names
its base: the `version` from a `doc get` run after `sync`, since the base
check only sees what the clone has, or `none` for a new document. When the
base is not current, or another clone wrote a version at the same time,
see `zz agent-hooks show-document tickets/conflicts`.
