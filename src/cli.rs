//! The command line: argument definitions and dispatch. Every command prints
//! one JSON value on stdout, except `agent-hooks`, which prints plain text.

use std::collections::BTreeSet;
use std::io::Read;
use std::path::{Path, PathBuf};

use clap::error::{ContextKind, ContextValue, ErrorKind};
use clap::{CommandFactory, Parser, Subcommand};
use serde_json::{Value, json};

use crate::clock::{Clock, SystemClock};
use crate::error::{Error, Result};
use crate::event::{
    BranchData, CommentData, CreateData, DocData, Empty, KindData, MrData, Op, ParentData,
    RelateData, ScheduledData, TagData, TextTo,
};
use crate::lint::lint;
use crate::replay::Replay;
use crate::state::{RejectCode, Rejection, Ticket};
use crate::store::{Tracker, blob_name};
use crate::ulid::Ulid;
use crate::view::{Comments, View};
use crate::workflow::DEFAULT_STATUS;
use crate::write::{Plan, Target, Written};

/// Comment text longer than this many bytes is stored as a blob.
pub const INLINE_COMMENT_LIMIT: usize = 2048;

#[derive(Debug, Parser)]
#[command(
    name = "zwanenzang",
    version = env!("ZWANENZANG_VERSION"),
    about = "A small, local-first issue tracker"
)]
pub struct Cli {
    /// Tracker directory; the tracker is searched for upward from it.
    /// Otherwise discover the enclosing tracker or local git trackerUrl setting.
    #[arg(short = 'C', long = "tracker", global = true, value_name = "DIR")]
    pub tracker: Option<PathBuf>,
    /// Use a durable clone of this exact origin URL instead of local discovery.
    #[arg(long, global = true, value_name = "URL", conflicts_with = "tracker")]
    pub tracker_url: Option<String>,
    /// The identity this write is made as, one of the tracker's `actors`;
    /// recorded on every event it writes. Defaults to the clone's
    /// `zwanenzang.defaultActor`; a write with neither is refused.
    #[arg(long, global = true, value_name = "NAME")]
    pub actor_name: Option<String>,
    /// Fewer fields, sized for an agent's context: honoured by list,
    /// query, show, doc get and sync; other commands ignore it.
    #[arg(long, global = true)]
    pub brief: bool,
    #[command(subcommand)]
    pub command: Command,
}

