//! Lets bots join servers that run another Minecraft version.
//!
//! Azalea speaks one version. ViaProxy, a separate Java program, stands between
//! the bot and the server and translates. One copy serves all bots, and it ends
//! when the last of them is done with it.

use std::{
    collections::VecDeque,
    env, fs,
    io::{BufRead, BufReader},
    net::{Ipv4Addr, SocketAddr, TcpListener},
    path::{Path, PathBuf},
    process::{Child, Command, Stdio},
    sync::{
        Arc, Weak,
        atomic::{AtomicBool, AtomicU32, Ordering},
        mpsc,
    },
    thread,
    time::Duration,
};

use azalea::protocol::address::{ResolvedAddr, ServerAddr};
use parking_lot::Mutex;
use sha2::{Digest, Sha256};
use tokio::{io::copy_bidirectional, net::TcpStream, sync::oneshot, time::timeout};

use crate::MINECRAFT_VERSION;

/// A program that is run, so it has to be exactly the file that was tested.
struct Download {
    path: &'static str,
    url: &'static str,
    sha256: &'static str,
}

const VIAPROXY: Download = Download {
    path: "ViaProxy-3.5.1.jar",
    url: "https://github.com/ViaVersion/ViaProxy/releases/download/v3.5.1/ViaProxy-3.5.1.jar",
    sha256: "d2e5a69bea90e3b5d9e1c8be182070f9af22b008d1ba2ddae998bd3961be660c",
};
/// Lets the bots sign in with their own accounts. See `sign_in`.
const OPEN_AUTH_MOD: Download = Download {
    path: "plugins/ViaProxyOpenAuthMod-1.0.2.jar",
    url: "https://github.com/ViaVersionAddons/ViaProxyOpenAuthMod/releases/download/v1.0.2/ViaProxyOpenAuthMod-1.0.2.jar",
    sha256: "95085aac381ae92fc45d476732958b826254be4fbe2876f2d8b619b2373898fe",
};
/// What ViaProxy logs just before it asks a bot to sign in.
const SIGN_IN: &str = "Trying to join online mode server";
const START_TIMEOUT: Duration = Duration::from_secs(90);
const OLDEST_JAVA: u32 = 17;
/// Separates the parts of the address that ViaProxy reads.
const BELL: char = '\x07';

/// Finds out the server's version when joining.
pub const AUTOMATIC: &str = "auto";
const AUTOMATIC_NAME: &str = "Auto Detect (1.7+ servers)";

/// The versions a bot can join, in ViaProxy's words, newest first.
pub const VERSIONS: [&str; 52] = [
    MINECRAFT_VERSION,
    "26.4",
    "26.3",
    "26.2",
    "26.1-26.1.2",
    "1.21.11",
    "1.21.9-1.21.10",
    "1.21.7-1.21.8",
    "1.21.6",
    "1.21.5",
    "1.21.4",
    "1.21.2-1.21.3",
    "1.21-1.21.1",
    "1.20.5-1.20.6",
    "1.20.3-1.20.4",
    "1.20.2",
    "1.20-1.20.1",
    "1.19.4",
    "1.19.3",
    "1.19.1-1.19.2",
    "1.19",
    "1.18.2",
    "1.18-1.18.1",
    "1.17.1",
    "1.17",
    "1.16.4-1.16.5",
    "1.16.3",
    "1.16.2",
    "1.16.1",
    "1.16",
    "1.15.2",
    "1.15.1",
    "1.15",
    "1.14.4",
    "1.14.3",
    "1.14.2",
    "1.14.1",
    "1.14",
    "1.13.2",
    "1.13.1",
    "1.13",
    "1.12.2",
    "1.12.1",
    "1.12",
    "1.11.1-1.11.2",
    "1.11",
    "1.10.x",
    "1.9.3-1.9.4",
    "1.9.2",
    "1.9.1",
    "1.9",
    "1.8.x",
];

/// Whether bots can join servers with this version, as saved in the settings.
pub fn is_known(version: &str) -> bool {
    version == AUTOMATIC || VERSIONS.contains(&version)
}

/// A running ViaProxy. It ends when nobody holds this any more, also if this app
/// crashes or is killed.
pub struct Translator {
    child: Mutex<Child>,
    ended: Arc<AtomicBool>,
    lines: Lines,
    address: SocketAddr,
    /// Windows ends what is in here when this app is gone.
    #[cfg(windows)]
    _job: Option<win32job::Job>,
}

impl Drop for Translator {
    fn drop(&mut self) {
        let mut child = self.child.lock();
        // The shell around it on Linux and macOS waits for this.
        drop(child.stdin.take());
        #[cfg(windows)]
        let _ = child.kill();
        let _ = child.wait();
    }
}

