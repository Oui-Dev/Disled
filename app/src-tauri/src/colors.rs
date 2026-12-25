// SPDX-License-Identifier: GPL-3.0-or-later
// SPDX-FileCopyrightText: 2026 The Disled contributors

//! The colors of the lamp as this computer keeps them: the names given to
//! the built-in colors, the custom colors and the touch cycle. The lamp keeps
//! none of them, so the app sends them again at every connection. A color is
//! a chromaticity (`Xy`), as the lamp takes it, the brightness set apart.

use anyhow::{Context, ensure};
use base64::Engine;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use disled_protocol::{Command, FIRST_CUSTOM_SLOT, SLOT_COUNT, SetState, TOUCH_CYCLE_MAX, Xy};
use serde::{Deserialize, Serialize};
use serde_json::Value;

/// The version of the `colors` key that this app writes: 2, its colors as
/// chromaticities. Version 1 kept `#RRGGBB` codes, which drop.
pub const SCHEMA: u8 = 2;
/// The built-in colors fill the slots below this one.
pub const BUILT_IN: u8 = FIRST_CUSTOM_SLOT;
/// Most custom colors. They take slots `BUILT_IN` to `LAST_CUSTOM_SLOT`.
pub const CUSTOM_MAX: usize = 5;
pub const LAST_CUSTOM_SLOT: u8 = BUILT_IN + CUSTOM_MAX as u8 - 1;
/// Longest name, in characters.
pub const NAME_MAX: usize = 16;
/// The touch cycle of version 1: green, orange, red.
const DEFAULT_CYCLE: [u8; 3] = [0, 1, 2];
/// The slot of the preview of the editor: the last one, which no color takes.
pub const PREVIEW_SLOT: u8 = SLOT_COUNT - 1;
/// The slot of the color that a plugin gives its state, when it is none of
/// the palette: the one before the preview, which no color takes either.
pub const PLUGIN_SLOT: u8 = SLOT_COUNT - 2;

/// A color of the user's own.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(test, derive(ts_rs::TS), ts(export))]
pub struct CustomColor {
    /// `BUILT_IN` to `LAST_CUSTOM_SLOT`, the same number on the lamp.
    pub slot: u8,
    pub name: String,
    /// A chromaticity (`Xy::is_chromaticity`).
    pub xy: Xy,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(test, derive(ts_rs::TS), ts(export))]
pub struct Palette {
    pub schema: u8,
    /// The names of the built-in colors; `None` shows the default name in the
    /// language of the app.
    pub names: [Option<String>; BUILT_IN as usize],
    /// In the order the user made them.
    pub custom: Vec<CustomColor>,
    /// The slots a short press goes through, 1 to `TOUCH_CYCLE_MAX`.
    pub cycle: Vec<u8>,
}

impl Default for Palette {
    fn default() -> Self {
        Self {
            schema: SCHEMA,
            names: Default::default(),
            custom: Vec::new(),
            cycle: DEFAULT_CYCLE.to_vec(),
        }
    }
}

/// A color the app gives the lamp: a slot of the palette, or the chromaticity
/// of a plugin state, which the lamp shows in `PLUGIN_SLOT`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[cfg_attr(test, derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "snake_case")]
pub enum LampColor {
    Slot(u8),
    Xy(Xy),
}

impl LampColor {
    /// The slot the lamp shows it in.
    pub fn slot(self) -> u8 {
        match self {
            LampColor::Slot(slot) => slot,
            LampColor::Xy(_) => PLUGIN_SLOT,
        }
    }

    /// The commands that show it with the rest of `state`: the color of
    /// `PLUGIN_SLOT` first, then the state that names its slot.
    pub fn commands(self, state: SetState) -> Vec<Command> {
        let mut commands = Vec::with_capacity(2);
        if let LampColor::Xy(xy) = self {
            commands.push(Command::SetColor {
                slot: PLUGIN_SLOT,
                xy,
            });
        }
        commands.push(Command::SetState(SetState {
            color: Some(self.slot()),
            ..state
        }));
        commands
    }
}

