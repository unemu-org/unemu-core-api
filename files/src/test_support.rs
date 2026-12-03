// SPDX-License-Identifier: MIT OR Apache-2.0
//! Command-line fixtures for front-end tests (since 0.7).
//!
//! Available with this companion's opt-in `test-support` feature. No real
//! core commands, files or host services are invoked. The API crate's separate
//! feature of the same name is neither required nor enabled by this feature.

use crate::command::{CommandIo, CommandLine};
use std::collections::VecDeque;
use std::ffi::OsString;
use std::io::{self, Write};

/// An owned recording of a [`ScriptedCommandLine::run`] invocation.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CommandCall {
    args: Vec<OsString>,
    invocation: String,
}

impl CommandCall {
    /// Exact native argument values, copied without converting to text.
    pub fn args(&self) -> &[OsString] {
        &self.args
    }

    /// The display prefix supplied by the caller.
    pub fn invocation(&self) -> &str {
        &self.invocation
    }
}

struct Step {
    args: Vec<OsString>,
    output: Vec<u8>,
    errors: Vec<u8>,
    status: u8,
}

/// A scripted provider for routing, I/O and exit-status tests through trait objects.
///
/// [`Self::push`] queues expected native arguments with independent result and
/// diagnostic bytes and a status. Only an exact match consumes the next step.
/// Empty args and a sole `--help`/`-h` print usage and consume no step; unmatched
/// args print a diagnostic and usage to errors and return 2. All run calls,
/// including help and refusals, are recorded. Direct usage calls are not.
/// Stream failures return 1, with both streams flushed on every run return.
pub struct ScriptedCommandLine {
    core_id: String,
    usage: String,
    steps: VecDeque<Step>,
    calls: Vec<CommandCall>,
}

impl ScriptedCommandLine {
    /// Start an empty script. Usage renders as `usage: {invocation} {usage}\n`.
    /// `core_id` is the paired core's id; `usage` is the command suffix.
    pub fn new(core_id: impl Into<String>, usage: impl Into<String>) -> Self {
        Self {
            core_id: core_id.into(),
            usage: usage.into(),
            steps: VecDeque::new(),
            calls: Vec::new(),
        }
    }

    /// Queue a command's exact arguments, result bytes, diagnostic bytes and status.
    /// Help is handled before scripts; queue only execution commands here.
    pub fn push(&mut self, args: Vec<OsString>, output: Vec<u8>, errors: Vec<u8>, status: u8) {
        self.steps.push_back(Step {
            args,
            output,
            errors,
            status,
        });
    }

    /// Calls in execution order, including help and unmatched arguments.
    pub fn calls(&self) -> &[CommandCall] {
        &self.calls
    }

    /// Number of expected commands not yet consumed.
    pub fn pending(&self) -> usize {
        self.steps.len()
    }

    fn execute(
        &mut self,
        args: &[OsString],
        invocation: &str,
        io: &mut CommandIo<'_>,
    ) -> io::Result<u8> {
        if args.is_empty() || matches!(args, [arg] if arg == "--help" || arg == "-h") {
            self.usage(invocation, io.output)?;
            return Ok(0);
        }
        if !self.steps.front().is_some_and(|step| step.args == args) {
            writeln!(io.errors, "unknown or unexpected command arguments")?;
            self.usage(invocation, io.errors)?;
            return Ok(2);
        }
        let step = self.steps.pop_front().expect("the front step matched");
        io.output.write_all(&step.output)?;
        io.errors.write_all(&step.errors)?;
        Ok(step.status)
    }
}

impl CommandLine for ScriptedCommandLine {
    fn core_id(&self) -> &str {
        &self.core_id
    }

    fn usage(&self, invocation: &str, output: &mut dyn Write) -> io::Result<()> {
        writeln!(output, "usage: {invocation} {}", self.usage)
    }

    fn run(&mut self, args: &[OsString], invocation: &str, io: &mut CommandIo<'_>) -> u8 {
        self.calls.push(CommandCall {
            args: args.to_vec(),
            invocation: invocation.to_owned(),
        });
        let mut status = match self.execute(args, invocation, io) {
            Ok(status) => status,
            Err(error) => {
                let _ = writeln!(io.errors, "command I/O failed: {error}");
                1
            }
        };
        if let Err(error) = io.output.flush() {
            let _ = writeln!(io.errors, "command output flush failed: {error}");
            status = 1;
        }
        if io.errors.flush().is_err() {
            status = 1;
        }
        status
    }
}
