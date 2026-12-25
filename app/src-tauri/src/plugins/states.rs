// SPDX-License-Identifier: GPL-3.0-or-later
// SPDX-FileCopyrightText: 2026 The Disled contributors

//! The states of a plugin, kept by key, such as one for each session of
//! Claude Code. Each key holds its state until its time to live runs out,
//! and the plugin shows the state of its live key of the highest priority,
//! the most recent among equals, or else its idle state, once it has heard
//! of something.

use std::time::{Duration, Instant};

use super::manifest::Manifest;

/// The key of what comes without one.
pub const DEFAULT_KEY: &str = "default";
/// Live keys of a plugin; past this, the key used least recently leaves.
/// High on purpose: the one that leaves may be a question that waits.
const MAX_KEYS: usize = 256;

#[derive(Debug, Clone)]
struct Key {
    key: String,
    state: String,
    /// When the key dies without a new event, if ever.
    until: Option<Instant>,
    /// When an event last touched it.
    touched: Instant,
}

#[derive(Debug, Clone, Default)]
pub struct Keys {
    keys: Vec<Key>,
    /// A state or a clear came once.
    heard: bool,
}

impl Keys {
    /// Puts a key in a state for `ttl`. True when the key changes state,
    /// the only case in which the state may alert.
    pub fn set(&mut self, key: &str, state: &str, ttl: Option<Duration>, now: Instant) -> bool {
        self.heard = true;
        let until = ttl.map(|ttl| now + ttl);
        if let Some(known) = self.keys.iter_mut().find(|known| known.key == key) {
            let changed = known.state != state;
            known.state = state.to_owned();
            known.until = until;
            known.touched = now;
            return changed;
        }
        if self.keys.len() >= MAX_KEYS
            && let Some(oldest) = self
                .keys
                .iter()
                .enumerate()
                .min_by_key(|(_, known)| known.touched)
                .map(|(at, _)| at)
        {
            self.keys.remove(oldest);
        }
        self.keys.push(Key {
            key: key.to_owned(),
            state: state.to_owned(),
            until,
            touched: now,
        });
        true
    }

    /// Takes away a key and those under it, `a/b` under `a`, or all with none.
    pub fn clear(&mut self, key: Option<&str>) {
        self.heard = true;
        match key {
            Some(key) => self.keys.retain(|known| {
                known
                    .key
                    .strip_prefix(key)
                    .is_none_or(|rest| !rest.is_empty() && !rest.starts_with('/'))
            }),
            None => self.keys.clear(),
        }
    }

    /// Forgets everything, as when the plugin stops.
    pub fn reset(&mut self) {
        *self = Self::default();
    }

    /// The keys whose time ran out leave. True when one left.
    pub fn expire(&mut self, now: Instant) -> bool {
        let before = self.keys.len();
        self.keys
            .retain(|known| known.until.is_none_or(|until| until > now));
        self.keys.len() != before
    }

    /// The state the plugin shows: that of the live key of the highest
    /// priority, the most recent among equals, or its idle state once it
    /// heard of something. Call `expire` first.
    pub fn current<'a>(&'a self, manifest: &'a Manifest) -> Option<&'a str> {
        self.keys
            .iter()
            .max_by_key(|known| {
                let state = manifest.state(&known.state);
                (state.map(|state| state.priority), known.touched)
            })
            .map(|known| known.state.as_str())
            .or_else(|| manifest.idle.as_deref().filter(|_| self.heard))
    }

    /// The next time a key dies, for the timer of the host.
    pub fn next_expiry(&self) -> Option<Instant> {
        self.keys.iter().filter_map(|known| known.until).min()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::plugins::manifest::State;
    use serde_json::json;

    fn manifest() -> Manifest {
        Manifest::parse(
            &json!({
                "api": 3, "id": "claude-code", "name": "Claude Code", "version": "1.0.0",
                "author": "le projet Disled", "description": "…",
                "states": [
                    { "id": "waiting", "label": "attend", "color": "orange", "priority": 3 },
                    { "id": "working", "label": "travaille", "color": "red", "priority": 2, "ttl": 600 },
                    { "id": "paused", "label": "en pause", "color": "warm_white", "priority": 2 },
                    { "id": "done", "label": "a fini", "color": "green" }
                ],
                "idle": "done",
                "events": { "from": "Claude Code", "key": "/session_id" }
            })
            .to_string(),
        )
        .expect("manifest")
    }

    #[test]
    fn the_highest_priority_wins_then_the_most_recent() {
        let manifest = manifest();
        let mut keys = Keys::default();
        let now = Instant::now();
        assert_eq!(keys.current(&manifest), None, "nothing heard yet");
        for (after, key, state, shown) in [
            (0, "a", "working", "working"),
            (1, "b", "done", "working"),
            (2, "c", "paused", "paused"),
            (3, "a", "working", "working"),
            (4, "b", "waiting", "waiting"),
            (5, "c", "paused", "waiting"),
        ] {
            keys.set(key, state, None, now + Duration::from_secs(after));
            assert_eq!(keys.current(&manifest), Some(shown), "{key} {state}");
        }
    }

    #[test]
    fn a_key_dies_with_its_time_to_live_and_the_plugin_goes_idle() {
        let manifest = manifest();
        let ttl = manifest.state("working").and_then(State::ttl);
        let mut keys = Keys::default();
        let now = Instant::now();
        let at = |seconds| now + Duration::from_secs(seconds);
        keys.set("a", "working", ttl, now);
        assert_eq!(keys.next_expiry(), Some(at(600)));
        // A new event renews it.
        keys.set("a", "working", ttl, at(599));
        assert!(!keys.expire(at(1198)));
        assert!(keys.expire(at(1199)));
        assert_eq!(keys.current(&manifest), Some("done"), "idle");
    }

    #[test]
    fn only_a_change_of_state_may_alert() {
        let mut keys = Keys::default();
        let now = Instant::now();
        assert!(keys.set("a", "waiting", None, now));
        assert!(!keys.set("a", "waiting", None, now), "a repeated event");
        assert!(keys.set("a", "working", None, now));
        assert!(keys.set("b", "working", None, now), "a new key");
    }

    #[test]
    fn a_key_leaves_with_the_keys_under_it() {
        let manifest = manifest();
        let mut keys = Keys::default();
        keys.clear(Some("s1"));
        assert_eq!(keys.current(&manifest), Some("done"), "heard of a session");
        let now = Instant::now();
        for key in ["s1", "s1/a1", "s1/a2", "s10"] {
            keys.set(key, "working", None, now);
        }
        for (cleared, left) in [(Some("s1/a1"), 3), (Some("s1"), 1), (None, 0)] {
            keys.clear(cleared);
            assert_eq!(keys.keys.len(), left, "{cleared:?}");
        }
        keys.reset();
        assert_eq!(keys.current(&manifest), None);
    }
}
