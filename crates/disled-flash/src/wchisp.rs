// SPDX-License-Identifier: GPL-3.0-or-later
// SPDX-FileCopyrightText: 2026 The Disled contributors

//! The wchisp flasher, GPL-2.0, which this code cannot link: it runs as a separate
//! program, read through its log lines. Those below are of the version that the app ships.

use std::ffi::OsStr;
use std::io::{self, BufRead, BufReader};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::thread;
use std::time::Duration;

use serde::Serialize;

/// Start of the name wchisp gives the lamp's chip, `CH32V203G6U6[0x3619]`.
const CHIP: &str = "CH32V203";
/// How often the wait for the bootloader probes.
pub const POLL: Duration = Duration::from_secs(1);
/// Failed probes in a row before the wait for the bootloader gives up.
const PROBE_FAILURES: u32 = 5;

/// File name of the program.
pub const PROGRAM: &str = if cfg!(windows) {
    "wchisp.exe"
} else {
    "wchisp"
};

/// What `wchisp probe` found on USB.
#[derive(Debug, PartialEq, Eq)]
pub enum Probe {
    /// No WCH bootloader.
    Nothing,
    /// One bootloader, opened, with the name of its chip.
    Ready(String),
    /// Several bootloaders, so which one is the lamp is unknown.
    Several,
    /// On Windows, the bootloader has no WinUSB driver.
    DriverMissing,
    /// On Linux, the user may not open the bootloader, for lack of the udev
    /// rule.
    NoPermission,
}

/// Steps of a flash.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "snake_case")]
pub enum Stage {
    Erasing,
    Writing,
    Verifying,
    Restarting,
}

/// A wchisp program.
#[derive(Debug)]
pub struct Wchisp {
    program: PathBuf,
}

impl Wchisp {
    /// A path, or a bare name that the PATH resolves.
    pub fn new(program: impl Into<PathBuf>) -> Self {
        Self {
            program: program.into(),
        }
    }

    pub fn program(&self) -> &Path {
        &self.program
    }

    /// Returns whether wchisp succeeded, and all it said, its errors included.
    fn run(
        &self,
        arguments: &[&OsStr],
        mut on_line: impl FnMut(&str),
    ) -> io::Result<(bool, String)> {
        let (output, both) = io::pipe()?;
        let mut command = Command::new(&self.program);
        // Plain log lines, without color codes.
        command
            .args(arguments)
            .env("NO_COLOR", "1")
            .stdin(Stdio::null())
            .stdout(both.try_clone()?)
            .stderr(both);
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            // Without it, a console program started by a GUI app opens a
            // console window.
            const CREATE_NO_WINDOW: u32 = 0x0800_0000;
            command.creation_flags(CREATE_NO_WINDOW);
        }
        let mut child = command.spawn()?;
        // With it go our ends of the pipe, whose reading then ends with wchisp.
        drop(command);
        let mut text = String::new();
        for line in BufReader::new(output).split(b'\n') {
            let line = line?;
            let line = String::from_utf8_lossy(&line);
            on_line(&line);
            text.push_str(&line);
            text.push('\n');
        }
        Ok((child.wait()?.success(), text))
    }

    fn succeed(&self, arguments: &[&OsStr], on_line: impl FnMut(&str)) -> Result<String, String> {
        match self.run(arguments, on_line).map_err(cannot_run)? {
            (true, text) => Ok(text),
            (false, text) => Err(failure(&text)),
        }
    }

    /// Such as `wchisp X.Y.Z`. Fails when the program cannot run.
    pub fn version(&self) -> Result<String, String> {
        let text = self.succeed(&["--version".as_ref()], |_| {})?;
        Ok(text.trim().to_owned())
    }

    /// Looks for WCH bootloaders and opens the one it finds.
    pub fn probe(&self) -> Result<Probe, String> {
        let (_, text) = self.run(&["probe".as_ref()], |_| {}).map_err(cannot_run)?;
        parse_probe(&text)
    }

    /// Probes every `POLL` until the lamp's bootloader shows up, and returns
    /// the name of its chip. Fails after `PROBE_FAILURES` failed probes in a
    /// row, and returns None once `cancelled`. `waiting` hears what holds it up.
    pub fn wait_for_bootloader(
        &self,
        cancelled: impl Fn() -> bool,
        mut waiting: impl FnMut(&Probe),
    ) -> Result<Option<String>, String> {
        let mut previous = None;
        let mut failures = 0;
        while !cancelled() {
            match self.probe() {
                Ok(Probe::Ready(chip)) if chip.starts_with(CHIP) => return Ok(Some(chip)),
                Ok(probe) => {
                    failures = 0;
                    if settled(&probe, previous.as_ref()) {
                        waiting(&probe);
                    }
                    previous = Some(probe);
                }
                Err(error) => {
                    failures += 1;
                    if failures >= PROBE_FAILURES {
                        return Err(error);
                    }
                }
            }
            thread::sleep(POLL);
        }
        Ok(None)
    }

    /// Flashes a firmware file into the bootloader that `probe` found, then
    /// restarts the chip. Reports each stage as it starts. It erases the
    /// whole flash first: `wchisp flash` erases only the sectors the new
    /// firmware covers, which would leave the end of a longer firmware behind
    /// it.
    pub fn flash(&self, file: &Path, mut on_stage: impl FnMut(Stage)) -> Result<(), String> {
        on_stage(Stage::Erasing);
        self.succeed(&["erase".as_ref()], |_| {})?;
        self.succeed(&["flash".as_ref(), file.as_ref()], |line| {
            parse_stage(line).into_iter().for_each(&mut on_stage);
        })?;
        Ok(())
    }
}

