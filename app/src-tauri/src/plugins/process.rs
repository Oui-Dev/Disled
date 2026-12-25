// SPDX-License-Identifier: GPL-3.0-or-later
// SPDX-FileCopyrightText: 2026 The Disled contributors

//! The programs of the plugins. Disled runs the command of the manifest in
//! the folder of the plugin, reads one JSON-RPC 2.0 notification per line on
//! its output, as the stdio transport of MCP does, keeps its error output as
//! its log, and stops it by closing its input. The program of a plugin with
//! the `lamp` capability also gets notifications on its input, from a feed.
//! A program that crashes starts again after 1, 5, 30 then 60 s, until its
//! fifth crash in ten minutes. A job object on Windows, a process group
//! elsewhere, and on Linux the death signal of its parent, take its own
//! children down with it.

use std::fs::{self, File, OpenOptions};
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::sync::Arc;
use std::time::Duration;

use parking_lot::Mutex;
use process_wrap::tokio::{ChildWrapper, CommandWrap};
use serde::Deserialize;
use tokio::io::{AsyncBufRead, AsyncBufReadExt, AsyncReadExt, AsyncWriteExt, BufReader};
use tokio::process::ChildStdin;
use tokio::sync::{broadcast, mpsc, watch};
use tokio::task::JoinSet;
use tokio::time::{Instant, sleep, timeout};

use super::manifest;

/// A line of the output, at most.
const MAX_LINE: u64 = 64 * 1024;
/// The log of a plugin, before it moves to its `.1` file.
const MAX_LOG: u64 = 256 * 1024;
/// The presses that wait for a program that does not read its input, at most.
const MAX_PRESSES: usize = 16;
/// A program that crashes this many times within `CRASH_WINDOW` stays
/// stopped.
const MAX_CRASHES: usize = 5;
const CRASH_WINDOW: Duration = Duration::from_secs(600);
/// At most, for the end of a tree: a process that left it may hold its pipes.
const END: Duration = Duration::from_millis(500);

/// What a program asks for.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Notification {
    /// A key takes a state, the key `default` without one.
    State {
        state: String,
        key: Option<String>,
        alert: bool,
    },
    /// A key leaves with the keys under it, or all of them without one.
    Clear {
        key: Option<String>,
    },
    Alert,
}

/// A line of the output: a JSON-RPC 2.0 notification, or why it is none.
fn parse(line: &str) -> Result<Notification, String> {
    #[derive(Deserialize)]
    struct Line {
        #[serde(rename = "jsonrpc")]
        _jsonrpc: Version,
        method: Method,
        #[serde(default)]
        params: Params,
    }
    #[derive(Deserialize)]
    enum Version {
        #[serde(rename = "2.0")]
        V2,
    }
    #[derive(Deserialize)]
    #[serde(rename_all = "snake_case")]
    enum Method {
        State,
        Clear,
        Alert,
    }
    #[derive(Default, Deserialize)]
    struct Params {
        state: Option<String>,
        key: Option<String>,
        #[serde(default)]
        alert: bool,
    }

    let line: Line = serde_json::from_str(line).map_err(|error| error.to_string())?;
    let Params { state, key, alert } = line.params;
    Ok(match line.method {
        Method::State => Notification::State {
            state: state.ok_or("missing field `state` in `params`")?,
            key,
            alert,
        },
        Method::Clear => Notification::Clear { key },
        Method::Alert => Notification::Alert,
    })
}

/// A program given by its path in the folder of the plugin, rather than by
/// a name that the PATH finds.
pub fn is_path(program: &str) -> bool {
    program.contains(['/', '\\'])
}

/// A program of the folder of the plugin, never out of it.
fn inside(program: &str, folder: &Path) -> io::Result<PathBuf> {
    let folder = folder.canonicalize()?;
    let program = folder.join(program).canonicalize()?;
    if program.starts_with(&folder) {
        Ok(program)
    } else {
        Err(io::ErrorKind::NotFound.into())
    }
}

