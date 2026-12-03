# CLI JSON contract

What a client (the Emacs client, an agent, a script) can rely on when it
runs `zwanenzang`. Every write is committed to the tracker's git repository
and synced with its upstream. Clients can read or apply a whole scope in one
JSON request. The format grows by adding fields; a client must ignore fields
it does not know. This document covers output, ticket references and the
command list; the sections listed at its end cover the rest.

## Output and exit status

- Success: exactly one JSON value on stdout, exit status 0. It is printed
  on one line, but its layout (white space, key order) is not part of the
  contract.
- Failure: `{"error": {"code": "...", "message": "..."}}` on stdout, exit
  status 1. `code` is stable and machine-readable; `message` is for humans.
- Usage errors (unknown command, missing argument) are reported by the
  argument parser on stderr with exit status 2, not as JSON. A ticket
  number given where a subcommand belongs, as in `zz doc ZZ-42 brief`,
  gets a tip naming the command in its order: `zz doc get ZZ-42 brief`.
- `lint` prints its report and exits 1 when it found any issue.
- `sync` prints its sync object and exits 1 when `sync.error` is set; there
  is no top-level `error` then.

Nothing is printed on stderr on success, apart from warnings: a write
that changes a ticket's status or tags and leaves it in `revw` without the
tag `needs_human` still succeeds, and prints one line per such ticket,
after the write and its sync, such as the line below. The pairing is
checked again after the sync, so no line is printed for a ticket that is
paired by then (another clone published the tag) or tombstoned.

```
warning: ZZ-42: status revw without tag needs_human; fix: `zz tag ZZ-42 needs_human` (more: `zz agent-hooks show-document tickets/statuses`)
```

The JSON output does not carry warnings, and a dry run prints none.

The global flag `--brief` asks for fewer fields, sized for an agent's
context. `list`, `query`, `show`, `doc get` and `sync` honour it; other
commands accept and ignore it. Without it every field is printed. The
brief forms are described with the full objects.

Two commands print plain text instead of JSON on success: `doc get
--text`, the document's text alone, and `agent-hooks`
(`zz agent-hooks show-document cli-json/init`).

## Ticket references

Wherever a command takes a ticket it accepts:

- a full ULID,
- any unique prefix of at least 4 characters, case-insensitive,
- a number such as `ZZ-42`, once the ticket has one; letter case and
  leading zeros do not matter, so `zz-0042` is the same ticket.

An unknown reference fails with `unknown-ticket`, an ambiguous prefix with
`ambiguous-ticket`. When the unknown reference is followed by a ticket
number on the command line, as in `zz doc get brief ZZ-42`, the message
names the command with the number in its place: `zz doc get ZZ-42 brief`.
Tombstoned tickets still resolve, so `show` works on
them; any change to them fails with `tombstoned`.

## Commands

| Command | Writes | Output |
|---|---|---|
| `init DIRECTORY --remote LOCATOR --prefix P [--name N] [--use-git-identity]` | config (with `actors`), `.gitattributes`, `AGENTS.md`, writer id, `zwanenzang.useGitIdentity` with the flag; a git repository on the published branch; first commit; origin and upstream; initial push | init object |
| `create TITLE [--status S] [--kind K] [--parent T] [--tag X]...` | `create`, then `parent`, `tag` | mutation object |
| `status T STATUS` | `status` | mutation object |
| `title T TITLE` | `title` | mutation object |
| `kind T KIND` / `kind T --clear` | `kind` | mutation object |
| `priority T VALUE` / `priority T --clear` | `priority` | mutation object |
| `schedule T VALUE...` / `schedule T --clear` | `scheduled` | mutation object with `message` |
| `parent T P` / `parent T --clear` | `parent` | mutation object |
| `relate T OTHER [--remove]` | `relate` / `unrelate` | mutation object |
| `depend T PREREQUISITE [--remove]` | `depend` / `undepend` | mutation object |
| `tag T TAG [--remove]` | `tag` / `untag` | mutation object |
| `branch T REPO NAME` | `branch` | mutation object |
| `mr T REPO URL` | `mr` | mutation object |
| `archive T` | `archive` | mutation object |
| `unarchive T` | `unarchive` | mutation object |
| `tombstone T` | `tombstone` | mutation object |
| `comment T [TEXT] [--file PATH] [--link L]` | `comment` | mutation object |
| `doc set T NAME --base ID\|none [--file PATH]` | `doc` | mutation object |
| `doc get T NAME [--text]` | nothing | document object, or its text |
| `show T [--comments N\|all]` | nothing | ticket object |
| `list [--status S]... [--tag X]... [--kind K]... [--all]` | nothing | `{"tickets": [summary, ...]}` |
| `query [T]... [--status S]... [--tag X]... [--kind K]... [--parent T\|none] [--under T] [--repo R]... [--title TEXT] [--all] [--summary]` | nothing | `{"tickets": [ticket, ...]}` |
| `sync` | `number`, commits | `{"sync": sync object}` |
| `read` | nothing; request from stdin | scope read object |
| `apply` | list of changes from stdin, one mutation commit and one sync | batch apply object |
| `lint` | nothing | lint report |
| `render DIR [--assets SRC]` | nothing in the tracker; the site in `DIR` | render object |
| `agent-hooks init` | nothing | bootstrap text (not JSON) |
| `agent-hooks show-document NAME` | nothing | document text (not JSON) |
| `import ai-workflow SOURCE [--exclude ENTRIES]... [--exclude-file PATH]... [--repo-alias FROM=TO]... [--dry-run]` | `actor`, then per ticket `create`, `doc`, `comment`, `branch`, `mr`, then `relate`, `parent`; copies linked files into `docs/` | import report |


## Sections

- `zz agent-hooks show-document cli-json/invocation`: tracker selection,
  locators, URL-selected storage, identities and commit identity.
- `zz agent-hooks show-document cli-json/commands`: what each command does
  beyond its output.
- `zz agent-hooks show-document cli-json/tickets`: ticket object, summary
  and document object, with their brief forms.
- `zz agent-hooks show-document cli-json/writes`: mutation object and
  event envelope.
- `zz agent-hooks show-document cli-json/sync`: sync object.
- `zz agent-hooks show-document cli-json/apply`: batch apply.
- `zz agent-hooks show-document cli-json/read`: scope read.
- `zz agent-hooks show-document cli-json/init`: init object and agent
  hooks.
- `zz agent-hooks show-document cli-json/import`: `import ai-workflow` and
  its report.
- `zz agent-hooks show-document cli-json/lint`: lint report and render
  object.
- `zz agent-hooks show-document cli-json/errors`: error codes.
