// SPDX-License-Identifier: GPL-3.0-or-later
// SPDX-FileCopyrightText: 2026 The Disled contributors

//! The calls, told by the microphone in use: on Windows by the capture
//! sessions of WASAPI, on macOS by the process objects of CoreAudio, on
//! Linux by the capture streams of the sound server. Disled only reads what
//! the system shows: it never opens a stream, so it hears nothing. Only the
//! log gets the process that records, to find what the lamp took for a call.
//!
//! The monitor runs only while the control wants it: the "Microphone in
//! use" switch on, in manual mode, with a version 3 lamp. It reads every
//! second on a thread of its own, `disled-mic`, and a debounce turns the
//! readings into calls: 2 s of capture to begin one, 5 s without to end it.
//! A microphone that cannot be read is not in use.

#[cfg(target_os = "linux")]
mod linux;
#[cfg(target_os = "macos")]
mod macos;
#[cfg(windows)]
mod windows;

#[cfg(target_os = "linux")]
use self::linux::Microphone;
#[cfg(target_os = "macos")]
use self::macos::Microphone;
#[cfg(windows)]
use self::windows::Microphone;

use std::sync::mpsc::{self, RecvTimeoutError, Sender};
use std::thread;
use std::time::{Duration, Instant};

use tauri::AppHandle;

use crate::control::{self, Input};

const POLL: Duration = Duration::from_secs(1);
/// Capture without a break that begins a call.
const ON_DELAY: Duration = Duration::from_secs(2);
/// No capture without a break that ends it.
const OFF_DELAY: Duration = Duration::from_secs(5);

pub fn available() -> bool {
    // The first macOS whose system object lists its processes.
    #[cfg(target_os = "macos")]
    return objc2::available!(macos = 14.2);
    #[cfg(not(target_os = "macos"))]
    true
}

#[derive(Debug, Default)]
struct Debounce {
    in_call: bool,
    /// Since when the readings say otherwise, without a break.
    since: Option<Instant>,
}

impl Debounce {
    /// Takes a reading: true when a call begins, false when it ends.
    fn step(&mut self, now: Instant, in_use: bool) -> Option<bool> {
        if in_use == self.in_call {
            self.since = None;
            return None;
        }
        let delay = if in_use { ON_DELAY } else { OFF_DELAY };
        if now - *self.since.get_or_insert(now) < delay {
            return None;
        }
        self.since = None;
        self.in_call = in_use;
        Some(in_use)
    }
}

/// Follows the microphone until the sender it returns is dropped.
pub fn follow(app: AppHandle, run: u64) -> Sender<()> {
    let (running, stopped) = mpsc::channel();
    let _ = thread::Builder::new()
        .name("disled-mic".into())
        .spawn(move || {
            let mut microphone = Microphone::new();
            let mut debounce = Debounce::default();
            loop {
                let process = microphone.in_use();
                if let Some(in_call) = debounce.step(Instant::now(), process.is_some()) {
                    if let Some(process) = process {
                        log::info!("a call begins: process {process} records");
                    }
                    let _ = control::input(&app, Input::Call { run, in_call });
                }
                if stopped.recv_timeout(POLL) != Err(RecvTimeoutError::Timeout) {
                    return;
                }
            }
        });
    running
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Readings one second apart, `#` in use, and when a call begins or ends.
    fn play(readings: &str) -> Vec<(u64, bool)> {
        let mut debounce = Debounce::default();
        let start = Instant::now();
        readings
            .chars()
            .zip(0u64..)
            .filter_map(|(reading, second)| {
                debounce
                    .step(start + Duration::from_secs(second), reading == '#')
                    .map(|change| (second, change))
            })
            .collect()
    }

    #[test]
    fn a_call_begins_after_2_s_of_capture_and_ends_after_5_s_without() {
        for (readings, calls) in [
            (".####......", vec![(3, true), (10, false)]),
            ("#.#.##..##.", vec![]),
            ("###....#....#....#", vec![(2, true)]),
        ] {
            assert_eq!(play(readings), calls, "{readings}");
        }
    }

    /// The only run of the CoreAudio calls before a release: any answer will do.
    #[cfg(target_os = "macos")]
    #[test]
    fn the_microphone_reads() {
        if available() {
            Microphone::new().in_use();
        }
    }
}
