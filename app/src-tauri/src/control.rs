// SPDX-License-Identifier: GPL-3.0-or-later
// SPDX-FileCopyrightText: 2026 The Disled contributors

//! What the lamp has to show. The first of these wins: the preview of the
//! editor, the color of the integration it follows, that of a call, the color
//! of the user. Also the alerts, and the lamp handed back as the app quits.
//!
//! A pure core, `Control::step`, decides from what happens to the lamp, in
//! the windows, in the plugins and on the microphone; the functions around
//! it carry out what it decides, the microphone monitor included.

use std::collections::HashMap;
use std::sync::mpsc::Sender;
use std::time::{Duration, Instant};

use disled_protocol::{ChangeSource, Command, ProtocolError, SetState, State, TouchMode, Xy};
use parking_lot::Mutex;
use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Manager};

use crate::calls;
use crate::colors::{LampColor, PLUGIN_SLOT, PREVIEW_SLOT, Palette};
use crate::device::DeviceHandle;
use crate::lamp;
use crate::plugins::manifest::Icon;
use crate::published::Published;
use crate::settings::{self, CallSettings};

pub(crate) const EVENT_CONTROL: &str = "control-changed";

/// Breaths of an alert, the same for every plugin.
const ALERT_COUNT: u8 = 3;
/// Length of a breath, chosen by eye on a closed lamp: 4.5 s in all.
const ALERT_PERIOD_MS: u16 = 1500;
/// The alert of every plugin.
const ALERT: Command = Command::Alert {
    count: ALERT_COUNT,
    period_ms: ALERT_PERIOD_MS,
};
/// An alert counts as over this long after its breaths, should its
/// ALERT_DONE never come.
const ALERT_MARGIN: Duration = Duration::from_secs(2);
/// One alert at most this often for each plugin.
const ALERT_SPACING: Duration = Duration::from_secs(10);
/// How long the app waits for the lamp to take the commands of its exit.
const QUIT_WAIT: Duration = Duration::from_millis(200);
/// The integration the lamp follows changes its color at most this often,
/// 4 times a second: with the fade of the lamp, the colors flow into each
/// other, at most 2 back and forth a second, under the 3 flashes a second of
/// the accessibility guidelines.
pub(crate) const INTEGRATION_SPACING: Duration = Duration::from_millis(250);

/// An integration the lamp can follow: an approved and enabled plugin that
/// picks a color, or an outdated one, which waits for its update.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(test, derive(ts_rs::TS), ts(export))]
pub struct Integration {
    pub id: String,
    pub name: String,
    pub icon: Icon,
    /// None before its first event.
    pub state: Option<IntegrationState>,
    pub problem: Option<Problem>,
}

/// The state an integration announces, and the color it gives the lamp.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(test, derive(ts_rs::TS), ts(export))]
pub struct IntegrationState {
    /// Such as "Claude travaille".
    pub label: String,
    pub color: LampColor,
    /// When the state began, seconds since 1970-01-01 UTC.
    pub since: u64,
}

/// What stops an integration.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(test, derive(ts_rs::TS), ts(export))]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Problem {
    /// Made for an earlier Disled.
    Outdated,
    PortTaken {
        port: u16,
    },
    NotFound {
        program: String,
    },
    /// It crashed, and starts again after a pause.
    Stopped,
    /// It stopped for good, until the user starts it again.
    Failed,
}

/// What the call line of the popup reads.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
#[cfg_attr(test, derive(ts_rs::TS), ts(export))]
pub struct CallStatus {
    /// This system can tell a call from the microphone.
    pub available: bool,
    /// A call is under way, in manual mode with the microphone on.
    pub in_call: bool,
    /// The lamp shows the call color, which the user has not overridden.
    pub imposed: bool,
    /// The color the lamp gets back after the call, while imposed.
    pub back: Option<u8>,
}

/// What the windows show of the control.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
#[cfg_attr(test, derive(ts_rs::TS), ts(export))]
pub struct ControlStatus {
    /// The integration the lamp follows, none in manual mode.
    pub mode: Option<String>,
    /// The state of that integration, none before its first event.
    pub state: Option<IntegrationState>,
    pub calls: CallStatus,
    pub integrations: Vec<Integration>,
}