/// None asks the login shell again, as after a program that was not found.
#[cfg(unix)]
static LOGIN_PATH: tokio::sync::Mutex<Option<String>> = tokio::sync::Mutex::const_new(None);

/// An app started from the Finder or the desktop does not get the PATH of the
/// shell, where the runtimes often are, so the login shell gives it.
#[cfg(unix)]
async fn path() -> std::ffi::OsString {
    use std::env;
    let login = {
        let mut known = LOGIN_PATH.lock().await;
        if known.is_none() {
            *known = login_path().await;
        }
        known.clone()
    };
    let path = login.map(Into::into).or(env::var_os("PATH"));
    let mut folders: Vec<PathBuf> = path
        .map(|path| env::split_paths(&path).collect())
        .unwrap_or_default();
    if cfg!(target_os = "macos") {
        folders.extend(["/opt/homebrew/bin", "/usr/local/bin"].map(PathBuf::from));
    }
    folders.extend(env::home_dir().map(|home| home.join(".local/bin")));
    env::join_paths(folders).unwrap_or_default()
}

/// None past 5 s, as from a shell that waits for a key.
#[cfg(unix)]
async fn login_path() -> Option<String> {
    const MARK: &str = "_DISLED_";
    let shell = std::env::var_os("SHELL").unwrap_or_else(|| {
        let shell = if cfg!(target_os = "macos") {
            "/bin/zsh"
        } else {
            "/bin/sh"
        };
        shell.into()
    });
    let output = tokio::process::Command::new(shell)
        .arg("-ilc")
        .arg(format!("echo {MARK}; printenv PATH; echo {MARK}; exit"))
        // Oh My Zsh would ask whether to update.
        .env("DISABLE_AUTO_UPDATE", "true")
        .stdin(Stdio::null())
        .kill_on_drop(true)
        .output();
    let output = timeout(Duration::from_secs(5), output).await.ok()?.ok()?;
    // The start-up files of the shell may write around the marks.
    let output = String::from_utf8(output.stdout).ok()?;
    let path = output.split(MARK).nth(1)?.trim();
    (!path.is_empty()).then(|| path.to_owned())
}

/// How a program fares.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ProgramStatus {
    Running,
    /// It crashed, with its last error, and starts again after a pause.
    Stopped {
        error: Option<String>,
    },
    /// The program of the command is nowhere.
    NotFound {
        program: String,
    },
    /// Five crashes in ten minutes, or no start at all: it waits for the user.
    Failed {
        error: Option<String>,
    },
}

#[derive(Debug, PartialEq, Eq)]
pub enum Event {
    Note(Notification),
    Status(ProgramStatus),
    /// The last event of all: nothing of it runs, and another start may follow.
    Ended,
}

/// Where the programs send their events, with the id of their plugin.
pub type Events = mpsc::Sender<(String, Event)>;

/// What Disled writes on the input of a program, one JSON-RPC 2.0
/// notification per line: the state of the lamp, then its changes and the
/// presses on the lid. Each start of the program gets the latest state
/// first. While the program does not read, a new state takes the place of
/// the one that waits, and the presses past `MAX_PRESSES` go, the oldest
/// first, so that Disled never waits for it.
#[derive(Clone)]
pub struct Feed {
    state: watch::Sender<String>,
    presses: broadcast::Sender<&'static str>,
}

impl Feed {
    pub fn new(state: String) -> Self {
        Self {
            state: watch::Sender::new(state),
            presses: broadcast::Sender::new(MAX_PRESSES),
        }
    }

    pub fn state(&self, line: String) {
        self.state.send_if_modified(|known| {
            let changed = *known != line;
            *known = line;
            changed
        });
    }

    /// A press, for the programs that run only.
    pub fn press(&self, line: &'static str) {
        let _ = self.presses.send(line);
    }