/// Ends ViaProxy when our side of its input closes, which happens on every way
/// this app can end.
#[cfg(unix)]
const GUARD: &str = r#""$@" <&0 &
exec > /dev/null
cat > /dev/null
kill -9 $!"#;

#[cfg(windows)]
fn end_with_us(child: &Child) -> Option<win32job::Job> {
    use std::os::windows::io::AsRawHandle;
    let mut limits = win32job::ExtendedLimitInfo::new();
    limits.limit_kill_on_job_close();
    let job = win32job::Job::create_with_limit_info(&limits).ok()?;
    job.assign_process(child.as_raw_handle() as _).ok()?;
    Some(job)
}

impl Translator {
    fn is_running(&self) -> bool {
        !self.ended.load(Ordering::Relaxed)
    }

    /// Connects to ViaProxy for one bot. The bot goes to the address, which
    /// passes everything on. That way we know the port that ViaProxy sees.
    pub async fn connect(
        &self,
        server: &ServerAddr,
        version: &str,
    ) -> std::io::Result<(ResolvedAddr, Arc<Line>)> {
        let mut proxy = TcpStream::connect(self.address).await?;
        proxy.set_nodelay(true)?;
        let line = Arc::new(Line {
            port: proxy.local_addr()?.port(),
            sign_ins: Default::default(),
        });
        {
            let mut lines = self.lines.lock();
            lines.retain(|l| l.strong_count() > 0);
            lines.push(Arc::downgrade(&line));
        }
        let listener = tokio::net::TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).await?;
        let address = listener.local_addr()?;
        tokio::spawn(async move {
            let Ok(Ok((mut bot, _))) = timeout(Duration::from_secs(30), listener.accept()).await
            else {
                return;
            };
            let _ = bot.set_nodelay(true);
            let _ = copy_bidirectional(&mut bot, &mut proxy).await;
        });
        Ok((self.address_of(server, version, address), line))
    }

    fn address_of(&self, server: &ServerAddr, version: &str, socket: SocketAddr) -> ResolvedAddr {
        let version = match version {
            AUTOMATIC => AUTOMATIC_NAME,
            version => version,
        };
        let ServerAddr { host, port } = server;
        ResolvedAddr {
            server: ServerAddr {
                host: format!("localhost{BELL}{host}:{port}{BELL}{version}"),
                port: *port,
            },
            socket,
        }
    }
}

type Lines = Arc<Mutex<Vec<Weak<Line>>>>;

/// A bot's connection to ViaProxy.
pub struct Line {
    port: u16,
    sign_ins: AtomicU32,
}

impl Line {
    /// How often ViaProxy logged that the server wants the bot to sign in.
    pub fn sign_ins(&self) -> u32 {
        self.sign_ins.load(Ordering::SeqCst)
    }

    /// Reads a line of ViaProxy's log. Servers can't write this one: they don't
    /// know the port.
    fn read(&self, log: &str) {
        if log.contains(&format!("[AUTH] (127.0.0.1:{} |", self.port)) && log.contains(SIGN_IN) {
            self.sign_ins.fetch_add(1, Ordering::SeqCst);
        }
    }
}

#[cfg(test)]
impl Line {
    pub fn for_test(sign_ins: u32) -> Self {
        Self {
            port: 1234,
            sign_ins: sign_ins.into(),
        }
    }

    pub fn set_for_test(&self, sign_ins: u32) {
        self.sign_ins.store(sign_ins, Ordering::SeqCst);
    }
}

/// Starts the translator when a bot needs it.
pub struct Translators {
    dir: PathBuf,
    running: Mutex<Weak<Translator>>,
}

impl Translators {
    pub fn new(data_dir: &Path) -> Arc<Self> {
        Arc::new(Self {
            dir: data_dir.join("viaproxy"),
            running: Default::default(),
        })
    }

    /// The running translator, or a new one. `say` is told what takes long.
    pub async fn get(
        self: &Arc<Self>,
        say: impl Fn(&str) + Send + 'static,
    ) -> Result<Arc<Translator>, String> {
        let (tx, rx) = oneshot::channel();
        let this = self.clone();
        // A thread of its own, so that a bot that is told to stop needn't wait.
        thread::Builder::new()
            .name("translator".into())
            .spawn(move || {
                // Others who need it at the same time wait here for this one.
                let mut running = this.running.lock();
                let result = match running.upgrade().filter(|t| t.is_running()) {
                    Some(translator) => Ok(translator),
                    None => this.start(&say).map(Arc::new),
                };
                if let Ok(translator) = &result {
                    *running = Arc::downgrade(translator);
                }
                drop(running);
                let _ = tx.send(result);
            })
            .map_err(|e| e.to_string())?;
        rx.await
            .unwrap_or_else(|_| Err("ViaProxy couldn't be started.".into()))
    }

