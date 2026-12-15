//! Standalone mode on a desktop (phaseplan-6.md 7c, decision #094): this computer's own server.
//!
//! When "This computer only" is the chosen server (7d), the desktop starts **the server
//! program** beside it before its window opens ([`start_if_chosen`]), and connects to it like
//! any server: its address is `http://127.0.0.1:<port>`.
//! - **Where:** `standalone/` in the data folder: `data/` (the server's data folder: its
//!   database, files, snapshots, and logs), `public/` (an empty folder Dioxus's server needs,
//!   7b's spike), and `server.lock`.
//! - **The program:** `vehiclemanager-server` (`.exe` on Windows) beside the app's own
//!   executable, as the packages lay it out (milestone 10); in development,
//!   `VEHICLEMANAGER_STANDALONE_SERVER` names it (`scripts/desktop/standalone-server.sh`).
//! - **The same port each time** ([`Settings::standalone_port`]), so the address, and the
//!   pairing filed under it, never change. If another program has taken it, a free one is
//!   chosen and the pairing and settings move with it ([`move_to_port`]).
//! - **One app runs it:** `server.lock` is held while it runs. A second copy of the app uses
//!   the server the first one started.
//! - **Started** with a setup code made here, sent as the first line on its input
//!   ([`setup_code`] gives it to the setup screen, 7d), and kept running until this app
//!   exits: the operating system then closes its input, and it stops (7b), even after a crash.
//! - **Its log lines** come into this app's log, under the `standalone` area.
//!
//! What happened is in [`status`], for the sign-in card and Diagnostics.

use std::io::{BufRead, BufReader, Read, Write};
use std::net::{Ipv4Addr, SocketAddr, TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdin, Command, Stdio};
use std::sync::Mutex;
use std::time::{Duration, Instant};

use domain::log_area;
use domain::secret::Secret;
use domain::server_address::ServerAddress;

use crate::settings::{self, Settings};

/// The folder, in the data folder, for this computer's own server.
pub const STANDALONE_DIR_NAME: &str = "standalone";

/// The server's data folder, inside [`STANDALONE_DIR_NAME`].
pub const SERVER_DATA_DIR_NAME: &str = "data";

/// The empty folder the server program needs for web files it doesn't serve.
pub const PUBLIC_DIR_NAME: &str = "public";

/// The lock held while this app runs the server.
pub const LOCK_FILE_NAME: &str = "server.lock";

/// The environment variable naming the server program in development, without the app prefix.
pub const PROGRAM_ENV_NAME: &str = "STANDALONE_SERVER";

/// How long the server may take to start listening before it's reported as not started.
const START_WAIT: Duration = Duration::from_secs(30);

/// How often a starting server is checked.
const START_POLL: Duration = Duration::from_millis(100);

/// The exit code the server program uses when standalone mode can't start (7b's
/// `STANDALONE_REFUSED_EXIT_CODE` in `main.rs`).
pub const REFUSED_EXIT_CODE: i32 = 3;

/// How many characters the setup code has (the server's `setup::CODE_CHARS`).
const SETUP_CODE_CHARS: usize = 16;

/// What this computer's own server is doing.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Status {
    /// Standalone mode isn't the chosen server.
    NotChosen,
    /// Running on this port.
    Running(u16),
    /// Another copy of this app runs it, on this port.
    RunByAnotherApp(u16),
    /// The server program isn't where it should be.
    ProgramMissing(PathBuf),
    /// It stopped while starting: refused (exit code 3; see its log), or another exit.
    Stopped(Option<i32>),
    /// It couldn't be started or didn't answer in time; the reason is in the log.
    NotStarted,
}

/// What happened, for the sign-in card and Diagnostics.
static STATUS: Mutex<Status> = Mutex::new(Status::NotChosen);

/// The setup code given to the server, until setup is done (7d reads it).
static SETUP_CODE: Mutex<Option<Secret>> = Mutex::new(None);

/// The running server and its input, held until this app exits (closing the input stops it).
static RUNNING: Mutex<Option<Running>> = Mutex::new(None);

/// The running server: its process, its input, and the lock.
struct Running {
    _child: Child,
    _input: ChildStdin,
    _lock: std::fs::File,
}

/// What this computer's own server is doing.
#[must_use]
pub fn status() -> Status {
    STATUS
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .clone()
}

