# Moving to contract 0.7

Contract 0.7 adds optional host-side command providers in `unemu-core-files`.
`unemu-core-api` remains dependency-free and host-free; no Core/Machine method
or description gains a duty. Both packages are 0.7.0 and CONTRACT is 0.7.
Before 1.0, `ContractVersion::drives` still requires equal minors, so all
consumers coordinate even when they offer no commands.

This source is unreleased. No tag, release or downstream edit is part of this
change. After review, use the actual full reviewed commit for all contract
pins and update consumer lockfiles; do not use a branch, a movable tag or an
invented release revision. See [embedding](embedding.md) for local overrides
and the one-copy rule. A core states literal `ContractVersion::new(0, 7)`,
never the resolved CONTRACT constant. Earlier migration guides still apply
when starting before 0.6.

## Shared interface and composition

Only host-side crates opt into
`unemu_core_files::command::{CommandIo, CommandLine}`. There is no shared
registration type: the front end pairs providers with compiled-in `&dyn Core`
objects using its own representation. A provider's `core_id()` must equal its
paired core's `CoreDescription::id`; ids must be unique, and mismatches or
duplicates fail at start-up. Call the public
`unemu_core_files::command::check_command_pairs` over the compiled-in pairs;
this 0.7 companion API requires no feature and returns Usage for mismatched
or duplicate paired ids. Check inventory membership, unpaired core ids and
contract versions separately. Omitted providers
are absent capabilities. Existing core implementations compile without adding
methods or companion dependencies.

Share parsing, command execution and diagnostics between a standalone binary
and `unemu core <id> <command>`. Bind caller-owned typed host services when
constructing the provider. The common trait does not know image-store policy,
search paths, application versions or core-specific loader result types.
Standalone defaults belong in its binary; the front end keeps its own host
policy. A denied/unavailable service never triggers standalone discovery.
Continue using ContentSource/ContentReader, Storage and content bindings where
they already fit; none replaces host preparation before identities are known.

Providers render a caller-supplied prefix, accept native arguments excluding
argv[0]/routing words, use independent borrowed output/error streams and return
an exact `u8` without exiting the process. Empty args and a sole `--help`/`-h`
print usage on output with status 0. Invalid args print a diagnostic and usage
on errors with status 2. Execution failures default to 1; documented other
statuses are forwarded unchanged. Flush both streams on every run return;
write/flush failure returns 1 with best-effort diagnostics. Direct usage calls
return `io::Error`, leaving flushing to their caller.

## unemupc

In [unemupc](https://github.com/unemu-org/unemupc), update contract pins and the
PC CoreDescription implements literal. Keep the host-free core library free
of a dependency on the companion. Its existing host-side `unemupc` crate
implements CommandLine and reuses Command, parsing and execution for both
entry points. Refactor usage/machine_usage rendering to take the invocation
prefix directly; do not replace all occurrences of an executable's name.

Bind a typed loader preserving the current `execute_with_loader` preparation
path. It must carry parsed store selection (Default, Disabled or explicit root),
search-directory order, assembly options and warning output. Standalone run
uses its own default loader; unemu supplies its image-store and compatibility
aware loader. Cover host-sensitive check/run paths, and keep front-end service
dependencies out of this crate. The PC adapter sketch in decision 0003 is
consumer guidance, not an API type in either contract package.

Adapt `impl Write` bounds where needed to accept borrowed trait-object streams.
Keep legacy words, diagnostics and exit statuses, including parse status 2.
Empty args already show usage; `--help` and `-h` success are intentional
additions. Existing standalone/front-end store-option policy profiles may
remain behind the same parser and executor. Pin their behavior with consumer
tests alongside diagnostic options, loader arguments and warnings, execution
parity, failed streams and refusal without default-host fallback.

## unemunes

In [unemunes](https://github.com/unemu-org/unemunes), update
`crates/nes-core/Cargo.toml`'s contract pin, the core's implements literal and
affected version assertions. The inspected workspace has no executable target
or implemented command line, despite the README's description. Do not invent
one or add a companion dependency to `nes-core` for this migration. It has no
provider and remains available through the normal machine contract. A future
host-side command crate may implement the trait with its own typed services.

## unemu-host

[unemu-host](https://github.com/unemu-org/unemu-host) is affected by version
coordination, not by the command interface. Its workspace Cargo.toml pins the
API; update that pin and lockfile, the `crates/test-core/src/lib.rs`
CoreDescription literal and the assertion in
`crates/test-core/tests/contract/honest.rs`. Consumers of machine-view and
unemu-test-core must resolve the same API revision as their real cores.
Keep the test core host-free; no companion dependency or command provider is
required. Existing session behavior, content/storage objects and lifecycle
rules do not change. Run its existing session and contract conformance tests
with the coordinated dependency graph.

## unemu

In [unemu](https://github.com/unemu-org/unemu), coordinate API/companion pins,
PC/NES revisions and the migrated unemu-host revision in one dependency graph.
Update lockfiles, local test-core implements literals where present and
version acceptance/refusal assertions. Check every compiled-in core with
CONTRACT.drives before exposing it.

Compose providers beside the existing core list. At start-up, call
`unemu_core_files::command::check_command_pairs` over its compiled-in
`(core, provider)` pairs and fail start-up if it reports mismatched or duplicate
ids. No test feature is needed for this production check. Validate unpaired
core ids and inventory membership separately. Add `core ls` (providers sorted
by core id; empty succeeds) and explicit id dispatch. Unknown ids and known cores without commands get
distinct diagnostics and status 2. Strip exactly the routing words, pass the
remaining OsString values unchanged, and supply `unemu core <id>` as the usage
prefix. Never offer an invalid routed command to another parser.

In cli-pc, construct the PC provider with the existing loader that prepares
through the image store, ordered search roots and compatibility table.
HostSources, default data/cache roots and stored-image checks stay in the
front end. The neutral cli-core gains no PC parser or machine-file knowledge.
Legacy top-level aliases and other CliPlatform services can remain while
delegating core commands to the shared PC implementation. Forward the returned
status exactly and leave error formatting to the provider.

For scripted tests, add the companion's independent `test-support` feature in
dev-dependencies at the same reviewed revision. It exposes only
`ScriptedCommandLine` and `CommandCall`. The scripted provider queues expected
native arguments with output, errors and status, records prefixes/arguments
and handles help and stream failure. Composition tests call the public
`command::check_command_pairs`, just as production start-up does. Use the
scripted provider for routing, absent support, independent streams, all exit
statuses and native path tests without linking a real command line. Run real
PC adapter tests separately to verify host policy preservation.

The [accepted decision](decisions/0003-core-command-lines.md) and
[conformance rules](conformance.md#optional-core-command-lines-07) state the
complete duties. Companion tests run on Linux, macOS and Windows; the API-only
host/dependency checks and wasm builds keep their scope unchanged.
