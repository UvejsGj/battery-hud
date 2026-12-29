//! Finds newer versions of this app on GitHub and installs them when the user wants that.

use serde::Deserialize;
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::mpsc::{Receiver, RecvTimeoutError};
use std::time::{Duration, Instant};
use std::{fmt, fs, io};
use windows::Win32::Security::Cryptography::{BCRYPT_SHA256_ALG_HANDLE, BCryptHash};

const RELEASES: &str = "https://api.github.com/repos/UvejsGj/battery-hud/releases";
const PAGES: &str = "https://github.com/UvejsGj/battery-hud/releases/tag/v";
/// Only files from here are installed.
const DOWNLOADS: &str = "https://github.com/UvejsGj/battery-hud/releases/download/";

/// Like 0.1.0-beta.6, or 0.1.0 once it is finished.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Version {
    numbers: [u32; 3],
    stage: Stage,
}

/// The order matters: a finished version is newer than its betas.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Stage {
    Beta(u32),
    Finished,
}

impl Version {
    pub fn parse(text: &str) -> Option<Self> {
        let text = text.strip_prefix('v').unwrap_or(text);
        let (numbers, stage) = match text.split_once('-') {
            Some((numbers, beta)) => (numbers, Stage::Beta(beta.strip_prefix("beta.")?.parse().ok()?)),
            None => (text, Stage::Finished),
        };
        let numbers: Vec<u32> = numbers.split('.').map(|n| n.parse().ok()).collect::<Option<_>>()?;
        Some(Self { numbers: numbers.try_into().ok()?, stage })
    }

    /// The name of the zip and of the folder in it, see release.ps1.
    fn package(&self) -> String {
        format!("battery-hud-{self}-windows-x64")
    }
}

impl fmt::Display for Version {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        let [major, minor, patch] = self.numbers;
        write!(f, "{major}.{minor}.{patch}")?;
        match self.stage {
            Stage::Beta(number) => write!(f, "-beta.{number}"),
            Stage::Finished => Ok(()),
        }
    }
}

#[derive(Clone, Debug)]
pub struct Release {
    pub version: Version,
    pub zip: String,
    pub sha256: String,
    /// What is new in it, one text for each point.
    pub news: Vec<String>,
}

/// The page of a version on GitHub.
pub fn page(version: &str) -> String {
    PAGES.to_string() + version
}

/// The points below the heading "New in ..." of a release's text.
pub fn whats_new(text: &str) -> Vec<String> {
    let lines = text.lines().map(str::trim);
    let below = lines.skip_while(|line| !line.starts_with("## New")).skip(1).take_while(|line| !line.starts_with("## "));
    below.filter(|line| !line.is_empty() && !line.starts_with('#')).map(plain).collect()
}

/// Removes the marks for points, bold letters, code and links.
fn plain(line: &str) -> String {
    let mut line = line.strip_prefix("- ").unwrap_or(line).replace("**", "").replace('`', "");
    let mut from = 0;
    while let Some(middle) = line[from..].find("](").map(|at| from + at) {
        from = middle + 2;
        if let (Some(start), Some(end)) = (line[..middle].rfind('['), line[middle..].find(')')) {
            line = format!("{}{}{}", &line[..start], &line[start + 1..middle], &line[middle + end + 1..]);
            from = middle - 1;
        }
    }
    line
}

/// Picks the newest version from GitHub's list of releases, or None when there is nothing newer.
pub fn newest(list: &str, current: Version) -> serde_json::Result<Option<Release>> {
    let releases: Vec<Listed> = serde_json::from_str(list)?;
    let wanted = |version: Version| version > current && (version.stage == Stage::Finished || current.stage != Stage::Finished);
    Ok(releases.into_iter().filter_map(Listed::release).filter(|r| wanted(r.version)).max_by_key(|r| r.version))
}

#[derive(Deserialize)]
struct Listed {
    tag_name: String,
    /// GitHub has none for a release without a text.
    body: Option<String>,
    assets: Vec<Asset>,
}