/// Whether this app is using this computer's own server (run by it or by another copy of the
/// app): the account menu then offers Export backup… (7e).
#[must_use]
pub fn in_use() -> bool {
    matches!(status(), Status::Running(_) | Status::RunByAnotherApp(_))
}

fn set_status(status: Status) {
    *STATUS
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner) = status;
}

/// The setup code this app gave its server, while it has one (7d's setup screen sends it).
#[must_use]
pub fn setup_code() -> Option<Secret> {
    SETUP_CODE
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .clone()
}

/// This computer's own server's address on `port`.
#[must_use]
pub fn address(port: u16) -> String {
    format!("http://127.0.0.1:{port}")
}

/// Whether `address` is this computer's own server, by the port in `saved`.
#[must_use]
pub fn is_this_computer(saved: &Settings, address_in_use: &str) -> bool {
    saved
        .standalone_port
        .is_some_and(|port| address(port) == address_in_use)
}

/// Chooses this computer's own server (the sign-in card, 7d): its port (kept, or a free one
/// the first time), the address saved as the server to use from the next start, and its entry
/// in the recent servers. Returns the address.
///
/// # Errors
///
/// The I/O error if no port could be had or the settings can't be written.
pub fn choose_this_computer(data_folder: &Path) -> std::io::Result<String> {
    let saved = settings::load(data_folder);
    let port = match saved.standalone_port {
        Some(port) => port,
        None => free_port()?,
    };
    let chosen = address(port);
    settings::update(data_folder, |saved| {
        saved.standalone_port = Some(port);
        saved.server_address = Some(chosen.clone());
        if !saved.servers.iter().any(|known| known.address == chosen) {
            let entry = settings::KnownServer {
                address: chosen.clone(),
                instance: None,
                database_id: None,
                last_used_ms: 0,
                standalone: true,
            };
            saved.servers = settings::with_known_server(std::mem::take(&mut saved.servers), entry);
        }
    })?;
    tracing::info!(target: log_area::STANDALONE, port, "this computer chosen; it starts its server at the next start");
    Ok(chosen)
}

/// What the sign-in card says when this computer's server isn't running, if anything.
#[must_use]
pub fn problem(status: &Status) -> Option<domain::i18n::MessageId> {
    use domain::i18n::messages;
    match status {
        Status::NotChosen | Status::Running(_) | Status::RunByAnotherApp(_) => None,
        Status::ProgramMissing(_) => Some(messages::STANDALONE_PROGRAM_MISSING),
        Status::Stopped(_) | Status::NotStarted => Some(messages::STANDALONE_NOT_STARTED),
    }
}

/// The setup code for the server at `current`, if it's this computer's own and has one (the
/// setup screen sends it, so the person never types one).
#[must_use]
pub fn setup_code_for(current: &str) -> Option<Secret> {
    let data_folder = crate::data_folder::platform_data_folder()?;
    if is_this_computer(&settings::load(&data_folder), current) {
        setup_code()
    } else {
        None
    }
}

/// Whether standalone mode is the chosen server in `saved`.
#[must_use]
pub fn is_chosen(saved: &Settings) -> bool {
    saved
        .server_address
        .as_deref()
        .is_some_and(|chosen| is_this_computer(saved, chosen))
}

/// The server program's file name on this platform.
#[must_use]
pub fn program_name() -> String {
    format!(
        "{}-server{}",
        domain::identity::APP_ID,
        std::env::consts::EXE_SUFFIX
    )
}

/// Where the server program is: `named` (the development setting) if given, else beside this
/// app's executable in `exe_dir`.
#[must_use]
pub fn program_path(named: Option<&Path>, exe_dir: Option<&Path>) -> Option<PathBuf> {
    named
        .map(Path::to_path_buf)
        .or_else(|| exe_dir.map(|dir| dir.join(program_name())))
}

/// Whether `port` on 127.0.0.1 is free to listen on.
#[must_use]
pub fn port_is_free(port: u16) -> bool {
    TcpListener::bind((Ipv4Addr::LOCALHOST, port)).is_ok()
}

/// A free port on 127.0.0.1, chosen by the operating system.
///
/// # Errors
///
/// The I/O error if no port could be had.
pub fn free_port() -> std::io::Result<u16> {
    let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0))?;
    Ok(listener.local_addr()?.port())
}