    fn start(&self, say: &impl Fn(&str)) -> Result<Translator, String> {
        let java = find_java().ok_or_else(|| {
            format!(
                "Joining another Minecraft version needs Java {OLDEST_JAVA} or newer. \
                 Install it from https://adoptium.net and connect again."
            )
        })?;
        if !VIAPROXY.is_in(&self.dir) {
            say("Downloading ViaProxy (53 MB), which translates between Minecraft versions");
            VIAPROXY.fetch(&self.dir)?;
        }
        if !OPEN_AUTH_MOD.is_in(&self.dir) {
            OPEN_AUTH_MOD.fetch(&self.dir)?;
        }
        say("Starting ViaProxy");
        let failed = |e: std::io::Error| format!("ViaProxy couldn't be started: {e}");
        let address = TcpListener::bind((Ipv4Addr::LOCALHOST, 0))
            .and_then(|l| l.local_addr())
            .map_err(failed)?;
        #[cfg(unix)]
        let mut command = {
            let mut shell = Command::new("/bin/sh");
            shell.args(["-c", GUARD, "sh"]).arg(&java);
            shell
        };
        #[cfg(windows)]
        let mut command = quiet(&java);
        let child = command
            .current_dir(&self.dir)
            .arg("-jar")
            .arg(VIAPROXY.path)
            .arg("cli")
            .args(["--bind-address", &address.to_string()])
            .args(["--wildcard-domain-handling", "INTERNAL"])
            .args(["--auth-method", "OPENAUTHMOD"])
            // Never used, as each bot says where it wants to go.
            .args(["--backend-address", "127.0.0.1:1"])
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .map_err(failed)?;
        // From here on it is ended on every way out.
        let ended = Arc::new(AtomicBool::new(false));
        let lines = Lines::default();
        let translator = Translator {
            #[cfg(windows)]
            _job: end_with_us(&child),
            child: child.into(),
            ended: ended.clone(),
            lines: lines.clone(),
            address,
        };
        let output = translator.child.lock().stdout.take();
        let (tx, rx) = mpsc::channel();
        thread::spawn(move || {
            let mut last = VecDeque::new();
            // Read to the end, as it would hang if nobody did.
            for line in BufReader::new(output.expect("it is piped")).lines() {
                let Ok(line) = line else { continue };
                if line.contains("Finished mapping loading") {
                    let _ = tx.send(Ok(()));
                }
                for bot in lines.lock().iter().filter_map(Weak::upgrade) {
                    bot.read(&line);
                }
                last.push_back(line);
                if last.len() > 3 {
                    last.pop_front();
                }
            }
            ended.store(true, Ordering::Relaxed);
            let last: Vec<String> = last.into();
            let _ = tx.send(Err(format!("ViaProxy stopped: {}", last.join(" "))));
        });
        rx.recv_timeout(START_TIMEOUT)
            .unwrap_or_else(|_| Err("ViaProxy took too long to start.".into()))?;
        Ok(translator)
    }
}

impl Download {
    fn is_in(&self, dir: &Path) -> bool {
        fs::read(dir.join(self.path)).is_ok_and(|file| checksum(&file) == self.sha256)
    }

    fn fetch(&self, dir: &Path) -> Result<(), String> {
        let failed = |e: &dyn std::fmt::Display| format!("Couldn't download ViaProxy: {e}");
        let runtime = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .map_err(|e| failed(&e))?;
        let file = runtime
            .block_on(async {
                let client = reqwest::Client::builder()
                    .connect_timeout(Duration::from_secs(20))
                    .read_timeout(Duration::from_secs(30))
                    .build()?;
                let response = client.get(self.url).send().await?;
                response.error_for_status()?.bytes().await
            })
            .map_err(|e| failed(&e))?;
        if checksum(&file) != self.sha256 {
            return Err(failed(&"it isn't the file that was expected"));
        }
        let jar = dir.join(self.path);
        let part = jar.with_extension("part");
        fs::create_dir_all(jar.parent().unwrap_or(dir))
            .and_then(|()| fs::write(&part, &file))
            .and_then(|()| fs::rename(&part, &jar))
            .map_err(|e| failed(&e))
    }
}

fn checksum(file: &[u8]) -> String {
    let sum = Sha256::digest(file);
    sum.iter().map(|b| format!("{b:02x}")).collect()
}

/// A command that doesn't open a window on Windows.
fn quiet(program: &Path) -> Command {
    #[allow(unused_mut)]
    let mut command = Command::new(program);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        command.creation_flags(CREATE_NO_WINDOW);
    }
    command
}