#[derive(Debug, Subcommand)]
pub enum Command {
    /// Apply one JSON batch from stdin, commit once and sync once.
    Apply,
    /// Read a scope, document text and events after per-ticket cursors.
    /// Takes one JSON request on stdin; does not fetch or write.
    Read,
    /// Create a standalone tracker checkout and publish it on a new branch
    /// of an existing remote.
    Init {
        /// Destination directory: created when missing, and required
        /// empty when it exists. The tracker's own checkout.
        directory: PathBuf,
        /// The remote locator: `URL` or `URL?ref=BRANCH`.
        #[arg(long)]
        remote: String,
        /// Number prefix, e.g. ZZ.
        #[arg(long)]
        prefix: String,
        /// Tracker name; defaults to the directory name.
        #[arg(long)]
        name: Option<String>,
        /// Commit as git's own user (user.name, user.email) instead of the
        /// writer: sets zwanenzang.useGitIdentity in the new clone's local
        /// git configuration before its first commit. For remotes that
        /// only accept commits by a verified address of the pusher.
        #[arg(long)]
        use_git_identity: bool,
    },
    /// Create a ticket.
    Create {
        title: String,
        /// Initial status; defaults to `todo`.
        #[arg(long)]
        status: Option<String>,
        #[arg(long)]
        kind: Option<String>,
        #[arg(long)]
        parent: Option<String>,
        #[arg(long = "tag", value_name = "TAG")]
        tags: Vec<String>,
    },
    /// Set a ticket's status.
    Status { ticket: String, status: String },
    /// Set a ticket's title.
    Title { ticket: String, title: String },
    /// Set or clear a ticket's kind.
    Kind {
        ticket: String,
        #[arg(required_unless_present = "clear")]
        kind: Option<String>,
        #[arg(long, conflicts_with = "kind")]
        clear: bool,
    },
    /// Set native Org priority (0..64 numeric; 65..90 = A..Z), or clear it.
    Priority {
        ticket: String,
        #[arg(required_unless_present = "clear")]
        priority: Option<u8>,
        #[arg(long, conflicts_with = "priority")]
        clear: bool,
    },
    /// Set the Org SCHEDULED date, or clear it. VALUE is YYYY-MM-DD with
    /// an optional HH:MM or HH:MM-HH:MM, repeater (+1w) and delay (-2d),
    /// or today, tomorrow or +N with d, w, m or y and an optional time.
    Schedule {
        ticket: String,
        /// The date, in one argument or several.
        #[arg(
            required_unless_present = "clear",
            num_args = 1..,
            allow_hyphen_values = true,
            value_name = "VALUE"
        )]
        value: Vec<String>,
        #[arg(long, conflicts_with = "value")]
        clear: bool,
    },
    /// Set or clear a ticket's parent.
    Parent {
        ticket: String,
        #[arg(required_unless_present = "clear")]
        parent: Option<String>,
        #[arg(long, conflicts_with = "parent")]
        clear: bool,
    },
    /// Relate two tickets, or remove the relation.
    Relate {
        ticket: String,
        other: String,
        #[arg(long)]
        remove: bool,
    },
    /// Add a prerequisite to a ticket, or remove it. Never restricts status changes.
    Depend {
        ticket: String,
        prerequisite: String,
        #[arg(long)]
        remove: bool,
    },
    /// Add or remove a tag.
    Tag {
        ticket: String,
        tag: String,
        #[arg(long)]
        remove: bool,
    },
    /// Reference a branch in a configured repository.
    Branch {
        ticket: String,
        repo: String,
        name: String,
    },
    /// Reference a merge request in a configured repository.
    Mr {
        ticket: String,
        repo: String,
        url: String,
    },
    /// Move a ticket out of the active set.
    Archive { ticket: String },
    /// Put an archived ticket back in the active set.
    Unarchive { ticket: String },
    /// Hide a ticket created by mistake.
    Tombstone { ticket: String },
    /// Add a comment; text from the argument, --file, or stdin.
    Comment {
        ticket: String,
        text: Option<String>,
        #[arg(long, conflicts_with = "text")]
        file: Option<PathBuf>,
        #[arg(long)]
        link: Option<String>,
    },
    /// Read or write a named document.
    Doc {
        #[command(subcommand)]
        command: DocCommand,
    },
    /// Show one ticket in full.
    Show {
        ticket: String,
        /// Show only the latest N comments, or `all`; with --brief the
        /// default is the latest one, otherwise all.
        #[arg(long, value_name = "N|all")]
        comments: Option<Comments>,
    },
    /// List ticket summaries.
    List {
        /// Only these statuses (repeatable; any of them).
        #[arg(long)]
        status: Vec<String>,
        /// Only tickets with these tags (repeatable; all of them).
        #[arg(long)]
        tag: Vec<String>,
        /// Only these kinds (repeatable; any of them).
        #[arg(long)]
        kind: Vec<String>,
        /// Include archived and tombstoned tickets.
        #[arg(long)]
        all: bool,
    },
    /// Full ticket objects matching every given filter.
    Query {
        /// Only these tickets (references; any of them). Named tickets are
        /// returned even when archived or tombstoned.
        tickets: Vec<String>,
        /// Only these statuses (repeatable; any of them).
        #[arg(long)]
        status: Vec<String>,
        /// Only tickets with these tags (repeatable; all of them).
        #[arg(long)]
        tag: Vec<String>,
        /// Only these kinds (repeatable; any of them).
        #[arg(long)]
        kind: Vec<String>,
        /// Only direct children of this ticket, or top-level tickets with
        /// `none`.
        #[arg(long, value_name = "TICKET|none")]
        parent: Option<String>,
        /// Only descendants of this ticket, at any depth.
        #[arg(long, value_name = "TICKET")]
        under: Option<String>,
        /// Only tickets with a branch or merge request in this repository
        /// alias (repeatable; any of them).
        #[arg(long)]
        repo: Vec<String>,
        /// Only titles containing this text, ignoring case.
        #[arg(long)]
        title: Option<String>,
        /// Include archived and tombstoned tickets.
        #[arg(long)]
        all: bool,
        /// Return summaries, as `list` does, instead of full objects.
        #[arg(long)]
        summary: bool,
    },
    /// Fetch, rebase, number unnumbered tickets and push. Exits 1 when the
    /// remote could not be reached or the rebase conflicted.
    Sync,
    /// Report skipped events, concurrent changes, lost document edits,
    /// dangling repository aliases, unnamed actors and obsolete
    /// configuration keys. Exits 1 on issues.
    Lint,
    /// Write a static HTML site of the tracker into DIR, outside the
    /// tracker. Reads the tracker only; replaces only files an earlier
    /// render generated there.
    Render {
        dir: PathBuf,
        /// Take index.html, style.css and app.js from this directory (such
        /// as a checkout's `site/`) instead of the embedded copies.
        #[arg(long, value_name = "SRC")]
        assets: Option<PathBuf>,
    },
    /// Import tickets from another tracker.
    Import {
        #[command(subcommand)]
        command: ImportCommand,
    },
    /// Agent instructions bundled with this executable. Prints plain text,
    /// not JSON.
    AgentHooks {
        #[command(subcommand)]
        command: AgentHooksCommand,
    },
}

