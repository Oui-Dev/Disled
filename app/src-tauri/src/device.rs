// SPDX-License-Identifier: GPL-3.0-or-later
// SPDX-FileCopyrightText: 2026 The Disled contributors

//! Connection to the lamp on a worker thread: discovery and reconnection,
//! command writes, message reads, and the heartbeat of the integrations
//! mode. A callback (lamp.rs) tells the app what happens.
//!
//! Until the INFO of a lamp says it speaks protocol 3, only GET_INFO goes to
//! it and only its INFO comes back: an older lamp gets the lock of the app,
//! with its firmware update, and nothing that it sends shows as an error.

use std::sync::mpsc::{self, RecvTimeoutError, TryRecvError};
use std::thread;
use std::time::{Duration, Instant};

use hidapi::{HidApi, HidDevice, HidResult};
use serde::Serialize;

use disled_protocol::{
    self as protocol, Command, DecodeError, Frame, Info, Message, PAYLOAD_SIZE, PROTOCOL_MAJOR,
    SetState, TouchMode, USB_PRODUCT_ID_DEBUG, USB_VENDOR_ID,
};

const READ_TIMEOUT_MS: i32 = 20;

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
#[cfg_attr(test, derive(ts_rs::TS), ts(export))]
pub struct Connection {
    pub presence: Presence,
    pub debug_build: bool,
    /// Known from the first INFO of the lamp.
    pub generation: Option<Generation>,
}

impl Connection {
    fn without(presence: Presence) -> Self {
        Self {
            presence,
            ..Self::default()
        }
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize)]
#[cfg_attr(test, derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "snake_case")]
pub enum Presence {
    /// The first scan has not ended: a slow device can hold it for a minute.
    #[default]
    Searching,
    NotFound,
    /// The system does not open the lamp, as without the udev rule on Linux.
    Refused,
    Connected,
}

/// What the protocol of a lamp lets the app do, read in its INFO.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[cfg_attr(test, derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "snake_case")]
pub enum Generation {
    /// Protocol 1 or 2, firmware 2.x and before: the app only reads its
    /// INFO, and updates its firmware.
    Older,
    /// Protocol 3, which this app drives.
    Current,
    /// A later protocol, which this app does not know.
    Newer,
}

impl Generation {
    pub fn of(info: &Info) -> Self {
        match info.protocol[0] {
            PROTOCOL_MAJOR => Generation::Current,
            major if major < PROTOCOL_MAJOR => Generation::Older,
            _ => Generation::Newer,
        }
    }
}

/// What the worker tells the app, in order.
#[derive(Debug, PartialEq)]
pub enum Event {
    /// The same absence comes again at each scan.
    Connection(Connection),
    /// `automatic` when it answers a command that the backend sent on its own.
    Message { frame: Frame, automatic: bool },
    /// A report that a version 3 lamp should not send.
    Unreadable(String),
}

/// What the worker gets from the rest of the app, in order.
enum Request {
    /// A command, `automatic` when the backend sends it on its own.
    Command { command: Command, automatic: bool },
    /// The heartbeat on or off. Through the same queue as the commands, so
    /// that none follows the command that turns the touch back to normal.
    Heartbeat(bool),
    /// Told once the lamp has the commands queued before.
    Flush(mpsc::Sender<()>),
}

pub struct DeviceHandle(mpsc::Sender<Request>);

impl DeviceHandle {
    /// Queues a command of the user, whose replies the windows get. Without a
    /// version 3 lamp it drops: the windows show that instead of an error.
    pub fn send(&self, command: Command) {
        self.request(Request::Command {
            command,
            automatic: false,
        });
    }

    /// Queues a command that the backend sends on its own: its refusal goes
    /// to the control, never to the windows.
    pub fn send_automatic(&self, command: Command) {
        self.request(Request::Command {
            command,
            automatic: true,
        });
    }

    /// Turns the heartbeat of the integrations mode on or off.
    pub fn heartbeat(&self, on: bool) {
        self.request(Request::Heartbeat(on));
    }

