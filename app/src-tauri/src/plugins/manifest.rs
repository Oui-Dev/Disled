// SPDX-License-Identifier: GPL-3.0-or-later
// SPDX-FileCopyrightText: 2026 The Disled contributors

//! The manifest of a plugin, `plugin.json`, in version 3 of the plugin API:
//! who made it, what it can do, its states and their colors, how it talks
//! to Disled, and its installation note. Unknown fields are ignored, so that
//! version 3 reads richer manifests. A manifest that breaks a rule leaves
//! the plugin unreadable, for one reason.

use std::fmt;
use std::io::ErrorKind;
use std::marker::PhantomData;
use std::ops::Deref;
use std::path::Path;
use std::time::Duration;

#[cfg(test)]
use schemars::JsonSchema;
use semver::Version;
use serde::de::value::{SeqAccessDeserializer, StrDeserializer};
use serde::de::{Error, MapAccess, SeqAccess, Visitor};
use serde::{Deserialize, Deserializer, Serialize};
#[cfg(test)]
use serde_json::Number;
use serde_json::Value;
use sha2::{Digest, Sha256};

use super::process::Notification;
use super::scan;
use crate::colors::LampColor;
use disled_protocol::Xy;

pub const FILE: &str = "plugin.json";
/// The only version of the plugin API that this app reads.
pub const API: u64 = 3;

const MAX_STATES: usize = 8;
const MAX_BLOCK: usize = 16 * 1024;

/// Why a plugin cannot be read: in its details, and after a refused import.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(test, derive(ts_rs::TS), ts(export))]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Reason {
    /// No `plugin.json`.
    Missing,
    /// A file of the plugin, or of its zip file, cannot be read or written.
    Io,
    /// The manifest breaks a rule. In English, with its place in the file.
    Manifest { detail: String },
    /// Made for an earlier version of the plugin API than this app reads.
    Earlier { name: Option<String> },
    /// Made for a later one.
    Later { name: Option<String> },
    /// The id differs from the name of the folder.
    Id,
    /// A symbolic link, which could lead out of the folder.
    Link { path: String },
    /// Too many files, or too large.
    Size,
}

impl Reason {
    /// Made for an earlier API: the plugin waits for its update.
    pub fn is_outdated(&self) -> bool {
        matches!(self, Self::Earlier { .. })
    }
}

/// A text of 1 to `MAX` characters.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(try_from = "String")]
pub struct Text<const MAX: usize>(String);

impl<const MAX: usize> TryFrom<String> for Text<MAX> {
    type Error = String;

    fn try_from(text: String) -> Result<Self, String> {
        match text.chars().count() {
            0 => Err("an empty text".into()),
            count if count > MAX => Err(format!("a text of {count} characters, past {MAX}")),
            _ => Ok(Self(text)),
        }
    }
}

impl<const MAX: usize> Deref for Text<MAX> {
    type Target = str;

    fn deref(&self) -> &str {
        &self.0
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Deserialize)]
#[serde(try_from = "u32")]
pub struct Within<const MIN: u32, const MAX: u32>(u32);

impl<const MIN: u32, const MAX: u32> TryFrom<u32> for Within<MIN, MAX> {
    type Error = String;

    fn try_from(number: u32) -> Result<Self, String> {
        if (MIN..=MAX).contains(&number) {
            Ok(Self(number))
        } else {
            Err(format!("{number} is not from {MIN} to {MAX}"))
        }
    }
}

/// The id of a plugin or of a state: a lowercase letter or digit, then up to
/// 31 of them or dashes.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[cfg_attr(test, derive(JsonSchema))]
#[serde(try_from = "String")]
#[cfg_attr(test, schemars(extend("pattern" = "^[a-z0-9][a-z0-9-]{0,31}$")))]
pub struct Id(String);

impl TryFrom<String> for Id {
    type Error = String;

    fn try_from(id: String) -> Result<Self, String> {
        if valid_id(&id) {
            Ok(Self(id))
        } else {
            Err(format!("`{id}` is not an id"))
        }
    }
}

impl Deref for Id {
    type Target = str;

    fn deref(&self) -> &str {
        &self.0
    }
}