/// What the user chose for the lamp. Without a slot, it keeps its color.
#[derive(Debug, Clone, Copy, PartialEq, Deserialize)]
#[cfg_attr(test, derive(ts_rs::TS), ts(export, optional_fields))]
pub struct LampChoice {
    pub on: bool,
    pub slot: Option<u8>,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Input {
    /// A version 3 lamp got the settings and the palette.
    Connected,
    Disconnected,
    /// A STATE of the lamp, a reply or a change.
    State(State),
    Choose(LampChoice),
    /// The source the lamp follows: an integration, or none for manual.
    Follow(Option<String>),
    /// The user removed the plugin of this id.
    Forget(String),
    /// The integrations on offer, from the plugins.
    Integrations(Vec<Integration>),
    CallSettings(CallSettings),
    /// A run of the microphone monitor hears a call begin, or end.
    Call {
        run: u64,
        in_call: bool,
    },
    /// The editor shows a color on the lamp, or closes.
    Preview(Option<Xy>),
    /// The color of `slot` was deleted: `first`, that of the cycle, replaces it.
    ColorLeft {
        slot: u8,
        first: u8,
    },
    /// A plugin asks for an alert.
    Alert {
        plugin: String,
    },
    AlertDone,
    Refused {
        command: u8,
        error: ProtocolError,
    },
    /// A self-test started, or ended.
    SelfTest(bool),
    /// The time that a color of the integration waited for is over.
    Wake,
    /// The app restarts, for an update of its own.
    Restart,
    Quit,
}

#[derive(Debug, Clone, PartialEq)]
enum Effect {
    /// A command for the lamp; `user` when it carries a choice of the user,
    /// whose refusal the windows show.
    Send { command: Command, user: bool },
    /// The settings and the palette again, as at a connection.
    SendSettings,
    /// The heartbeat of the integrations mode, on or off.
    Heartbeat(bool),
    /// The microphone monitor starts under the number of its run, or
    /// stops.
    Monitor(Option<u64>),
    /// `Input::Wake` after this long.
    Wake(Duration),
    /// The source that the user chose, to save for the next start.
    Remember(Option<String>),
}

/// A command that the backend sends on its own.
fn automatic(command: Command) -> Effect {
    Effect::Send {
        command,
        user: false,
    }
}

/// Gives the lamp its own behavior back as the app quits.
fn hand_back(effects: &mut Vec<Effect>) {
    effects.push(automatic(Command::SetTouchSensitivity { percent: 0 }));
    effects.extend(Palette::default().commands().into_iter().map(automatic));
}

/// The preview slot emptied, once the lamp left it.
const PREVIEW_OVER: Command = Command::SetColor {
    slot: PREVIEW_SLOT,
    xy: Xy::NONE,
};

/// The lamp as the user left it, by a click or a touch.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Own {
    on: bool,
    slot: u8,
}

#[derive(Debug, Default)]
struct Control {
    /// The integration that the user chose, kept while its plugin is away.
    chosen: Option<String>,
    /// The one the lamp follows, the chosen one while it is on offer.
    mode: Option<String>,
    integrations: Vec<Integration>,
    /// The color that the integration the lamp follows last gave it, and
    /// when.
    integration_shown: Option<(LampColor, Instant)>,
    /// A color of that integration that came too soon after it, and waits
    /// for its turn: the last one only.
    integration_pending: Option<LampColor>,
    /// A version 3 lamp is there.
    connected: bool,
    /// Its last STATE.
    state: Option<State>,
    /// None until the first STATE of a connection.
    own: Option<Own>,
    /// The color that the app had given a lamp that left, and that of the
    /// user under it: a lamp on a powered hub comes back in the first one.
    lent: Option<(u8, u8)>,
    preview: Option<Xy>,
    calls: CallSettings,
    /// This system can tell a call from the microphone.
    calls_available: bool,
    /// The run of the microphone monitor, while it runs.
    monitor: Option<u64>,
    /// The runs started so far.
    runs: u64,
    /// The monitor that runs hears a call.
    in_call: bool,
    /// The call color holds the lamp, until the user chooses another.
    imposed: bool,
    /// When the alert under way began.
    alert: Option<Instant>,
    last_alerts: HashMap<String, Instant>,
    self_test: bool,
    refused_in_test: bool,
}

impl Control {
    fn new(calls: CallSettings, calls_available: bool, chosen: Option<String>) -> Self {
        Self {
            calls,
            calls_available,
            chosen,
            ..Self::default()
        }
    }

    fn status(&self) -> ControlStatus {
        ControlStatus {
            mode: self.mode.clone(),
            state: self.integration_state().cloned(),
            calls: CallStatus {
                available: self.calls_available,
                in_call: self.in_call && self.own.is_some(),
                imposed: self.imposed,
                back: self.own.filter(|_| self.imposed).map(|own| own.slot),
            },
            integrations: self.integrations.clone(),
        }
    }

    fn offered(&self, id: &str) -> Option<&Integration> {
        self.integrations.iter().find(|known| known.id == id)
    }

    fn integration_state(&self) -> Option<&IntegrationState> {
        self.offered(self.mode.as_ref()?)?.state.as_ref()
    }

    /// The color the lamp has to show under the preview of the editor.
    fn wanted(&self) -> Option<LampColor> {
        let own = self.own.map(|own| LampColor::Slot(own.slot));
        match self.mode {
            Some(_) => self.integration_shown.map(|(color, _)| color).or(own),
            None if self.imposed => Some(LampColor::Slot(self.calls.color)),
            None => own,
        }
    }

    /// The commands that set `state` with the color the lamp has to show.
    fn show(&self, state: SetState) -> Vec<Effect> {
        let commands = match (self.preview, self.wanted()) {
            (Some(xy), _) => vec![
                Command::SetColor {
                    slot: PREVIEW_SLOT,
                    xy,
                },
                Command::SetState(SetState {
                    color: Some(PREVIEW_SLOT),
                    ..state
                }),
            ],
            (None, Some(color)) => color.commands(state),
            (None, None) => vec![Command::SetState(state)],
        };
        commands.into_iter().map(automatic).collect()
    }

    /// Shows a color that changed, or leaves it to the end of the preview.
    fn refresh(&self, effects: &mut Vec<Effect>) {
        if self.preview.is_none() {
            effects.extend(self.show(SetState::default()));
        }
    }