    /// Waits until the lamp has the commands queued so far, or `timeout`.
    pub fn flush(&self, timeout: Duration) {
        let (done, written) = mpsc::channel();
        self.request(Request::Flush(done));
        let _ = written.recv_timeout(timeout);
    }

    fn request(&self, request: Request) {
        // The worker lives as long as the app.
        let _ = self.0.send(request);
    }
}

/// The worker, its thread still to start, once the app can hear it.
pub struct Worker {
    requests: mpsc::Receiver<Request>,
    pace: Pace,
}

pub fn new() -> (DeviceHandle, Worker) {
    let (sender, requests) = mpsc::channel();
    let pace = Pace::default();
    (DeviceHandle(sender), Worker { requests, pace })
}

impl Worker {
    pub fn spawn(self, tell: impl FnMut(Event) + Send + 'static) {
        thread::Builder::new()
            .name("disled-usb".into())
            .spawn(move || {
                let mut scanner = Scanner::default();
                self.run(|| scanner.open(), tell);
            })
            .expect("spawn the USB worker thread");
    }

    fn run<P: Port>(
        self,
        mut open: impl FnMut() -> Result<(Connection, P), Presence>,
        mut tell: impl FnMut(Event),
    ) {
        let mut last = Presence::default();
        loop {
            match open() {
                Ok((connection, port)) => {
                    tell(Event::Connection(connection));
                    if let Exit::AppClosed = self.serve(&port, &mut tell) {
                        return;
                    }
                    last = Presence::NotFound;
                    tell(Event::Connection(Connection::without(last)));
                }
                Err(absence) => {
                    // A lamp just plugged in may refuse once.
                    if absence != Presence::Refused || last == Presence::Refused {
                        tell(Event::Connection(Connection::without(absence)));
                    }
                    last = absence;
                    if let Exit::AppClosed = self.wait() {
                        return;
                    }
                }
            }
        }
    }

    /// Waits for the next scan, and drops the requests made meanwhile.
    fn wait(&self) -> Exit {
        let next = Instant::now() + self.pace.scan;
        loop {
            let left = next.saturating_duration_since(Instant::now());
            match self.requests.recv_timeout(left) {
                Ok(_) => {}
                Err(RecvTimeoutError::Timeout) => return Exit::Disconnected,
                Err(RecvTimeoutError::Disconnected) => return Exit::AppClosed,
            }
        }
    }

    fn serve(&self, port: &impl Port, tell: &mut impl FnMut(Event)) -> Exit {
        let mut link = Link::new(port);
        // Learn who is there; the rest waits for its INFO.
        if !link.write(&Command::GetInfo, true) {
            return Exit::Disconnected;
        }
        let mut heartbeat = false;
        let mut buffer = [0u8; PAYLOAD_SIZE + 1];
        loop {
            loop {
                match self.requests.try_recv() {
                    Ok(Request::Command { command, automatic }) => {
                        if !link.write(&command, automatic) {
                            return Exit::Disconnected;
                        }
                    }
                    Ok(Request::Heartbeat(on)) => heartbeat = on,
                    Ok(Request::Flush(done)) => {
                        let _ = done.send(());
                    }
                    Err(TryRecvError::Empty) => break,
                    Err(TryRecvError::Disconnected) => return Exit::AppClosed,
                }
            }
            // Every command counts as a heartbeat.
            if heartbeat
                && link.last_write.elapsed() >= self.pace.heartbeat
                && !link.write(&heartbeat_command(), true)
            {
                return Exit::Disconnected;
            }
            let Some(length) = port.read(&mut buffer) else {
                return Exit::Disconnected;
            };
            // Nothing before the timeout, or a report of another ID.
            if let Some(decoded) = protocol::decode_report(&buffer[..length])
                && let Some(event) = link.receive(decoded)
            {
                tell(event);
            }
        }
    }
}

struct Pace {
    scan: Duration,
    /// Well under 10 s: after that silence, the lamp goes back to normal touch.
    heartbeat: Duration,
}

impl Default for Pace {
    fn default() -> Self {
        Self {
            scan: Duration::from_secs(1),
            heartbeat: Duration::from_secs(3),
        }
    }
}