pub fn valid_id(id: &str) -> bool {
    id.len() <= 32
        && id.starts_with(|c: char| c.is_ascii_lowercase() || c.is_ascii_digit())
        && id
            .chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-')
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Localized<T> {
    /// By language, an empty language for the value of every language.
    values: Vec<(String, T)>,
}

impl<T> Localized<T> {
    /// In `language`, else in English, else in French, else the first one.
    pub fn get(&self, language: &str) -> &T {
        [language, "en", "fr"]
            .iter()
            .find_map(|wanted| self.values.iter().find(|(known, _)| known == wanted))
            .map_or(&self.values[0].1, |(_, value)| value)
    }
}

/// By hand, since an untagged enum loses the reason of a refusal.
impl<'de, T: Deserialize<'de>> Deserialize<'de> for Localized<T> {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        struct Values<T>(PhantomData<T>);

        impl<'de, T: Deserialize<'de>> Visitor<'de> for Values<T> {
            type Value = Vec<(String, T)>;

            fn expecting(&self, formatter: &mut fmt::Formatter) -> fmt::Result {
                formatter.write_str("a value for every language, or an object by language")
            }

            fn visit_str<E: Error>(self, text: &str) -> Result<Self::Value, E> {
                let value = T::deserialize(StrDeserializer::new(text))?;
                Ok(vec![(String::new(), value)])
            }

            fn visit_seq<A: SeqAccess<'de>>(self, list: A) -> Result<Self::Value, A::Error> {
                let value = T::deserialize(SeqAccessDeserializer::new(list))?;
                Ok(vec![(String::new(), value)])
            }

            fn visit_map<A: MapAccess<'de>>(self, mut map: A) -> Result<Self::Value, A::Error> {
                let mut values = Vec::new();
                while let Some(value) = map.next_entry()? {
                    values.push(value);
                }
                if values.is_empty() {
                    return Err(A::Error::custom("no language"));
                }
                Ok(values)
            }
        }

        let values = deserializer.deserialize_any(Values(PhantomData))?;
        Ok(Self { values })
    }
}

/// The icon of a plugin, puzzle when there is none.
// The windows bundle exactly these: they load nothing from the Internet.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(test, derive(ts_rs::TS, JsonSchema), ts(export))]
#[serde(rename_all = "kebab-case")]
pub enum Icon {
    Terminal,
    Timer,
    Bot,
    Code,
    GitBranch,
    Calendar,
    Bell,
    Mail,
    MessageSquare,
    Music,
    Headphones,
    Coffee,
    Zap,
    #[default]
    #[serde(other)]
    Puzzle,
}

/// What a plugin asks for beyond what its other fields say.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[cfg_attr(test, derive(JsonSchema))]
#[serde(rename_all = "snake_case")]
pub enum Capability {
    /// Show an alert on the lamp.
    Alert,
    /// Read the state of the lamp and its presses, on the input of its
    /// program.
    Lamp,
    /// One that this app does not know, and never grants.
    #[serde(other)]
    #[cfg_attr(test, schemars(skip))]
    Unknown,
}

/// What a plugin can do, from its manifest only.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize)]
#[cfg_attr(test, derive(ts_rs::TS), ts(export))]
pub struct Capabilities {
    /// Disled runs its program.
    pub run: bool,
    /// It picks the color of the lamp, when the lamp follows it.
    pub color: bool,
    pub alert: bool,
    /// It gets events through the local server.
    pub events: bool,
    /// Its program reads the state of the lamp and its presses on its input.
    pub lamp: bool,
}

/// A state of the plugin, and its color unless the user picks another.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[cfg_attr(test, derive(JsonSchema), schemars(deny_unknown_fields))]
pub struct State {
    pub id: Id,
    /// What the windows show, in plain text.
    pub label: Localized<Text<40>>,
    /// Its color, which the user can change: a built-in color, or a color of
    /// the plugin itself.
    #[serde(deserialize_with = "color")]
    #[cfg_attr(test, schemars(with = "Color"))]
    pub color: LampColor,
    /// 1 by default: the live key of the highest priority gives the state.
    #[serde(default = "lowest")]
    pub priority: Within<1, 9>,
    /// The seconds that a key keeps this state without a new event.
    ttl: Option<Within<1, 86_400>>,
}

impl State {
    /// How long a key keeps the state without a new event.
    pub fn ttl(&self) -> Option<Duration> {
        self.ttl.map(|ttl| Duration::from_secs(ttl.0.into()))
    }
}

fn lowest() -> Within<1, 9> {
    Within(1)
}