fn cannot_run(error: io::Error) -> String {
    format!("cannot run wchisp: {error}")
}

/// A probe that found nothing counts at once. Any other counts only when the
/// probe before found the same, since a bootloader that just appeared may not
/// open at once.
fn settled(probe: &Probe, previous: Option<&Probe>) -> bool {
    *probe == Probe::Nothing || previous == Some(probe)
}

fn parse_probe(text: &str) -> Result<Probe, String> {
    if text.contains("Failed to open USB device on Windows") {
        return Ok(Probe::DriverMissing);
    }
    if text.contains("Failed to open USB device on Linux") {
        return Ok(Probe::NoPermission);
    }
    // "Found 1 USB device", then "Device #0: CH32V203G6U6[0x3619]".
    let found = text
        .lines()
        .filter(|line| line.contains(" device"))
        .find_map(|line| {
            line.split("Found ")
                .nth(1)?
                .split(' ')
                .next()?
                .parse::<usize>()
                .ok()
        });
    match found {
        Some(0) => Ok(Probe::Nothing),
        Some(1) => text
            .lines()
            .find_map(|line| line.split("Device #0: ").nth(1))
            .map(|chip| Probe::Ready(chip.trim().to_owned()))
            .ok_or_else(|| failure(text)),
        Some(_) => Ok(Probe::Several),
        None => Err(failure(text)),
    }
}

fn parse_stage(line: &str) -> Option<Stage> {
    [
        ("Writing to code flash...", Stage::Writing),
        ("Verifying...", Stage::Verifying),
        ("Now reset device", Stage::Restarting),
    ]
    .into_iter()
    .find(|(message, _)| line.contains(message))
    .map(|(_, stage)| stage)
}

/// The `Error: …` line wchisp ended with, or its last line.
fn failure(text: &str) -> String {
    let reason = text
        .lines()
        .find_map(|line| line.strip_prefix("Error: "))
        .or_else(|| text.lines().rev().find(|line| !line.trim().is_empty()))
        .unwrap_or("no output");
    format!("wchisp: {}", reason.trim())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;
    use std::time::Instant;

    // Log lines on stdout, errors on stderr.

    #[test]
    fn a_probe_reads_the_lines_of_wchisp() {
        for (text, found) in [
            (
                "03:29:57 [INFO] Found 0 USB devices\n\
                 03:29:57 [INFO] hint: use `wchisp info` to check chip info\n",
                Ok(Probe::Nothing),
            ),
            (
                "03:29:57 [INFO] Found 1 USB device\n\
                 03:29:57 [INFO] Opening USB device #0\n\
                 03:29:57 [INFO] \tDevice #0: CH32V203G6U6[0x3619]\n",
                Ok(Probe::Ready("CH32V203G6U6[0x3619]".into())),
            ),
            (
                "03:29:57 [INFO] Found 2 USB devices\n\
                 03:29:57 [INFO] Opening USB device #0\n",
                Ok(Probe::Several),
            ),
            (
                "03:29:57 [INFO] Found 1 USB device\n\
                 Error: Failed to open USB device on Windows\n",
                Ok(Probe::DriverMissing),
            ),
            (
                "03:29:57 [INFO] Found 1 USB device\n\
                 Error: Failed to open USB device on Linux due to no enough permission\n",
                Ok(Probe::NoPermission),
            ),
            (
                "03:29:57 [INFO] Found 1 USB device\n\
                 Error: Operation timed out\n",
                Err("wchisp: Operation timed out".to_owned()),
            ),
        ] {
            assert_eq!(parse_probe(text), found, "{text}");
        }
    }

    /// With `probe`, this test program stands in for wchisp.
    #[test]
    fn a_probe_of_another_chip_is_not_the_lamp() {
        if std::env::args().any(|argument| argument == "probe") {
            // Past the harness, which keeps what `println!` says.
            let found = b"Found 1 USB device\nDevice #0: CH32V003F4P6[0x0F]\n";
            return io::stdout().write_all(found).expect("written");
        }
        let program = Wchisp::new(std::env::current_exe().expect("this program"));
        let start = Instant::now();
        let chip = program.wait_for_bootloader(|| start.elapsed() >= POLL, |_| {});
        assert_eq!(chip, Ok(None));
    }

    /// This test program stands in for wchisp.
    #[test]
    fn a_run_tells_its_lines_or_its_error() {
        let program = Wchisp::new(std::env::current_exe().expect("this program"));
        let mut lines = 0;
        let listed = program.succeed(&["--list".as_ref()], |_| lines += 1);
        assert!(listed.is_ok() && lines > 0, "{listed:?}");
        let refused = program.succeed(&["--no-such-option".as_ref()], |_| {});
        let error = refused.expect_err("an unknown option");
        assert!(error.contains("no-such-option"), "{error}");
    }
}