/// A new setup code: 16 characters from the server's code alphabet.
///
/// # Errors
///
/// The random source's error.
pub fn new_setup_code() -> Result<Secret, getrandom::Error> {
    server::codes::random_code(SETUP_CODE_CHARS).map(Secret::new)
}

/// The environment the server program starts with (besides the app's own): standalone mode,
/// its folders, and this computer's address and `port`.
#[must_use]
pub fn program_environment(folder: &Path, port: u16) -> Vec<(String, String)> {
    let env = domain::identity::env_var_name;
    vec![
        (env(server::standalone::STANDALONE_ENV_NAME), "1".to_owned()),
        (
            env(crate::logging::DATA_DIR_ENV_NAME),
            folder.join(SERVER_DATA_DIR_NAME).display().to_string(),
        ),
        (
            "DIOXUS_PUBLIC_PATH".to_owned(),
            folder.join(PUBLIC_DIR_NAME).display().to_string(),
        ),
        ("IP".to_owned(), Ipv4Addr::LOCALHOST.to_string()),
        ("PORT".to_owned(), port.to_string()),
    ]
}

/// Settings the server program must not inherit from this app's environment: another
/// instance's name or snapshot folder would put a server's files where they don't belong.
#[must_use]
pub fn removed_environment() -> Vec<String> {
    [
        server::startup::INSTANCE_ENV_NAME,
        server::startup::SNAPSHOT_DIR_ENV_NAME,
    ]
    .iter()
    .map(|name| domain::identity::env_var_name(name))
    .collect()
}

/// Moves this computer's own server to `new_port`: the settings (the port, the chosen
/// address, and its entry in the recent servers) and the pairing filed under its address.
///
/// # Errors
///
/// The I/O error if the settings can't be written.
pub fn move_to_port(data_folder: &Path, old_port: u16, new_port: u16) -> std::io::Result<()> {
    let (old, new) = (address(old_port), address(new_port));
    if let Some(sealed) = crate::device_credential::load(&old) {
        match crate::device_credential::save(&new, &sealed) {
            Ok(()) => crate::device_credential::forget(&old),
            Err(error) => {
                tracing::warn!(target: log_area::STANDALONE, %error, "couldn't move the pairing; signing in again");
            }
        }
    }
    move_settings_to_port(data_folder, old_port, new_port)?;
    tracing::info!(target: log_area::STANDALONE, old_port, new_port, "this computer's server moved to another port");
    Ok(())
}

/// [`move_to_port`]'s settings part: the port, the chosen address, and the recent servers.
///
/// # Errors
///
/// The I/O error if the settings can't be written.
pub fn move_settings_to_port(
    data_folder: &Path,
    old_port: u16,
    new_port: u16,
) -> std::io::Result<()> {
    let (old, new) = (address(old_port), address(new_port));
    settings::update(data_folder, |saved| {
        saved.standalone_port = Some(new_port);
        if saved.server_address.as_deref() == Some(old.as_str()) {
            saved.server_address = Some(new.clone());
        }
        for known in &mut saved.servers {
            if known.address == old {
                known.address.clone_from(&new);
            }
        }
    })
}

/// The port to use: the saved one if it's free, else a new one (the settings and pairing
/// moved to it).
fn port_to_use(data_folder: &Path, saved_port: u16) -> Option<u16> {
    if port_is_free(saved_port) {
        return Some(saved_port);
    }
    let new_port = free_port()
        .map_err(|error| tracing::error!(target: log_area::STANDALONE, %error, "no free port"))
        .ok()?;
    match move_to_port(data_folder, saved_port, new_port) {
        Ok(()) => Some(new_port),
        Err(error) => {
            tracing::error!(target: log_area::STANDALONE, %error, "couldn't save the new port");
            None
        }
    }
}

