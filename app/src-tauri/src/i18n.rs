// SPDX-License-Identifier: GPL-3.0-or-later
// SPDX-FileCopyrightText: 2026 The Disled contributors

//! English and French. The windows translate themselves with vue-i18n, and the backend
//! reads the same files in `app/src/locales` for the texts the system draws: the tray
//! menu and tooltip, and the names of the colors (`lamp.colors`).

use std::sync::LazyLock;

use serde::Serialize;
use serde_json::Value;

use crate::settings::Language;

/// A language the app speaks.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize)]
#[cfg_attr(test, derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "snake_case")]
pub enum Locale {
    #[default]
    En,
    Fr,
}

/// The message files, in the order of `Locale`, parsed at first use.
static MESSAGES: LazyLock<[Value; 2]> = LazyLock::new(|| {
    [
        include_str!("../../src/locales/en.json"),
        include_str!("../../src/locales/fr.json"),
    ]
    .map(|json| serde_json::from_str(json).expect("the message files are JSON"))
});

impl Locale {
    /// The language of a setting. "System" takes the first language of the
    /// system that the app speaks, English if there is none.
    pub fn of(language: Language) -> Self {
        match language {
            Language::En => Locale::En,
            Language::Fr => Locale::Fr,
            Language::System => sys_locale::get_locales()
                .find_map(|tag| Self::from_tag(&tag))
                .unwrap_or_default(),
        }
    }

    /// Reads a system language tag, such as "fr-FR", or "fr_FR.UTF-8" on
    /// Linux.
    fn from_tag(tag: &str) -> Option<Self> {
        let language = tag.split(['-', '_', '.']).next()?;
        match language.to_ascii_lowercase().as_str() {
            "en" => Some(Locale::En),
            "fr" => Some(Locale::Fr),
            _ => None,
        }
    }

    fn messages(self) -> &'static Value {
        &MESSAGES[self as usize]
    }

    /// The message at a dotted key such as "tray.open". It falls back to
    /// English when this language lacks it, and to the key itself when no
    /// file has it.
    pub fn t(self, key: &str) -> String {
        let find = |messages: &'static Value| {
            key.split('.')
                .try_fold(messages, |node, part| node.get(part))
                .and_then(Value::as_str)
        };
        find(self.messages())
            .or_else(|| find(Locale::En.messages()))
            .unwrap_or(key)
            .to_owned()
    }

    /// The message at `key`, with each named mark, such as `{name}`,
    /// replaced by its value.
    pub fn format(self, key: &str, values: &[(&str, &str)]) -> String {
        values.iter().fold(self.t(key), |text, (mark, value)| {
            text.replace(&format!("{{{mark}}}"), value)
        })
    }
}