/// A built-in color by its name, or a color of the plugin itself.
#[derive(Deserialize)]
#[cfg_attr(test, derive(JsonSchema))]
#[serde(
    untagged,
    expecting = "a color is `green`, `orange`, `red`, `warm_white` or `{ \"x\": …, \"y\": … }`"
)]
enum Color {
    BuiltIn(BuiltIn),
    Own(Chromaticity),
}

/// A CIE 1931 chromaticity, x + y at most 1.
#[derive(Deserialize)]
#[cfg_attr(test, derive(JsonSchema), schemars(deny_unknown_fields))]
struct Chromaticity {
    #[cfg_attr(test, schemars(with = "Number", extend("minimum" = 0, "exclusiveMaximum" = 1)))]
    x: f64,
    #[cfg_attr(test, schemars(with = "Number", extend("exclusiveMinimum" = 0, "exclusiveMaximum" = 1)))]
    y: f64,
}

// In the order of their slots.
#[derive(Clone, Copy, Deserialize)]
#[cfg_attr(test, derive(JsonSchema))]
#[serde(rename_all = "snake_case")]
enum BuiltIn {
    Green,
    Orange,
    Red,
    WarmWhite,
}

fn color<'de, D: Deserializer<'de>>(deserializer: D) -> Result<LampColor, D::Error> {
    match Color::deserialize(deserializer)? {
        Color::BuiltIn(color) => Ok(LampColor::Slot(color as u8)),
        Color::Own(Chromaticity { x, y }) => Xy::from_coordinates(x, y)
            .map(LampColor::Xy)
            .ok_or_else(|| D::Error::custom(format!("no color has x {x} and y {y}"))),
    }
}

/// The events of a program that Disled does not run.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[cfg_attr(test, derive(JsonSchema), schemars(deny_unknown_fields))]
pub struct Events {
    /// Who sends them, such as "Claude Code".
    pub from: Localized<Text<40>>,
    /// Where an event says what tells the sources apart, such as a session:
    /// a JSON pointer (RFC 6901), or a list of them from the widest to the
    /// narrowest.
    #[serde(default, deserialize_with = "pointers")]
    #[cfg_attr(test, schemars(with = "Pointers"))]
    pub key: Vec<Pointer>,
}

/// A JSON pointer, such as `/session_id`.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[cfg_attr(test, derive(JsonSchema))]
#[serde(try_from = "String")]
#[cfg_attr(test, schemars(extend("pattern" = "^/")))]
pub struct Pointer(String);

impl TryFrom<String> for Pointer {
    type Error = String;

    fn try_from(pointer: String) -> Result<Self, String> {
        if pointer.starts_with('/') {
            Ok(Self(pointer))
        } else {
            Err(format!("`{pointer}` is not a JSON pointer"))
        }
    }
}

impl Deref for Pointer {
    type Target = str;

    fn deref(&self) -> &str {
        &self.0
    }
}

#[derive(Deserialize)]
#[cfg_attr(test, derive(JsonSchema))]
#[serde(
    untagged,
    expecting = "a key is a JSON pointer such as `/session`, or a list of them"
)]
enum Pointers {
    One(Pointer),
    Several(Vec<Pointer>),
}

fn pointers<'de, D: Deserializer<'de>>(deserializer: D) -> Result<Vec<Pointer>, D::Error> {
    Ok(match Pointers::deserialize(deserializer)? {
        Pointers::One(pointer) => vec![pointer],
        Pointers::Several(pointers) => pointers,
    })
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(try_from = "Vec<String>")]
pub struct Command(Vec<String>);

impl TryFrom<Vec<String>> for Command {
    type Error = &'static str;

    fn try_from(command: Vec<String>) -> Result<Self, Self::Error> {
        let program = command.first().filter(|program| !program.is_empty());
        let extension = program
            .ok_or("a command without a program")?
            .rsplit_once('.')
            .map(|(_, extension)| extension.to_ascii_lowercase());
        // Rust runs them only with an escape that a plugin could get wrong.
        if matches!(extension.as_deref(), Some("bat" | "cmd")) {
            return Err("a batch file is not a program");
        }
        Ok(Self(command))
    }
}

/// The command of the program for each system, else the default one. A
/// system without either cannot run the plugin.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[cfg_attr(test, derive(JsonSchema), schemars(deny_unknown_fields))]
#[cfg_attr(test, schemars(extend("minProperties" = 1)))]
pub struct Run {
    windows: Option<Command>,
    macos: Option<Command>,
    linux: Option<Command>,
    default: Option<Command>,
}