/// A name trimmed of spaces, if it keeps 1 to `NAME_MAX` characters.
fn valid_name(name: &str) -> Option<String> {
    let name = name.trim();
    (1..=NAME_MAX)
        .contains(&name.chars().count())
        .then(|| name.to_owned())
}

/// XYZ to linear sRGB, of IEC 61966-2-1.
const XYZ_TO_SRGB: [[f64; 3]; 3] = [
    [3.240_454_2, -1.537_138_5, -0.498_531_4],
    [-0.969_266_0, 1.876_010_8, 0.041_556_0],
    [0.055_643_4, -0.204_025_9, 1.057_225_2],
];

/// The screen color of a chromaticity at full brightness, in sRGB: its
/// linear sRGB with a channel below 0 brought to 0, since a screen shows
/// nothing more saturated, then the largest channel at full. The lamp shows
/// colors beyond sRGB; a screen shows them as near as it can, the same way
/// as the windows do (`screenOf` in src/utils/color.ts). Black for anything
/// but a chromaticity.
pub fn srgb_of(xy: Xy) -> [u8; 3] {
    if !xy.is_chromaticity() {
        return [0; 3];
    }
    let (x, y) = xy.coordinates();
    let xyz = [x / y, 1.0, (1.0 - x - y) / y];
    let linear =
        XYZ_TO_SRGB.map(|row| (row[0] * xyz[0] + row[1] * xyz[1] + row[2] * xyz[2]).max(0.0));
    let max = linear.iter().copied().fold(0.0, f64::max);
    linear.map(|channel| {
        let value = channel / max;
        let encoded = if value <= 0.003_130_8 {
            value * 12.92
        } else {
            1.055 * value.powf(1.0 / 2.4) - 0.055
        };
        (encoded * 255.0).round() as u8
    })
}

impl Palette {
    /// Reads a saved palette part by part: a name, a custom color or a slot
    /// of the cycle that is not valid drops alone, past the fifth custom color
    /// the rest drops, and a cycle left empty is the default one. The custom
    /// colors of version 1 have no chromaticity, and drop.
    pub fn from_value(saved: &Value) -> Self {
        let list = |key: &str| {
            saved
                .get(key)
                .and_then(Value::as_array)
                .into_iter()
                .flatten()
        };
        let mut palette = Palette::default();
        for (entry, name) in palette.names.iter_mut().zip(list("names")) {
            *entry = name.as_str().and_then(valid_name);
        }
        for color in list("custom").filter_map(|color| CustomColor::deserialize(color).ok()) {
            if palette.custom.len() < CUSTOM_MAX
                && (BUILT_IN..=LAST_CUSTOM_SLOT).contains(&color.slot)
                && !palette.defines(color.slot)
                && color.xy.is_chromaticity()
                && let Some(name) = valid_name(&color.name)
            {
                palette.custom.push(CustomColor { name, ..color });
            }
        }
        let mut cycle: Vec<u8> = Vec::new();
        for slot in list("cycle").filter_map(|slot| u8::deserialize(slot).ok()) {
            if cycle.len() < TOUCH_CYCLE_MAX && palette.defines(slot) && !cycle.contains(&slot) {
                cycle.push(slot);
            }
        }
        if !cycle.is_empty() {
            palette.cycle = cycle;
        }
        palette
    }

    /// Tells whether a slot holds a color, built in or custom.
    pub fn defines(&self, slot: u8) -> bool {
        slot < BUILT_IN || self.custom.iter().any(|color| color.slot == slot)
    }

    /// The custom colors, then the touch cycle, once the colors it names exist.
    pub fn definitions(&self) -> Vec<Command> {
        let mut commands: Vec<Command> = self
            .custom
            .iter()
            .map(|color| Command::SetColor {
                slot: color.slot,
                xy: color.xy,
            })
            .collect();
        commands.push(Command::SetTouchCycle {
            slots: self.cycle.clone(),
        });
        commands
    }

    /// The definitions, then no color in the other custom slots, which clears an earlier session.
    pub fn commands(&self) -> Vec<Command> {
        let mut commands = self.definitions();
        commands.extend(
            (BUILT_IN..SLOT_COUNT)
                .filter(|slot| !self.defines(*slot))
                .map(|slot| Command::SetColor { slot, xy: Xy::NONE }),
        );
        commands
    }