    /// The touch mode and the color of the source the lamp follows.
    fn impose(&self) -> Vec<Effect> {
        let touch_mode = match self.mode {
            Some(_) => TouchMode::PowerOnly,
            None => TouchMode::Normal,
        };
        self.show(SetState {
            touch_mode: Some(touch_mode),
            ..SetState::default()
        })
    }

    fn forget_lamp(&mut self) {
        if let (Some(own), Some(state)) = (self.own, &self.state) {
            self.lent = (own.slot != state.color).then_some((state.color, own.slot));
        }
        self.connected = false;
        self.state = None;
        self.own = None;
        self.preview = None;
        self.imposed = false;
        self.integration_shown = None;
        self.integration_pending = None;
        self.alert = None;
        self.self_test = false;
        self.refused_in_test = false;
    }

    fn step(&mut self, now: Instant, input: Input) -> Vec<Effect> {
        let mut effects = Vec::new();
        match input {
            Input::Connected => {
                self.forget_lamp();
                self.connected = true;
                self.integration_shown = self.integration_state().map(|state| (state.color, now));
                effects.extend(self.impose());
                if self.mode.is_some() {
                    effects.push(Effect::Heartbeat(true));
                }
            }
            Input::Disconnected => self.forget_lamp(),
            Input::State(state) => self.hear(state, &mut effects),
            Input::Choose(LampChoice { on, slot }) => {
                if let Some(own) = &mut self.own {
                    own.on = on;
                    own.slot = slot.unwrap_or(own.slot);
                }
                let previewed = slot.is_some() && self.preview.take().is_some();
                // The power alone is no choice of a color.
                if slot.is_some() {
                    self.imposed = false;
                    self.choose_source(None, now, &mut effects);
                }
                effects.push(Effect::Send {
                    command: Command::SetState(SetState {
                        on: Some(on),
                        color: slot,
                        ..SetState::default()
                    }),
                    user: true,
                });
                if previewed {
                    effects.push(automatic(PREVIEW_OVER));
                }
            }
            Input::Follow(chosen) => self.choose_source(chosen, now, &mut effects),
            Input::Forget(id) => {
                if self.chosen.as_ref() == Some(&id) {
                    self.choose_source(None, now, &mut effects);
                }
            }
            Input::Integrations(integrations) => {
                self.integrations = integrations;
                self.settle(now, &mut effects);
                // The color follows the state, the power never. Without a
                // state, the lamp keeps the color it has.
                if self.connected
                    && let Some(color) = self.integration_state().map(|state| state.color)
                {
                    self.show_integration(now, color, &mut effects);
                }
            }
            Input::Wake => {
                if let Some(color) = self.integration_pending.take() {
                    self.show_integration(now, color, &mut effects);
                }
            }
            Input::CallSettings(calls) => {
                let before = std::mem::replace(&mut self.calls, calls);
                if !calls.mic {
                    self.end_call(&mut effects);
                } else if self.imposed && calls.color != before.color {
                    self.refresh(&mut effects);
                }
            }
            // A run stopped since may still have spoken.
            Input::Call { run, in_call } if self.monitor == Some(run) => {
                self.in_call = in_call;
                if in_call {
                    self.start_call(&mut effects);
                } else {
                    self.end_call(&mut effects);
                }
            }
            Input::Call { .. } => {}
            Input::Preview(Some(xy)) => {
                if self.preview.is_some() {
                    self.preview = Some(xy);
                    effects.push(automatic(Command::SetColor {
                        slot: PREVIEW_SLOT,
                        xy,
                    }));
                } else if self.own.is_some() {
                    self.preview = Some(xy);
                    effects.extend(self.show(SetState {
                        on: Some(true),
                        ..SetState::default()
                    }));
                }
            }
            Input::Preview(None) => {
                if self.preview.take().is_some() {
                    effects.extend(self.show(SetState {
                        on: self.own.map(|own| own.on),
                        ..SetState::default()
                    }));
                    effects.push(automatic(PREVIEW_OVER));
                }
            }
            Input::ColorLeft { slot, first } => {
                if let Some(own) = self.own.as_mut().filter(|own| own.slot == slot) {
                    own.slot = first;
                }
                if let Some((_, own)) = self.lent.as_mut().filter(|(_, own)| *own == slot) {
                    *own = first;
                }
                let left = LampColor::Slot(slot);
                if self
                    .integration_shown
                    .take_if(|(color, _)| *color == left)
                    .is_some()
                {
                    self.refresh(&mut effects);
                }
            }
            Input::Alert { plugin } => {
                let lit = self.state.as_ref().is_some_and(|state| state.on);
                let length =
                    Duration::from_millis(u64::from(ALERT_COUNT) * u64::from(ALERT_PERIOD_MS))
                        + ALERT_MARGIN;
                let running = self
                    .alert
                    .is_some_and(|since| now.saturating_duration_since(since) < length);
                let spaced = self
                    .last_alerts
                    .get(&plugin)
                    .is_none_or(|last| now.saturating_duration_since(*last) >= ALERT_SPACING);
                // No queue: a request that cannot play now is lost.
                if self.connected && lit && !self.self_test && !running && spaced {
                    self.alert = Some(now);
                    self.last_alerts.insert(plugin, now);
                    effects.push(automatic(ALERT));
                }
            }
            Input::AlertDone => self.alert = None,
            Input::Refused { command, error } => {
                if command == ALERT.code() {
                    self.alert = None;
                }
                if error == ProtocolError::Busy && self.self_test {
                    self.refused_in_test = true;
                }
            }
            Input::SelfTest(running) => {
                self.self_test = running;
                if std::mem::take(&mut self.refused_in_test) && !running && self.connected {
                    effects.push(Effect::SendSettings);
                    effects.extend(self.impose());
                    effects.push(automatic(Command::SetState(SetState {
                        on: self.own.map(|own| own.on),
                        ..SetState::default()
                    })));
                }
            }
            leaving @ (Input::Restart | Input::Quit) => {
                if self.connected {
                    self.give_back(&mut effects);
                    if leaving == Input::Quit {
                        hand_back(&mut effects);
                    }
                }
                self.forget_lamp();
            }
        }
        self.watch(&mut effects);
        effects
    }

