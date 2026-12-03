# Init and agent hooks

## Init object

`init DIRECTORY --remote LOCATOR --prefix P [--name N] [--use-git-identity]`
creates a tracker in
`DIRECTORY`, which must be nonexistent or empty and outside every tracker and
other work tree. The remote must already exist; no repository is provisioned.
The tracker starts independent history on a new branch:

- A `?ref=BRANCH` selector names the branch. Without one, the branch is the
  remote's advertised default, which an existing tracker already occupies:
  an unqualified `init` is for an empty remote, where the branch is git's
  configured `init.defaultBranch`, defaulting to `master`.
- An existing target branch is `branch-exists`, including one created while
  the init ran: the push that publishes the tracker is a create-only,
  non-force push, and nothing is ever overwritten.
- The initial commit holds the configuration, `.gitattributes` and a
  human-editable `AGENTS.md` with the bundled bootstrap paragraph (see
  `agent-hooks init`). The origin and the branch's upstream are configured,
  so later `sync`s publish normally.
- Success is reported only after the initial push succeeded. On failure the
  local checkout and its commit are kept (never rolled back) and the error
  `push-failed` names the exact retry push command.
- `--use-git-identity` sets `zwanenzang.useGitIdentity` (see Commit
  identity in `zz agent-hooks show-document cli-json/invocation`) in the
  new clone's local git configuration before its first commit, so even that commit is git's own user's. Whenever the switch is
  on for the init, by the flag or by configuration outside the clone, a
  git without an identity is `git-identity-missing` before the destination
  is created. Configuration that only the new clone sees (an `includeIf
  gitdir:`) is checked in it before anything is written there; that
  refusal removes the repository and directories the init created, so the
  same `init` can be retried.

```json
{"tracker": {"root": "/path", "id": "<root ULID>", "name": "...", "prefix": "ZZ",
             "statuses": ["todo", "..."], "retired_statuses": [],
             "kinds": ["task", "..."]},
 "remote": {"url": "https://forge.example/owner/repo.git", "branch": "tickets"},
 "actor": "<this clone's writer ULID>",
 "identity": "<the --actor-name given>" | null,
 "sync": {<sync object>}}
```

`remote.url` is the locator's URL half and `remote.branch` the branch
published. `identity` is the `--actor-name` given, which the new
configuration's `actors` list starts with; it must be in the vocabulary
name format (`config` otherwise). `init` writes no events and does not set
`zwanenzang.defaultActor`. `--name` defaults to the destination directory's name. The remote's
default-branch settings are never touched, and connected project repositories
are neither discovered nor configured.

## Agent hooks

Instructions for agents ship with the executable, so a project using a
tracker does not copy them. Both commands print plain text on stdout and exit
0. On failure they print a message on stderr, nothing on stdout, and exit 1.

`agent-hooks init` prints a short bootstrap paragraph to paste into a
project's agent instructions (such as `AGENTS.md`). It names the selected
tracker's ticket prefix and tells an agent to run `zz agent-hooks
show-document overview` before working with tickets. The tracker is selected
as for any other command, which may provision a URL-selected clone; nothing
else is written. It contains no local paths. Without a usable tracker
configuration it fails and prints no bootstrap.

`agent-hooks show-document NAME` prints one bundled document. It needs no
tracker, git or network, ignores `-C` and `--tracker-url`, and reads and
writes nothing on disk. Documents are named by topic, with `/` between
levels: `overview` is the entry point, a topic such as `tickets` is the
landing document of its subtopics, and `cli-json/sync` is one of those.
Each landing document lists its immediate subtopics, each as the command
that prints it. An unknown name fails and lists the topics
under its nearest known parent, or the top-level topics. Names are not
paths; nothing outside the bundle can be read. The text is that of the
executable being run; documents carry no version marker.