enum Exit {
    Disconnected,
    AppClosed,
}

/// The heartbeat: a SET_STATE that only sets the touch to power only, which
/// also brings it back after a fallback.
fn heartbeat_command() -> Command {
    Command::SetState(SetState {
        touch_mode: Some(TouchMode::PowerOnly),
        ..SetState::default()
    })
}

/// The lamp, or the one that the tests play.
trait Port {
    /// False if the lamp is gone.
    fn write(&self, report: &[u8]) -> bool;
    /// The length of the report, 0 when none came, `None` if the lamp is gone.
    fn read(&self, buffer: &mut [u8]) -> Option<usize>;
}

impl Port for HidDevice {
    fn write(&self, report: &[u8]) -> bool {
        HidDevice::write(self, report)
            .inspect_err(|e| log::warn!("write to the lamp: {e}"))
            .is_ok()
    }

    fn read(&self, buffer: &mut [u8]) -> Option<usize> {
        self.read_timeout(buffer, READ_TIMEOUT_MS)
            .inspect_err(|e| log::warn!("read from the lamp: {e}"))
            .ok()
    }
}

/// What the worker keeps of one connection.
struct Link<'a, P> {
    port: &'a P,
    generation: Option<Generation>,
    /// The sequence number of the last command written.
    seq: u8,
    /// For each sequence number, whether the backend sent that command on
    /// its own.
    automatic: [bool; 256],
    last_write: Instant,
}

impl<'a, P: Port> Link<'a, P> {
    fn new(port: &'a P) -> Self {
        Self {
            port,
            generation: None,
            seq: 0,
            automatic: [false; 256],
            last_write: Instant::now(),
        }
    }

    fn drives(&self) -> bool {
        self.generation == Some(Generation::Current)
    }

    /// Drops all but GET_INFO until the lamp proved to speak protocol 3.
    fn write(&mut self, command: &Command, automatic: bool) -> bool {
        if *command != Command::GetInfo && !self.drives() {
            return true;
        }
        self.seq = protocol::next_seq(self.seq);
        self.automatic[usize::from(self.seq)] = automatic;
        self.last_write = Instant::now();
        self.port.write(&command.report(self.seq))
    }

    /// Until a version 3 lamp sent its INFO, only INFO passes: anything else
    /// from that lamp, readable or not, such as the 9-byte STATE of a version
    /// 1 lamp, drops without an error.
    fn receive(&mut self, decoded: Result<Frame, DecodeError>) -> Option<Event> {
        match decoded {
            Ok(frame) => {
                if let Message::Info(info) = &frame.message {
                    self.generation = Some(Generation::of(info));
                } else if !self.drives() {
                    return None;
                }
                // The lamp sends its own messages, such as a touch, under 0.
                let automatic = frame.seq != 0 && self.automatic[usize::from(frame.seq)];
                Some(Event::Message { frame, automatic })
            }
            // A newer lamp may send message types this app does not know,
            // which the protocol says to ignore.
            Err(DecodeError::UnknownType(_)) => None,
            Err(error) => self.drives().then(|| Event::Unreadable(error.to_string())),
        }
    }
}

#[derive(Default)]
struct Scanner {
    api: Option<HidApi>,
    /// Why the last scan failed, already in the log.
    failure: Option<String>,
}

impl Scanner {
    fn open(&mut self) -> Result<(Connection, HidDevice), Presence> {
        let mut presence = Presence::Searching;
        let found = self.scan(&mut presence);
        self.note(found.as_ref().err().map(ToString::to_string));
        found.ok().flatten().ok_or(presence)
    }

