// SPDX-License-Identifier: MIT OR Apache-2.0
//! Consumer-side command composition and routing through the public API.

use unemu_core_files::command::CommandIo;

#[test]
fn companion_package_version_matches_the_contract() {
    assert_eq!(env!("CARGO_PKG_VERSION"), "0.7.0");
    assert_eq!(
        unemu_core_api::CONTRACT,
        unemu_core_api::ContractVersion::new(0, 7)
    );
}

#[test]
fn command_streams_are_borrowed_and_independent() {
    let mut output = Vec::new();
    let mut errors = Vec::new();
    let io = CommandIo::new(&mut output, &mut errors);
    io.output.write_all(b"result").unwrap();
    io.errors.write_all(b"warning").unwrap();
    assert_eq!(output, b"result");
    assert_eq!(errors, b"warning");
}

mod pairing {
    use super::*;
    use std::ffi::OsString;
    use std::io::{self, Write};
    use unemu_core_api::{
        ContractVersion, Core, CoreDescription, CreateRequest, Error, ErrorKind, Machine,
    };
    use unemu_core_files::command::{check_command_pairs, CommandLine};

    struct BareCore(CoreDescription);

    impl BareCore {
        fn new(id: &'static str) -> Self {
            Self(CoreDescription::new(
                ContractVersion::new(0, 7),
                id,
                "Test core without optional methods",
                "1.0.0",
            ))
        }
    }

    impl Core for BareCore {
        fn description(&self) -> &CoreDescription {
            &self.0
        }

        fn create(&self, _: &CreateRequest<'_>) -> Result<Box<dyn Machine>, Error> {
            Err(Error::new(ErrorKind::Unsupported, "test core"))
        }
    }

    struct Provider(&'static str);

    impl CommandLine for Provider {
        fn core_id(&self) -> &str {
            self.0
        }

        fn usage(&self, _: &str, _: &mut dyn Write) -> io::Result<()> {
            panic!("start-up validation must not call usage")
        }

        fn run(&mut self, _: &[OsString], _: &str, _: &mut CommandIo<'_>) -> u8 {
            panic!("start-up validation must not run a command")
        }
    }

    #[test]
    fn pairing_is_optional_and_valid_pairs_do_not_execute_commands() {
        let core = BareCore::new("first");
        let other = BareCore::new("second");
        let provider = Provider("first");
        let second = Provider("second");
        check_command_pairs(&[]).unwrap();
        check_command_pairs(&[(&core, &provider)]).unwrap();
        check_command_pairs(&[(&core, &provider), (&other, &second)]).unwrap();
        // A core without commands retains the existing host-free default methods.
        assert_eq!(
            (&other as &dyn Core)
                .validate(
                    "anything",
                    unemu_core_api::ConfigDocument::new("text/plain", b"")
                )
                .unwrap_err()
                .kind,
            ErrorKind::Unsupported
        );
    }

    #[test]
    fn pairing_rejects_mismatches_and_distinct_cores_with_duplicate_ids() {
        let core = BareCore::new("first");
        let duplicate = BareCore::new("first");
        let provider = Provider("first");
        let wrong = Provider("wrong");
        let error = check_command_pairs(&[(&core, &wrong)]).unwrap_err();
        assert_eq!(error.kind, ErrorKind::Usage);
        assert!(error.to_string().contains("first"));
        assert!(error.to_string().contains("wrong"));
        let error =
            check_command_pairs(&[(&core, &provider), (&duplicate, &provider)]).unwrap_err();
        assert_eq!(error.kind, ErrorKind::Usage);
        assert!(error.to_string().contains("duplicate"));
        assert!(error.to_string().contains("first"));
    }

    #[test]
    fn pairing_checks_the_entire_list() {
        let first = BareCore::new("first");
        let second = BareCore::new("second");
        let provider = Provider("first");
        let wrong = Provider("wrong");
        assert_eq!(
            check_command_pairs(&[(&first, &provider), (&second, &wrong)])
                .unwrap_err()
                .kind,
            ErrorKind::Usage
        );
    }
}

#[cfg(feature = "test-support")]
mod support {
    use super::*;
    use std::cell::Cell;
    use std::ffi::OsString;
    use std::io::{self, Write};
    use std::rc::Rc;
    use unemu_core_files::command::CommandLine;
    use unemu_core_files::test_support::ScriptedCommandLine;