    async fn write(self, mut input: ChildStdin) -> io::Result<()> {
        let (mut state, mut presses) = (self.state.subscribe(), self.presses.subscribe());
        let first = state.borrow_and_update().clone();
        input.write_all(format!("{first}\n").as_bytes()).await?;
        loop {
            let line = tokio::select! {
                // A press comes before the change that it made.
                biased;
                press = presses.recv() => match press {
                    Ok(press) => press.to_owned(),
                    // The oldest presses went: the next one is there.
                    Err(_) => continue,
                },
                _ = state.changed() => state.borrow_and_update().clone(),
            };
            input.write_all(format!("{line}\n").as_bytes()).await?;
        }
    }
}

/// What a program needs to run.
#[derive(Debug, Clone)]
pub struct Spec {
    pub id: String,
    pub command: Vec<String>,
    pub folder: PathBuf,
    /// Its own folder for data, outside its folder, whose fingerprint would
    /// change.
    pub data: PathBuf,
    pub language: String,
    pub log: PathBuf,
}

/// The delays of the supervisor, which the tests shorten.
#[derive(Debug, Clone, Copy)]
pub struct Timing {
    /// The pause before starting again after the first, second, third and
    /// later crashes in the window.
    pub restarts: [Duration; 4],
    /// How long a program has to stop by itself once its input closes.
    pub grace: Duration,
}

impl Default for Timing {
    fn default() -> Self {
        Self {
            restarts: [1, 5, 30, 60].map(Duration::from_secs),
            grace: Duration::from_secs(2),
        }
    }
}

/// A program under supervision, until `stop` or its last failure.
pub struct Program {
    /// Closed once the supervision is over.
    stop: mpsc::Sender<()>,
    stopping: bool,
    log: Arc<Log>,
}

impl Program {
    /// Starts the program, which gets the lines of `feed` on its input, if
    /// any, and nothing otherwise.
    pub fn start(spec: Spec, timing: Timing, feed: Option<Feed>, events: Events) -> Self {
        let (stop, stopped) = mpsc::channel(1);
        let log = Arc::new(Log::open(spec.log.clone()));
        let supervisor = Supervisor {
            spec,
            timing,
            feed,
            events,
            log: Arc::clone(&log),
        };
        tauri::async_runtime::spawn(async move {
            supervisor.supervise(stopped).await;
            supervisor.report(Event::Ended).await;
        });
        Self {
            stop,
            stopping: false,
            log,
        }
    }

    pub fn refuse(&self, reason: &str) {
        self.log.refuse(reason);
    }

    /// Closes the input of the program, gives it its grace to stop, then
    /// ends its whole tree. Returns at once: `ended` waits.
    pub fn stop(&mut self) {
        self.stopping = true;
        let _ = self.stop.try_send(());
    }

    pub fn stopping(&self) -> bool {
        self.stopping
    }

    pub fn ended(&self) -> impl Future<Output = ()> + Send + use<> {
        let stop = self.stop.clone();
        async move { stop.closed().await }
    }
}

struct Supervisor {
    spec: Spec,
    timing: Timing,
    feed: Option<Feed>,
    events: Events,
    log: Arc<Log>,
}

enum End {
    Stopped,
    Crashed { error: Option<String> },
}

impl Supervisor {
    async fn report(&self, event: Event) {
        let _ = self.events.send((self.spec.id.clone(), event)).await;
    }

    async fn supervise(&self, mut stopped: mpsc::Receiver<()>) {
        let mut crashes: Vec<Instant> = Vec::new();
        loop {
            let started = tokio::select! {
                started = self.spawn() => started,
                _ = stopped.recv() => return,
            };
            let child = match started {
                Ok(child) => child,
                Err(error) => {
                    let status = if error.kind() == io::ErrorKind::NotFound {
                        let program = self.spec.command[0].clone();
                        ProgramStatus::NotFound { program }
                    } else {
                        let error = Some(error.to_string());
                        ProgramStatus::Failed { error }
                    };
                    return self.report(Event::Status(status)).await;
                }
            };
            self.report(Event::Status(ProgramStatus::Running)).await;
            let End::Crashed { error } = self.follow(child, &mut stopped).await else {
                return;
            };
            let now = Instant::now();
            crashes.retain(|crash| now.duration_since(*crash) <= CRASH_WINDOW);
            crashes.push(now);
            if crashes.len() >= MAX_CRASHES {
                let failed = ProgramStatus::Failed { error };
                return self.report(Event::Status(failed)).await;
            }
            self.report(Event::Status(ProgramStatus::Stopped { error }))
                .await;
            let restarts = self.timing.restarts;
            tokio::select! {
                () = sleep(restarts[(crashes.len() - 1).min(restarts.len() - 1)]) => {}
                _ = stopped.recv() => return,
            }
        }
    }