/// Starts this computer's own server if it's the chosen one in `data_folder`'s settings, and
/// returns the address to use (the saved address may have moved to a new port). Called once,
/// before the window opens; waits up to 30 seconds for the server to listen.
pub fn start_if_chosen(data_folder: &Path) -> Option<ServerAddress> {
    let saved = settings::load(data_folder);
    let saved_port = saved.standalone_port.filter(|_| is_chosen(&saved))?;
    let folder = data_folder.join(STANDALONE_DIR_NAME);
    if let Err(error) = std::fs::create_dir_all(folder.join(PUBLIC_DIR_NAME)) {
        tracing::error!(target: log_area::STANDALONE, %error, "can't make the standalone folder");
        set_status(Status::NotStarted);
        return None;
    }
    let lock = match take_lock(&folder) {
        Ok(Some(lock)) => lock,
        // Another copy of the app runs it: use that one.
        Ok(None) => {
            tracing::info!(target: log_area::STANDALONE, port = saved_port, "another copy of the app runs this computer's server; using it");
            set_status(Status::RunByAnotherApp(saved_port));
            return ServerAddress::parse(&address(saved_port)).ok();
        }
        Err(error) => {
            tracing::error!(target: log_area::STANDALONE, %error, "can't take the server lock");
            set_status(Status::NotStarted);
            return None;
        }
    };
    let Some(port) = port_to_use(data_folder, saved_port) else {
        set_status(Status::NotStarted);
        return None;
    };
    set_status(run(&folder, port, lock));
    ServerAddress::parse(&address(port)).ok()
}

/// Whether another app holds `server.lock` in `folder` (it runs this computer's server).
#[must_use]
pub fn lock_is_held(folder: &Path) -> bool {
    matches!(take_lock(folder), Ok(None))
}

/// Takes `server.lock` in `folder`: `None` if another app holds it.
fn take_lock(folder: &Path) -> std::io::Result<Option<std::fs::File>> {
    let file = std::fs::OpenOptions::new()
        .create(true)
        .truncate(false)
        .write(true)
        .open(folder.join(LOCK_FILE_NAME))?;
    match file.try_lock() {
        Ok(()) => Ok(Some(file)),
        Err(std::fs::TryLockError::WouldBlock) => Ok(None),
        Err(std::fs::TryLockError::Error(error)) => Err(error),
    }
}

/// Finds, starts, and waits for the server program; returns what happened.
fn run(folder: &Path, port: u16, lock: std::fs::File) -> Status {
    let program = match find_program() {
        Ok(program) => program,
        Err(status) => return status,
    };
    let code = match new_setup_code() {
        Ok(code) => code,
        Err(error) => {
            tracing::error!(target: log_area::STANDALONE, %error, "can't make a setup code");
            return Status::NotStarted;
        }
    };
    let Some((mut child, input)) = spawn(&program, folder, port, &code) else {
        return Status::NotStarted;
    };
    let status = wait_until_listening(&mut child, port);
    if status == Status::Running(port) {
        *SETUP_CODE
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner) = Some(code);
        *RUNNING
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner) = Some(Running {
            _child: child,
            _input: input,
            _lock: lock,
        });
    }
    status
}

/// The server program's path, if it's there.
fn find_program() -> Result<PathBuf, Status> {
    let named =
        std::env::var_os(domain::identity::env_var_name(PROGRAM_ENV_NAME)).map(PathBuf::from);
    let exe_dir = std::env::current_exe()
        .ok()
        .and_then(|exe| exe.parent().map(Path::to_path_buf));
    checked_program(program_path(named.as_deref(), exe_dir.as_deref()))
}

/// `program`, if it's a file there.
fn checked_program(program: Option<PathBuf>) -> Result<PathBuf, Status> {
    let program = program.ok_or(Status::NotStarted)?;
    if program.is_file() {
        Ok(program)
    } else {
        tracing::error!(target: log_area::STANDALONE, program = %program.display(), "the server program isn't there");
        Err(Status::ProgramMissing(program))
    }
}

/// Starts the server program, its output copied into this log, and sends it `code`.
pub(crate) fn spawn(
    program: &Path,
    folder: &Path,
    port: u16,
    code: &Secret,
) -> Option<(Child, ChildStdin)> {
    let mut command = Command::new(program);
    command
        .envs(program_environment(folder, port))
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    for name in removed_environment() {
        command.env_remove(name);
    }
    let mut child = command
        .spawn()
        .map_err(|error| tracing::error!(target: log_area::STANDALONE, program = %program.display(), %error, "can't start the server program"))
        .ok()?;
    tracing::info!(target: log_area::STANDALONE, program = %program.display(), port, "server program started");
    forward_output(&mut child);
    let mut input = child.stdin.take()?;
    writeln!(input, "{}", code.expose())
        .map_err(|error| tracing::error!(target: log_area::STANDALONE, %error, "can't send the setup code"))
        .ok()?;
    Some((child, input))
}

