// SPDX-License-Identifier: GPL-3.0-or-later
// SPDX-FileCopyrightText: 2026 The Disled contributors

//! Linux: the capture streams of the sound server, PulseAudio or
//! pipewire-pulse, which speak the same protocol on a Unix socket. When it
//! does not answer, as when it restarts, the next reading connects again.

use std::ffi::CStr;
use std::fs;
use std::io::Read;
use std::os::unix::net::UnixStream;
use std::time::Duration;

use pulseaudio::protocol::{
    self as pulse, AuthParams, AuthReply, Command, CommandReply, DESCRIPTOR_SIZE, GetSourceInfo,
    MAX_VERSION, Prop, Props, ProtocolError, SetClientNameReply, SourceInfo, SourceOutputInfo,
    SourceOutputInfoList, SourceState,
};

const TIMEOUT: Duration = Duration::from_secs(2);
/// Both servers refuse a cookie of any other length.
const COOKIE_LENGTH: usize = 256;

/// The level meters of the desktops: they capture only to draw a meter.
/// GNOME skips the first two, the sound applet of KDE all four. Compared
/// in lower case, since pavucontrol names itself both ways.
const LEVEL_METERS: [&str; 4] = [
    "org.gnome.volumecontrol",
    "org.pulseaudio.pavucontrol",
    "org.kde.kmixd",
    "org.kde.plasma-pa",
];

/// The connection to the sound server, while it answers.
pub struct Microphone(Option<Server>);

impl Microphone {
    pub fn new() -> Self {
        Self(None)
    }

    /// The first process that captures, 0 when the server does not tell it.
    pub fn in_use(&mut self) -> Option<String> {
        if self.0.is_none() {
            self.0 = Server::connect();
        }
        match self.0.as_mut()?.recorder() {
            Ok(process) => process.map(|pid| pid.to_string()),
            Err(_) => {
                self.0 = None;
                None
            }
        }
    }
}

struct Server {
    socket: UnixStream,
    version: u16,
}

impl Server {
    fn connect() -> Option<Self> {
        let socket = UnixStream::connect(pulseaudio::socket_path_from_env()?).ok()?;
        socket.set_read_timeout(Some(TIMEOUT)).ok()?;
        socket.set_write_timeout(Some(TIMEOUT)).ok()?;
        let mut server = Self {
            socket,
            version: MAX_VERSION,
        };
        // Without its cookie, a server still accepts the programs of its user.
        let cookie = pulseaudio::cookie_path_from_env()
            .and_then(|path| fs::read(path).ok())
            .filter(|cookie| cookie.len() == COOKIE_LENGTH)
            .unwrap_or_else(|| vec![0; COOKIE_LENGTH]);
        let auth: AuthReply = server
            .ask(&Command::Auth(AuthParams {
                version: MAX_VERSION,
                cookie,
                ..AuthParams::default()
            }))
            .ok()??;
        server.version = auth.version.min(MAX_VERSION);
        let mut props = Props::new();
        props.set(Prop::ApplicationName, c"Disled");
        let _: SetClientNameReply = server.ask(&Command::SetClientName(props)).ok()??;
        Some(server)
    }

    /// None when the server refuses, or when its answer cannot be decoded.
    fn ask<R: CommandReply>(&mut self, command: &Command) -> Result<Option<R>, ProtocolError> {
        pulse::write_command_message(&mut self.socket, 0, command, self.version)?;
        // Taken whole: one that cannot be decoded leaves nothing for the next.
        let mut answer = vec![0; DESCRIPTOR_SIZE];
        self.socket.read_exact(&mut answer)?;
        let length = pulse::read_descriptor(&mut answer.as_slice())?.length;
        answer.resize(DESCRIPTOR_SIZE + length as usize, 0);
        self.socket.read_exact(&mut answer[DESCRIPTOR_SIZE..])?;
        let reply = pulse::read_reply_message(&mut answer.as_slice(), self.version);
        Ok(reply.ok().map(|(_, reply)| reply))
    }

    /// The process that records, by the rule of GNOME's microphone indicator.
    fn recorder(&mut self) -> Result<Option<u32>, ProtocolError> {
        let streams: SourceOutputInfoList = self
            .ask(&Command::GetSourceOutputInfoList)?
            .unwrap_or_default();
        for stream in streams.iter().filter(|stream| may_be_a_call(stream)) {
            // One at a time: pulseaudio 0.3.2 reads no list with a source in error
            // or still being created (colinmarc/pulseaudio-rs#16).
            let source: Option<SourceInfo> = self.ask(&Command::GetSourceInfo(GetSourceInfo {
                index: Some(stream.source_index),
                name: None,
            }))?;
            if source
                .is_some_and(|source| source.state == SourceState::Running && !is_monitor(&source))
            {
                let pid = text(&stream.props, Prop::ApplicationProcessId);
                return Ok(Some(pid.and_then(|pid| pid.parse().ok()).unwrap_or(0)));
            }
        }
        Ok(None)
    }
}

/// Not a level meter, nor paused by its app, nor virtual, nor without a source (`u32::MAX`).
fn may_be_a_call(stream: &SourceOutputInfo) -> bool {
    let meter = text(&stream.props, Prop::ApplicationId)
        .is_some_and(|id| LEVEL_METERS.contains(&id.to_lowercase().as_str()));
    !meter && !stream.corked && stream.client_index.is_some() && stream.source_index != u32::MAX
}