    fn hear(&mut self, state: State, effects: &mut Vec<Effect>) {
        let previous = self.state.replace(state.clone());
        // A touch shows as a change that the touch made: a reply
        // repeats the number and the source of the last change.
        let touched = state.source == ChangeSource::Touch
            && previous
                .as_ref()
                .is_some_and(|last| last.state_seq != state.state_seq);
        // A short touch chooses a color, a long one the power only.
        if touched && previous.is_some_and(|last| last.color != state.color) {
            self.imposed = false;
            if self.preview.take().is_some() {
                effects.push(automatic(PREVIEW_OVER));
            }
        }
        // The slots of the plugins and of the preview are nobody's choice.
        let chosen = state.color < PLUGIN_SLOT;
        if let Some(own) = &mut self.own {
            if touched || !(self.preview.is_some() || self.self_test) {
                own.on = state.on;
            }
            let held =
                self.mode.is_some() || self.imposed || self.preview.is_some() || self.self_test;
            if chosen && !held {
                own.slot = state.color;
            }
        } else {
            let lent = self.lent.take().filter(|(shown, _)| *shown == state.color);
            let slot = lent.map(|(_, own)| own);
            let Some(slot) = slot.or(chosen.then_some(state.color)) else {
                return;
            };
            self.own = Some(Own { on: state.on, slot });
            // A call heard before the lamp told its state.
            if self.in_call {
                self.start_call(effects);
            } else if slot != state.color {
                self.refresh(effects);
            }
        }
    }

    /// Gives the color of the user back as the app leaves: an app that starts
    /// again takes the color of the lamp for that of the user.
    fn give_back(&mut self, effects: &mut Vec<Effect>) {
        let followed = self.mode.take().is_some();
        let previewed = self.preview.take().is_some();
        if followed {
            effects.push(Effect::Heartbeat(false));
        }
        if std::mem::take(&mut self.imposed) || followed || previewed {
            effects.extend(self.show(SetState {
                on: self.own.filter(|_| previewed).map(|own| own.on),
                touch_mode: Some(TouchMode::Normal),
                ..SetState::default()
            }));
        }
    }

    /// The microphone monitor runs only while it serves: the switch on, a
    /// system that tells calls, in manual mode, with a version 3 lamp. Each
    /// start is a new run, which first hears no call.
    fn watch(&mut self, effects: &mut Vec<Effect>) {
        let wanted =
            self.calls.mic && self.calls_available && self.mode.is_none() && self.connected;
        if wanted == self.monitor.is_some() {
            return;
        }
        self.in_call = false;
        self.monitor = wanted.then(|| {
            self.runs += 1;
            self.runs
        });
        effects.push(Effect::Monitor(self.monitor));
    }

    /// Gives the lamp the color of the integration it follows, at most once
    /// every `INTEGRATION_SPACING`. A color that comes sooner waits for the
    /// end of that time, in the place of the one that waited, if any: the
    /// lamp always ends on the state the integration gives last.
    fn show_integration(&mut self, now: Instant, color: LampColor, effects: &mut Vec<Effect>) {
        if self.integration_shown.map(|(shown, _)| shown) == Some(color) {
            self.integration_pending = None;
            return;
        }
        let since = self
            .integration_shown
            .map(|(_, at)| now.saturating_duration_since(at));
        match since {
            Some(since) if since < INTEGRATION_SPACING => {
                if self.integration_pending.is_none() {
                    effects.push(Effect::Wake(INTEGRATION_SPACING - since));
                }
                self.integration_pending = Some(color);
            }
            _ => {
                self.integration_shown = Some((color, now));
                self.integration_pending = None;
                self.refresh(effects);
            }
        }
    }

    fn choose_source(&mut self, chosen: Option<String>, now: Instant, effects: &mut Vec<Effect>) {
        if chosen != self.chosen {
            self.chosen = chosen;
            effects.push(Effect::Remember(self.chosen.clone()));
        }
        self.settle(now, effects);
    }

    /// Follows the chosen integration while its plugin is on offer.
    fn settle(&mut self, now: Instant, effects: &mut Vec<Effect>) {
        let next = self.chosen.clone().filter(|id| self.offered(id).is_some());
        if next != self.mode {
            self.follow(next, now, effects);
        }
    }