#[derive(Debug, Subcommand)]
pub enum AgentHooksCommand {
    /// Print a bootstrap paragraph naming the selected tracker's prefix, to
    /// paste into a project's agent instructions. Writes nothing.
    Init,
    /// Print a bundled document by name, starting with `overview`. Needs no
    /// tracker.
    ShowDocument { name: String },
}

#[derive(Debug, Subcommand)]
pub enum ImportCommand {
    /// Import the frozen ai-workflow tracker, written by a new writer as
    /// identity "import". Tickets already imported are skipped.
    AiWorkflow {
        /// The tracker checkout (holding tickets/ and docs/), or its
        /// tickets/ directory. Only read.
        source: PathBuf,
        /// What to leave out, comma-separated (repeatable): ticket ids, and
        /// `docs/` path patterns (`*`, `?`) of supporting files not to copy.
        #[arg(long, value_delimiter = ',', value_name = "ENTRIES")]
        exclude: Vec<String>,
        /// A file of exclude entries, one per line; `#` starts a comment
        /// (repeatable).
        #[arg(long, value_name = "PATH")]
        exclude_file: Vec<PathBuf>,
        /// Use repository alias TO for the source's alias FROM
        /// (repeatable).
        #[arg(long = "repo-alias", value_name = "FROM=TO")]
        repo_alias: Vec<String>,
        /// Validate and report, write nothing.
        #[arg(long)]
        dry_run: bool,
    },
}

#[derive(Debug, Subcommand)]
pub enum DocCommand {
    /// Write a new version; text from --file or stdin.
    Set {
        ticket: String,
        name: String,
        /// The version id read before editing, or `none` for a new document.
        #[arg(long)]
        base: String,
        #[arg(long)]
        file: Option<PathBuf>,
    },
    /// Print the current version's text and id.
    Get {
        ticket: String,
        name: String,
        /// Print only the document's Org text, not JSON. Errors are still
        /// JSON.
        #[arg(long)]
        text: bool,
    },
}

/// Parses arguments, runs the command, prints its JSON and returns the exit
/// code.
pub fn main() -> i32 {
    let args: Vec<String> = std::env::args_os()
        .skip(1)
        .map(|a| a.to_string_lossy().into_owned())
        .collect();
    let cli = match Cli::try_parse() {
        Ok(cli) => cli,
        Err(mut e) => {
            if let Some(tip) = misplaced_ticket_tip(&e, &args) {
                e.insert(
                    ContextKind::Suggested,
                    ContextValue::StyledStrs(vec![tip.into()]),
                );
            }
            e.exit()
        }
    };
    if let Command::AgentHooks { command } = &cli.command {
        return match agent_hooks(&cli, command) {
            Ok(text) => {
                print!("{text}");
                0
            }
            Err(message) => {
                eprint!("{message}");
                1
            }
        };
    }
    let raw_text = matches!(
        cli.command,
        Command::Doc {
            command: DocCommand::Get { text: true, .. }
        }
    );
    let (value, code) = run(cli, &args, &mut SystemClock, &mut std::io::stdin());
    if let (true, 0, Value::String(text)) = (raw_text, code, &value) {
        print!("{text}");
        return code;
    }
    // One line: the layout is outside the contract, and compact output
    // costs a reader less.
    println!(
        "{}",
        serde_json::to_string(&value).expect("JSON values serialize")
    );
    code
}

/// Global options that take a value as the next argument.
const VALUE_OPTIONS: [&str; 4] = ["-C", "--tracker", "--tracker-url", "--actor-name"];

/// Whether `word` reads as a ticket number such as `ZZ-1`.
fn looks_like_ticket_number(word: &str) -> bool {
    word.split_once('-').is_some_and(|(prefix, digits)| {
        prefix.starts_with(|c: char| c.is_ascii_alphabetic())
            && prefix.chars().all(|c| c.is_ascii_alphanumeric())
            && !digits.is_empty()
            && digits.chars().all(|c| c.is_ascii_digit())
    })
}

