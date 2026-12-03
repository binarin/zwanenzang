# Using a zwanenzang tracker

How an agent uses a project's zwanenzang tracker; the project's own
instructions take precedence. `zz` and `zwanenzang` are the same command.
This text and the ticket's brief are enough for most tasks: an agent
delegating ticket work passes both to its workers, which then do not read
the other documents or `--help`.

## Rules

- `zz --actor-name agent sync --brief` before reading: reads do not
  fetch, and the sync may publish ticket numbers, a write.
- Every write is `zz --actor-name agent ...`, never another name; the
  examples below leave it out.
- The tracker is the enclosing one, or the code repository's configured
  one. From elsewhere pass `-C TRACKER_DIR` or `--tracker-url URL`
  instead of changing directory.
- A ticket is `ZZ-42` (case and leading zeros do not matter) or a unique
  id prefix of 4+ characters. A new ticket gets its number when a sync
  publishes it; until then, and whenever `sync.error` is set, cite its
  `display`, the short id.
- Output is one line of JSON. A refusal is `{"error":{"code","message"}}`
  with exit 1, and nothing was written; a usage error goes to stderr with
  exit 2.

## Commands

```sh
zz list --brief [--status S]... [--tag X]... [--kind K]... [--all]
zz query --brief [--parent T|none] [--under T] [--title TEXT] [--repo R]
zz show --brief ZZ-42 [--comments N|all]
zz doc get --brief ZZ-42 brief   # or --text: the Org text alone
zz create "Title" [--status S] [--kind K] [--parent T] [--tag X]...
zz status ZZ-42 agnt
zz tag ZZ-42 needs_human [--remove]
zz mr ZZ-42 REPO_ALIAS URL
zz relate ZZ-42 ZZ-7 [--remove]
zz depend ZZ-42 ZZ-7 [--remove]  # ZZ-42 needs ZZ-7 done first
zz comment ZZ-42 --file note.org [--link URL]
zz doc set ZZ-42 brief --base VERSION|none --file brief.org
```

`list --brief` and `query --brief` print `{"tickets":[{display,status,
kind,priority,tags,title,parent?}]}`. `show --brief` adds, when set,
`scheduled`, `children`, `related`, `depends_on`, `blocks`, `branches`,
`mrs`, `documents` (`{name:version}`) and `comments`
(`{count,last:[{identity,ts,text,link?}]}`). `doc get --brief` prints
`{display,version,text}`, a write `{written,event,events,ticket,sync}`.

## Statuses

`todo` not started; `next` the human is on it, alone or investigating it
with an agent, or it can be started now; `wait` waiting, on the human
when tagged `needs_human`; `agnt` an agent is implementing it; `revw`
ready for review, always with `needs_human`; `done` only after the merge
request merged or on the human's word; `cncl` cancelled. Never add or
remove `ready_for_agent`.

## Prose

All prose is Org. The `description` document is the human's. A comment
is a short delta (a decision, outcome or pointer; about ten lines, no
headings). Anything longer or to be revised goes in a named document:
`brief` for the current handoff, `notes` for evidence, `summary`. Pass
prose with `--file`. `doc set` names as its base the `version` that
`doc get` printed.

## More

Run `zz agent-hooks show-document NAME` for:

| Task | NAME |
|---|---|
| Advance a ticket, change status, work autonomously | `tickets/statuses` |
| Write a brief; comment or document | `tickets/prose` |
| Relations, projects, priority, schedule, write results | `tickets/commands` |
| `stale-doc-base`, lost version, `sync.error` | `tickets/conflicts` |
| No `zz`; set up or create a tracker; failed provisioning | `selection` |
| Every field and error code, `apply`, `read` | `cli-json` |