    #[test]
    fn trait_object_execution_preserves_native_arguments_streams_and_every_status() {
        let mut provider = ScriptedCommandLine::new("core", "run FILE");
        let mut args = vec!["run".into(), "--".into(), OsString::new(), "FILE".into()];
        #[cfg(unix)]
        {
            use std::os::unix::ffi::OsStringExt;
            args.push(OsString::from_vec(b"native-\xff".to_vec()));
        }
        #[cfg(windows)]
        {
            use std::os::windows::ffi::OsStringExt;
            args.push(OsString::from_wide(&[0xD800]));
        }
        for status in 0..=u8::MAX {
            provider.push(
                args.clone(),
                b"result\0".to_vec(),
                b"warning\n".to_vec(),
                status,
            );
            let mut output = Vec::new();
            let mut errors = Vec::new();
            let command: &mut dyn CommandLine = &mut provider;
            assert_eq!(command.core_id(), "core");
            assert_eq!(
                command.run(
                    &args,
                    "unemu core core",
                    &mut CommandIo::new(&mut output, &mut errors)
                ),
                status
            );
            assert_eq!(output, b"result\0");
            assert_eq!(errors, b"warning\n");
            assert_eq!(provider.calls().last().unwrap().args(), args);
            assert_eq!(
                provider.calls().last().unwrap().invocation(),
                "unemu core core"
            );
        }
        assert_eq!(provider.pending(), 0);
        assert_eq!(provider.calls().len(), 256);
    }

    #[test]
    fn help_and_invalid_arguments_do_not_consume_execution_steps() {
        let args = vec!["run".into()];
        let mut provider = ScriptedCommandLine::new("core", "run");
        provider.push(args.clone(), b"executed".to_vec(), vec![], 0);
        for help in [vec![], vec!["--help".into()], vec!["-h".into()]] {
            let mut output = Vec::new();
            let mut errors = Vec::new();
            assert_eq!(
                provider.run(&help, "core", &mut CommandIo::new(&mut output, &mut errors)),
                0
            );
            assert_eq!(output, b"usage: core run\n");
            assert!(errors.is_empty());
            assert_eq!(provider.pending(), 1);
        }
        let mut output = Vec::new();
        let mut errors = Vec::new();
        assert_eq!(
            provider.run(
                &["--help".into(), "extra".into()],
                "unemu core core",
                &mut CommandIo::new(&mut output, &mut errors)
            ),
            2
        );
        assert!(output.is_empty());
        assert_eq!(
            errors,
            b"unknown or unexpected command arguments\nusage: unemu core core run\n"
        );
        assert_eq!(provider.pending(), 1);
        assert_eq!(
            provider.run(&args, "core", &mut CommandIo::new(&mut output, &mut errors)),
            0
        );
        assert_eq!(output, b"executed");
        assert_eq!(provider.pending(), 0);
    }

    #[test]
    fn usage_renders_the_prefix_without_rewriting_core_names_in_the_suffix() {
        let provider = ScriptedCommandLine::new("core", "run core-file");
        let mut standalone = Vec::new();
        let mut embedded = Vec::new();
        let command: &dyn CommandLine = &provider;
        command.usage("core", &mut standalone).unwrap();
        command.usage("unemu core core", &mut embedded).unwrap();
        assert_eq!(standalone, b"usage: core run core-file\n");
        assert_eq!(embedded, b"usage: unemu core core run core-file\n");
        assert!(provider.calls().is_empty());
    }