/// For a ticket number given where a subcommand belongs, as in
/// `zz doc ZZ-1 brief`, the command with the ticket after the subcommand:
/// the one named after it, else `show` at the top and `get` under `doc`.
/// `args` are the arguments without the program name.
fn misplaced_ticket_tip(e: &clap::Error, args: &[String]) -> Option<String> {
    if e.kind() != ErrorKind::InvalidSubcommand {
        return None;
    }
    let Some(ContextValue::String(word)) = e.get(ContextKind::InvalidSubcommand) else {
        return None;
    };
    if !looks_like_ticket_number(word) {
        return None;
    }
    let at = args.iter().position(|a| a == word)?;
    let mut options = Vec::new();
    let mut path = Vec::new();
    let mut i = 0;
    while i < at {
        let a = &args[i];
        if a.starts_with('-') {
            options.push(a.as_str());
            if VALUE_OPTIONS.contains(&a.as_str()) && i + 1 < at {
                i += 1;
                options.push(args[i].as_str());
            }
        } else {
            path.push(a.as_str());
        }
        i += 1;
    }
    let mut command = Cli::command();
    for name in &path {
        command = command.find_subcommand(name)?.clone();
    }
    let rest: Vec<&str> = args[at + 1..].iter().map(String::as_str).collect();
    let (sub, rest) = match rest.split_first() {
        Some((first, more)) if command.find_subcommand(first).is_some() => (*first, more),
        _ => match path.as_slice() {
            [] => ("show", &[][..]),
            ["doc"] => ("get", &rest[..]),
            _ => return None,
        },
    };
    let words: Vec<&str> = options
        .into_iter()
        .chain(path)
        .chain([sub, word.as_str()])
        .chain(rest.iter().copied())
        .collect();
    Some(format!(
        "the ticket comes after the subcommand: `{}`",
        command_line(&words)
    ))
}

/// For an unknown ticket reference that is not a ticket number, followed by
/// an argument that is, as in `zz doc get brief ZZ-42`: the command with
/// that number moved to the reference's place. Words right after an option
/// are skipped on both sides, since they may be its value. `args` are the
/// arguments without the program name.
fn swapped_ticket_tip(reference: &str, args: &[String]) -> Option<String> {
    if looks_like_ticket_number(reference) {
        return None;
    }
    let after_option = |i: usize| i > 0 && args[i - 1].starts_with('-');
    let at = (0..args.len()).find(|&i| args[i] == reference && !after_option(i))?;
    let from =
        (at + 1..args.len()).find(|&i| looks_like_ticket_number(&args[i]) && !after_option(i))?;
    let mut words: Vec<&str> = args.iter().map(String::as_str).collect();
    let ticket = words.remove(from);
    words.insert(at, ticket);
    Some(format!(
        "the ticket comes first: `{}`",
        command_line(&words)
    ))
}

/// `zz` followed by `words`, each quoted for a POSIX shell when it needs it.
fn command_line(words: &[&str]) -> String {
    let quote = |a: &str| {
        if !a.is_empty()
            && a.chars()
                .all(|c| c.is_ascii_alphanumeric() || "-_./:=@+,".contains(c))
        {
            a.to_string()
        } else {
            format!("'{}'", a.replace('\'', r"'\''"))
        }
    };
    ["zz"]
        .into_iter()
        .chain(words.iter().copied())
        .map(quote)
        .collect::<Vec<_>>()
        .join(" ")
}

/// Runs an `agent-hooks` command: the text for stdout, or a message for
/// stderr. Only `init` selects a tracker, and it writes nothing to it.
pub fn agent_hooks(cli: &Cli, command: &AgentHooksCommand) -> std::result::Result<String, String> {
    match command {
        AgentHooksCommand::ShowDocument { name } => {
            crate::agent_hooks::show(name).map(str::to_string)
        }
        AgentHooksCommand::Init => {
            crate::locator::open(cli.tracker.as_deref(), cli.tracker_url.as_deref())
                .map(|t| crate::agent_hooks::bootstrap(&t.config.prefix))
                .map_err(|e| format!("error: {e} ({})\n", e.code()))
        }
    }
}

/// Runs a parsed command. Returns the JSON to print and the exit code.
/// `args` are the arguments it was parsed from, without the program name;
/// they serve only to suggest a fix for an unknown ticket.
pub fn run(cli: Cli, args: &[String], clock: &mut dyn Clock, stdin: &mut dyn Read) -> (Value, i32) {
    match dispatch(cli, clock, stdin) {
        Ok(r) => r,
        Err(e) => {
            let mut message = e.to_string();
            if let Error::UnknownTicket(reference) = &e
                && let Some(tip) = swapped_ticket_tip(reference, args)
            {
                message = format!("{message}: {tip}");
            }
            (json!({"error": {"code": e.code(), "message": message}}), 1)
        }
    }
}

fn read_text(file: Option<&Path>, stdin: &mut dyn Read) -> Result<String> {
    match file {
        Some(p) => std::fs::read_to_string(p).map_err(Error::io(p)),
        None => {
            let mut s = String::new();
            stdin.read_to_string(&mut s).map_err(Error::io("<stdin>"))?;
            Ok(s)
        }
    }
}

