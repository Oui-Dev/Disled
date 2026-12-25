// SPDX-License-Identifier: GPL-3.0-or-later
// SPDX-FileCopyrightText: 2026 The Disled contributors

//! A value of the backend that the windows follow, through an event (src/ipc/events.ts).

use serde::Serialize;
use tauri::{AppHandle, Emitter, async_runtime};
use tokio::sync::watch;

/// A single task sends the events, so that an older value never comes after a newer one.
pub struct Published<T>(watch::Sender<T>);

impl<T: Clone + PartialEq + Serialize + Send + Sync + 'static> Published<T> {
    pub fn new(app: &AppHandle, event: &'static str, value: T) -> Self {
        let app = app.clone();
        let (sender, mut changes) = watch::channel(value);
        async_runtime::spawn(async move {
            while changes.changed().await.is_ok() {
                let value = changes.borrow_and_update().clone();
                if let Err(error) = app.emit(event, value) {
                    log::warn!("send {event}: {error}");
                }
            }
        });
        Self(sender)
    }

    pub fn get(&self) -> T {
        self.0.borrow().clone()
    }

    /// Tells whether the value changed. `edit` runs under its lock, and must not call `get`.
    pub fn change(&self, edit: impl FnOnce(&mut T)) -> bool {
        self.0.send_if_modified(|value| {
            let before = value.clone();
            edit(value);
            *value != before
        })
    }

    pub fn subscribe(&self) -> watch::Receiver<T> {
        self.0.subscribe()
    }
}