impl Run {
    /// The command for this system.
    pub fn command(&self) -> Option<&[String]> {
        let own = if cfg!(windows) {
            &self.windows
        } else if cfg!(target_os = "macos") {
            &self.macos
        } else {
            &self.linux
        };
        let command = own.as_ref().or(self.default.as_ref())?;
        Some(&command.0)
    }
}

/// What the user must do, such as paste a block into another program.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(test, derive(JsonSchema), schemars(deny_unknown_fields))]
pub struct Note {
    /// Paragraphs, where a passage between backquotes shows as code.
    pub text: Option<Localized<Vec<Text<500>>>>,
    /// The file the block goes into, such as "settings.json".
    pub file: Option<Text<64>>,
    /// A text to copy, or JSON that shows with 2 spaces of indentation: 16
    /// KiB at most.
    #[cfg_attr(test, schemars(with = "Option<Value>"))]
    pub block: Option<Block>,
}

impl Note {
    pub fn digest(&self) -> String {
        let note = serde_json::to_vec(self).expect("texts only");
        scan::hex(&Sha256::digest(note))
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(try_from = "Value")]
pub struct Block(pub String);

impl TryFrom<Value> for Block {
    type Error = String;

    fn try_from(block: Value) -> Result<Self, String> {
        let text = match block {
            Value::String(text) => text,
            json => serde_json::to_string_pretty(&json).map_err(|error| error.to_string())?,
        };
        if text.len() > MAX_BLOCK {
            return Err(format!("a block of {} bytes, past 16 KiB", text.len()));
        }
        Ok(Self(text))
    }
}

/// `plugin.json`, version 3 of the plugin API of Disled
/// (docs/plugins/manifest.md). The schema refuses the fields and values that
/// the app ignores, which are typos most of the time.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[cfg_attr(test, derive(JsonSchema), schemars(deny_unknown_fields))]
#[cfg_attr(test, schemars(title = "Disled plugin manifest"))]
pub struct Manifest {
    /// The name of the folder of the plugin.
    pub id: Id,
    /// The name that the windows show.
    pub name: Text<32>,
    /// The version of the plugin, in SemVer, such as 1.2.0.
    pub version: Version,
    /// Shown after "by".
    pub author: Text<40>,
    #[serde(default)]
    pub icon: Icon,
    /// What the plugin does, in plain text.
    pub description: Localized<Text<300>>,
    /// `alert` and `lamp`, which the approval lists with what the other
    /// fields say.
    #[serde(default)]
    capabilities: Vec<Capability>,
    /// The states of the plugin, whose ids differ. With them, the lamp can
    /// follow the plugin.
    #[serde(default)]
    #[cfg_attr(test, schemars(length(max = MAX_STATES)))]
    pub states: Vec<State>,
    /// The id of the state shown when no key is alive.
    pub idle: Option<Id>,
    pub events: Option<Events>,
    pub run: Option<Run>,
    pub note: Option<Note>,
}

/// Why a notification of a plugin does nothing.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Refusal {
    State(String),
    Alert,
}

impl fmt::Display for Refusal {
    fn fmt(&self, formatter: &mut fmt::Formatter) -> fmt::Result {
        match self {
            Refusal::State(state) => write!(formatter, "no state `{state}` in the manifest"),
            Refusal::Alert => formatter.write_str("an alert needs the capability `alert`"),
        }
    }
}

/// Reads the manifest of the plugin in `folder`.
pub fn read(folder: &Path) -> Result<Manifest, Reason> {
    let manifest = read_any(folder)?;
    if folder.file_name().and_then(|name| name.to_str()) == Some(&*manifest.id) {
        Ok(manifest)
    } else {
        Err(Reason::Id)
    }
}

/// Reads the manifest of `folder`, whatever its name.
pub(super) fn read_any(folder: &Path) -> Result<Manifest, Reason> {
    let text = std::fs::read_to_string(folder.join(FILE)).map_err(|error| match error.kind() {
        ErrorKind::NotFound => Reason::Missing,
        ErrorKind::InvalidData => Reason::Manifest {
            detail: "not UTF-8".into(),
        },
        _ => Reason::Io,
    })?;
    Manifest::parse(&text)
}