    struct FaultyStream {
        bytes: Vec<u8>,
        fail_write: bool,
        fail_flush: bool,
        flushes: usize,
    }

    impl Write for FaultyStream {
        fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
            if self.fail_write {
                return Err(io::Error::other("planted write failure"));
            }
            self.bytes.extend_from_slice(bytes);
            Ok(bytes.len())
        }

        fn flush(&mut self) -> io::Result<()> {
            self.flushes += 1;
            if self.fail_flush {
                return Err(io::Error::other("planted flush failure"));
            }
            Ok(())
        }
    }

    fn stream(fail_write: bool, fail_flush: bool) -> FaultyStream {
        FaultyStream {
            bytes: vec![],
            fail_write,
            fail_flush,
            flushes: 0,
        }
    }

    #[test]
    fn every_run_path_flushes_both_streams_and_io_failure_overrides_the_status() {
        // Exercise both streams independently and together, on execution, help
        // and parsing failure. A failed output must still flush diagnostics.
        for failure_mask in 0..16 {
            for args in [vec!["run".into()], vec![], vec!["invalid".into()]] {
                let mut provider = ScriptedCommandLine::new("core", "run");
                provider.push(vec!["run".into()], b"out".to_vec(), b"err".to_vec(), 73);
                let mut output = stream(failure_mask & 1 != 0, failure_mask & 2 != 0);
                let mut errors = stream(failure_mask & 4 != 0, failure_mask & 8 != 0);
                let status =
                    provider.run(&args, "core", &mut CommandIo::new(&mut output, &mut errors));
                assert_eq!(output.flushes, 1);
                assert_eq!(errors.flushes, 1);
                let expected = if output.fail_flush
                    || errors.fail_flush
                    || (output.fail_write && args != [OsString::from("invalid")])
                    || (errors.fail_write && !args.is_empty())
                {
                    1
                } else if args.is_empty() {
                    0
                } else if args == [OsString::from("invalid")] {
                    2
                } else {
                    73
                };
                assert_eq!(
                    status, expected,
                    "failure mask {failure_mask}, args {args:?}"
                );
                if status == 1 && !errors.fail_write && !errors.fail_flush {
                    assert!(String::from_utf8_lossy(&errors.bytes).contains("failed"));
                }
            }
        }
        let provider = ScriptedCommandLine::new("core", "run");
        assert!(provider.usage("core", &mut stream(true, false)).is_err());
    }

    #[test]
    fn a_provider_can_borrow_local_host_policy_without_send_or_sync() {
        struct LocalProvider<'a> {
            host: &'a Rc<Cell<u8>>,
            script: ScriptedCommandLine,
        }

        impl CommandLine for LocalProvider<'_> {
            fn core_id(&self) -> &str {
                self.script.core_id()
            }
            fn usage(&self, invocation: &str, output: &mut dyn Write) -> io::Result<()> {
                self.script.usage(invocation, output)
            }
            fn run(&mut self, args: &[OsString], invocation: &str, io: &mut CommandIo<'_>) -> u8 {
                self.script
                    .push(args.to_vec(), vec![], vec![], self.host.get());
                self.script.run(args, invocation, io)
            }
        }

        let host = Rc::new(Cell::new(73));
        let mut provider = LocalProvider {
            host: &host,
            script: ScriptedCommandLine::new("core", "run"),
        };
        let command: &mut dyn CommandLine = &mut provider;
        let mut output = Vec::new();
        let mut errors = Vec::new();
        assert_eq!(
            command.run(
                &["run".into()],
                "core",
                &mut CommandIo::new(&mut output, &mut errors)
            ),
            73
        );
        host.set(19);
        assert_eq!(
            command.run(
                &["run".into()],
                "core",
                &mut CommandIo::new(&mut output, &mut errors)
            ),
            19
        );
    }
}