    /// Changes the source the lamp follows. Back to manual, the heartbeat
    /// stops before the touch goes back to normal, so that none follows.
    fn follow(&mut self, mode: Option<String>, now: Instant, effects: &mut Vec<Effect>) {
        let was_manual = self.mode.is_none();
        self.mode = mode;
        self.imposed = false;
        self.integration_shown = self.integration_state().map(|state| (state.color, now));
        self.integration_pending = None;
        if !self.connected {
            return;
        }
        if self.mode.is_none() {
            effects.push(Effect::Heartbeat(false));
        }
        effects.extend(self.impose());
        if was_manual {
            effects.push(Effect::Heartbeat(true));
        }
    }

    /// A call takes the lamp, lit or not, once the lamp told its own color.
    fn start_call(&mut self, effects: &mut Vec<Effect>) {
        if self.own.is_some() {
            self.imposed = true;
            self.refresh(effects);
        }
    }

    /// The call ends: the lamp gets its color back, unless the user chose
    /// another during the call.
    fn end_call(&mut self, effects: &mut Vec<Effect>) {
        if std::mem::take(&mut self.imposed) {
            self.refresh(effects);
        }
    }
}

/// The core, and the sender whose drop stops the monitor.
pub struct ControlState(Mutex<(Control, Option<Sender<()>>)>);

impl ControlState {
    pub fn new(calls: CallSettings, calls_available: bool, chosen: Option<String>) -> Self {
        Self(Mutex::new((
            Control::new(calls, calls_available, chosen),
            None,
        )))
    }

    pub fn status(&self) -> ControlStatus {
        self.0.lock().0.status()
    }
}

/// Feeds the core, carries out its decisions and publishes its status, all
/// under its lock: the commands leave in the order of the decisions.
pub fn input(app: &AppHandle, input: Input) {
    let control = app.state::<ControlState>();
    let (core, monitor) = &mut *control.0.lock();
    for effect in core.step(Instant::now(), input) {
        carry_out(app, monitor, effect);
    }
    app.state::<Published<ControlStatus>>()
        .change(|status| *status = core.status());
}

fn carry_out(app: &AppHandle, monitor: &mut Option<Sender<()>>, effect: Effect) {
    let device = app.state::<DeviceHandle>();
    match effect {
        Effect::Send {
            command,
            user: true,
        } => device.send(command),
        Effect::Send {
            command,
            user: false,
        } => device.send_automatic(command),
        Effect::SendSettings => lamp::send_settings(app),
        Effect::Heartbeat(on) => device.heartbeat(on),
        Effect::Monitor(run) => {
            *monitor = run.map(|run| calls::follow(app.clone(), run));
        }
        Effect::Wake(after) => {
            let app = app.clone();
            tauri::async_runtime::spawn(async move {
                tokio::time::sleep(after).await;
                input(&app, Input::Wake);
            });
        }
        Effect::Remember(chosen) => {
            if let Err(error) = settings::save_mode(app, chosen) {
                log::warn!("save the plugin to follow: {error:#}");
            }
        }
    }
}

/// Gives the lamp back as the app ends, and waits a moment for it. An app that
/// restarts leaves its settings and its palette, which it sends again.
pub fn release(app: &AppHandle, restarting: bool) {
    let leaving = if restarting {
        Input::Restart
    } else {
        Input::Quit
    };
    input(app, leaving);
    app.state::<DeviceHandle>().flush(QUIT_WAIT);
}

#[cfg(test)]
mod tests {
    use super::*;
    use ChangeSource::{AutoBrightness, Boot, Host, Touch};
    use disled_protocol::{BrightnessMode, SLOT_GREEN, SLOT_ORANGE, SLOT_RED, UsbLink};

    const VIOLET: Xy = Xy { x: 16384, y: 7864 };
    const FOLLOWED: CallSettings = CallSettings {
        mic: true,
        color: SLOT_RED,
    };

    fn state(on: bool, color: u8, state_seq: u16, source: ChangeSource) -> Input {
        Input::State(State {
            state_seq,
            on,
            color,
            brightness_mode: BrightnessMode::Auto,
            manual_level: 50,
            applied_level: 40,
            link: UsbLink::Configured,
            source,
            touch_mode: TouchMode::Normal,
            xy: Xy::NONE,
        })
    }

    /// A version 3 lamp, lit in green, the microphone followed, on a system
    /// that hears calls.
    fn control() -> (Control, Instant) {
        let mut control = Control::new(FOLLOWED, true, None);
        let now = Instant::now();
        control.step(now, Input::Connected);
        control.step(now, state(true, SLOT_GREEN, 1, Boot));
        (control, now)
    }

    /// What the monitor that runs hears.
    fn heard(control: &Control, in_call: bool) -> Input {
        Input::Call {
            run: control.monitor.expect("the monitor runs"),
            in_call,
        }
    }

    fn choose(on: bool, slot: Option<u8>) -> Input {
        Input::Choose(LampChoice { on, slot })
    }

    fn offer(color: Option<LampColor>) -> Input {
        Input::Integrations(vec![Integration {
            id: "claude-code".into(),
            name: "Claude Code".into(),
            icon: Icon::Terminal,
            state: color.map(|color| IntegrationState {
                label: "Claude travaille".into(),
                color,
                since: 1_793_000_000,
            }),
            problem: None,
        }])
    }

    fn announce(slot: u8) -> Input {
        offer(Some(LampColor::Slot(slot)))
    }