/// Looks for a Java that is new enough: the usual one, or one that came with
/// Minecraft.
fn find_java() -> Option<PathBuf> {
    let program = if cfg!(windows) { "java.exe" } else { "java" };
    let mut places = Vec::new();
    if let Some(home) = env::var_os("JAVA_HOME") {
        places.push(Path::new(&home).join("bin").join(program));
    }
    if cfg!(target_os = "macos") {
        // `java` itself is always there, but opens a window if Java isn't.
        let output = Command::new("/usr/libexec/java_home")
            .args(["-v", &format!("{OLDEST_JAVA}+")])
            .output();
        if let Ok(output) = output
            && output.status.success()
        {
            let home = String::from_utf8_lossy(&output.stdout).trim().to_owned();
            places.push(Path::new(&home).join("bin/java"));
        }
    } else {
        places.push(program.into());
    }
    for dir in minecraft_runtimes() {
        look_for(program, &dir, 8, &mut places);
    }
    places
        .into_iter()
        .find(|java| java_version(java).is_some_and(|v| v >= OLDEST_JAVA))
}

/// Where Minecraft's launcher keeps the Java versions it comes with.
fn minecraft_runtimes() -> Vec<PathBuf> {
    let from = |variable: &str, rest: &str| Some(Path::new(&env::var_os(variable)?).join(rest));
    let dirs = if cfg!(windows) {
        vec![
            from("APPDATA", ".minecraft/runtime"),
            from(
                "LOCALAPPDATA",
                "Packages/Microsoft.4297127D64EC6_8wekyb3d8bbwe/LocalCache/Local/runtime",
            ),
            from("ProgramFiles(x86)", "Minecraft Launcher/runtime"),
        ]
    } else if cfg!(target_os = "macos") {
        vec![from(
            "HOME",
            "Library/Application Support/minecraft/runtime",
        )]
    } else {
        vec![from("HOME", ".minecraft/runtime")]
    };
    dirs.into_iter().flatten().collect()
}

fn look_for(program: &str, dir: &Path, depth: usize, found: &mut Vec<PathBuf>) {
    let java = dir.join("bin").join(program);
    if java.is_file() {
        found.push(java);
        return;
    }
    let Some(depth) = depth.checked_sub(1) else {
        return;
    };
    for entry in fs::read_dir(dir).into_iter().flatten().flatten() {
        if entry.file_type().is_ok_and(|t| t.is_dir()) {
            look_for(program, &entry.path(), depth, found);
        }
    }
}

fn java_version(java: &Path) -> Option<u32> {
    let output = quiet(java).arg("-version").output().ok()?;
    parse_java_version(&String::from_utf8_lossy(&output.stderr))
}

fn parse_java_version(text: &str) -> Option<u32> {
    let version = text.split("version \"").nth(1)?;
    let mut parts = version.split(|c: char| !c.is_ascii_digit());
    match parts.next()?.parse().ok()? {
        // Java 8 calls itself 1.8.
        1 => parts.next()?.parse().ok(),
        version => Some(version),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn java_versions_are_read() {
        let version = |text| parse_java_version(text);
        assert_eq!(version("java version \"1.8.0_401\"\nJava(TM)"), Some(8));
        assert_eq!(version("openjdk version \"21.0.4\" 2024-07-16"), Some(21));
        assert_eq!(version("Picked up X\nopenjdk version \"25\""), Some(25));
        assert_eq!(version("command not found"), None);
    }

    #[test]
    fn java_that_came_with_minecraft_is_found() {
        let dir = tempfile::tempdir().unwrap();
        let bin = dir
            .path()
            .join("java-runtime-delta/linux/java-runtime-delta/bin");
        fs::create_dir_all(&bin).unwrap();
        fs::write(bin.join("java"), "").unwrap();
        let mut found = Vec::new();
        look_for("java", dir.path(), 8, &mut found);
        assert_eq!(found, [bin.join("java")]);
    }

    #[test]
    fn a_wrong_file_is_noticed() {
        let dir = tempfile::tempdir().unwrap();
        assert!(!VIAPROXY.is_in(dir.path()));
        fs::write(dir.path().join(VIAPROXY.path), "something else").unwrap();
        assert!(!VIAPROXY.is_in(dir.path()));
    }

    #[test]
    fn sign_ins_are_seen_in_the_log() {
        let line = Line::for_test(0);
        let log = |port: u16, text: &str| {
            line.read(&format!(
                "[12:00:00] [Netty EPOLL Client IO #0/INFO] (ViaProxy) [AUTH] \
                 (127.0.0.1:{port} | Tester) {text}"
            ));
            line.sign_ins()
        };
        assert_eq!(log(1234, "Filling player data"), 0);
        assert_eq!(log(12345, SIGN_IN), 0);
        assert_eq!(log(1234, SIGN_IN), 1);
    }
}