#[derive(Deserialize)]
struct Asset {
    name: String,
    browser_download_url: String,
    digest: Option<String>,
}

impl Listed {
    /// None when there is no zip for this app, or no checksum to compare it with.
    fn release(self) -> Option<Release> {
        let version = Version::parse(&self.tag_name)?;
        let name = version.package() + ".zip";
        let asset = self.assets.into_iter().find(|asset| asset.name == name)?;
        let sha256 = asset.digest?.strip_prefix("sha256:")?.to_string();
        asset.browser_download_url.starts_with(DOWNLOADS).then_some(Release {
            version,
            zip: asset.browser_download_url,
            sha256,
            news: whats_new(&self.body.unwrap_or_default()),
        })
    }
}

/// Beside the program while an update is installed. The name is unusual because it is deleted afterwards.
const WORK: &str = "battery-hud-update";
/// Holds the last version that was announced.
const ANNOUNCED: &str = "battery-hud-update-notice.txt";
const NO_WINDOW: u32 = 0x08000000;

pub enum News {
    Available {
        release: Release,
        /// False when the user asked for it, or when an earlier start of the app has announced this version already.
        first_time: bool,
    },
    Installing,
    /// The user asked, and there is nothing newer.
    Newest,
    /// The user asked, but GitHub did not answer.
    Unreachable,
    Failed {
        release: Release,
        error: io::Error,
    },
    /// The app has to end now, and then call `start`.
    Installed(Installed),
    /// The user does not want to hear about updates any more.
    Stopped,
}

/// What the user wants.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Order {
    /// Install the update that was told last.
    Install,
    /// Look for an update right now, also if that is switched off.
    Check,
    /// Look for updates, or stop that.
    Look(bool),
}

pub struct SelfUpdate<F> {
    pub program: PathBuf,
    pub current: Version,
    /// Downloads an address.
    pub fetch: F,
    /// How long to wait after the start.
    pub first_check: Duration,
    pub check_every: Duration,
    /// How long to wait after GitHub did not answer.
    pub retry: Duration,
}

impl<F: Fn(&str) -> io::Result<Vec<u8>>> SelfUpdate<F> {
    /// Follows the `orders` until their sender is gone. It also looks for updates by itself if `looking` is true.
    pub fn run(self, orders: Receiver<Order>, mut looking: bool, tell: impl Fn(News)) {
        let mut offered = None;
        let mut next_check = Instant::now() + self.first_check;
        loop {
            let order = match looking {
                true => orders.recv_timeout(next_check.saturating_duration_since(Instant::now())),
                false => orders.recv().map_err(|_| RecvTimeoutError::Disconnected),
            };
            match (order, &offered) {
                (Ok(Order::Look(look)), _) if look != looking => {
                    looking = look;
                    next_check = Instant::now();
                    if !looking {
                        offered = None;
                        tell(News::Stopped);
                    }
                }
                (Ok(Order::Install), Some(release)) => {
                    tell(News::Installing);
                    match install(release, &self.program, &self.fetch) {
                        Ok(installed) => return tell(News::Installed(installed)),
                        Err(error) => {
                            clean(&self.program);
                            tell(News::Failed { release: release.clone(), error });
                        }
                    }
                }
                (Ok(Order::Check), None) | (Err(RecvTimeoutError::Timeout), _) => {
                    let asked = order == Ok(Order::Check);
                    let found = self.check();
                    next_check = Instant::now() + if found.is_ok() { self.check_every } else { self.retry };
                    match found {
                        Ok(Some(release)) => {
                            let first_time = self.announce(release.version) && !asked;
                            offered = Some(release.clone());
                            tell(News::Available { release, first_time });
                        }
                        Ok(None) if asked => tell(News::Newest),
                        Err(_) if asked => tell(News::Unreachable),
                        _ => {}
                    }
                }
                (Ok(_), _) => {}
                (Err(RecvTimeoutError::Disconnected), _) => return,
            }
        }
    }