    fn follow() -> Input {
        Input::Follow(Some("claude-code".into()))
    }

    /// The control above, following an integration in state "working",
    /// orange.
    fn following() -> (Control, Instant) {
        let (mut control, now) = control();
        control.step(now, announce(SLOT_ORANGE));
        control.step(now, follow());
        (control, now)
    }

    fn set(state: SetState) -> Effect {
        automatic(Command::SetState(state))
    }

    fn color(slot: u8) -> Effect {
        set(SetState {
            color: Some(slot),
            ..SetState::default()
        })
    }

    fn power_and_color(on: bool, slot: u8) -> Effect {
        set(SetState {
            on: Some(on),
            color: Some(slot),
            ..SetState::default()
        })
    }

    fn touch(mode: TouchMode, color: Option<u8>) -> Effect {
        set(SetState {
            color,
            touch_mode: Some(mode),
            ..SetState::default()
        })
    }

    fn slot_color(slot: u8, xy: Xy) -> Effect {
        automatic(Command::SetColor { slot, xy })
    }

    #[test]
    fn a_call_shows_its_color_then_gives_the_lamp_back() {
        // The color alone: a lamp that is off stays off.
        for on in [true, false] {
            let (mut control, now) = control();
            control.step(now, state(on, SLOT_ORANGE, 2, Touch));
            assert_eq!(control.step(now, heard(&control, true)), [color(SLOT_RED)]);
            assert_eq!(control.status().calls.back, Some(SLOT_ORANGE));
            assert_eq!(
                control.step(now, heard(&control, false)),
                [color(SLOT_ORANGE)]
            );
        }
    }

    #[test]
    fn a_color_chosen_during_a_call_keeps_the_hand_the_power_does_not() {
        for (input, given_back) in [
            (choose(true, Some(SLOT_ORANGE)), vec![]),
            (state(true, SLOT_GREEN, 3, Touch), vec![]),
            (choose(false, None), vec![color(SLOT_GREEN)]),
            (state(false, SLOT_RED, 3, Touch), vec![color(SLOT_GREEN)]),
        ] {
            let (mut control, now) = control();
            control.step(now, state(true, SLOT_GREEN, 2, Touch));
            control.step(now, heard(&control, true));
            // A reply that repeats the last touch is no touch.
            control.step(now, state(true, SLOT_RED, 2, Touch));
            control.step(now, input.clone());
            let end = control.step(now, heard(&control, false));
            assert_eq!(end, given_back, "{input:?}");
        }
    }

    #[test]
    fn a_call_follows_its_settings_at_once() {
        let settings = |mic, color| Input::CallSettings(CallSettings { mic, color });
        let (mut control, now) = control();
        control.step(now, heard(&control, true));
        assert_eq!(
            control.step(now, settings(true, SLOT_ORANGE)),
            [color(SLOT_ORANGE)]
        );
        assert_eq!(
            control.step(now, settings(false, SLOT_ORANGE)),
            [color(SLOT_GREEN), Effect::Monitor(None)]
        );
    }

    #[test]
    fn the_monitor_runs_only_while_it_serves() {
        let switch = |mic| Input::CallSettings(CallSettings { mic, ..FOLLOWED });
        let (mut control, now) = control();
        assert_eq!(control.step(now, switch(false)), [Effect::Monitor(None)]);
        assert_eq!(control.step(now, switch(true)), [Effect::Monitor(Some(2))]);
        assert_eq!(control.step(now, switch(true)), []);
        let stopped_run = Input::Call {
            run: 1,
            in_call: true,
        };
        assert_eq!(control.step(now, stopped_run), []);
        assert_eq!(
            control.step(now, Input::Disconnected),
            [Effect::Monitor(None)]
        );
        for mut control in [
            Control::new(CallSettings::default(), true, None),
            Control::new(FOLLOWED, false, None),
        ] {
            control.step(now, Input::Connected);
            assert_eq!(control.monitor, None);
        }
    }

    #[test]
    fn a_lamp_plugged_in_again_starts_afresh() {
        let (mut control, now) = control();
        control.step(now, heard(&control, true));
        control.step(now, Input::Disconnected);
        assert_eq!(
            control.step(now, Input::Connected),
            [touch(TouchMode::Normal, None), Effect::Monitor(Some(2))]
        );
        assert_eq!(control.step(now, state(true, SLOT_ORANGE, 1, Boot)), []);
        control.step(now, heard(&control, true));
        assert_eq!(control.status().calls.back, Some(SLOT_ORANGE));

        let (mut control, now) = following();
        control.step(now, Input::Disconnected);
        assert_eq!(
            control.step(now, Input::Connected),
            [
                touch(TouchMode::PowerOnly, Some(SLOT_ORANGE)),
                Effect::Heartbeat(true)
            ]
        );
    }

