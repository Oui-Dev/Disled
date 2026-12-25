// SPDX-License-Identifier: GPL-3.0-or-later
// SPDX-FileCopyrightText: 2026 The Disled contributors

//! The log of the app, to attach to a bug report: no secret goes into it, nor the serial
//! number of the lamp. It is written here because tauri-plugin-log keeps the app from
//! starting when its file does not open, and may panic on a line that it cannot write.

use std::fs::{self, File};
use std::io::{self, Seek, SeekFrom, Write};
use std::path::Path;

use parking_lot::Mutex;
use tauri::plugin::{self, TauriPlugin};
use tauri::{AppHandle, Manager, Wry};
use tauri_plugin_log::{Builder, Target, TargetKind, TimezoneStrategy, attach_logger, fern};

const FILE: &str = "Disled.log";
/// Past this size, in bytes, the file starts again from empty.
const MAX_SIZE: u64 = 1_000_000;

/// A release build aborts on a panic, without a console to show it.
pub fn record_panics() {
    let print = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |panic| {
        log::error!("{panic}");
        print(panic);
    }));
}

pub fn plugin() -> TauriPlugin<Wry> {
    plugin::Builder::new("logs")
        .setup(|app, _| {
            if let Err(error) = open(app) {
                // `eprintln!` panics when the standard error is closed.
                let _ = writeln!(io::stderr(), "open the log: {error:#}");
            }
            Ok(())
        })
        .build()
}

fn open(app: &AppHandle) -> anyhow::Result<()> {
    let file = Mutex::new(LogFile::open(&app.path().app_log_dir()?)?);
    let write = fern::Output::call(move |record| {
        // Formatted out of the lock: a value may log, or panic, as it formats.
        let line = format!("{}\n", record.args());
        let _ = file.lock().write(&line);
    });
    let file = TargetKind::Dispatch(fern::Dispatch::new().chain(write));
    let mut targets = vec![Target::new(file)];
    if cfg!(debug_assertions) {
        targets.push(Target::new(TargetKind::Stdout));
    }
    let (_, level, logger) = Builder::new()
        .level(log::LevelFilter::Info)
        .timezone_strategy(TimezoneStrategy::UseLocal)
        .targets(targets)
        .split(app)?;
    Ok(attach_logger(level, logger)?)
}

struct LogFile(File);

impl LogFile {
    fn open(folder: &Path) -> io::Result<Self> {
        fs::create_dir_all(folder)?;
        let mut file = File::options()
            .create(true)
            .truncate(false)
            .write(true)
            .open(folder.join(FILE))?;
        file.seek(SeekFrom::End(0))?;
        Ok(Self(file))
    }

    fn write(&mut self, line: &str) -> io::Result<()> {
        // Emptied in place: another program may keep the file from being deleted.
        if self.0.stream_position()? > MAX_SIZE {
            self.0.set_len(0)?;
            self.0.rewind()?;
        }
        self.0.write_all(line.as_bytes())
    }
}