struct Ctx<'a> {
    tracker: Tracker,
    clock: &'a mut dyn Clock,
    actor_name: Option<String>,
}

impl Ctx<'_> {
    /// Runs a mutating command on one existing ticket.
    fn mutate(
        &mut self,
        ticket: &str,
        f: impl FnOnce(&View, Ulid) -> Result<Plan>,
    ) -> Result<(Value, i32)> {
        let tracker = &self.tracker;
        let mut target = None;
        let written = tracker.write(self.clock, self.actor_name.as_deref(), |rp| {
            let view = View::new(tracker, rp);
            let id = view.resolve(ticket)?;
            target = Some(id);
            f(&view, id)
        })?;
        Ok((self.report(&written, target.expect("resolved")), 0))
    }

    fn report(&self, w: &Written, ticket: Ulid) -> Value {
        let view = View::new(&self.tracker, &w.replay);
        let t = &w.replay.state.tickets[&ticket];
        json!({
            "written": w.written(),
            "event": w.primary(),
            "events": w.events,
            "ticket": view.ticket(t),
            "sync": w.sync,
        })
    }
}

fn one(target: Ulid, op: Op) -> Plan {
    Plan {
        ops: vec![(Target::Entity(target), op)],
        blobs: Vec::new(),
        refs: Vec::new(),
    }
}

/// The `--brief` sync report: only what needs attention or is new, the
/// error, the tickets just numbered and checkouts that were not updated.
/// An empty object for a clean sync.
fn brief_sync(report: &crate::sync::SyncReport) -> Value {
    let mut out = serde_json::Map::new();
    if let Some(e) = &report.error {
        out.insert("error".into(), json!(e));
    }
    if !report.numbered.is_empty() {
        let numbered: Vec<Value> = report
            .numbered
            .iter()
            .map(|n| json!({"display": n.display, "id": n.id}))
            .collect();
        out.insert("numbered".into(), json!(numbered));
    }
    let skipped: Vec<&crate::checkout::CheckoutResult> = report
        .checkouts
        .results
        .iter()
        .filter(|r| matches!(r.outcome, crate::checkout::CheckoutOutcome::Skipped { .. }))
        .collect();
    if report.checkouts.error.is_some() || !skipped.is_empty() {
        let mut checkouts = serde_json::Map::new();
        if let Some(e) = &report.checkouts.error {
            checkouts.insert("error".into(), json!(e));
        }
        if !skipped.is_empty() {
            checkouts.insert("skipped".into(), json!(skipped));
        }
        out.insert("checkouts".into(), Value::Object(checkouts));
    }
    Value::Object(out)
}

fn parse_base(s: &str) -> Result<Option<Ulid>> {
    if s.eq_ignore_ascii_case("none") || s == "null" {
        return Ok(None);
    }
    Ulid::parse_canonical(&s.to_ascii_uppercase())
        .map(Some)
        .map_err(|_| {
            Error::InvalidArgument(format!(
                "--base must be a full version id or `none`, not {s:?}"
            ))
        })
}

