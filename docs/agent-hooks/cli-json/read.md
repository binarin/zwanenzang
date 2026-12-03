# Scope read

`read` takes exactly one JSON object on stdin. Both fields may be omitted:

```json
{"cursors": {"ZZ-42": "<opaque ticket cursor>", "ZZ-43": null},
 "since": "<opaque scope cursor>"}
```

`cursors` names headings already in scope using any supported ticket
reference. Null requests all history for that ticket. `since` is the scope
cursor from the last read; null requests discovery of all live tickets.
Unknown or ambiguous references fail the whole call with the usual ticket
reference errors. Duplicate references to the same ticket, malformed cursors
and unknown request fields fail with `invalid-argument`.
No writer is allocated and no identity is needed; no git repository is
needed.

```json
{"tracker": {"id": "<tracker ULID>", "name": "...", "prefix": "ZZ",
             "statuses": ["todo", "..."], "retired_statuses": ["draft", "..."],
             "kinds": ["task", "..."],
             "priority": {"highest": 65, "lowest": 67, "default": 66},
             "actors": {"<writer ULID>": "<display name>"}},
 "cursor": "<opaque scope cursor>" | null,
 "reset": false,
 "tickets": [{"ticket": {<full ticket object>},
              "documents": {"description": "<current text>", "plan": "..."},
              "events": [{<accepted event>, "identity": "agent" | null}, ...],
              "cursor": "<opaque ticket cursor>", "reset": false}]}
```

- Tickets are in id order. All named tickets are returned, including
  archived and tombstoned tickets, even with no newer events. Other tickets
  appear only when neither archived nor tombstoned and affected by an
  event newer than the scope cursor. Supplying only `since` discovers
  changes to absent tickets; supplying `{}` reads every live ticket.
- Full state and current document text are returned even when no events
  are newer. `documents` maps names to UTF-8 text, with version ids and
  blob names in `ticket.documents`. Missing document blobs fail the call.
  `statuses` are the seven fixed statuses (`todo next wait agnt revw done
  cncl`, the same in every tracker), then the configuration's
  `retired_statuses`, then names added by accepted `config` events; `kinds`
  include accepted `config` events too. `retired_statuses` are the
  configuration's retired names: in `statuses`, so tickets may carry
  them, but refused in new writes with `retired-status`. `tracker.actors` maps
  every writer with an accepted declaration to its display name, which is
  what its events without `as` resolve to; undeclared writers are left
  out. Comments, document versions and events carry their resolved
  `identity` themselves.
- Events are in id order, exclusive of the input cursor. Each is the
  envelope as written plus its resolved `identity`. They include
  relations from the other end, child moves on both old and new parents,
  and tombstones that remove visible children or relations. The event's
  `entity` remains the ticket it was written on. Tracker-level events are
  excluded from per-ticket history.
- Cursors are opaque and specific to a tracker or ticket. Save them
  verbatim, separately from `last_event`. They fingerprint history so a
  lower-id event merged later cannot be silently missed. A changed or
  unavailable history prefix returns `reset: true` and all accepted
  history for that ticket. A scope reset rediscovers all live absent
  tickets. Treat these as a full comparison against the client's saved
  sync state, preserving local edits and avoiding duplicate comments.
  A well-formed cursor for another entity also resets. Null input is an
  initial read, with `reset: false`. An empty tracker has a null scope cursor.
- The response uses one replay of local logs. It does not fetch; call
  `sync` first to incorporate remote events.