    async fn spawn(&self) -> io::Result<Box<dyn ChildWrapper>> {
        let Spec {
            id,
            command,
            folder,
            data,
            language,
            ..
        } = &self.spec;
        let program = if is_path(&command[0]) {
            inside(&command[0], folder)?
        } else {
            command[0].clone().into()
        };
        let _ = fs::create_dir_all(data);
        #[cfg(unix)]
        let path = path().await;
        let mut command = CommandWrap::with_new(program, |run| {
            run.args(&command[1..])
                .current_dir(folder)
                .stdin(Stdio::piped())
                .stdout(Stdio::piped())
                .stderr(Stdio::piped())
                .env("DISLED_API", manifest::API.to_string())
                .env("DISLED_PLUGIN_ID", id)
                .env("DISLED_PLUGIN_DATA", data)
                .env("DISLED_LANG", language);
            #[cfg(unix)]
            run.env("PATH", path);
        });
        #[cfg(windows)]
        {
            use process_wrap::tokio::{CreationFlags, JobObject, KillOnDrop};
            use windows::Win32::System::Threading::CREATE_NO_WINDOW;
            command
                // Without it, a console program started by a GUI app opens a
                // console window.
                .wrap(CreationFlags(CREATE_NO_WINDOW.0))
                .wrap(JobObject)
                // With it, the job ends its processes when Disled dies.
                .wrap(KillOnDrop);
        }
        #[cfg(unix)]
        command.wrap(process_wrap::tokio::ProcessGroup::leader());
        // The signal follows this thread, a worker that ends with the app.
        #[cfg(target_os = "linux")]
        command.wrap(process_wrap::tokio::PropagateThreadDeath::default());
        let started = command.spawn();
        #[cfg(unix)]
        if let Err(error) = &started
            && error.kind() == io::ErrorKind::NotFound
        {
            *LOGIN_PATH.lock().await = None;
        }
        started
    }

    /// Follows a start of the program to its end, and ends its tree.
    async fn follow(
        &self,
        mut child: Box<dyn ChildWrapper>,
        stopped: &mut mpsc::Receiver<()>,
    ) -> End {
        let last_error = Arc::new(Mutex::new(None));
        let mut readers = JoinSet::new();
        if let Some(output) = child.stdout().take() {
            let (id, events) = (self.spec.id.clone(), self.events.clone());
            let log = Arc::clone(&self.log);
            readers.spawn(async move {
                let mut output = BufReader::new(output);
                while let Some(line) = next_line(&mut output).await {
                    match line.and_then(|line| parse(&line)) {
                        Ok(note) => {
                            let _ = events.send((id.clone(), Event::Note(note))).await;
                        }
                        Err(reason) => log.refuse(&reason),
                    }
                }
            });
        }
        if let Some(errors) = child.stderr().take() {
            let (log, last_error) = (Arc::clone(&self.log), Arc::clone(&last_error));
            readers.spawn(async move {
                let mut errors = BufReader::new(errors);
                while let Some(line) = next_line(&mut errors).await {
                    let line = line.unwrap_or_else(|reason| format!("({reason})"));
                    log.write(&line);
                    if says_why(&line) {
                        *last_error.lock() = Some(line.trim_end().to_owned());
                    }
                }
            });
        }
        // The task keeps the input open until its end, even without a feed.
        let mut writer = JoinSet::new();
        if let Some(input) = child.stdin().take() {
            let feed = self.feed.clone();
            writer.spawn(async move {
                match feed {
                    Some(feed) => {
                        let _ = feed.write(input).await;
                    }
                    None => std::future::pending().await,
                }
            });
        }

        // The program itself: the wrapper waits for its whole tree.
        let asked = tokio::select! {
            _ = child.inner_mut().wait() => false,
            _ = stopped.recv() => true,
        };
        writer.shutdown().await;
        if asked {
            let _ = timeout(self.timing.grace, child.inner_mut().wait()).await;
        }
        let _ = timeout(END, async {
            let _ = Box::into_pin(child.kill()).await;
            while readers.join_next().await.is_some() {}
        })
        .await;
        if asked {
            End::Stopped
        } else {
            End::Crashed {
                error: last_error.lock().take(),
            }
        }
    }
}