fn dispatch(cli: Cli, clock: &mut dyn Clock, stdin: &mut dyn Read) -> Result<(Value, i32)> {
    if matches!(cli.command, Command::AgentHooks { .. }) {
        return Err(Error::InvalidArgument(
            "agent-hooks prints text, not JSON; run it through `agent_hooks`".into(),
        ));
    }
    if let Command::Init {
        directory,
        remote,
        prefix,
        name,
        use_git_identity,
    } = &cli.command
    {
        if cli.tracker_url.is_some() {
            return Err(Error::InvalidArgument(
                "init takes its remote as --remote, not --tracker-url".into(),
            ));
        }
        let name = match name {
            Some(n) => n.clone(),
            None => directory
                .canonicalize()
                .unwrap_or_else(|_| directory.clone())
                .file_name()
                .map(|n| n.to_string_lossy().into_owned())
                .unwrap_or_else(|| "tracker".into()),
        };
        let locator = crate::locator::parse_locator(remote)?;
        let started = crate::init::run(
            directory,
            &locator,
            &name,
            prefix,
            cli.actor_name.as_deref(),
            *use_git_identity,
            clock,
        )?;
        let t = &started.tracker;
        return Ok((
            json!({
                "tracker": {
                    "root": t.root,
                    "id": t.config.id,
                    "name": t.config.name,
                    "prefix": t.config.prefix,
                    "statuses": t.config.status_vocabulary(),
                    "retired_statuses": t.config.retired_statuses,
                    "kinds": t.config.kinds,
                },
                "remote": {
                    "url": started.url,
                    "branch": started.branch,
                },
                "actor": started.actor,
                "identity": cli.actor_name,
                "sync": started.report,
            }),
            0,
        ));
    }

    let tracker = crate::locator::open(cli.tracker.as_deref(), cli.tracker_url.as_deref())?;
    let brief = cli.brief;
    let mut ctx = Ctx {
        tracker,
        clock,
        actor_name: cli.actor_name,
    };
    match cli.command {
        Command::Apply => {
            let request = serde_json::from_str(&read_text(None, stdin)?)
                .map_err(|e| Error::InvalidArgument(format!("apply request: {e}")))?;
            Ok((
                crate::batch::apply(&ctx.tracker, ctx.clock, ctx.actor_name.as_deref(), request)?,
                0,
            ))
        }
        Command::Read => {
            let request = serde_json::from_str(&read_text(None, stdin)?)
                .map_err(|e| Error::InvalidArgument(format!("read request: {e}")))?;
            Ok((crate::read::read(&ctx.tracker, request)?, 0))
        }
        Command::Init { .. } => unreachable!("handled above"),
        Command::AgentHooks { .. } => unreachable!("handled above"),
        Command::Create {
            title,
            status,
            kind,
            parent,
            tags,
        } => {
            let tracker = &ctx.tracker;
            let w = tracker.write(ctx.clock, ctx.actor_name.as_deref(), |rp: &Replay| {
                let view = View::new(tracker, rp);
                let status = status.unwrap_or_else(|| DEFAULT_STATUS.to_string());
                let mut ops = vec![(
                    Target::Created,
                    Op::Create(CreateData {
                        title,
                        status,
                        kind,
                    }),
                )];
                if let Some(p) = parent {
                    let p = view.resolve(&p)?;
                    ops.push((Target::Created, Op::Parent(ParentData { to: Some(p) })));
                }
                for tag in tags {
                    ops.push((Target::Created, Op::Tag(TagData { tag })));
                }
                Ok(Plan {
                    ops,
                    blobs: Vec::new(),
                    refs: Vec::new(),
                })
            })?;
            let created = w
                .events
                .iter()
                .find(|e| matches!(e.op, Op::Create(_)))
                .expect("create always changes state");
            let id = created.id;
            let view = View::new(&ctx.tracker, &w.replay);
            Ok((
                json!({
                    "written": true,
                    "event": created,
                    "events": w.events,
                    "ticket": view.ticket(&w.replay.state.tickets[&id]),
                    "sync": w.sync,
                }),
                0,
            ))
        }
        Command::Status { ticket, status } => ctx.mutate(&ticket, |_, id| {
            Ok(one(id, Op::Status(TextTo { to: status })))
        }),
        Command::Title { ticket, title } => ctx.mutate(&ticket, |_, id| {
            Ok(one(id, Op::Title(TextTo { to: title })))
        }),
        Command::Kind { ticket, kind, .. } => ctx.mutate(&ticket, |_, id| {
            Ok(one(id, Op::Kind(KindData { to: kind })))
        }),
        Command::Priority {
            ticket, priority, ..
        } => ctx.mutate(&ticket, |_, id| {
            Ok(one(
                id,
                Op::Priority(crate::event::PriorityData { to: priority }),
            ))
        }),
        Command::Schedule { ticket, value, .. } => {
            let to = if value.is_empty() {
                None
            } else {
                let today = crate::clock::local_today(ctx.clock);
                Some(
                    crate::planning::resolve_input(&value.join(" "), today)
                        .map_err(Error::Rejected)?,
                )
            };
            let op = Op::Scheduled(ScheduledData { to: to.clone() });
            let (mut out, code) = ctx.mutate(&ticket, |_, id| Ok(one(id, op)))?;
            let display = out["ticket"]["display"].as_str().unwrap_or_default();
            out["message"] = json!(match &to {
                Some(v) => format!("{display} scheduled {}", crate::planning::display(v)),
                None => format!("{display} not scheduled"),
            });
            Ok((out, code))
        }
        Command::Parent { ticket, parent, .. } => ctx.mutate(&ticket, |view, id| {
            let to = parent.map(|p| view.resolve(&p)).transpose()?;
            Ok(one(id, Op::Parent(ParentData { to })))
        }),
        Command::Relate {
            ticket,
            other,
            remove,
        } => ctx.mutate(&ticket, |view, id| {
            let to = view.resolve(&other)?;
            let d = RelateData { to };
            Ok(one(
                id,
                if remove {
                    Op::Unrelate(d)
                } else {
                    Op::Relate(d)
                },
            ))
        }),
        Command::Depend {
            ticket,
            prerequisite,
            remove,
        } => ctx.mutate(&ticket, |view, id| {
            let d = RelateData {
                to: view.resolve(&prerequisite)?,
            };
            Ok(one(
                id,
                if remove {
                    Op::Undepend(d)
                } else {
                    Op::Depend(d)
                },
            ))
        }),
        Command::Tag {
            ticket,
            tag,
            remove,
        } => ctx.mutate(&ticket, |_, id| {
            let d = TagData { tag };
            Ok(one(id, if remove { Op::Untag(d) } else { Op::Tag(d) }))
        }),
        Command::Branch { ticket, repo, name } => ctx.mutate(&ticket, |_, id| {
            Ok(one(id, Op::Branch(BranchData { repo, name })))
        }),
        Command::Mr { ticket, repo, url } => {
            ctx.mutate(&ticket, |_, id| Ok(one(id, Op::Mr(MrData { repo, url }))))
        }
        Command::Archive { ticket } => {
            ctx.mutate(&ticket, |_, id| Ok(one(id, Op::Archive(Empty {}))))
        }
        Command::Unarchive { ticket } => {
            ctx.mutate(&ticket, |_, id| Ok(one(id, Op::Unarchive(Empty {}))))
        }
        Command::Tombstone { ticket } => {
            ctx.mutate(&ticket, |_, id| Ok(one(id, Op::Tombstone(Empty {}))))
        }
        Command::Comment {
            ticket,
            text,
            file,
            link,
        } => {
            let text = match text {
                Some(t) => t,
                None => read_text(file.as_deref(), stdin)?,
            };
            ctx.mutate(&ticket, |_, id| {
                // Checked here as well as in `apply`, which cannot read a
                // blob's text: whether text is stored inline or as a blob
                // must not change what is accepted.
                if text.trim().is_empty() {
                    return Err(Error::Rejected(Rejection {
                        code: RejectCode::InvalidComment,
                        message: "comment text is empty".into(),
                    }));
                }
                if text.len() > INLINE_COMMENT_LIMIT {
                    let blob = blob_name(&text);
                    Ok(Plan {
                        ops: vec![(
                            Target::Entity(id),
                            Op::Comment(CommentData {
                                text: None,
                                blob: Some(blob),
                                link,
                            }),
                        )],
                        blobs: vec![text],
                        refs: Vec::new(),
                    })
                } else {
                    Ok(one(
                        id,
                        Op::Comment(CommentData {
                            text: Some(text),
                            blob: None,
                            link,
                        }),
                    ))
                }
            })
        }
        Command::Doc {
            command:
                DocCommand::Set {
                    ticket,
                    name,
                    base,
                    file,
                },
        } => {
            let base = parse_base(&base)?;
            let text = read_text(file.as_deref(), stdin)?;
            ctx.mutate(&ticket, |_, id| {
                Ok(Plan {
                    ops: vec![(
                        Target::Entity(id),
                        Op::Doc(DocData {
                            name,
                            blob: blob_name(&text),
                            base,
                        }),
                    )],
                    blobs: vec![text],
                    refs: Vec::new(),
                })
            })
        }
        Command::Doc {
            command: DocCommand::Get { ticket, name, text },
        } => {
            let rp = ctx.tracker.load()?;
            let view = View::new(&ctx.tracker, &rp);
            let t = &rp.state.tickets[&view.resolve(&ticket)?];
            let v = t
                .documents
                .get(&name)
                .and_then(|d| d.current_version())
                .ok_or_else(|| Error::UnknownDocument(name.clone()))?;
            let doc = ctx.tracker.get_blob(&v.blob)?;
            if text {
                // `main` prints a string result raw.
                return Ok((Value::String(doc), 0));
            }
            if brief {
                return Ok((
                    json!({"display": view.display(t), "version": v.id, "text": doc}),
                    0,
                ));
            }
            Ok((
                json!({
                    "ticket": t.id,
                    "display": view.display(t),
                    "name": name,
                    "version": v.id,
                    "blob": v.blob,
                    "actor": v.actor,
                    "identity": view.identity(v.actor, v.identity.as_deref()),
                    "ts": v.ts,
                    "text": doc,
                }),
                0,
            ))
        }
        Command::Show { ticket, comments } => {
            let rp = ctx.tracker.load()?;
            let view = View::new(&ctx.tracker, &rp);
            let t = &rp.state.tickets[&view.resolve(&ticket)?];
            Ok((
                if brief {
                    view.brief_ticket(t, comments.unwrap_or(Comments::Last(1)))
                } else {
                    view.ticket_with_comments(t, comments.unwrap_or(Comments::All))
                },
                0,
            ))
        }
        Command::List {
            status,
            tag,
            kind,
            all,
        } => {
            let rp = ctx.tracker.load()?;
            let view = View::new(&ctx.tracker, &rp);
            let items: Vec<Value> = rp
                .state
                .tickets
                .values()
                .filter(|t| all || !(t.archived || t.tombstoned))
                .filter(|t| status.is_empty() || status.contains(&t.status))
                .filter(|t| tag.iter().all(|g| t.tags.contains(g)))
                .filter(|t| kind.is_empty() || t.kind.as_ref().is_some_and(|k| kind.contains(k)))
                .map(|t| {
                    if brief {
                        view.brief_summary(t)
                    } else {
                        view.summary(t)
                    }
                })
                .collect();
            Ok((json!({ "tickets": items }), 0))
        }
        Command::Query {
            tickets,
            status,
            tag,
            kind,
            parent,
            under,
            repo,
            title,
            all,
            summary,
        } => {
            let rp = ctx.tracker.load()?;
            let view = View::new(&ctx.tracker, &rp);
            let named: BTreeSet<Ulid> = tickets
                .iter()
                .map(|r| view.resolve(r))
                .collect::<Result<_>>()?;
            let parent = match parent.as_deref() {
                None => None,
                Some(p) if p.eq_ignore_ascii_case("none") => Some(None),
                Some(p) => Some(Some(view.resolve(p)?)),
            };
            let under = under.map(|u| view.resolve(&u)).transpose()?;
            let below = |t: &Ticket, root: Ulid| {
                // The parent chain has no cycles; the bound only guards a
                // state this build did not produce.
                let mut cur = t.parent;
                for _ in 0..rp.state.tickets.len() {
                    match cur {
                        Some(p) if p == root => return true,
                        Some(p) => cur = rp.state.tickets.get(&p).and_then(|t| t.parent),
                        None => return false,
                    }
                }
                false
            };
            let title = title.map(|t| t.to_lowercase());
            let items: Vec<Value> = rp
                .state
                .tickets
                .values()
                .filter(|t| named.is_empty() || named.contains(&t.id))
                .filter(|t| all || !named.is_empty() || !(t.archived || t.tombstoned))
                .filter(|t| status.is_empty() || status.contains(&t.status))
                .filter(|t| tag.iter().all(|g| t.tags.contains(g)))
                .filter(|t| kind.is_empty() || t.kind.as_ref().is_some_and(|k| kind.contains(k)))
                .filter(|t| parent.is_none_or(|p| t.parent == p))
                .filter(|t| under.is_none_or(|u| below(t, u)))
                .filter(|t| {
                    repo.is_empty()
                        || t.branches.iter().any(|(r, _)| repo.contains(r))
                        || t.mrs.iter().any(|(r, _)| repo.contains(r))
                })
                .filter(|t| {
                    title
                        .as_ref()
                        .is_none_or(|q| t.title.to_lowercase().contains(q))
                })
                .map(|t| {
                    if brief {
                        view.brief_summary(t)
                    } else if summary {
                        view.summary(t)
                    } else {
                        view.ticket(t)
                    }
                })
                .collect();
            Ok((json!({ "tickets": items }), 0))
        }
        Command::Import {
            command:
                ImportCommand::AiWorkflow {
                    source,
                    exclude,
                    exclude_file,
                    repo_alias,
                    dry_run,
                },
        } => {
            let mut opts = crate::import::Options {
                source,
                dry_run,
                ..Default::default()
            };
            for entry in exclude {
                opts.add_exclude(&entry)?;
            }
            for path in exclude_file {
                let text = std::fs::read_to_string(&path).map_err(Error::io(&path))?;
                for entry in crate::import::parse_exclude_file(&text)? {
                    opts.add_exclude(&entry)?;
                }
            }
            for pair in repo_alias {
                let (from, to) = pair.split_once('=').ok_or_else(|| {
                    Error::InvalidArgument(format!("--repo-alias wants FROM=TO, not {pair:?}"))
                })?;
                opts.repo_aliases
                    .insert(from.trim().to_string(), to.trim().to_string());
            }
            let report = crate::import::import(&ctx.tracker, ctx.clock, &opts)?;
            Ok((report, 0))
        }
        Command::Sync => {
            let report = ctx.tracker.sync(ctx.clock, ctx.actor_name.as_deref())?;
            let code = if report.error.is_some() { 1 } else { 0 };
            if brief {
                return Ok((json!({ "sync": brief_sync(&report) }), code));
            }
            Ok((json!({ "sync": report }), code))
        }
        Command::Render { dir, assets } => Ok((
            crate::render::render(&ctx.tracker, &crate::render::Options { dir, assets })?,
            0,
        )),
        Command::Lint => {
            let rp = ctx.tracker.load()?;
            let (report, issues) = lint(&ctx.tracker.config, &rp);
            Ok((report, if issues { 1 } else { 0 }))
        }
    }
}