    #[test]
    fn a_lamp_that_kept_its_power_gets_the_color_of_the_user_back() {
        // It left in red: the color of the call, or of the integration.
        for (back_in, given_back) in [(SLOT_RED, SLOT_GREEN), (SLOT_ORANGE, SLOT_ORANGE)] {
            let (mut control, now) = control();
            control.step(now, heard(&control, true));
            control.step(now, state(true, SLOT_RED, 2, Host));
            control.step(now, Input::Disconnected);
            control.step(now, Input::Connected);
            let back = control.step(now, state(true, back_in, 3, ChangeSource::Usb));
            let given = (back_in != given_back).then(|| color(given_back));
            assert_eq!(back, Vec::from_iter(given));

            let (mut control, now) = following();
            control.step(now, state(true, SLOT_RED, 2, Host));
            control.step(now, Input::Disconnected);
            control.step(now, Input::Connected);
            control.step(now, state(true, back_in, 3, ChangeSource::Usb));
            let manual = control.step(now, Input::Follow(None));
            assert!(
                manual.contains(&touch(TouchMode::Normal, Some(given_back))),
                "{manual:?}"
            );
        }
    }

    #[test]
    fn a_deleted_color_leaves_the_lamp() {
        let deleted = || Input::ColorLeft {
            slot: 4,
            first: SLOT_ORANGE,
        };
        let (mut control, now) = control();
        control.step(now, choose(true, Some(4)));
        control.step(now, heard(&control, true));
        assert_eq!(control.step(now, deleted()), []);
        assert_eq!(
            control.step(now, heard(&control, false)),
            [color(SLOT_ORANGE)]
        );

        control.step(now, announce(4));
        control.step(now, follow());
        assert_eq!(control.step(now, deleted()), [color(SLOT_ORANGE)]);
    }

    #[test]
    fn an_integration_takes_the_lamp_from_a_call_then_gives_it_back() {
        let (mut control, now) = control();
        control.step(now, heard(&control, true));
        control.step(now, announce(SLOT_ORANGE));
        assert_eq!(
            control.step(now, follow()),
            [
                Effect::Remember(Some("claude-code".into())),
                touch(TouchMode::PowerOnly, Some(SLOT_ORANGE)),
                Effect::Heartbeat(true),
                Effect::Monitor(None)
            ]
        );
        control.step(now, state(true, SLOT_ORANGE, 2, Host));
        assert_eq!(
            control.step(now, Input::Follow(None)),
            [
                Effect::Remember(None),
                Effect::Heartbeat(false),
                touch(TouchMode::Normal, Some(SLOT_GREEN)),
                Effect::Monitor(Some(2))
            ]
        );
    }

    #[test]
    fn a_color_chosen_leaves_the_integration_the_power_does_not() {
        let (mut control, now) = following();
        control.step(now, choose(false, None));
        assert!(control.status().mode.is_some());
        let red = SetState {
            on: Some(true),
            color: Some(SLOT_RED),
            ..SetState::default()
        };
        // The lamp never passes through the former color of the user.
        assert_eq!(
            control.step(now, choose(true, Some(SLOT_RED))),
            [
                Effect::Remember(None),
                Effect::Heartbeat(false),
                touch(TouchMode::Normal, Some(SLOT_RED)),
                Effect::Send {
                    command: Command::SetState(red),
                    user: true,
                },
                Effect::Monitor(Some(2))
            ]
        );
    }

    #[test]
    fn a_new_state_changes_the_color_never_the_power() {
        let (mut control, now) = following();
        let now = now + INTEGRATION_SPACING;
        let own_color = || offer(Some(LampColor::Xy(VIOLET)));
        assert_eq!(
            control.step(now, own_color()),
            [slot_color(PLUGIN_SLOT, VIOLET), color(PLUGIN_SLOT)]
        );
        assert_eq!(control.step(now, own_color()), []);
        // Without a state, the lamp keeps its color.
        assert_eq!(control.step(now, offer(None)), []);
    }

    #[test]
    fn the_integration_changes_the_color_4_times_a_second_at_most() {
        // Orange shows at `now`, when the lamp starts to follow.
        let (mut control, now) = following();
        let at = |ms| now + Duration::from_millis(ms);
        // Red comes too soon: it waits for the end of the 250 ms.
        assert_eq!(
            control.step(at(100), announce(SLOT_RED)),
            [Effect::Wake(Duration::from_millis(150))]
        );
        // Green takes its place, without another wait.
        assert_eq!(control.step(at(200), announce(SLOT_GREEN)), []);
        assert_eq!(control.step(at(250), Input::Wake), [color(SLOT_GREEN)]);
        // Back to the color shown, nothing waits any more.
        control.step(at(300), announce(SLOT_RED));
        assert_eq!(control.step(at(310), announce(SLOT_GREEN)), []);
        assert_eq!(control.step(at(500), Input::Wake), []);
        // Spaced enough, a color shows at once.
        assert_eq!(control.step(at(510), announce(SLOT_RED)), [color(SLOT_RED)]);
        // One that waits drops with the integration.
        control.step(at(520), announce(SLOT_GREEN));
        control.step(at(530), Input::Follow(None));
        assert_eq!(control.step(at(800), Input::Wake), []);
    }

    #[test]
    fn the_chosen_integration_is_followed_while_it_is_on_offer() {
        let mut control = Control::new(FOLLOWED, true, Some("claude-code".into()));
        let now = Instant::now();
        control.step(now, Input::Connected);
        for (input, followed) in [
            (Input::Forget("timer".into()), false),
            (announce(SLOT_ORANGE), true),
            (Input::Integrations(Vec::new()), false),
            (announce(SLOT_ORANGE), true),
            (Input::Forget("claude-code".into()), false),
            (announce(SLOT_ORANGE), false),
        ] {
            control.step(now, input.clone());
            assert_eq!(control.status().mode.is_some(), followed, "{input:?}");
        }
    }

