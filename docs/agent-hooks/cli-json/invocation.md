# Invocation and identities

```
zwanenzang [-C DIR | --tracker DIR | --tracker-url URL] [--actor-name NAME] [--brief] <command> ...
```

The Nix package also installs `zz` as a short name for the same wrapped
executable. It accepts the same arguments and stdin, returns the same JSON
and exit statuses, and retains the git PATH fallback. `zwanenzang` remains
the default command for `nix run` and the binary built/installed by Cargo.

A tracker is named by a **locator**: an origin URL with an optional
`?ref=BRANCH` selector naming the branch the tracker lives on, such as
`ssh://git@forge/owner/repo.git?ref=tickets`. The selector is a plain
branch name; tags and commit revisions are not accepted, and a locator
with any other query is `invalid-argument`. Without a selector the
remote's advertised default branch is used. The same locator spelling is
accepted by `init --remote`, `--tracker-url` and the project-local
`zwanenzang.trackerUrl` setting.

- `-C DIR`: start the tracker search in `DIR` instead of the current
  directory. The tracker is the nearest directory, upward, that holds
  `zwanenzang.toml`. `init` takes no search direction: it ignores `-C` and
  creates the tracker in its `DIRECTORY` argument, which must not be in or
  below an existing tracker, nor inside another git work tree.
- `--tracker-url URL`: provision/reuse a durable clone keyed by the exact
  locator, selector included. Mutually exclusive with `-C` / `--tracker`.
  Not valid for `init`, which names its remote with `--remote`.
- With neither selector, use the enclosing tracker, if any; otherwise use
  exactly one `zwanenzang.trackerUrl` value from the enclosing code repository's
  **local** git configuration. No global config or project file is consulted.
  Missing configuration is `not-a-tracker`; multiple values are
  `invalid-argument`. Explicit `-C` never falls back to URL selection.
- `--actor-name NAME`: the identity this write is made as, recorded as `as`
  on every event the command writes, including the `number` events its
  sync publishes. Without it, the clone's `zwanenzang.defaultActor` local
  git configuration is used. A write that changes something with neither
  is refused with `actor-required`; a name the tracker does not accept is
  refused with `unknown-actor`, even on a dry run, and any name but
  `import` on a tracker whose configuration has no `actors` list with
  `actors-not-configured`. Read-only commands, dry runs without the flag
  and a `sync` with nothing to number need none.

The `git` binary must be on `PATH` (the nix package falls back to its own).
The clone's writer id is `zwanenzang.actor` in its local git configuration;
`zwanenzang.defaultActor` there, set by hand, is its default identity.

## URL-selected storage

The clone lives at
`${XDG_DATA_HOME:-$HOME/.local/share}/zwanenzang/trackers/<key>`, where `<key>`
is the full lowercase SHA-256 of the locator's exact UTF-8 bytes, selector
included, without a trailing newline. A locator without a selector keeps
hashing its plain URL bytes, as storage written before selectors did.
Different locator spellings are distinct; no normalization or git rewrite
is used to compute identity, so different selected branches never share a
clone. Use a canonical URL without credentials; when machines differ in
transport (SSH or HTTPS), keep that one spelling everywhere and let each
machine's git `url.<base>.insteadOf` choose the transport. Local origins must be
absolute paths or `file://` URLs. Storage must be absolute; missing HOME
and XDG_DATA_HOME, or relative data-home values, are `invalid-argument`.

An exclusive parent-directory lock covers provisioning and validation. Existing
storage must be a standalone tracker work-tree root with a `.git` directory,
the clone-local origin exactly the locator's URL, and, when a branch is
selected, that branch checked out; a clone is never switched to another
selector's branch. Invalid storage is refused, never reset or replaced.
Incomplete storage and origin mismatches are `invalid-argument`; git failures
are `git`, filesystem failures `io`. A failed clone may leave a directory
requiring manual inspection. Symlinks to valid standalone clones work; linked
worktrees do not. The clone's existing writer, unpublished work and
configuration survive reuse.

The initial clone needs the network; existing clones are not fetched implicitly.
Read-only commands retain their unlocked, local-only semantics, and mutations
retain the exclusive clone lock and usual commit/sync behavior. Storage is
persistent data, not a cache: do not remove it during workspace cleanup.

## Commit identity

Every commit the CLI makes is authored and committed as the write's
identity (else the writer's display name, else its id) with the address
`<writer id>@zwanenzang.invalid`, so a clone needs no git identity. With the
boolean git configuration key `zwanenzang.useGitIdentity` on, read with
git's normal resolution (local, global, system, `includeIf`), author and
committer are git's own `user.name` and `user.email` instead, for every
commit: init's, writes', numbering's, and the committer of commits a sync
rebase replays. Set it in a clone with `git -C CLONE config
zwanenzang.useGitIdentity true`, or for a new tracker with `init
--use-git-identity`. A value git cannot read as a boolean is `config`;
with the switch on and no identity git can resolve, a write or `sync` is
`git-identity-missing` and writes nothing. Events, not commits, record
who wrote what.

## Identities

An event's `actor` is its writer, the clone's id, which names its log. Its
identity is who the write is for, chosen per write: the envelope's `as`.
The tracker's `actors` list in `zwanenzang.toml` names the identities
writes may use, in the vocabulary name format:

```toml
actors = ["alice", "agent"]
```

`init` writes the name given to it with `--actor-name`, if any, followed by
`agent`. A configuration without the key, from a tracker created before
identities, accepts none: its old events still replay, but a write naming
an identity is refused with `actors-not-configured` until the key is
added. `import` is the importer's identity and is always accepted. Outputs resolve each event's
identity next to its writer, as `identity`: its `as`, or for an event
written before identities its writer's declared display name, or `null`
when the writer declared none.

