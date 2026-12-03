// SPDX-License-Identifier: MIT OR Apache-2.0
//! Optional core command lines (since contract 0.7).
//!
//! A front end pairs providers with its compiled-in cores. Every provider's
//! [`CommandLine::core_id`] must equal its core's
//! [`unemu_core_api::CoreDescription::id`]; ids must be unique. A mismatch or
//! duplicate fails at start-up, before dispatch. Call [`check_command_pairs`]
//! over the compiled-in pairs to check this. No provider means commands
//! are absent in this executable; no `Core` method or description changes.
//!
//! The caller checks contract compatibility separately. It lists providers
//! for `unemu core ls`, renders usage for one core, and strips exactly `core`
//! and the selected id before forwarding arguments. Unknown ids and cores
//! without providers get distinct diagnostics and exit status 2. There is no
//! parser fall-through. The front end forwards the exact returned `u8`.
//!
//! A core's host-side command crate implements this interface, sharing its
//! parser and executor with its standalone binary. The provider is constructed
//! with caller-owned host policy: content selection, compatibility checks,
//! data/cache roots and typed loader hooks remain outside this interface.
//! The standalone binary binds its own default host. A refused service never
//! falls back to standalone discovery. Existing content and storage objects
//! retain their guarantees; this interface adds no host service protocol.
//!
//! Native arguments and borrowed streams belong in this companion, not in
//! the host-free API or core library. Providers need not be `Send` or `Sync`.

use std::collections::BTreeSet;
use std::ffi::OsString;
use std::io::{self, Write};
use unemu_core_api::{Core, Error, ErrorKind};

/// Streams borrowed for one command (since 0.7).
///
/// Results go to [`Self::output`]; warnings, stop reports and errors go to
/// [`Self::errors`]. The provider uses exactly these streams, never discovers
/// process streams, and neither closes them nor retains their borrows.
#[non_exhaustive]
pub struct CommandIo<'a> {
    /// The command's result stream.
    pub output: &'a mut dyn Write,
    /// The command's diagnostic stream.
    pub errors: &'a mut dyn Write,
}

impl<'a> CommandIo<'a> {
    /// Borrow exactly these streams without discovering process streams.
    pub fn new(output: &'a mut dyn Write, errors: &'a mut dyn Write) -> Self {
        Self { output, errors }
    }
}

/// One core's command line, bound to the caller's host policy (since 0.7).
///
/// Support is optional: an executable can omit a provider for any core. The
/// command vocabulary stays with the core; shared duties cover routing,
/// usage, streams and exit status. Calls are synchronous on the calling thread.
/// No parsed command, machine, lock or borrowed I/O escapes execution; normal
/// machine finish/cleanup duties apply, without promising persistent rollback.
pub trait CommandLine {
    /// Stable [`unemu_core_api::CoreDescription::id`] of the paired core.
    ///
    /// Constant for this provider's lifetime. This is a core id, not a platform
    /// id or executable path. The front end checks matching and unique ids at
    /// start-up, separately from contract compatibility.
    fn core_id(&self) -> &str;

    /// Write complete usage using `invocation` as the displayed command prefix.
    ///
    /// The caller supplies e.g. `unemupc` or `unemu core unemupc`. Render that
    /// prefix directly, never by replacing substrings in completed usage text.
    /// It is display-only, never parsed as arguments. Do no content resolution,
    /// storage acquisition or host discovery. Return stream failures directly;
    /// a caller invoking this method itself handles errors and flushing.
    fn usage(&self, invocation: &str, output: &mut dyn Write) -> io::Result<()>;

    /// Parse and execute this core's arguments using its bound host policy.
    ///
    /// `args` excludes `argv[0]` and front-end routing words. Preserve native
    /// argument values and order, including non-UTF-8 paths. `invocation` has
    /// the display-only meaning specified by [`Self::usage`]. The provider owns
    /// all further parsing, including `--` and core-specific flags.
    ///
    /// Empty arguments or a sole `--help`/`-h` write usage to output and return
    /// 0. Invalid/unknown arguments write a useful diagnostic and usage to
    /// errors and return 2. Neither help nor parsing failure performs content
    /// or storage work. Core-specific informational flags identify the core.
    ///
    /// Return 0 for success, 2 for invalid invocation, and 1 by default for
    /// execution/host I/O failure. Documented core-specific execution statuses
    /// may also be returned. Format errors once here, using only `io`; never
    /// obtain global streams or exit the process. The caller forwards the
    /// exact `u8` without printing the same error again.
    ///
    /// Flush both streams before every return, including help and failure.
    /// Any write/flush failure returns 1; report it on errors when possible,
    /// with best-effort reporting if that stream fails. Do not retain borrowed
    /// streams or arguments after this call.
    fn run(&mut self, args: &[OsString], invocation: &str, io: &mut CommandIo<'_>) -> u8;
}

/// Check command-provider pairs at front-end start-up (since 0.7).
///
/// Every provider id must equal its paired `CoreDescription::id`, and paired
/// ids must be unique. Empty input succeeds. Return `ErrorKind::Usage` with
/// the offending ids on mismatch or duplication. No usage, commands or host
/// services are called, and neither object is changed.
///
/// This checks only the supplied pairs. The front end still ensures these
/// cores belong to its compiled-in inventory, checks uniqueness of unpaired
/// cores too, checks contract versions separately, and fails at start-up if
/// composition is invalid. Call this before listing or executing commands.
/// This public check requires no feature; no shared registration type is needed.
pub fn check_command_pairs(pairs: &[(&dyn Core, &dyn CommandLine)]) -> Result<(), Error> {
    let mut ids = BTreeSet::new();
    for (core, provider) in pairs {
        let id = core.description().id;
        let provider_id = provider.core_id();
        if provider_id != id {
            return Err(Error::new(
                ErrorKind::Usage,
                format!("command provider id {provider_id:?} does not match core id {id:?}"),
            ));
        }
        if !ids.insert(id) {
            return Err(Error::new(
                ErrorKind::Usage,
                format!("duplicate command core id {id:?}"),
            ));
        }
    }
    Ok(())
}