    /// The lamp, if one is plugged in, and how far the scan went.
    fn scan(&mut self, presence: &mut Presence) -> HidResult<Option<(Connection, HidDevice)>> {
        let api = match &mut self.api {
            Some(api) => api,
            None => self.api.insert(HidApi::new()?),
        };
        // Only the lamp's vendor. hidapi then skips the other devices before
        // reading their strings, so a slow one cannot keep the lamp out of
        // sight.
        api.reset_devices()?;
        api.add_devices(USB_VENDOR_ID, 0)?;
        *presence = Presence::NotFound;
        let Some(info) = api
            .device_list()
            .find(|d| protocol::is_lamp_interface(d.vendor_id(), d.product_id(), d.usage_page()))
        else {
            return Ok(None);
        };
        *presence = Presence::Refused;
        let device = info.open_device(api)?;
        let connection = Connection {
            presence: Presence::Connected,
            debug_build: info.product_id() == USB_PRODUCT_ID_DEBUG,
            generation: None,
        };
        Ok(Some((connection, device)))
    }

    /// Logs why a scan failed, once: the next ones most often fail alike.
    fn note(&mut self, failure: Option<String>) {
        if self.failure != failure {
            if let Some(failure) = &failure {
                log::warn!("look for the lamp: {failure}");
            }
            self.failure = failure;
        }
    }
}

#[cfg(test)]
mod tests {
    use std::sync::mpsc::{Receiver, Sender};

    use serde_json::Value;

    use super::*;

    type Report = Vec<u8>;

    const PATIENCE: Duration = Duration::from_secs(5);
    const PACE: Duration = Duration::from_millis(30);