/// Whether a line of the error output can tell why a program ended. The rest
/// of a stack does not, nor what Node.js adds after an error.
fn says_why(line: &str) -> bool {
    const NODE: [&str; 5] = [
        "Emitted 'error' event",
        "Require stack:",
        "- ",
        "(Use `node --trace-",
        "Node.js v",
    ];
    let goes_on = line.is_empty() || line.starts_with([' ', '\t', '}']);
    !goes_on && !NODE.iter().any(|start| line.starts_with(start))
}

/// None at the end. The rest of a line past `MAX_LINE` goes without a copy.
async fn next_line(reader: &mut (impl AsyncBufRead + Unpin)) -> Option<Result<String, String>> {
    let mut line = Vec::new();
    let read = reader
        .take(MAX_LINE + 1)
        .read_until(b'\n', &mut line)
        .await
        .ok()?;
    if read == 0 {
        return None;
    }
    if line.last() != Some(&b'\n') && line.len() as u64 > MAX_LINE {
        loop {
            let buffer = reader.fill_buf().await.ok()?;
            let end = buffer.iter().position(|byte| *byte == b'\n');
            let used = end.map_or(buffer.len(), |at| at + 1);
            reader.consume(used);
            if end.is_some() || used == 0 {
                return Some(Err("a line past 64 KiB".into()));
            }
        }
    }
    let line = String::from_utf8(line).map_err(|_| "a line that is not UTF-8".to_owned());
    Some(line.map(|line| line.trim_end_matches(['\n', '\r']).to_owned()))
}

/// The log of a plugin: its error output and the lines that Disled refused,
/// 256 KiB at most, then once more in its `.1` file.
struct Log {
    path: PathBuf,
    file: Mutex<Option<File>>,
}

impl Log {
    fn open(path: PathBuf) -> Self {
        if let Some(folder) = path.parent() {
            let _ = fs::create_dir_all(folder);
        }
        let file = Mutex::new(Self::append(&path));
        Self { path, file }
    }

    fn append(path: &Path) -> Option<File> {
        OpenOptions::new().create(true).append(true).open(path).ok()
    }

    fn refuse(&self, reason: &str) {
        self.write(&format!("refused line: {reason}"));
    }