    #[test]
    fn the_editor_holds_the_lamp_until_it_closes() {
        let violet = || slot_color(PREVIEW_SLOT, VIOLET);
        let (mut control, now) = control();
        control.step(now, choose(false, None));
        assert_eq!(
            control.step(now, Input::Preview(Some(VIOLET))),
            [violet(), power_and_color(true, PREVIEW_SLOT)]
        );
        control.step(now, state(true, PREVIEW_SLOT, 2, Host));
        assert_eq!(control.step(now, Input::Preview(Some(VIOLET))), [violet()]);
        assert_eq!(control.step(now, heard(&control, true)), []);
        assert_eq!(
            control.step(now, Input::Preview(None)),
            [power_and_color(false, SLOT_RED), automatic(PREVIEW_OVER)]
        );
    }

    #[test]
    fn a_color_chosen_under_the_editor_ends_its_preview_the_power_does_not() {
        let over = || automatic(PREVIEW_OVER);
        for (input, left) in [
            (choose(true, Some(SLOT_ORANGE)), vec![]),
            (state(true, SLOT_ORANGE, 3, Touch), vec![]),
            (
                state(false, PREVIEW_SLOT, 3, Touch),
                vec![power_and_color(false, SLOT_GREEN), over()],
            ),
        ] {
            let (mut control, now) = control();
            control.step(now, Input::Preview(Some(VIOLET)));
            control.step(now, state(true, PREVIEW_SLOT, 2, Host));
            let effects = control.step(now, input.clone());
            assert_eq!(effects.contains(&over()), left.is_empty(), "{input:?}");
            assert_eq!(control.step(now, Input::Preview(None)), left, "{input:?}");
        }
    }

    #[test]
    fn one_alert_at_a_time_on_a_lit_lamp_and_every_10_s_for_each_plugin() {
        let alert = |plugin: &str| Input::Alert {
            plugin: plugin.into(),
        };
        let refused = Input::Refused {
            command: ALERT.code(),
            error: ProtocolError::LampOff,
        };
        let (mut control, now) = control();
        for (ms, input, sent) in [
            (0, state(false, SLOT_GREEN, 2, Touch), false),
            (0, alert("a"), false),
            (0, state(true, SLOT_GREEN, 3, Touch), false),
            (0, Input::SelfTest(true), false),
            (0, alert("a"), false),
            (0, Input::SelfTest(false), false),
            (0, alert("a"), true),
            (0, alert("b"), false),
            (0, Input::AlertDone, false),
            (0, alert("b"), true),
            (0, refused, false),
            (0, alert("c"), true),
            (0, Input::AlertDone, false),
            (9_999, alert("a"), false),
            (10_000, alert("a"), true),
            // An alert whose end never came is over after its breaths.
            (16_499, alert("b"), false),
            (16_500, alert("b"), true),
        ] {
            let effects = control.step(now + Duration::from_millis(ms), input.clone());
            assert_eq!(!effects.is_empty(), sent, "{input:?} at {ms} ms");
        }
    }

    #[test]
    fn a_self_test_that_refused_the_state_gets_it_again() {
        let (mut control, now) = control();
        control.step(now, heard(&control, true));
        control.step(now, Input::SelfTest(true));
        control.step(now, heard(&control, false));
        control.step(now, choose(false, None));
        let refused = Input::Refused {
            command: Command::SetState(SetState::default()).code(),
            error: ProtocolError::Busy,
        };
        control.step(now, refused);
        // The lamp still shows the call, which is not the color of the user.
        control.step(now, state(true, SLOT_RED, 2, AutoBrightness));
        assert_eq!(
            control.step(now, Input::SelfTest(false)),
            [
                Effect::SendSettings,
                touch(TouchMode::Normal, Some(SLOT_GREEN)),
                set(SetState {
                    on: Some(false),
                    ..SetState::default()
                })
            ]
        );
        // Nothing was refused this time.
        control.step(now, Input::SelfTest(true));
        assert_eq!(control.step(now, Input::SelfTest(false)), []);
    }

    #[test]
    fn quitting_hands_the_lamp_back_to_its_own_behavior() {
        let (mut control, now) = following();
        let mut handed_back = vec![
            Effect::Heartbeat(false),
            touch(TouchMode::Normal, Some(SLOT_GREEN)),
            automatic(Command::SetTouchSensitivity { percent: 0 }),
            automatic(Command::SetTouchCycle {
                slots: vec![0, 1, 2],
            }),
        ];
        handed_back.extend((4..16).map(|slot| slot_color(slot, Xy::NONE)));
        assert_eq!(control.step(now, Input::Quit), handed_back);
        // The last word of a program comes too late.
        let later = now + INTEGRATION_SPACING;
        assert_eq!(control.step(later, announce(SLOT_RED)), []);
    }

    #[test]
    fn a_restart_gives_the_color_of_the_user_back_and_no_more() {
        let (mut control, now) = control();
        control.step(now, heard(&control, true));
        assert_eq!(
            control.step(now, Input::Restart),
            [
                touch(TouchMode::Normal, Some(SLOT_GREEN)),
                Effect::Monitor(None)
            ]
        );
    }
}