    fn check(&self) -> io::Result<Option<Release>> {
        let list = (self.fetch)(RELEASES)?;
        Ok(newest(&String::from_utf8_lossy(&list), self.current)?)
    }

    /// Returns whether this version is announced for the first time.
    fn announce(&self, version: Version) -> bool {
        let (file, version) = (self.program.with_file_name(ANNOUNCED), version.to_string());
        let first_time = fs::read_to_string(&file).ok().as_ref() != Some(&version);
        if first_time {
            let _ = fs::write(&file, version); // it is only announced again if that fails
        }
        first_time
    }
}

/// An update that is in place but does not run yet.
pub struct Installed {
    program: PathBuf,
    old: PathBuf,
}

impl Installed {
    /// Starts the new version, or the old one again if Windows refuses to start the new one.
    pub fn start(self) -> io::Result<()> {
        let started = Command::new(&self.program).spawn();
        if started.is_err() {
            fs::rename(&self.old, &self.program)?;
            let _ = Command::new(&self.program).spawn();
        }
        started.map(|_| ())
    }
}

/// Puts a release in the place of this program. If that fails, everything stays as it was.
pub fn install(release: &Release, program: &Path, fetch: &dyn Fn(&str) -> io::Result<Vec<u8>>) -> io::Result<Installed> {
    let zip = fetch(&release.zip)?;
    if sha256(&zip) != release.sha256 {
        return Err(io::Error::other("The download is damaged."));
    }

    clean(program);
    let work = program.with_file_name(WORK);
    fs::create_dir(&work)?;
    fs::write(work.join("new.zip"), zip)?;
    unpack(&work)?;

    // Windows lets a running program be moved, but not be replaced.
    let (new, old) = (work.join(release.version.package()), work.join("old.exe"));
    let new_program = new.join("battery-hud.exe");
    fs::rename(program, &old)?;
    if let Err(error) = fs::rename(&new_program, program) {
        fs::rename(&old, program)?;
        return Err(error);
    }

    // Without the tools this is not the folder from the zip, and a README in it belongs to something else.
    let folder = program.with_file_name("");
    if folder.join(r"tools\battery-probe.exe").exists() {
        for file in ["README.md", "LICENSE.txt", "THIRD-PARTY.txt", r"tools\battery-probe.exe", r"tools\airpods-sniffer.exe"] {
            let _ = fs::rename(new.join(file), folder.join(file)); // the app works without these
        }
    }
    Ok(Installed { program: program.into(), old })
}

/// Removes what an update has left behind.
pub fn clean(program: &Path) {
    for _ in 0..50 {
        match fs::remove_dir_all(program.with_file_name(WORK)) {
            // The old version is in there and may still be closing.
            Err(error) if error.kind() != io::ErrorKind::NotFound => std::thread::sleep(Duration::from_millis(100)),
            _ => return,
        }
    }
}

/// Windows comes with a program that can open zips. It gets no paths, because it does not know all letters.
fn unpack(work: &Path) -> io::Result<()> {
    let windows = std::env::var_os("SystemRoot").unwrap_or_else(|| r"C:\Windows".into());
    let mut tar = Command::new(Path::new(&windows).join(r"System32\tar.exe"));
    let result = tar.args(["-xf", "new.zip"]).current_dir(work).creation_flags(NO_WINDOW).status()?;
    if result.success() { Ok(()) } else { Err(io::Error::other("The download could not be unpacked.")) }
}

pub fn sha256(data: &[u8]) -> String {
    let mut hash = [0; 32];
    let status = unsafe { BCryptHash(BCRYPT_SHA256_ALG_HANDLE, None, data, &mut hash) };
    assert!(status.is_ok(), "Windows always has SHA-256");
    hash.iter().map(|byte| format!("{byte:02x}")).collect()
}