impl Manifest {
    /// Reads the version of the API first, which the other fields follow.
    pub fn parse(text: &str) -> Result<Self, Reason> {
        #[derive(Deserialize)]
        struct Header {
            api: u64,
            #[serde(default)]
            name: Value,
        }
        fn read<'de, T: Deserialize<'de>>(text: &'de str) -> Result<T, Reason> {
            serde_json::from_str(text).map_err(|error| Reason::Manifest {
                detail: error.to_string(),
            })
        }

        let Header { api, name } = read(text)?;
        if api != API {
            let name = serde_json::from_value::<Text<32>>(name).ok();
            let name = name.map(|name| name.to_string());
            return Err(if api < API {
                Reason::Earlier { name }
            } else {
                Reason::Later { name }
            });
        }
        let manifest: Self = read(text)?;
        manifest
            .check()
            .map_err(|detail| Reason::Manifest { detail })?;
        Ok(manifest)
    }

    /// The links between the fields, which their types cannot say.
    fn check(&self) -> Result<(), String> {
        let states = &self.states;
        if states.len() > MAX_STATES {
            return Err(format!("{} states, past {MAX_STATES}", states.len()));
        }
        for (at, state) in states.iter().enumerate() {
            if states[..at].iter().any(|before| before.id == state.id) {
                return Err(format!("two states have the id `{}`", &*state.id));
            }
        }
        if let Some(idle) = &self.idle
            && self.state(idle).is_none()
        {
            return Err(format!("`idle` names no state: `{}`", &**idle));
        }
        match &self.run {
            None if self.events.is_none() => Err("a plugin needs `run` or `events`".into()),
            None if self.can(Capability::Lamp) => {
                Err("the capability `lamp` needs `run`, a program that reads the lamp".into())
            }
            Some(Run {
                windows: None,
                macos: None,
                linux: None,
                default: None,
            }) => Err("`run` has no command".into()),
            _ => Ok(()),
        }
    }

    fn can(&self, capability: Capability) -> bool {
        self.capabilities.contains(&capability)
    }

    pub fn capabilities(&self) -> Capabilities {
        Capabilities {
            run: self.run.is_some(),
            color: !self.states.is_empty(),
            alert: self.can(Capability::Alert),
            events: self.events.is_some(),
            lamp: self.can(Capability::Lamp),
        }
    }

    pub fn command(&self) -> Option<&[String]> {
        self.run.as_ref()?.command()
    }

    /// No more abilities than `former`, and the same command.
    pub fn asks_no_more_than(&self, former: &Self) -> bool {
        let abilities = |manifest: &Self| {
            let Capabilities {
                run,
                color,
                alert,
                events,
                lamp,
            } = manifest.capabilities();
            [run, color, alert, events, lamp]
        };
        let mut both = abilities(self).into_iter().zip(abilities(former));
        both.all(|(asked, had)| had || !asked) && self.command() == former.command()
    }

    /// Made for other systems: it has a program, and no command for this one.
    pub fn is_foreign(&self) -> bool {
        self.run.is_some() && self.command().is_none()
    }

    /// The state of this id.
    pub fn state(&self, id: &str) -> Option<&State> {
        self.states.iter().find(|state| &*state.id == id)
    }

    pub fn allows(&self, note: &Notification) -> Result<(), Refusal> {
        match note {
            Notification::State { state, .. } if self.state(state).is_none() => {
                Err(Refusal::State(state.clone()))
            }
            Notification::State { alert: true, .. } | Notification::Alert
                if !self.can(Capability::Alert) =>
            {
                Err(Refusal::Alert)
            }
            _ => Ok(()),
        }
    }
}

/// The schemas that the attributes of the types above cannot write.
#[cfg(test)]
mod schema {
    use std::borrow::Cow;

    use schemars::{JsonSchema, Schema, SchemaGenerator, json_schema};

    use super::{Command, Localized, Text, Within};

    impl<const MAX: usize> JsonSchema for Text<MAX> {
        fn schema_name() -> Cow<'static, str> {
            format!("text{MAX}").into()
        }