/// Whether a source listens to an output: it monitors a sink, by its
/// index, its name or its class.
fn is_monitor(source: &SourceInfo) -> bool {
    source.monitor_of_sink_index.is_some()
        || source.name.to_bytes().ends_with(b".monitor")
        || text(&source.props, Prop::DeviceClass) == Some("monitor")
}

fn text(props: &Props, key: Prop) -> Option<&str> {
    CStr::from_bytes_with_nul(props.get(key)?)
        .ok()?
        .to_str()
        .ok()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::BufReader;
    use std::process::{Command as Program, Stdio};
    use std::thread;
    use std::time::Instant;

    const USB: u32 = 56;
    const MONITOR_BY_INDEX: u32 = 57;
    const MONITOR_BY_NAME: u32 = 58;
    const MONITOR_BY_CLASS: u32 = 59;
    const BLUETOOTH: u32 = 70;
    const IN_ERROR: u32 = 71;

    fn props(key: Prop, value: &CStr) -> Props {
        let mut props = Props::new();
        props.set(key, value);
        props
    }

    fn source(index: u32) -> Option<SourceInfo> {
        let usb = SourceInfo {
            name: c"alsa_input.usb".into(),
            state: SourceState::Running,
            props: props(Prop::DeviceClass, c"sound"),
            ..SourceInfo::default()
        };
        match index {
            USB => Some(usb),
            MONITOR_BY_INDEX => Some(SourceInfo {
                monitor_of_sink_index: Some(3),
                ..usb
            }),
            MONITOR_BY_NAME => Some(SourceInfo {
                name: c"alsa_output.usb.monitor".into(),
                ..usb
            }),
            MONITOR_BY_CLASS => Some(SourceInfo {
                props: props(Prop::DeviceClass, c"monitor"),
                ..usb
            }),
            BLUETOOTH => Some(SourceInfo {
                state: SourceState::Suspended,
                ..usb
            }),
            _ => None,
        }
    }

    fn stream(source_index: u32) -> SourceOutputInfo {
        SourceOutputInfo {
            client_index: Some(1),
            source_index,
            props: props(Prop::ApplicationProcessId, c"4321"),
            ..SourceOutputInfo::default()
        }
    }

    fn meter(app: &CStr) -> SourceOutputInfo {
        SourceOutputInfo {
            props: props(Prop::ApplicationId, app),
            ..stream(USB)
        }
    }

    /// Answers with the streams for a source in error, which does not decode.
    fn serve(streams: Vec<SourceOutputInfo>) -> Server {
        let (socket, served) = UnixStream::pair().expect("a pair of sockets");
        thread::spawn(move || {
            let mut served = BufReader::new(served);
            while let Ok((seq, command)) = pulse::read_command_message(&mut served, MAX_VERSION) {
                let found = match command {
                    Command::GetSourceInfo(asked) => source(asked.index.unwrap_or(USB)),
                    _ => None,
                };
                let socket = served.get_mut();
                match &found {
                    Some(source) => pulse::write_reply_message(socket, seq, source, MAX_VERSION),
                    None => pulse::write_reply_message(socket, seq, &streams, MAX_VERSION),
                }
                .expect("an answer");
            }
        });
        Server {
            socket,
            version: MAX_VERSION,
        }
    }

    #[test]
    fn a_stream_from_a_microphone_that_runs_is_a_capture() {
        let quiet = [
            meter(c"org.PulseAudio.pavucontrol"),
            meter(c"org.gnome.VolumeControl"),
            stream(MONITOR_BY_INDEX),
            stream(MONITOR_BY_NAME),
            stream(MONITOR_BY_CLASS),
            stream(BLUETOOTH),
            stream(IN_ERROR),
            // Linked to no source.
            stream(u32::MAX),
            // The echo canceller of the server.
            SourceOutputInfo {
                client_index: None,
                ..stream(USB)
            },
            // Chrome paused its stream.
            SourceOutputInfo {
                corked: true,
                ..stream(USB)
            },
        ];
        for stream in &quiet {
            let recorder = serve(vec![stream.clone()]).recorder();
            assert_eq!(recorder.expect("an answer"), None, "{stream:?}");
        }
        // None of them hides a call, whose process may be unknown.
        let unknown = SourceOutputInfo {
            props: Props::new(),
            ..stream(USB)
        };
        for (stream, process) in [(stream(USB), 4321), (unknown, 0)] {
            let mut streams = quiet.to_vec();
            streams.push(stream);
            let recorder = serve(streams).recorder();
            assert_eq!(recorder.expect("an answer"), Some(process));
        }
    }

    /// The whole reader, that the CI runs against PulseAudio, then PipeWire.
    #[test]
    #[ignore = "needs parec and a sound server with a source named mic"]
    fn a_recording_shows_while_it_lasts() {
        let mut microphone = Microphone::new();
        let mut wait_for = |wanted: Option<String>| {
            let start = Instant::now();
            let mut seen = microphone.in_use();
            while seen != wanted && start.elapsed() < Duration::from_secs(10) {
                thread::sleep(Duration::from_millis(100));
                seen = microphone.in_use();
            }
            (seen, wanted)
        };
        let mut parec = Program::new("parec")
            .arg("--device=mic")
            .stdout(Stdio::null())
            .spawn()
            .expect("parec runs");
        let (recording, expected) = wait_for(Some(parec.id().to_string()));
        parec.kill().expect("parec ends");
        parec.wait().expect("parec ends");
        assert_eq!(recording, expected);
        let (after, none) = wait_for(None);
        assert_eq!(after, none);
    }
}