    fn report(name: &str, seq: u8) -> Report {
        let path = concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../protocol/vectors/v3.json"
        );
        let doc: Value =
            serde_json::from_str(&std::fs::read_to_string(path).expect("v3.json")).expect("JSON");
        let vector = doc["messages"]
            .as_array()
            .expect("messages")
            .iter()
            .find(|v| v["name"] == name)
            .unwrap_or_else(|| panic!("vector {name}"));
        let bytes = vector["bytes"].as_str().expect("bytes");
        let mut report = vec![2];
        report.extend(
            bytes
                .split_whitespace()
                .map(|pair| u8::from_str_radix(pair, 16).expect("hex")),
        );
        report[2] = seq;
        report.resize(PAYLOAD_SIZE + 1, 0);
        report
    }

    struct FakePort {
        written: Sender<Report>,
        said: Receiver<Report>,
    }

    impl Port for FakePort {
        fn write(&self, report: &[u8]) -> bool {
            self.written.send(report.to_vec()).is_ok()
        }

        fn read(&self, buffer: &mut [u8]) -> Option<usize> {
            match self.said.recv_timeout(Duration::from_millis(1)) {
                Ok(report) => {
                    buffer.copy_from_slice(&report);
                    Some(report.len())
                }
                Err(RecvTimeoutError::Timeout) => Some(0),
                Err(RecvTimeoutError::Disconnected) => None,
            }
        }
    }

    struct Bench {
        handle: DeviceHandle,
        events: Receiver<Event>,
        written: Receiver<Report>,
        says: Sender<Report>,
    }

    impl Bench {
        /// A lamp plugged in, which already got its GET_INFO.
        fn new() -> Self {
            let (handle, mut worker) = new();
            worker.pace = Pace {
                scan: PACE,
                heartbeat: PACE,
            };
            let (gets, written) = mpsc::channel();
            let (says, said) = mpsc::channel();
            let (tells, events) = mpsc::channel();
            let mut port = Some(FakePort {
                written: gets,
                said,
            });
            thread::spawn(move || {
                worker.run(
                    || {
                        let port = port.take().ok_or(Presence::NotFound)?;
                        Ok((Connection::without(Presence::Connected), port))
                    },
                    |event| {
                        let _ = tells.send(event);
                    },
                );
            });
            let bench = Self {
                handle,
                events,
                written,
                says,
            };
            assert!(matches!(bench.event(), Event::Connection(_)));
            assert_eq!(bench.command(), Command::GetInfo.report(1));
            bench
        }

        fn event(&self) -> Event {
            self.events.recv_timeout(PATIENCE).expect("an event")
        }

        fn command(&self) -> Report {
            self.written.recv_timeout(PATIENCE).expect("a command")
        }

        fn say(&self, name: &str, seq: u8) {
            self.says.send(report(name, seq)).expect("the worker reads");
        }
    }

    #[test]
    fn a_version_3_lamp_gets_the_commands_in_their_order() {
        let bench = Bench::new();
        // Before its INFO, nothing: the command drops.
        bench.handle.send(Command::Reset);
        bench.handle.flush(PATIENCE);
        bench.say("info", 1);
        assert!(matches!(bench.event(), Event::Message { .. }));
        bench.handle.send_automatic(Command::GetGamut);
        bench.handle.send(Command::GetState);
        // Once told, the lamp has every command queued before.
        bench.handle.flush(PATIENCE);
        assert_eq!(
            bench.written.try_iter().collect::<Vec<_>>(),
            [
                Command::GetGamut.report(2).to_vec(),
                Command::GetState.report(3).to_vec()
            ]
        );
        // Each reply tells whether the app sent its command by itself.
        for (seq, own) in [(2, true), (3, false), (0, false)] {
            bench.say("error_unknown_command", seq);
            let Event::Message { automatic, .. } = bench.event() else {
                panic!("no reply");
            };
            assert_eq!(automatic, own, "{seq}");
        }
    }

    #[test]
    fn a_lamp_of_another_protocol_gets_and_shows_nothing_but_its_info() {
        for name in ["info_of_a_version_1_lamp", "info_of_a_version_2_lamp"] {
            let bench = Bench::new();
            // The STATE that a version 1 lamp sends at every change: 9 bytes.
            bench.say("state_of_a_version_1_lamp", 0);
            bench.say(name, 1);
            let Event::Message { frame, .. } = bench.event() else {
                panic!("no INFO");
            };
            let Message::Info(mut info) = frame.message else {
                panic!("no INFO");
            };
            assert_eq!(Generation::of(&info), Generation::Older, "{name}");
            bench.say("state_of_a_version_1_lamp", 0);
            bench.handle.send(Command::GetState);
            bench.handle.heartbeat(true);
            bench.handle.flush(PATIENCE);
            thread::sleep(2 * PACE);
            assert_eq!(bench.written.try_recv(), Err(TryRecvError::Empty));
            assert_eq!(bench.events.try_recv(), Err(TryRecvError::Empty));

            info.protocol = [4, 0];
            assert_eq!(Generation::of(&info), Generation::Newer);
        }
    }

    #[test]
    fn the_heartbeat_fills_the_silence_while_it_is_on() {
        let bench = Bench::new();
        bench.say("info", 1);
        bench.handle.heartbeat(true);
        // Its own bytes: a SET_STATE that selects only the touch mode.
        for seq in [2, 3] {
            assert_eq!(
                bench.command()[1..10],
                [0x03, seq, 0x06, 0x10, 0, 0, 0, 0, 1]
            );
        }
        bench.handle.heartbeat(false);
        bench.handle.flush(PATIENCE);
        bench.written.try_iter().for_each(drop);
        thread::sleep(3 * PACE);
        assert_eq!(bench.written.try_recv(), Err(TryRecvError::Empty));
    }

    #[test]
    fn an_unplugged_lamp_is_looked_for_again() {
        let (_handle, worker) = new();
        let (gets, written) = mpsc::channel();
        let (tells, events) = mpsc::channel();
        // The first lamp leaves at once, the second one stays.
        let (_says, said) = mpsc::channel();
        let mut lamps = [mpsc::channel().1, said]
            .map(|said| FakePort {
                written: gets.clone(),
                said,
            })
            .into_iter();
        thread::spawn(move || {
            worker.run(
                || {
                    let lamp = lamps.next().ok_or(Presence::NotFound)?;
                    Ok((Connection::without(Presence::Connected), lamp))
                },
                |event| {
                    let _ = tells.send(event);
                },
            );
        });
        for presence in [Presence::Connected, Presence::NotFound, Presence::Connected] {
            let told = events.recv_timeout(PATIENCE).expect("an event");
            assert_eq!(told, Event::Connection(Connection::without(presence)));
        }
        for _ in 0..2 {
            let asked = written.recv_timeout(PATIENCE).expect("a command");
            assert_eq!(asked, Command::GetInfo.report(1));
        }
    }
}