/// Waits for the server to listen on `port`, or to stop, for up to [`START_WAIT`].
pub(crate) fn wait_until_listening(child: &mut Child, port: u16) -> Status {
    let started = Instant::now();
    let address = SocketAddr::from((Ipv4Addr::LOCALHOST, port));
    while started.elapsed() < START_WAIT {
        if let Some(stopped) = stopped(child) {
            return stopped;
        }
        if TcpStream::connect_timeout(&address, START_POLL).is_ok() {
            tracing::info!(target: log_area::STANDALONE, port, millis = started.elapsed().as_millis(), "this computer's server is listening");
            return Status::Running(port);
        }
        std::thread::sleep(START_POLL);
    }
    tracing::error!(target: log_area::STANDALONE, port, "the server program didn't start listening in time; stopping it");
    let _ = child.kill();
    Status::NotStarted
}

/// What happened if the server program has already stopped.
fn stopped(child: &mut Child) -> Option<Status> {
    match child.try_wait() {
        Ok(Some(exit)) => {
            tracing::error!(target: log_area::STANDALONE, code = exit.code(), refused = exit.code() == Some(REFUSED_EXIT_CODE), "the server program stopped while starting; see its lines above");
            Some(Status::Stopped(exit.code()))
        }
        Ok(None) => None,
        Err(error) => {
            tracing::error!(target: log_area::STANDALONE, %error, "can't check the server program");
            Some(Status::NotStarted)
        }
    }
}

/// Copies the server program's output, line by line, into this app's log.
fn forward_output(child: &mut Child) {
    if let Some(output) = child.stdout.take() {
        spawn_forwarder("standalone-stdout", output);
    }
    if let Some(output) = child.stderr.take() {
        spawn_forwarder("standalone-stderr", output);
    }
}

fn spawn_forwarder(name: &str, output: impl Read + Send + 'static) {
    let started = std::thread::Builder::new()
        .name(name.to_owned())
        .spawn(move || {
            for line in BufReader::new(output).lines() {
                let Ok(line) = line else { break };
                let line = without_colors(&line);
                if !line.trim().is_empty() {
                    tracing::info!(target: log_area::STANDALONE, "{line}");
                }
            }
        });
    if let Err(error) = started {
        tracing::warn!(target: log_area::STANDALONE, %error, "can't copy the server program's output");
    }
}

