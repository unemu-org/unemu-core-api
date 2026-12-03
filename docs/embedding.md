# Depending on the contract

A core and a front end name the crate the same way: by the git URL and the
exact commit of a release tag. Contract 0.7 keeps exact git pins; registry
SemVer requirements are planned for 1.0. The 0.7.0 source is unreleased;
replace the examples' placeholders with the full reviewed 40-hex commit
before use. No tag or release is part of this preparation. See the
[0.7 migration guide](migration-0.7.md) for coordinated consumer changes and
the earlier migration guides when starting before 0.6.

```toml
unemu-core-api = { version = "0.7", git = "https://github.com/unemu-org/unemu-core-api", rev = "<reviewed 40-hex commit>" }
```

- An exact revision, never a branch and never a tag name: a tag can be
  moved.
- Never a `path` dependency in a committed manifest: it breaks CI and
  every other checkout. Never a copy of the source.
- For local work, a gitignored `.cargo/config.toml`:

  ```toml
  [patch."https://github.com/unemu-org/unemu-core-api"]
  unemu-core-api = { path = "<your checkout>" }
  # Only when you depend on it too:
  unemu-core-files = { path = "<your checkout>/files" }
  ```

- A core's or a front end's tests may enable the feature `test-support`
  (a storage and content in memory) in `[dev-dependencies]`, on the same
  URL and revision. A library never enables it for its users.

## Storage and content over host files

The contract hands storage and content to a core as objects
(`Storage`, `Record`, `ContentReader`). `unemu-core-files`, the second
crate of this repository, is those objects over host files:
`FileStorage` and `FileContent`.

- **Who links it:** a front end, and a core's own command line, which is
  a front end of one core and lives in a crate of its own. Both name it
  by the same URL and revision as the contract:

  ```toml
  unemu-core-files = { version = "0.7", git = "https://github.com/unemu-org/unemu-core-api", rev = "<same reviewed 40-hex commit>" }
  ```

- **Who never links it:** a core library. A core takes the objects the
  front end hands to `Core::create`, so it builds and runs where there
  are no files, and an embedder with its own storage (a database, a
  browser's storage) leaves this crate out.
- A record is one file of the storage's directory, named after the
  record; the crate's documentation states the lock, the durability on
  each host and how Windows device names (`con`, `nul`) are mapped.

## Optional command providers (0.7)

A command-line crate links `unemu-core-files::command::{CommandIo, CommandLine}`
and the core's own crates. A core library implementing `Core` never links the
companion. Pairing is front-end composition: a caller may keep an optional
provider beside each `&dyn Core`, without a shared registration wrapper.
Provider absence means that executable offers no commands for that core.
Every provider's `core_id()` equals the `CoreDescription::id` of its paired
compiled-in core; ids are unique, and a mismatch or duplicate fails at start-up.
Call `unemu_core_files::command::check_command_pairs(&[(&core, &provider)])`
at start-up over the compiled-in pairs and fail start-up on error. This public
0.7 companion function requires no feature and rejects mismatched or duplicate
paired ids with `ErrorKind::Usage`. The front end checks inventory membership,
unpaired core ids and contract versions separately. `core ls` lists only
available providers; unknown ids and known cores without commands produce
distinct diagnostics.

Construct the provider with a typed loader or other core-local host services.
The provider's crate never depends on the front end's image store or policy
types. The front-end adapter closes over those services; the standalone
binary supplies its default implementation. Host refusal cannot fall back to
standalone discovery. ContentSource/ContentReader, Storage and the 0.6 binding
operations keep their existing roles; they do not choose host search roots or
the compatibility policy of a stored image.

Strip only the front-end routing words, pass the remaining `OsString` values
unchanged, and provide separate borrowed output/error streams. Supply
`unemu core <id>` as the usage prefix (the standalone binary supplies its name).
The provider owns help, parsing and error formatting, returns its exit status,
and flushes both streams. The front end forwards the exact `u8`, with no second
error print or process exit inside the provider. See
[conformance](conformance.md#optional-core-command-lines-07) for the full duties.

For scripted dispatch tests, opt into the companion's independent
`test-support` feature in dev-dependencies:

```toml
[dev-dependencies]
unemu-core-files = { version = "0.7", git = "https://github.com/unemu-org/unemu-core-api", rev = "<same reviewed 40-hex commit>", features = ["test-support"] }
```

This feature exposes only `ScriptedCommandLine` and `CommandCall`.
The scripted provider queues expected arguments, output/error bytes and exit
statuses, records argument values and prefixes, and handles help and stream
failures. Composition tests use the same public `command::check_command_pairs`
function that production code calls at start-up.

## One copy in every build

Cargo builds one copy of a git dependency for one URL and one revision.
Two revisions are two different crates with the same name, and a core
built against one does not implement the `Core` trait of the other. A
front end and every core it links therefore pin the same revision. When
they do not, the build fails at the line where the front end lists the
core.

At start-up a front end checks each core by value:
`CONTRACT.drives(core.description().implements)`. `implements` is a
literal the core's author writes, never the `CONTRACT` constant, because
the constant follows whichever copy Cargo resolved. A front end keeps a
test that every compiled-in core passes this check.

## Moving to a new release

1. The release is tagged here.
2. Each core re-pins, updates its `implements` literal and its code, and
   names its resulting revision.
3. The front end moves the contract's pin and every core's pin in one
   commit.

A core that has not re-pinned blocks step 3, not the other cores.