    /// The slot a new color takes: the lowest free one.
    pub fn free_slot(&self) -> Option<u8> {
        (BUILT_IN..=LAST_CUSTOM_SLOT).find(|slot| !self.defines(*slot))
    }

    /// Adds a custom color, for no `slot`, or changes one. Returns its slot.
    pub fn save_custom(&mut self, slot: Option<u8>, name: &str, xy: Xy) -> anyhow::Result<u8> {
        let name = valid_name(name).context("a name has 1 to 16 characters")?;
        ensure!(xy.is_chromaticity(), "not a chromaticity");
        match slot {
            None => {
                let slot = self.free_slot().context("five custom colors at most")?;
                self.custom.push(CustomColor { slot, name, xy });
                Ok(slot)
            }
            Some(slot) => {
                let color = self
                    .custom
                    .iter_mut()
                    .find(|color| color.slot == slot)
                    .context("no such custom color")?;
                color.name = name;
                color.xy = xy;
                Ok(slot)
            }
        }
    }

    /// Names a built-in color. A name equal to its default name in the
    /// language of the app is kept as none, so that it follows the language.
    pub fn rename_original(
        &mut self,
        slot: u8,
        name: Option<&str>,
        default_name: &str,
    ) -> anyhow::Result<()> {
        let entry = self
            .names
            .get_mut(usize::from(slot))
            .context("not a built-in color")?;
        *entry = match name {
            None => None,
            Some(name) => {
                let name = valid_name(name).context("a name has 1 to 16 characters")?;
                (name != default_name).then_some(name)
            }
        };
        Ok(())
    }

    /// Sets the touch cycle: 1 to 9 slots that hold a color, none twice.
    pub fn set_cycle(&mut self, slots: &[u8]) -> anyhow::Result<()> {
        let valid = (1..=TOUCH_CYCLE_MAX).contains(&slots.len())
            && slots.iter().all(|slot| self.defines(*slot))
            && slots
                .iter()
                .enumerate()
                .all(|(at, slot)| !slots[..at].contains(slot));
        ensure!(valid, "not a touch cycle");
        self.cycle = slots.to_vec();
        Ok(())
    }

    /// The cycle closes on the color that goes, and becomes the default one if left empty.
    pub fn without(mut self, slot: u8) -> Self {
        self.custom.retain(|color| color.slot != slot);
        self.cycle.retain(|kept| *kept != slot);
        if self.cycle.is_empty() {
            self.cycle = DEFAULT_CYCLE.to_vec();
        }
        self
    }

    /// The share code of the palette: `SHARE_PREFIX`, then its names, colors
    /// and cycle in JSON, in base64url without padding. In the code, the
    /// custom colors go by their rank, never by their slot.
    pub fn share_code(&self) -> String {
        let rank = |slot: u8| -> u8 {
            self.custom
                .iter()
                .position(|color| color.slot == slot)
                .map_or(slot, |at| BUILT_IN + at as u8)
        };
        let shared = Shared {
            v: SHARE_VERSION,
            n: self.names.clone(),
            c: self
                .custom
                .iter()
                .map(|color| (color.name.clone(), color.xy.x, color.xy.y))
                .collect(),
            t: self.cycle.iter().map(|slot| rank(*slot)).collect(),
        };
        let json = serde_json::to_vec(&shared).unwrap_or_default();
        format!("{SHARE_PREFIX}{}", URL_SAFE_NO_PAD.encode(json))
    }
}

/// The prefix of a share code, which keeps its capitals.
pub const SHARE_PREFIX: &str = "DISLED2-";
/// The version of the content of a share code: 2, its colors as
/// chromaticities. A later one raises it only if an older app would misread
/// the code; version 1 codes, with `#RRGGBB` colors, no longer read.
const SHARE_VERSION: u8 = 2;
/// A code that grows beyond this many characters while it is read is refused.
const SHARE_MAX: usize = 4096;