/// `line` without terminal color codes (`ESC [ … m`), which the server's console output has.
#[must_use]
pub fn without_colors(line: &str) -> String {
    let mut plain = String::with_capacity(line.len());
    let mut characters = line.chars();
    while let Some(character) = characters.next() {
        if character == '\u{1b}' {
            // Skip to the end of the escape sequence: its first letter.
            for code in characters.by_ref() {
                if code.is_ascii_alphabetic() {
                    break;
                }
            }
        } else {
            plain.push(character);
        }
    }
    plain
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::settings::KnownServer;

    fn chosen(port: u16) -> Settings {
        Settings {
            server_address: Some(address(port)),
            standalone_port: Some(port),
            servers: vec![KnownServer {
                address: address(port),
                instance: None,
                database_id: None,
                last_used_ms: 1,
                standalone: true,
            }],
            ..Settings::default()
        }
    }

    #[test]
    fn this_computer_is_known_by_its_saved_port() {
        let saved = chosen(47_321);
        assert!(is_chosen(&saved));
        assert!(is_this_computer(&saved, "http://127.0.0.1:47321"));
        assert!(!is_this_computer(&saved, "http://127.0.0.1:47322"));
        assert!(!is_this_computer(&saved, "https://nas.example.ts.net"));
        // A server is chosen: the port is remembered but not used.
        let server = Settings {
            server_address: Some("https://nas.example.ts.net".to_owned()),
            ..saved
        };
        assert!(!is_chosen(&server));
        assert!(!is_chosen(&Settings::default()));
    }

    #[test]
    fn its_address_follows_the_server_address_rules() {
        assert!(ServerAddress::parse(&address(47_321)).is_ok());
    }

    #[test]
    fn the_program_is_beside_the_app_unless_named() {
        let exe_dir = Path::new("/Applications/Vehicle Manager.app/Contents/MacOS");
        assert_eq!(
            program_path(None, Some(exe_dir)),
            Some(exe_dir.join(program_name()))
        );
        assert!(program_name().starts_with("vehiclemanager-server"));
        let named = Path::new("/work/target/debug/app");
        assert_eq!(
            program_path(Some(named), Some(exe_dir)),
            Some(named.to_path_buf())
        );
        assert_eq!(program_path(None, None), None);
    }

    #[test]
    fn the_program_gets_standalone_mode_its_folders_and_this_computer_s_address() {
        let folder = Path::new("/data/standalone");
        let environment = program_environment(folder, 47_321);
        let value = |name: &str| {
            environment
                .iter()
                .find(|(key, _)| key == name)
                .map(|(_, value)| value.clone())
        };
        assert_eq!(value("VEHICLEMANAGER_STANDALONE").as_deref(), Some("1"));
        assert_eq!(
            value("VEHICLEMANAGER_DATA_DIR").map(PathBuf::from),
            Some(folder.join("data"))
        );
        assert_eq!(
            value("DIOXUS_PUBLIC_PATH").map(PathBuf::from),
            Some(folder.join("public"))
        );
        assert_eq!(value("IP").as_deref(), Some("127.0.0.1"));
        assert_eq!(value("PORT").as_deref(), Some("47321"));
        assert!(removed_environment().contains(&"VEHICLEMANAGER_INSTANCE".to_owned()));
        assert!(removed_environment().contains(&"VEHICLEMANAGER_SNAPSHOT_DIR".to_owned()));
    }

    #[test]
    fn setup_codes_are_codes_the_server_takes() {
        let code = new_setup_code().unwrap();
        assert_eq!(code.expose().len(), SETUP_CODE_CHARS);
        assert!(server::setup::give_code(&code).is_ok());
    }

    #[test]
    fn a_port_in_use_is_seen_and_a_free_one_found() {
        let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();
        let taken = listener.local_addr().unwrap().port();
        assert!(!port_is_free(taken));
        let free = free_port().unwrap();
        assert_ne!(free, taken);
    }

    #[test]
    fn moving_to_another_port_moves_the_settings() {
        let temp = tempfile::tempdir().unwrap();
        settings::save(temp.path(), &chosen(47_321)).unwrap();

        move_settings_to_port(temp.path(), 47_321, 47_400).unwrap();

        let saved = settings::load(temp.path());
        assert_eq!(saved.standalone_port, Some(47_400));
        assert_eq!(
            saved.server_address.as_deref(),
            Some("http://127.0.0.1:47400")
        );
        assert_eq!(saved.servers[0].address, "http://127.0.0.1:47400");
        assert!(is_chosen(&saved));
    }

    #[test]
    fn one_app_holds_the_lock() {
        let temp = tempfile::tempdir().unwrap();
        let first = take_lock(temp.path()).unwrap();
        assert!(first.is_some());
        assert!(take_lock(temp.path()).unwrap().is_none());
        drop(first);
        assert!(take_lock(temp.path()).unwrap().is_some());
    }

    #[test]
    fn colors_are_taken_out_of_the_server_s_lines() {
        assert_eq!(
            without_colors(
                "\u{1b}[2m2026-12-14T21:00:45Z\u{1b}[0m \u{1b}[32m INFO\u{1b}[0m app: ready"
            ),
            "2026-12-14T21:00:45Z  INFO app: ready"
        );
        assert_eq!(without_colors("plain"), "plain");
    }

    /// Runs the real server program, named by `VEHICLEMANAGER_STANDALONE_SERVER`
    /// (`scripts/desktop/standalone-server.sh`): `cargo test -p app --features desktop --lib
    /// -- --ignored standalone`. Ignored by default, since it needs that build.
    #[test]
    #[ignore = "needs the server program built by scripts/desktop/standalone-server.sh"]
    fn the_server_program_starts_listens_and_takes_the_setup_code() {
        let temp = tempfile::tempdir().unwrap();
        let port = free_port().unwrap();
        settings::save(temp.path(), &chosen(port)).unwrap();

        let address_used = start_if_chosen(temp.path()).unwrap();

        assert_eq!(address_used.as_str(), address(port));
        assert_eq!(status(), Status::Running(port));
        assert_eq!(setup_code().unwrap().expose().len(), SETUP_CODE_CHARS);
        let answer = ask(port, "GET", "/api/v1/handshake", "");
        assert!(answer.starts_with("HTTP/1.1 200"), "{answer}");
        assert!(answer.contains("database_id"), "{answer}");
        // Set up with the code the app gave it (7d's setup screen sends it the same way).
        let setup = format!(
            r#"{{"code":"{}","username":"jordan","display_name":"Jordan","password":"correct horse battery","want_token":true}}"#,
            setup_code().unwrap().expose()
        );
        let answer = ask(port, "POST", "/api/v1/setup", &setup);
        assert!(answer.contains(r#""outcome":"signed-in""#), "{answer}");
        // Nobody else can set it up afterwards.
        let again = setup.replace("jordan", "sam");
        let answer = ask(port, "POST", "/api/v1/setup", &again);
        assert!(answer.contains(r#""outcome":"already"#), "{answer}");
        let server_data = temp
            .path()
            .join(STANDALONE_DIR_NAME)
            .join(SERVER_DATA_DIR_NAME);
        assert!(server_data.join("vehiclemanager.sqlite").exists());
        assert!(
            server_data
                .join(server::standalone::LAST_BUILD_FILE_NAME)
                .exists()
        );
    }

    #[test]
    fn choosing_this_computer_keeps_one_port_and_one_entry() {
        let temp = tempfile::tempdir().unwrap();
        settings::save_server_address(Some(temp.path()), "https://nas.example.ts.net").unwrap();

        let first = choose_this_computer(temp.path()).unwrap();
        let saved = settings::load(temp.path());
        assert!(is_chosen(&saved));
        assert_eq!(saved.server_address.as_deref(), Some(first.as_str()));
        assert_eq!(saved.servers.len(), 1);
        assert!(saved.servers[0].standalone);

        // Back to the server, then this computer again: the same port and entry.
        settings::save_server_address(Some(temp.path()), "https://nas.example.ts.net").unwrap();
        assert_eq!(choose_this_computer(temp.path()).unwrap(), first);
        assert_eq!(settings::load(temp.path()).servers.len(), 1);
    }

    #[test]
    fn the_card_says_why_it_isn_t_running() {
        use domain::i18n::messages;
        assert_eq!(problem(&Status::Running(47_321)), None);
        assert_eq!(problem(&Status::RunByAnotherApp(47_321)), None);
        assert_eq!(problem(&Status::NotChosen), None);
        assert_eq!(
            problem(&Status::ProgramMissing(PathBuf::from("x"))),
            Some(messages::STANDALONE_PROGRAM_MISSING)
        );
        assert_eq!(
            problem(&Status::Stopped(Some(REFUSED_EXIT_CODE))),
            Some(messages::STANDALONE_NOT_STARTED)
        );
        assert_eq!(
            problem(&Status::NotStarted),
            Some(messages::STANDALONE_NOT_STARTED)
        );
    }

    /// A plain HTTP/1.1 request to this computer's server on `port`, and its whole answer.
    fn ask(port: u16, method: &str, path: &str, json: &str) -> String {
        let mut stream = TcpStream::connect((Ipv4Addr::LOCALHOST, port)).unwrap();
        write!(
            stream,
            "{method} {path} HTTP/1.1\r\nHost: 127.0.0.1\r\nx-api-version: {}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{json}",
            domain::api::API_VERSION,
            json.len()
        )
        .unwrap();
        let mut answer = String::new();
        stream.read_to_string(&mut answer).unwrap();
        answer
    }

    #[test]
    fn a_missing_program_is_reported() {
        let temp = tempfile::tempdir().unwrap();
        let missing = program_path(None, Some(temp.path()));
        assert_eq!(
            checked_program(missing.clone()),
            Err(Status::ProgramMissing(missing.unwrap()))
        );
        assert_eq!(checked_program(None), Err(Status::NotStarted));
        std::fs::write(temp.path().join(program_name()), "").unwrap();
        assert!(checked_program(program_path(None, Some(temp.path()))).is_ok());
    }
}