    fn write(&self, line: &str) {
        let mut file = self.file.lock();
        let full = file
            .as_ref()
            .and_then(|file| file.metadata().ok())
            .is_some_and(|metadata| metadata.len() > MAX_LOG);
        if full {
            *file = None;
            let _ = fs::rename(&self.path, self.path.with_extension("log.1"));
            *file = Self::append(&self.path);
        }
        if let Some(file) = file.as_mut() {
            let _ = writeln!(file, "{line}");
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Read;
    use tokio::net::TcpListener;

    /// Not a test: the test program itself runs this, as the program of a
    /// plugin, when the tests below start it with a `mode=` argument, which
    /// matches no test name.
    #[test]
    fn program() {
        let argument =
            |name: &str| std::env::args().find_map(|arg| arg.strip_prefix(name).map(str::to_owned));
        let Some(mode) = argument("mode=") else {
            return;
        };
        // The test harness may have written the name of the test on this
        // line already.
        println!();
        println!(r#"{{"jsonrpc":"2.0","method":"state","params":{{"state":"work"}}}}"#);
        println!("not json");
        println!(r#"{{"jsonrpc":"2.0","method":"alert"}}"#);
        io::stdout().flush().expect("flush");
        match mode.as_str() {
            "crash" => {
                eprintln!("boom");
                std::process::exit(3);
            }
            "obey" => {
                // Ends when its input closes.
                let _ = io::stdin().read_to_end(&mut Vec::new());
            }
            // Says the method of each line of its input as a state, until
            // its input closes, or crashes after the method `crash`.
            "feed" => {
                for line in io::stdin().lines() {
                    let line = line.expect("line");
                    let line: serde_json::Value = serde_json::from_str(&line).expect("JSON");
                    let method = &line["method"];
                    println!(
                        r#"{{"jsonrpc":"2.0","method":"state","params":{{"state":{method}}}}}"#
                    );
                    io::stdout().flush().expect("flush");
                    if method == "crash" {
                        std::process::exit(3);
                    }
                }
            }
            "parent" => {
                let program = std::env::current_exe().expect("exe");
                let arguments = std::env::args().map(|arg| arg.replace("parent", "child"));
                let child = std::process::Command::new(program)
                    .args(arguments.skip(1))
                    .spawn();
                let _ = child.expect("child").wait();
            }
            "child" => {
                let address = format!("127.0.0.1:{}", argument("port=").expect("port"));
                let _stream = std::net::TcpStream::connect(address).expect("the test");
                std::thread::sleep(Duration::from_secs(30));
            }
            _ => panic!("{mode}"),
        }
    }

    fn spec(folder: &Path, mode: &str) -> Spec {
        let program = std::env::current_exe().expect("test program");
        let name = program.file_name().expect("name").display();
        Spec {
            id: "test".into(),
            command: vec![
                format!("./{name}"),
                "plugins::process::tests::program".into(),
                "--exact".into(),
                "--nocapture".into(),
                "--test-threads=1".into(),
                format!("mode={mode}"),
            ],
            folder: program.parent().expect("folder").to_owned(),
            data: folder.join("data"),
            language: "fr".into(),
            log: folder.join("test.log"),
        }
    }

    fn fast() -> Timing {
        Timing {
            restarts: [Duration::from_millis(10); 4],
            grace: Duration::from_millis(300),
        }
    }

    struct Running {
        program: Program,
        events: mpsc::Receiver<(String, Event)>,
    }

    fn start(spec: Spec, timing: Timing, feed: Option<&Feed>) -> Running {
        let (sender, events) = mpsc::channel(64);
        let program = Program::start(spec, timing, feed.cloned(), sender);
        Running { program, events }
    }

    impl Running {
        async fn next(&mut self) -> Event {
            let next = timeout(Duration::from_secs(30), self.events.recv()).await;
            next.expect("an event within 30 s").expect("an event").1
        }

        /// The next state it gives but `work`, which every mode starts with.
        async fn state(&mut self) -> String {
            loop {
                if let Event::Note(Notification::State { state, .. }) = self.next().await
                    && state != "work"
                {
                    return state;
                }
            }
        }

        async fn stop(mut self) {
            self.program.stop();
            self.program.ended().await;
        }
    }

    #[test]
    fn a_line_is_a_notification_or_is_refused() {
        let state = r#"{"jsonrpc":"2.0","method":"state","params":{"state":"work","key":"t2","alert":true}}"#;
        assert_eq!(
            parse(state),
            Ok(Notification::State {
                state: "work".into(),
                key: Some("t2".into()),
                alert: true,
            })
        );
        let clear = r#"{"jsonrpc":"2.0","method":"clear"}"#;
        assert_eq!(parse(clear), Ok(Notification::Clear { key: None }));
        for refused in [
            r#"{"jsonrpc":"1.0","method":"alert"}"#,
            r#"{"jsonrpc":"2.0","method":"state"}"#,
            // Never taken for a key that is missing, which clears them all.
            r#"{"jsonrpc":"2.0","method":"clear","params":{"key":7}}"#,
        ] {
            assert!(parse(refused).is_err(), "{refused}");
        }
    }

    #[tokio::test]
    async fn a_long_line_is_dropped_whole() {
        let most = "a".repeat(64 * 1024);
        let text = format!("{most}\n{most}a\nshort\r\n{most}{most}{most}");
        let mut reader = BufReader::new(text.as_bytes());
        let mut seen = Vec::new();
        while let Some(line) = next_line(&mut reader).await {
            seen.push(line.map(|line| line.len()).ok());
        }
        assert_eq!(seen, [Some(most.len()), None, Some(5), None]);
    }

    #[test]
    fn a_program_given_by_path_stays_in_its_folder() {
        let folder = tempfile::tempdir().expect("folder");
        let plugin = folder.path().join("demo");
        fs::create_dir_all(plugin.join("bin")).expect("plugin");
        fs::write(plugin.join("bin/run"), "").expect("program");
        fs::write(folder.path().join("outside"), "").expect("outside");
        assert!(inside("bin/run", &plugin).is_ok());
        assert!(inside("../outside", &plugin).is_err());
    }

    #[tokio::test]
    async fn a_program_that_crashes_starts_again_then_gives_up() {
        let folder = tempfile::tempdir().expect("folder");
        let mut running = start(spec(folder.path(), "crash"), fast(), None);
        let mut events = Vec::new();
        while events.last() != Some(&Event::Ended) {
            events.push(running.next().await);
        }
        let error = Some("boom".to_owned());
        let stopped = ProgramStatus::Stopped {
            error: error.clone(),
        };
        for (event, times) in [
            (Event::Status(ProgramStatus::Running), 5),
            // The last line of each start, past one that is refused.
            (Event::Note(Notification::Alert), 5),
            (Event::Status(stopped), 4),
            (Event::Status(ProgramStatus::Failed { error }), 1),
        ] {
            let count = events.iter().filter(|known| **known == event).count();
            assert_eq!(count, times, "{event:?}");
        }
    }

    #[tokio::test]
    async fn a_program_stops_when_its_input_closes() {
        let folder = tempfile::tempdir().expect("folder");
        let timing = Timing {
            grace: Duration::from_secs(20),
            ..fast()
        };
        let mut running = start(spec(folder.path(), "obey"), timing, None);
        while running.next().await != Event::Note(Notification::Alert) {}
        // Well before its grace ran out.
        let stopped = timeout(Duration::from_secs(10), running.stop()).await;
        assert!(stopped.is_ok());
    }

    #[tokio::test]
    async fn a_program_that_does_not_stop_is_ended_with_its_children() {
        let folder = tempfile::tempdir().expect("folder");
        let listener = TcpListener::bind("127.0.0.1:0").await.expect("listener");
        let port = listener.local_addr().expect("address").port();
        let mut spec = spec(folder.path(), "parent");
        spec.command.push(format!("port={port}"));
        let running = start(spec, fast(), None);
        let child = timeout(Duration::from_secs(30), listener.accept()).await;
        let mut child = child.expect("within 30 s").expect("the child").0;
        let end = timeout(Duration::from_secs(10), async {
            running.stop().await;
            child.read(&mut [0]).await
        });
        // The end of the child closes the connection, or resets it.
        assert!(matches!(end.await, Ok(Ok(0) | Err(_))), "it slept 30 s");
    }

    #[tokio::test]
    async fn a_program_reads_the_latest_state_first_then_the_changes() {
        let folder = tempfile::tempdir().expect("folder");
        let line = |method: &str| format!(r#"{{"jsonrpc":"2.0","method":"{method}"}}"#);
        let feed = Feed::new(line("old"));
        feed.state(line("lamp"));
        feed.press(r#"{"jsonrpc":"2.0","method":"lost"}"#);
        let mut running = start(spec(folder.path(), "feed"), fast(), Some(&feed));
        assert_eq!(running.state().await, "lamp");
        // The same state never comes twice.
        feed.state(line("lamp"));
        feed.press(r#"{"jsonrpc":"2.0","method":"touch"}"#);
        assert_eq!(running.state().await, "touch");
        // It crashes there, then starts again.
        feed.state(line("crash"));
        assert_eq!(running.state().await, "crash");
        assert_eq!(running.state().await, "crash");
        running.stop().await;
    }
}