/// The content of a share code, with short keys: the names of the built-in
/// colors, the custom colors as name, x and y, and the cycle, where the
/// custom colors go by `BUILT_IN` + rank.
#[derive(Debug, Serialize, Deserialize)]
struct Shared {
    v: u8,
    n: [Option<String>; BUILT_IN as usize],
    c: Vec<(String, u16, u16)>,
    t: Vec<u8>,
}

/// Reads a share code in a pasted text, which may hold other words and the
/// line breaks of a messaging app: the pieces from the prefix on join until they decode.
pub fn read_share_code(text: &str) -> Option<Palette> {
    let mut code = String::new();
    for piece in text[text.find(SHARE_PREFIX)?..].split_whitespace() {
        code.push_str(piece);
        if code.len() > SHARE_MAX {
            return None;
        }
        if let Some(palette) = decode_share(&code) {
            return Some(palette);
        }
    }
    None
}

/// The palette of a share code, if every part of it holds.
fn decode_share(code: &str) -> Option<Palette> {
    let bytes = URL_SAFE_NO_PAD
        .decode(code.strip_prefix(SHARE_PREFIX)?)
        .ok()?;
    let shared: Shared = serde_json::from_slice(&bytes).ok()?;
    if shared.v != SHARE_VERSION || shared.c.len() > CUSTOM_MAX {
        return None;
    }
    let mut palette = Palette::default();
    for (entry, name) in palette.names.iter_mut().zip(&shared.n) {
        *entry = match name {
            None => None,
            Some(name) => Some(valid_name(name)?),
        };
    }
    for (rank, (name, x, y)) in shared.c.iter().enumerate() {
        let xy = Xy { x: *x, y: *y };
        palette.custom.push(CustomColor {
            slot: BUILT_IN + rank as u8,
            name: valid_name(name)?,
            xy: xy.is_chromaticity().then_some(xy)?,
        });
    }
    palette.set_cycle(&shared.t).ok()?;
    Some(palette)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    const VIOLET: Xy = Xy { x: 16384, y: 7864 };
    const BLUE: Xy = Xy { x: 12452, y: 11796 };
    const YELLOW: Xy = Xy { x: 28836, y: 31457 };

    /// Two custom colors, Musique in slot 4 and Focus in slot 5, the second
    /// in the cycle.
    fn two_colors() -> Palette {
        Palette::from_value(&json!({
            "names": [null, "Libre", null, null],
            "custom": [
                { "slot": 4, "name": "Musique", "xy": { "x": 16384, "y": 7864 } },
                { "slot": 5, "name": "Focus", "xy": { "x": 12452, "y": 11796 } }
            ],
            "cycle": [0, 5, 1, 2]
        }))
    }

    #[test]
    fn a_saved_palette_reads_back_as_it_was() {
        // What the settings save, the next start reads: a field renamed on
        // one side only would lose every color of the user.
        let palette = two_colors();
        let saved = serde_json::to_value(&palette).expect("JSON");
        assert_eq!(saved["schema"], 2);
        assert_eq!(Palette::from_value(&saved), palette);
    }

    #[test]
    fn a_saved_palette_keeps_every_valid_part() {
        let palette = Palette::from_value(&json!({
            "names": [null, "  Libre  ", "", "Une phrase bien trop longue"],
            "custom": [
                { "slot": 4, "name": "Musique", "xy": { "x": 16384, "y": 7864 } },
                { "slot": 4, "name": "Doublon", "xy": { "x": 16384, "y": 7864 } },
                { "slot": 9, "name": "Trop loin", "xy": { "x": 16384, "y": 7864 } },
                { "slot": 5, "name": "Aucune", "xy": { "x": 0, "y": 0 } },
                { "slot": 7, "name": "Hors champ", "xy": { "x": 40000, "y": 30000 } },
                { "slot": 8, "name": "Version 1", "hex": "#A15DFF" },
                { "slot": 6, "name": "Focus", "xy": { "x": 12452, "y": 11796 } }
            ],
            "cycle": [0, 4, 4, 7, 2, 6]
        }));
        assert_eq!(palette.names, [None, Some("Libre".into()), None, None]);
        let slots: Vec<u8> = palette.custom.iter().map(|c| c.slot).collect();
        assert_eq!(slots, [4, 6]);
        assert_eq!(palette.cycle, [0, 4, 2, 6]);

        let nothing_valid = json!({ "cycle": [5, 12] });
        assert_eq!(Palette::from_value(&nothing_valid), Palette::default());
    }

    #[test]
    fn a_custom_color_is_valid_and_takes_one_of_the_five_slots() {
        let mut palette = two_colors().without(4);
        for (slot, name, xy) in [
            (None, "   ", VIOLET),
            (None, "Dix-sept lettres!", VIOLET),
            (None, "Aucune", Xy::NONE),
            (None, "Hors champ", Xy { x: 40000, y: 30000 }),
            (Some(4), "Absente", VIOLET),
        ] {
            assert!(palette.save_custom(slot, name, xy).is_err(), "{name}");
        }
        for free in [4, 6, 7, 8] {
            let saved = palette.save_custom(None, "  Lecture  ", YELLOW);
            assert_eq!(saved.expect("saved"), free);
        }
        assert!(palette.save_custom(None, "Six", VIOLET).is_err());
        assert_eq!(palette.custom[4].name, "Lecture");
        palette.save_custom(Some(8), "Bleu", BLUE).expect("saved");
        assert_eq!(palette.custom[4].xy, BLUE);
    }

    #[test]
    fn the_cycle_closes_on_a_color_that_goes() {
        assert_eq!(two_colors().without(5).cycle, [0, 1, 2]);
        // The only color of the cycle: the default cycle comes back.
        let mut alone = two_colors();
        alone.set_cycle(&[4]).expect("cycle");
        assert_eq!(alone.without(4).cycle, DEFAULT_CYCLE);
    }

    #[test]
    fn a_share_code_reads_back_from_a_message_that_broke_it() {
        // Slots with a gap: the code goes by rank.
        let mut palette = two_colors().without(4);
        palette.save_custom(None, "Lecture", YELLOW).expect("saved");
        palette.set_cycle(&[0, 5, 4]).expect("cycle");
        let code = palette.share_code();
        assert!(code.starts_with("DISLED2-"));
        let (head, tail) = code.split_at(30);
        let message = format!("Voici : {head}\r\n{tail}\nMerci");
        let read = read_share_code(&message).expect("read");
        assert_eq!(read.names, palette.names);
        let colors: Vec<(&str, Xy, u8)> = read
            .custom
            .iter()
            .map(|c| (c.name.as_str(), c.xy, c.slot))
            .collect();
        assert_eq!(colors, [("Focus", BLUE, 4), ("Lecture", YELLOW, 5)]);
        assert_eq!(read.cycle, [0, 4, 5]);
    }

    #[test]
    fn every_unreadable_code_is_refused_alike() {
        let code_of = |content: &Value| {
            let json = serde_json::to_vec(content).expect("JSON");
            format!("{SHARE_PREFIX}{}", URL_SAFE_NO_PAD.encode(json))
        };
        let good = json!({
            "v": 2,
            "n": [null, "Libre", null, null],
            "c": [["Musique", 16384, 7864]],
            "t": [0, 4]
        });
        assert!(read_share_code(&code_of(&good)).is_some());
        let mut unreadable = vec![
            "pas de code ici".to_owned(),
            "DISLED2-%%%%".to_owned(),
            // A code joined with what follows it on the same line.
            format!("{}merci", code_of(&good)),
        ];
        let changes: [(&str, Value); 10] = [
            // A code of version 1, its colors as #RRGGBB.
            ("v", json!(1)),
            ("c", json!([["Musique", "9B59F6"]])),
            ("c", json!(vec![("Couleur", 16384, 7864); 6])),
            ("c", json!([["Aucune", 0, 0]])),
            ("c", json!([["Hors champ", 40000, 30000]])),
            ("n", json!([null, "Dix-sept lettres!", null, null])),
            ("t", json!([])),
            ("t", json!([0, 5])),
            ("t", json!([0, 4, 0])),
            ("too long", json!("a".repeat(4200))),
        ];
        for (key, value) in changes {
            let mut content = good.clone();
            content[key] = value;
            unreadable.push(code_of(&content));
        }
        for text in unreadable {
            assert_eq!(read_share_code(&text), None, "{text:.60}");
        }
    }
}
