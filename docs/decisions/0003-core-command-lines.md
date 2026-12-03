# Optional core command lines

Status: accepted, 2026-12-03. Intended contract: 0.7.

The shared API is implemented in this repository. Consumer migration remains
separate work; this change does not tag or release either package.

## Context

Each core may supply commands reached both through its standalone binary and
through `unemu core <id> <command>`, for example
`unemu core unemupc run --machine FILE --diag-at N`. Parsing, command execution,
usage and diagnostics belong with the core. The front end selects a core and
supplies host policy. The two entry points must share an implementation.

In [unemupc](https://github.com/unemu-org/unemupc), the host-side `unemupc`
crate already supplies `Command`, `parse`, `parse_with_store`,
`execute_with_loader`, `run`, `usage` and `machine_usage!`. Its loader closure
returns a `machine_file::LoadedMachine`. The standalone entry point supplies
`run::load_machine`. Its run arguments include `FirmwareStore`, ordered search
directories and diagnostic options. These types belong to the PC command line,
not the shared contract.

In [unemu](https://github.com/unemu-org/unemu), `cli-core::CliPlatform` offers
`usage(slot)` and `parse(args)`; `PlatformCommand::execute` takes `Io` and
`HostSources`. `cli-pc` reuses the PC parser and executor. Its loader resolves
content through the image store and search directories, checks the front end's
compatibility table and forwards preparation warnings. Replacing that loader
with the standalone loader would change which stored images can run. The
front end must retain this policy, including its data and cache roots.

Decision 41, point 8, in that repository assigns each command line to its core
repository, without dependencies on the front end's image store, registry,
recipes or window toolkit. A core's command-line crate is a host-side embedder;
it is distinct from the host-free library implementing `Core`.

[unemunes](https://github.com/unemu-org/unemunes) currently has the `x65`, `nes`
and `nes-core` crates, with no executable target or command-line implementation.
Its README describes a headless command line, but that is not implemented in
the inspected sources. Optional support must allow that core to stay as it is.

`unemu-core-api` has no dependencies of any kind and no host interfaces. The
native argument strings and paths already accepted by the PC command line
must not enter it. `unemu-core-files` is already the companion for front ends
and a core's own command line, and is the repository's host boundary.

## Decision

Introduce an optional, object-safe command-line interface in
`unemu-core-files::command`, since 0.7. Register a host-bound implementation
beside `&dyn Core`. Add no command method or advertisement field to `Core`,
`CoreDescription` or `PlatformDescription`, and add no host types or new
dependencies to `unemu-core-api`.

The common interface standardises discovery, usage, argument forwarding,
streams and exit status. It does not standardise the command vocabulary of
unrelated cores. Native arguments remain `OsString`; converting the entire
argument list to UTF-8 would lose valid host paths. Streams are borrowed
`Write` objects, never process globals. Host paths and host policy types stay
in the companion or in a core's host-side command-line crate.

### Shared API shape

The shared API consists of these two types and the public start-up pairing
check. All are available without a feature gate. Public data structs are
extensible and have constructors. No new trait requires `Send` or `Sync`;
`Core: Send + Sync` is unchanged.

```rust,ignore
// Crate: unemu-core-files; module: command. Introduced in 0.7.
use std::ffi::OsString;
use std::io::{self, Write};
use unemu_core_api::{Core, Error};

/// Streams borrowed for one command; results go to output, diagnostics to errors.
/// Neither stream may be retained after the call or closed by the provider.
#[non_exhaustive]
pub struct CommandIo<'a> {
    pub output: &'a mut dyn Write,
    pub errors: &'a mut dyn Write,
}

impl<'a> CommandIo<'a> {
    /// Use exactly these streams, without discovering process streams.
    pub fn new(output: &'a mut dyn Write, errors: &'a mut dyn Write) -> Self;
}

/// One core's command line, already bound to the caller's host policy.
/// Implemented by a host-side crate in the core's repository.
pub trait CommandLine {
    /// Stable CoreDescription::id, constant for this provider's lifetime.
    /// This is a core id, not a platform id or executable path.
    fn core_id(&self) -> &str;

    /// Write complete usage using invocation as the displayed command prefix.
    /// No content resolution, storage acquisition or other host discovery.
    /// Report a stream failure directly to the caller.
    fn usage(&self, invocation: &str, output: &mut dyn Write) -> io::Result<()>;

    /// Parse and execute this core's arguments using its bound host policy.
    /// args excludes argv[0] and the front end's routing words.
    /// invocation is display-only, for usage and diagnostics, never parsed.
    /// Use only the supplied streams; return a status without exiting the process.
    fn run(
        &mut self,
        args: &[OsString],
        invocation: &str,
        io: &mut CommandIo<'_>,
    ) -> u8;
}

/// Check the front end's compiled-in core/provider pairs at start-up.
/// Reject mismatched or duplicate paired ids with ErrorKind::Usage.
/// Empty input succeeds. No execution or host services are called.
/// Inventory membership, unpaired core ids and versions are checked separately.
pub fn check_command_pairs(pairs: &[(&dyn Core, &dyn CommandLine)]) -> Result<(), Error>;
```

An omitted provider (for example `None` in a front-end-owned optional field)
is the absence/default meaning. This executable has no commands for that core,
even if another build links a provider. Existing core implementations and
composition mechanisms continue compiling unchanged; embedders adopt separate
provider composition only when useful. There
is no method to probe by executing an unknown command. Before 1.0, the normal
`CONTRACT.drives(core.description().implements)` check still requires the same
minor; adding optional commands does not waive that rule. A provider and its
core use the same resolved contract source and revision as the front end.

### Routing and execution duties

The front end owns composition. Every provider's `core_id()` must equal the
`CoreDescription::id` of its paired compiled-in core; core ids must be unique.
A mismatch or duplicate fails at start-up before any dispatch. The front end
uses that core id for routing, never a platform id or the binary's file name.
The public companion function `unemu_core_files::command::check_command_pairs`
checks a supplied list of compiled-in `(core, provider)` pairs at start-up
for mismatched and duplicate ids, returning
`Result<(), unemu_core_api::Error>` with `ErrorKind::Usage` on failure. It does
not require test-support. The front end fails start-up on error and checks
inventory membership, unpaired core ids and versions separately.

- `unemu core ls` lists compiled-in cores paired with a provider, sorted by
  core id, and may show the core's name and version. It does not call `run` or
  resolve content. An empty list is successful. A broader core inventory can
  show cores without commands separately.
- `unemu core <id>` and `unemu core <id> --help` show that provider's complete
  usage. `-h` is equivalent. The prefix is `unemu core <id>`; a standalone
  executable supplies its core's executable name. Providers render this
  prefix directly, rather than replacing substrings in a completed document.
- For execution the front end strips exactly `core` and `<id>`, preserving the
  remaining native argument values and their order. The selected provider
  owns all further parsing, including `--` and core-specific options. There
  is no parser fall-through to another core or to top-level commands.
- Empty arguments or a sole `--help`/`-h` write usage to output and return 0.
  Unknown or invalid arguments write a useful diagnostic and usage to errors
  and return 2. Help and parsing failures do no content/storage work. Other
  core-specific informational flags, such as `--version` and `--about`, stay
  with the provider and identify the core, not the front end.
- An unknown core id or a known core without a provider produces a distinct
  front-end diagnostic and status 2. It never silently invokes a default host.
- Status 0 means success, 2 means invalid invocation, and 1 is the default for
  execution or host I/O failure. Existing documented core-specific execution
  statuses can also be returned; the front end forwards the exact `u8`.
  Command execution has one error-reporting owner: the provider formats its
  errors once, rather than returning an error for the front end to print again.
- A write/flush failure must not become success. The provider returns 1 and
  reports the failure on errors when possible; a failed errors stream permits
  only best-effort reporting. It flushes both borrowed streams before returning,
  including after help or failure, without taking ownership of them. A caller
  invoking `usage` directly handles its `io::Error` and flushing itself.
- Calls are synchronous. Parsed state, machines, locks and borrowed I/O do not
  escape `run`. Execution performs the normal machine finish/cleanup duties;
  failure does not promise rollback of persistent writes. Providers never call
  process exit or obtain global stdout/stderr. Hosts own scheduling and any
  host services their selected commands require.

### Host policy is bound at composition

The neutral host seam is the already-bound `dyn CommandLine`: the front end
constructs the core's adapter with its own policy before registering it. The
shared interface neither knows the policy's type nor creates a default host.
There is deliberately no universal `CommandHost` with platform operations,
an `Any` downcast protocol or a serialized request/response language.

Each core's command-line crate exposes a typed factory or constructor taking
the services it actually needs. For the PC this can retain the existing
loader's exact inputs and result. For example, the following is a
**consumer-side sketch in unemupc**, not API in either contract package:

```rust,ignore
// Crate: unemupc (host-side); none of these PC types enter the shared traits.
pub trait MachineLoader {
    /// Prepare a command using caller-owned selection and compatibility policy.
    /// Forward preparation warnings to errors. A failure has no fallback loader.
    fn load(
        &mut self,
        path: &std::path::Path,
        options: assembly::AssemblyOptions,
        search_dirs: &[std::path::PathBuf],
        selection: &FirmwareStore,
        errors: &mut dyn std::io::Write,
    ) -> anyhow::Result<machine_file::LoadedMachine>;
}

pub struct PcCommandLine<'a> { /* borrows the loader */ }

impl<'a> PcCommandLine<'a> {
    /// Bind a loader without discovering directories or opening content.
    pub fn new(loader: &'a mut dyn MachineLoader) -> Self;
}

// PcCommandLine implements unemu_core_files::command::CommandLine.
```

The explicit selection argument preserves the existing `FirmwareStore` intent:
Default uses the host's default, Disabled prevents store lookup, and Root uses
the requested root subject to host checks. Search-directory order and assembly
options remain core-owned command data. The front end's loader closes over its
image store, compatibility table and data/cache roots, then invokes its existing
preparation path. The standalone loader invokes `run::load_machine` and supplies
standalone defaults. A refused or unavailable service is an execution failure;
the provider must not retry using standalone discovery. Check and other
commands that resolve content must use the chosen policy too; broadening the
current run-only loader is PC migration work, not a platform-specific addition
to the shared interface.

This keeps a real typed loader returning `LoadedMachine`, rather than forcing
the front end to interpret PC configuration or the shared contract to name
assembly types. The PC provider and default loader depend only on the core's
crates and the common companion. The front-end loader lives in `cli-pc` and
may depend on front-end services. A command-line provider may be rebuilt per
invocation when policy changes; it is not a process-wide singleton.

`ContentSource` and `ContentReader` already fit verified bytes after their
full SHA-256 and length are known. `Storage` already fits records that outlive
a machine. Decision 0002's `binding_slots`/`compose` fit resolving explicit
template bindings using faithful package facts into a `PreparedConfig`.
Command implementations should reuse those objects wherever they reach the
machine contract; verification, role evidence and storage guarantees remain
unchanged. They do not, however, select a host directory, resolve a local
machine file or choose an image compatible with this front end. They cannot
replace today's preparation closure by themselves. This decision adds no
second content reader, virtual file system or mandatory compose step, and
does not require the existing PC diagnostic runners to be rewritten through
`Core::create` to expose their commands.

### Review choices

The accepted choices are separate provider composition rather than a
host-free command protocol on `Core`; binding typed host services at provider
construction rather than inventing a common host RPC; and one `run` operation
rather than exposing a second public parsed-command lifecycle. Native paths
and the existing typed loader make those the smaller changes. Usage prefix
rendering and help/exit/stream conventions above are shared duties. Empty
arguments and `--help`/`-h` returning usage on output with status 0 are an
intentional addition for the PC migration. Parse failures remain status 2,
matching `unemupc::run` today.

PC legacy aliases and store-only flags can retain their existing policy
profiles, backed by the same parser and executor; the new namespace should
expose the full core command family. Their exact compatibility expectations
must be pinned in consumer tests before migration.

## Alternatives considered

- **A shared registration type.** A `CoreRegistration` wrapper was weighed and
  left out to keep the shared surface small. Pairing, inventory and start-up
  validation belong to front-end composition. The public start-up check validates
  pairs without prescribing ownership or a registry representation.

- **A native command method on `Core`.** Natural discovery through `&dyn Core`,
  but native paths, argument encoding and process I/O would enter the
  host-free package. Making it feature-gated would still violate its boundary
  and pull host concerns into core libraries. Not chosen.
- **A host-free `Core::commands` accepting strings and neutral byte streams.**
  It could remain object-safe and default to absent, and would work for purely
  textual commands. It needs an encoding and path/token resolution protocol
  to preserve native paths, plus a new preparation hook for today's loaders.
  It would force the current host-side command implementations toward a new
  architecture without an existing browser command-line consumer. Not chosen
  for 0.7; reconsider when such a consumer needs commands through `Core` alone.
- **A marker on `CoreDescription` with separate providers.** It would describe
  what a core might offer, not what the executable actually linked. A stale
  marker and missing adapter would disagree. Registration presence is the
  usable capability, so no additional advertisement field is chosen.
- **Only `ContentSource`, `Storage` and content bindings as the host hook.**
  They are the right machine boundary, but assume known identities or supplied
  facts. They cannot express the PC loader's host preparation and typed result
  without further migration. Not chosen as a replacement for that hook.
- **A universal host trait for search paths, image lookup and compatibility.**
  It would freeze application policy or introduce platform vocabulary. An
  erased payload/`Any` variant instead moves checked Rust interfaces into a
  runtime agreement. Typed core-local adapters keep those concerns out of the
  shared API, so neither form is chosen.
- **Spawn the standalone executable.** This depends on installation, subprocess
  I/O and executable versions, bypasses in-process host policy and makes tests
  harder. It is not the requested shared library implementation. Not chosen.
- **Keep `CliPlatform` as the contract, or duplicate PC commands in unemu.**
  `CliPlatform` also serves validators, image compression, recipes and usage
  slots for interleaved top-level commands. Those are front-end extensions,
  not duties of every core command line. Duplication would let diagnostics and
  options drift. Not chosen; legacy adapters can delegate to the shared code.
- **A new command-line crate or a parse/execute object protocol now.** A new
  crate adds another coordinated package where `unemu-core-files` already
  owns the host boundary. A common parsed-command trait adds ownership,
  lifetime and error rules unused by direct dispatch. Neither is needed for
  listing, usage and synchronous execution. Not chosen for 0.7.

## Consequences

Core libraries remain host-free and have no source changes required by this
capability. An embedder linking only `unemu-core-api` has machines but no
command discovery; it must opt into the companion and a provider. Registration
is extra composition work, in return for keeping native host commands out of
`Core`. Commands can perform host I/O, so this interface is not an isolation
boundary. Existing dependency and wasm checks keep their current scope.

For **unemupc**, implement the shared trait in its existing host-side command
crate. Refactor usage to render a supplied prefix; reuse `Command`, parsing,
execution and diagnostic runners in both standalone `run` and the provider.
Wrap the default loader in the standalone entry point. Allow the front end to
bind its typed loader, including the parsed store selection, without making
the PC crate depend on image-store code. Adjust writer bounds where existing
`impl Write` functions cannot accept borrowed trait-object streams. Preserve
documented legacy words, output and statuses, with intentional help additions
tested explicitly. Make host-sensitive check/run paths honour the same chosen
policy. This work belongs in that repository after the shared API is reviewed.

For **unemunes**, do not invent commands or add a host dependency to
`nes-core`. It registers with commands absent. Its eventual host-side command
crate can implement the same trait, using existing content and storage
objects and whatever smaller typed host services it needs. It still updates
its contract pin and implements literal during the coordinated 0.7 migration.

For **unemu-host** (https://github.com/unemu-org/unemu-host), update the API
pin, test-core implements literal and matching version assertion during
coordination. Its session libraries and host-free test core need no provider
or companion dependency. The 0.7 migration guide records these affected sites.

For **unemu**, compose the providers next to its existing core list,
implement `core ls` and explicit id dispatch, and construct the PC provider
with the existing image-store/compatibility-aware loader. Keep `HostSources`
and its data/cache policy on the front-end side. Existing top-level aliases
and `CliPlatform` services may remain, delegating their core operations to
the same PC implementation. The new route adds no PC parser or machine-file
knowledge to `cli-core`.

Phase 2 in **this repository** should add `files/src/command.rs`, export its
public API from `files/src/lib.rs`, and add companion integration tests, for
example `files/tests/command_lines.rs`. Add an opt-in companion `test-support`
feature and `files/src/test_support.rs` with a scripted provider that records
native arguments and the invocation prefix and emits independent output,
errors and chosen statuses, exposing only `ScriptedCommandLine` and
`CommandCall`. Include `command::check_command_pairs` as ordinary public 0.7
companion API for production start-up checks and composition tests, without a
shared registration type. The scripted provider supports
front-end routing tests without linking a real core CLI; it must not make the
API package depend on files. Document optional composition and consumer duties in
`docs/conformance.md`, `README.md`, `docs/embedding.md` and `docs/versioning.md`.

Tests must exercise object-safe calls, a baseline Core with no new methods,
absent providers, mismatched and duplicate ids, empty lists, exact argument
forwarding (including non-UTF-8/native host strings), help without host calls,
prefix rendering, independent streams, write/flush failure and exact exit-code
forwarding. Pairing-check tests run with default features; scripted-provider
tests use the companion test-support feature. Both live in the companion;
front-end dispatch tests belong in unemu. PC consumer tests compare standalone
and embedded parsing/execution, check loader inputs and warning routing, and
prove that host denial cannot fall back to standalone discovery. The existing
downstream compatibility fixture continues to omit all optional operations.

Run the workspace tests with default and all features, formatting, clippy and
rustdoc checks, `scripts/no-dependency.sh`, `scripts/no-host.sh` and its
self-test, plus API-only wasm32-unknown-unknown builds with default and all
features. Keep the existing Linux/macOS/Windows companion CI coverage; add
consumer routing and loader tests during their migrations. The host checks
must not be weakened to accommodate commands.

Phase 2 also updates `CHANGELOG.md`, adds `docs/migration-0.7.md`, bumps
`CONTRACT` to 0.7 and **both** package versions and the companion's API
requirement to 0.7.0 in `Cargo.toml`, `files/Cargo.toml` and `Cargo.lock`.
Update version assertions/fixtures and documentation consistently. The change
is an added optional companion capability; the pre-1.0 minor also requires
coordinated consumer pins and literal implements updates. Keep publish flags
false. Do not invent a release revision: record the reviewed commit for later
consumer coordination. This implementation neither tags nor releases, and
makes no downstream source or pin changes. Consumer migrations follow review
of the shared API.