        fn json_schema(_: &mut SchemaGenerator) -> Schema {
            json_schema!({ "type": "string", "minLength": 1, "maxLength": MAX })
        }
    }

    impl<const MIN: u32, const MAX: u32> JsonSchema for Within<MIN, MAX> {
        fn inline_schema() -> bool {
            true
        }

        fn schema_name() -> Cow<'static, str> {
            format!("from{MIN}to{MAX}").into()
        }

        fn json_schema(_: &mut SchemaGenerator) -> Schema {
            json_schema!({ "type": "integer", "minimum": MIN, "maximum": MAX })
        }
    }

    impl<T: JsonSchema> JsonSchema for Localized<T> {
        fn schema_name() -> Cow<'static, str> {
            format!("localized_{}", T::schema_name()).into()
        }

        fn json_schema(generator: &mut SchemaGenerator) -> Schema {
            let value = generator.subschema_for::<T>();
            json_schema!({
                "description": "One for every language, or an object by language, such as { \"en\": …, \"fr\": … }.",
                "anyOf": [
                    value,
                    { "type": "object", "minProperties": 1, "additionalProperties": value }
                ]
            })
        }
    }

    impl JsonSchema for Command {
        fn schema_name() -> Cow<'static, str> {
            "command".into()
        }

        fn json_schema(_: &mut SchemaGenerator) -> Schema {
            json_schema!({
                "description": "The program, never a batch file, then its arguments.",
                "type": "array",
                "minItems": 1,
                "items": [{
                    "type": "string",
                    "minLength": 1,
                    "not": { "pattern": "\\.([bB][aA][tT]|[cC][mM][dD])$" }
                }],
                "additionalItems": { "type": "string" }
            })
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    /// With a field, an icon and a capability that this app does not know.
    fn manifest() -> Value {
        json!({
            "$schema": "plugin-3.schema.json",
            "api": 3,
            "id": "claude-code",
            "name": "Claude Code",
            "version": "3.0.0",
            "author": "Disled",
            "icon": "skull",
            "description": { "fr": "Montre ce que fait Claude Code." },
            "capabilities": ["alert", "camera"],
            "states": [
                { "id": "waiting", "label": { "fr": "Attend" }, "color": "orange", "priority": 3 },
                { "id": "done", "label": "Claude a fini", "color": "green" }
            ],
            "idle": null,
            "events": { "from": "Claude Code", "key": ["/session_id", "/agent_id"] },
            "run": null
        })
    }

    fn with(place: &str, value: Value) -> Result<Manifest, Reason> {
        let mut manifest = manifest();
        *manifest.pointer_mut(place).expect(place) = value;
        Manifest::parse(&manifest.to_string())
    }

    #[test]
    fn what_a_plugin_can_do_comes_from_its_fields() {
        let can = |manifest: &Value| {
            let manifest = Manifest::parse(&manifest.to_string()).expect("read");
            manifest.capabilities()
        };
        let mut manifest = manifest();
        let events = Capabilities {
            color: true,
            alert: true,
            events: true,
            ..Capabilities::default()
        };
        assert_eq!(can(&manifest), events);
        manifest["capabilities"] = json!(["lamp"]);
        manifest["states"] = json!([]);
        manifest["events"] = Value::Null;
        manifest["run"] = json!({ "default": ["node", "index.js"] });
        let program = Capabilities {
            run: true,
            lamp: true,
            ..Capabilities::default()
        };
        assert_eq!(can(&manifest), program);
    }

    #[test]
    fn a_state_color_is_a_built_in_name_or_a_chromaticity() {
        let own = LampColor::Xy(Xy { x: 11141, y: 45875 });
        for (color, read) in [
            (json!("green"), LampColor::Slot(0)),
            (json!("orange"), LampColor::Slot(1)),
            (json!("red"), LampColor::Slot(2)),
            (json!("warm_white"), LampColor::Slot(3)),
            (json!({ "x": 0.17, "y": 0.7 }), own),
        ] {
            let manifest = with("/states/0/color", color).expect("read");
            assert_eq!(manifest.states[0].color, read);
        }
    }

    #[test]
    fn a_manifest_of_another_api_says_which() {
        let name = Some("Timer".to_owned());
        let earlier = Reason::Earlier { name: name.clone() };
        for (api, reason) in [(2, earlier), (4, Reason::Later { name })] {
            let manifest = json!({ "api": api, "name": "Timer", "states": "another shape" });
            assert_eq!(Manifest::parse(&manifest.to_string()), Err(reason));
        }
    }

    #[test]
    fn a_manifest_that_breaks_a_rule_is_refused_with_its_reason() {
        let done = manifest()["states"][1].clone();
        for (place, value, reason) in [
            ("/id", json!("a/../x"), "`a/../x` is not an id"),
            ("/name", json!("é".repeat(33)), "33 characters, past 32"),
            ("/version", json!("1.0"), "parsing minor version"),
            ("/author", json!(""), "an empty text"),
            ("/description", json!({}), "no language"),
            ("/capabilities", json!(["lamp"]), "`lamp` needs `run`"),
            ("/states", json!(vec![done; 9]), "9 states, past 8"),
            ("/states/0/id", json!("done"), "two states have the id"),
            ("/states/0/color", json!("pink"), "a color is `green`"),
            ("/states/0/color", json!({ "x": 0.6, "y": 0.5 }), "no color"),
            ("/states/0/priority", json!(10), "10 is not from 1 to 9"),
            ("/idle", json!("asleep"), "`idle` names no state"),
            ("/events", Value::Null, "needs `run` or `events`"),
            ("/events/key", json!("session"), "a key is a JSON pointer"),
            ("/run", json!({}), "`run` has no command"),
            ("/run", json!({ "default": [] }), "without a program"),
            ("/run", json!({ "default": ["a.CMD"] }), "a batch file"),
        ] {
            match with(place, value) {
                Err(Reason::Manifest { detail }) if detail.contains(reason) => {}
                read => panic!("{place}, {reason}: {read:?}"),
            }
        }
    }

    #[test]
    fn a_plugin_does_only_what_its_manifest_allows() {
        let state = |state: &str, alert| Notification::State {
            state: state.into(),
            key: None,
            alert,
        };
        let loud = with("/capabilities", json!(["alert"])).expect("read");
        assert_eq!(loud.allows(&state("done", true)), Ok(()));
        assert_eq!(loud.allows(&Notification::Alert), Ok(()));
        let unknown = Refusal::State("asleep".into());
        assert_eq!(loud.allows(&state("asleep", false)), Err(unknown));
        let quiet = with("/capabilities", json!([])).expect("read");
        assert_eq!(quiet.allows(&state("done", false)), Ok(()));
        for alert in [state("done", true), Notification::Alert] {
            assert_eq!(quiet.allows(&alert), Err(Refusal::Alert));
        }
    }

    #[test]
    fn ids_are_short_and_lowercase() {
        for id in ["claude-code", "a", "2fa", &"a".repeat(32)] {
            assert!(valid_id(id), "{id}");
        }
        for id in ["", "-claude", "Claude", "../x", "a/../x", &"a".repeat(33)] {
            assert!(!valid_id(id), "{id}");
        }
    }

    #[test]
    fn the_id_is_the_name_of_the_folder() {
        let folder = tempfile::tempdir().expect("folder");
        for (name, refusal) in [("claude-code", None), ("other", Some(Reason::Id))] {
            let plugin = folder.path().join(name);
            std::fs::create_dir(&plugin).expect("plugin");
            std::fs::write(plugin.join(FILE), manifest().to_string()).expect("write");
            assert_eq!(read(&plugin).err(), refusal);
        }
    }

    /// Writes docs/plugins/plugin-3.schema.json, whose changes fail the CI.
    #[test]
    fn export_bindings_plugin_schema() {
        const ADDRESS: &str = "https://raw.githubusercontent.com/Oui-Dev/Disled/main/docs/plugins/plugin-3.schema.json";
        let mut schema = schemars::generate::SchemaSettings::draft07()
            .into_generator()
            .into_root_schema_for::<Manifest>()
            .to_value();
        schema["$id"] = json!(ADDRESS);
        // What `Manifest::parse` reads before the other fields.
        schema["properties"]["$schema"] = json!({
            "type": "string",
            "description": "The address of this schema, for the editor."
        });
        schema["properties"]["api"] = json!({
            "const": API,
            "description": "The version of the plugin API."
        });
        let required = schema["required"].as_array_mut().expect("required");
        required.push(json!("api"));
        // The links that `Manifest::check` makes and a schema can see.
        schema["anyOf"] = json!([{ "required": ["run"] }, { "required": ["events"] }]);
        schema["if"] = json!({
            "required": ["capabilities"],
            "properties": { "capabilities": { "contains": { "const": "lamp" } } }
        });
        schema["then"] = json!({ "required": ["run"] });
        let docs = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../docs/plugins");
        let text = serde_json::to_string_pretty(&schema).expect("schema");
        std::fs::write(docs.join("plugin-3.schema.json"), text + "\n").expect("write");
    }
}
