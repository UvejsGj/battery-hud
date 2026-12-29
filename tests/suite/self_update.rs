use battery_hud::self_update::{Order, self, Installed, News, Release, SelfUpdate, Version, install, newest, page, sha256, whats_new};
use serde_json::{Value, json};
use std::cell::RefCell;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::mpsc::{Sender, channel};
use std::time::Duration;

fn version(text: &str) -> Version {
    Version::parse(text).unwrap()
}

fn release(version: &str) -> Value {
    let name = format!("battery-hud-{version}-windows-x64.zip");
    let url = format!("https://github.com/UvejsGj/battery-hud/releases/download/v{version}/{name}");
    json!({
        "tag_name": format!("v{version}"),
        "assets": [{ "name": name, "browser_download_url": url, "digest": format!("sha256:{}", "ab".repeat(32)) }],
    })
}

fn found(releases: Value, current: &str) -> Option<String> {
    newest(&releases.to_string(), version(current)).unwrap().map(|release| release.version.to_string())
}

#[test]
fn versions_are_in_the_right_order() {
    let order = ["0.1.0-beta.2", "0.1.0-beta.10", "0.1.0", "0.1.1-beta.1", "0.1.1", "0.2.0", "0.10.0", "1.0.0"];
    for pair in order.windows(2) {
        assert!(version(pair[0]) < version(pair[1]), "{pair:?}");
    }
    assert_eq!(version("v0.1.0-beta.6").to_string(), "0.1.0-beta.6");
}

#[test]
fn other_tags_are_not_versions() {
    for text in ["", "nightly", "0.1", "0.1.0.0", "0.1.0-rc.1", "0.1.0-beta", "0.1.0-beta.x", "0.1.-1"] {
        assert_eq!(Version::parse(text), None, "{text:?}");
    }
}

/// Without this, no copy that is already out there would ever offer an update.
#[test]
fn this_program_has_a_version_that_can_be_compared() {
    assert!(Version::parse(env!("CARGO_PKG_VERSION")).is_some());
}

#[test]
fn only_a_newer_version_is_offered() {
    let list = || json!([release("0.1.0-beta.6"), release("0.1.0-beta.7"), release("0.1.0-beta.5")]);
    assert_eq!(found(list(), "0.1.0-beta.6").as_deref(), Some("0.1.0-beta.7"));
    assert_eq!(found(list(), "0.1.0-beta.7"), None);
    assert_eq!(found(list(), "0.1.0-beta.8"), None);
}

#[test]
fn betas_are_only_offered_to_people_who_have_a_beta() {
    let list = || json!([release("0.2.0-beta.1"), release("0.1.0")]);
    assert_eq!(found(list(), "0.1.0-beta.6").as_deref(), Some("0.2.0-beta.1"));
    assert_eq!(found(list(), "0.1.0"), None);
    assert_eq!(found(json!([release("0.1.0")]), "0.1.0-beta.6").as_deref(), Some("0.1.0"));
}

/// A release without its zip, or with one that cannot be checked, must not hide the one before it.
#[test]
fn releases_that_cannot_be_installed_are_left_out() {
    let changed = |change: &dyn Fn(&mut Value)| {
        let mut broken = release("0.1.0-beta.8");
        change(&mut broken);
        found(json!([broken, { "tag_name": "nightly", "assets": [] }, release("0.1.0-beta.7")]), "0.1.0-beta.6")
    };
    let asset = |key: &'static str, value: Value| changed(&move |r| r["assets"][0][key] = value.clone());
    let seven = Some("0.1.0-beta.7".to_string());

    assert_eq!(changed(&|_| {}).as_deref(), Some("0.1.0-beta.8"));
    assert_eq!(changed(&|r| r["assets"] = json!([])), seven);
    assert_eq!(asset("name", json!("source.zip")), seven);
    assert_eq!(asset("digest", Value::Null), seven);
    assert_eq!(asset("digest", json!("md5:abcd")), seven);
    assert_eq!(asset("browser_download_url", json!("https://example.com/battery-hud.zip")), seven);
    assert_eq!(asset("browser_download_url", json!("http://github.com/UvejsGj/battery-hud/releases/download/x")), seven);
}

#[test]
fn an_answer_that_is_not_a_list_of_releases_is_an_error() {
    assert!(newest(r#"{ "message": "API rate limit exceeded" }"#, version("0.1.0")).is_err());
}

/// How the texts of the releases look on GitHub.
const TEXT: &str = "Shows the battery of your mouse.\r
\r
## New in 1.1.0\r
\r
- **Check for updates:** with a button, see `Settings`.\r
- The [README](https://github.com/UvejsGj/battery-hud#readme) has [two](a) links.\r
\r
### Small things\r
Nothing else changed.\r
\r
## Install\r
\r
- Open it.\r
";

#[test]
fn the_text_of_a_release_says_what_is_new() {
    assert_eq!(whats_new(TEXT), [
        "Check for updates: with a button, see Settings.",
        "The README has two links.",
        "Nothing else changed.",
    ]);
}

#[test]
fn a_text_without_news_has_none() {
    for text in ["", "It works.", "## Install\n- Open it.", "## New in 1.1.0", "## New in 1.1.0\n## Install\n- Open it."] {
        assert_eq!(whats_new(text), [""; 0], "{text:?}");
    }
    assert_eq!(whats_new("## New\n- a ](b [c](d [e]f)"), ["a ](b c"], "broken links do no harm");
}

#[test]
fn an_update_brings_its_news() {
    let news = |body: Option<Value>| {
        let mut release = release("1.1.0");
        if let Some(body) = body {
            release["body"] = body;
        }
        newest(&json!([release]).to_string(), version("1.0.0")).unwrap().unwrap().news
    };
    assert_eq!(news(Some(json!(TEXT))).len(), 3);
    assert_eq!(news(Some(Value::Null)), [""; 0]);
    assert_eq!(news(None), [""; 0]);
}

#[test]
fn every_version_has_a_page() {
    assert_eq!(page("1.1.0"), "https://github.com/UvejsGj/battery-hud/releases/tag/v1.1.0");
}

#[test]
fn checksum_is_a_real_sha256() {
    assert_eq!(sha256(b"abc"), "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad");
}

const SEVEN: &str = "battery-hud-0.1.0-beta.7-windows-x64";

/// A folder with version 6 of the app and a zip with version 7. It is removed at the end of the test.
struct Pc {
    folder: PathBuf,
    program: PathBuf,
    zip: Vec<u8>,
}

impl Pc {
    fn new(test: &str) -> Self {
        // Letters of several languages, because people have such names and their folders too.
        let folder = std::env::temp_dir().join(format!("battery-hud ünï 電池 {test} {}", std::process::id()));
        let _ = fs::remove_dir_all(&folder);
        let app = folder.join("app");
        for (place, text) in [(&app, "6"), (&folder.join(SEVEN), "7")] {
            fs::create_dir_all(place.join("tools")).unwrap();
            for file in ["battery-hud.exe", "README.md", "appsettings.json", r"tools\battery-probe.exe"] {
                fs::write(place.join(file), text).unwrap();
            }
        }
        Self { program: app.join("battery-hud.exe"), zip: pack(&folder), folder }
    }

    fn install(&self) -> io::Result<Installed> {
        self.install_checked(&sha256(&self.zip))
    }

    fn install_checked(&self, sha256: &str) -> io::Result<Installed> {
        let release = Release { version: version("0.1.0-beta.7"), zip: "the zip".into(), sha256: sha256.into(), news: Vec::new() };
        install(&release, &self.program, &|url| {
            assert_eq!(url, "the zip");
            Ok(self.zip.clone())
        })
    }

    fn read(&self, file: &str) -> String {
        fs::read_to_string(self.folder.join("app").join(file)).unwrap_or_else(|e| format!("{:?}", e.kind()))
    }

    fn files(&self) -> Vec<String> {
        let files = fs::read_dir(self.folder.join("app")).unwrap();
        let mut names: Vec<String> = files.map(|f| f.unwrap().file_name().into_string().unwrap()).collect();
        names.sort();
        names
    }
}

impl Drop for Pc {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.folder);
    }
}

fn pack(folder: &Path) -> Vec<u8> {
    let mut tar = Command::new(r"C:\Windows\System32\tar.exe");
    assert!(tar.current_dir(folder).args(["-a", "-cf", "new.zip", SEVEN]).status().unwrap().success());
    fs::read(folder.join("new.zip")).unwrap()
}

#[test]
fn update_replaces_the_program_and_keeps_the_settings() {
    let pc = Pc::new("replaces");
    pc.install().unwrap();
    assert_eq!(pc.read("battery-hud.exe"), "7");
    assert_eq!(pc.read("README.md"), "7");
    assert_eq!(pc.read(r"tools\battery-probe.exe"), "7");
    assert_eq!(pc.read("appsettings.json"), "6");
}

/// The path must stay the same, because Start with Windows points to it.
#[test]
fn a_renamed_program_keeps_its_name() {
    let mut pc = Pc::new("renamed");
    let renamed = pc.program.with_file_name("hud.exe");
    fs::rename(&pc.program, &renamed).unwrap();
    pc.program = renamed;
    pc.install().unwrap();
    assert_eq!(pc.read("hud.exe"), "7");
    assert_eq!(pc.read("battery-hud.exe"), "NotFound");
}

/// Someone who only copied the program to their desktop has other things there.
#[test]
fn only_the_program_is_replaced_when_the_folder_is_not_its_own() {
    let pc = Pc::new("shared");
    fs::remove_dir_all(pc.folder.join(r"app\tools")).unwrap();
    pc.install().unwrap();
    self_update::clean(&pc.program);
    assert_eq!(pc.read("battery-hud.exe"), "7");
    assert_eq!(pc.read("README.md"), "6");
    assert_eq!(pc.files(), ["README.md", "appsettings.json", "battery-hud.exe"]);
}

#[test]
fn a_damaged_download_changes_nothing() {
    let pc = Pc::new("damaged");
    assert!(pc.install_checked(&sha256(b"what it should be")).is_err());
    assert_eq!(pc.read("battery-hud.exe"), "6");
    assert_eq!(pc.read("README.md"), "6");
}

#[test]
fn a_zip_without_the_program_changes_nothing() {
    let mut pc = Pc::new("empty");
    fs::remove_file(pc.folder.join(SEVEN).join("battery-hud.exe")).unwrap();
    pc.zip = pack(&pc.folder);
    assert!(pc.install().is_err());
    assert_eq!(pc.read("battery-hud.exe"), "6");
    assert_eq!(pc.read("README.md"), "6");
}

#[test]
fn nothing_is_left_behind_after_an_update() {
    let pc = Pc::new("clean");
    let before = pc.files();
    pc.install().unwrap();
    self_update::clean(&pc.program);
    assert_eq!(pc.files(), before);
}

/// For example when a virus scanner blocks the new program. The files here are no programs, so neither starts.
#[test]
fn the_old_program_comes_back_when_the_new_one_does_not_start() {
    let pc = Pc::new("blocked");
    assert!(pc.install().unwrap().start().is_err());
    assert_eq!(pc.read("battery-hud.exe"), "6");
}

const NEVER: Duration = Duration::from_secs(3600);

/// Runs the updates of `pc` until `news` returns false. `answers` are those of GitHub, one for each question.
fn run(pc: &Pc, answers: Vec<io::Result<String>>, retry: Duration, news: impl Fn(&News, &Sender<Order>) -> bool) {
    run_with(pc, answers, retry, true, &[], news);
}

/// `orders` are there from the beginning. Returns the names of all news, also of those after the app was closed.
fn run_with(
    pc: &Pc,
    answers: Vec<io::Result<String>>,
    retry: Duration,
    looking: bool,
    orders: &[Order],
    news: impl Fn(&News, &Sender<Order>) -> bool,
) -> Vec<&'static str> {
    let log = RefCell::new(Vec::new());
    let (click, clicks) = channel();
    orders.iter().for_each(|order| click.send(*order).unwrap());
    let click = RefCell::new(Some(click));
    let answers = RefCell::new(answers.into_iter());
    let fetch = |url: &str| match url.ends_with(".zip") {
        true => Ok(pc.zip.clone()),
        false => answers.borrow_mut().next().expect("asked too often").map(String::into_bytes),
    };
    let current = version("0.1.0-beta.6");
    let program = pc.program.clone();
    let updates = SelfUpdate { program, current, fetch, first_check: Duration::ZERO, check_every: NEVER, retry };
    updates.run(clicks, looking, |item| {
        log.borrow_mut().push(name(&item));
        let mut click = click.borrow_mut();
        if !click.as_ref().is_some_and(|click| news(&item, click)) {
            *click = None; // the app is closed
        }
    });
    log.into_inner()
}

fn name(news: &News) -> &'static str {
    match news {
        News::Available { .. } => "available",
        News::Installing => "installing",
        News::Failed { .. } => "failed",
        News::Installed(_) => "installed",
        News::Stopped => "stopped",
        News::Newest => "newest",
        News::Unreachable => "unreachable",
    }
}

/// Asks GitHub only once by itself, `first_check` after the start.
fn updates<F>(pc: &Pc, fetch: F, first_check: Duration) -> SelfUpdate<F> {
    let current = version("0.1.0-beta.6");
    SelfUpdate { program: pc.program.clone(), current, fetch, first_check, check_every: NEVER, retry: NEVER }
}

fn list(version: &str) -> io::Result<String> {
    Ok(json!([release(version)]).to_string())
}

#[test]
fn an_update_is_announced_only_once() {
    let pc = Pc::new("announced");
    let offered = |version: &str| {
        let seen = RefCell::new(None);
        run(&pc, vec![list(version)], NEVER, |news, _| {
            let News::Available { release, first_time } = news else { panic!("not offered") };
            *seen.borrow_mut() = Some((release.version.to_string(), *first_time));
            false
        });
        seen.into_inner().unwrap()
    };
    assert_eq!(offered("0.1.0-beta.7"), ("0.1.0-beta.7".into(), true));
    assert_eq!(offered("0.1.0-beta.7"), ("0.1.0-beta.7".into(), false)); // after a restart
    assert_eq!(offered("0.1.0-beta.8"), ("0.1.0-beta.8".into(), true));
}

/// The app often starts before the internet connection is there.
#[test]
fn asks_again_soon_when_github_did_not_answer() {
    let pc = Pc::new("offline");
    let answers = vec![Err(io::ErrorKind::TimedOut.into()), Ok("oops".into()), list("0.1.0-beta.7")];
    let offered = RefCell::new(0);
    run(&pc, answers, Duration::from_millis(1), |news, _| {
        assert!(matches!(news, News::Available { .. }));
        *offered.borrow_mut() += 1;
        false
    });
    assert_eq!(offered.into_inner(), 1);
}

/// Clicks whenever that is possible and returns what happened.
fn click_until(pc: &Pc, answer: io::Result<String>, enough: usize) -> Vec<&'static str> {
    let count = RefCell::new(0);
    run_with(pc, vec![answer], NEVER, true, &[], |news, click| {
        *count.borrow_mut() += 1;
        let go_on = *count.borrow() < enough;
        if go_on && matches!(news, News::Available { .. } | News::Failed { .. }) {
            click.send(Order::Install).unwrap();
        }
        go_on
    })
}

#[test]
fn a_click_installs_the_update() {
    let pc = Pc::new("click");
    let answer = list("0.1.0-beta.7").map(|list| list.replace(&"ab".repeat(32), &sha256(&pc.zip)));
    assert_eq!(click_until(&pc, answer, 9), ["available", "installing", "installed"]);
    assert_eq!(pc.read("battery-hud.exe"), "7");
}

#[test]
fn nothing_is_installed_without_a_click() {
    let pc = Pc::new("unasked");
    let answer = list("0.1.0-beta.7").map(|list| list.replace(&"ab".repeat(32), &sha256(&pc.zip)));
    run(&pc, vec![answer], NEVER, |_, _| false);
    assert_eq!(pc.read("battery-hud.exe"), "6");
}

/// The checksum in the list is not the one of the zip here.
#[test]
fn a_failed_update_is_reported_and_can_be_tried_again() {
    let pc = Pc::new("retry");
    let log = click_until(&pc, list("0.1.0-beta.7"), 5);
    assert_eq!(log, ["available", "installing", "failed", "installing", "failed"]);
    assert_eq!(pc.read("battery-hud.exe"), "6");
}

#[test]
fn a_failed_update_leaves_no_files_behind() {
    let mut pc = Pc::new("leftover");
    fs::remove_file(pc.folder.join(SEVEN).join("battery-hud.exe")).unwrap();
    pc.zip = pack(&pc.folder);
    let answer = list("0.1.0-beta.7").map(|list| list.replace(&"ab".repeat(32), &sha256(&pc.zip)));
    assert_eq!(click_until(&pc, answer, 3), ["available", "installing", "failed"]);
    assert!(!pc.files().contains(&"battery-hud-update".into()), "{:?}", pc.files());
}

#[test]
fn looking_for_updates_can_be_switched_on_and_off_while_running() {
    let pc = Pc::new("switch");
    let told = run_with(&pc, vec![list("0.1.0-beta.7")], NEVER, false, &[Order::Look(true)], |_, orders| {
        orders.send(Order::Look(false)).unwrap();
        false
    });
    assert_eq!(told, ["available", "stopped"]);
}

#[test]
fn github_is_not_asked_when_looking_for_updates_is_off() {
    let pc = Pc::new("off");
    let fetch = |_: &str| -> io::Result<Vec<u8>> { panic!("asked although it is off") };
    let updates = updates(&pc, fetch, Duration::ZERO);
    let (orders, inbox) = channel();
    orders.send(Order::Install).unwrap();
    let running = std::thread::spawn(move || updates.run(inbox, false, |_| panic!("nothing can happen")));
    std::thread::sleep(Duration::from_millis(100)); // it would ask at once
    drop(orders);
    running.join().unwrap();
}

/// The app gives this order after every choice in the menu.
#[test]
fn github_is_asked_only_once_when_looking_for_updates_stays_on() {
    let pc = Pc::new("on");
    let asked = Arc::new(AtomicUsize::new(0));
    let fetch = {
        let asked = asked.clone();
        move |_: &str| {
            asked.fetch_add(1, Ordering::Relaxed);
            Ok(b"[]".to_vec())
        }
    };
    let updates = updates(&pc, fetch, Duration::ZERO);
    let (orders, inbox) = channel();
    let running = std::thread::spawn(move || updates.run(inbox, true, |_| panic!("there is no update")));
    for _ in 0..3 {
        std::thread::sleep(Duration::from_millis(50));
        orders.send(Order::Look(true)).unwrap();
    }
    std::thread::sleep(Duration::from_millis(50));
    drop(orders);
    running.join().unwrap();
    assert_eq!(asked.load(Ordering::Relaxed), 1);
}

#[test]
fn an_update_that_is_no_longer_offered_is_not_installed() {
    let pc = Pc::new("withdrawn");
    let told = run_with(&pc, vec![list("0.1.0-beta.7")], NEVER, true, &[], |_, orders| {
        orders.send(Order::Look(false)).unwrap();
        orders.send(Order::Install).unwrap();
        false
    });
    assert_eq!(told, ["available", "stopped"]);
}

/// What someone hears who clicks Check for updates while the app does not look by itself.
fn check(pc: &Pc, answer: io::Result<String>) -> Vec<&'static str> {
    run_with(pc, vec![answer], NEVER, false, &[Order::Check], |_, _| false)
}

#[test]
fn a_check_always_has_an_answer() {
    let pc = Pc::new("check");
    assert_eq!(check(&pc, list("0.1.0-beta.7")), ["available"]);
    assert_eq!(check(&pc, list("0.1.0-beta.6")), ["newest"]);
    assert_eq!(check(&pc, Err(io::ErrorKind::TimedOut.into())), ["unreachable"]);
    assert_eq!(check(&pc, Ok("oops".into())), ["unreachable"]);
}

#[test]
fn an_update_found_by_a_check_can_be_installed() {
    let pc = Pc::new("check and install");
    let answer = list("0.1.0-beta.7").map(|list| list.replace(&"ab".repeat(32), &sha256(&pc.zip)));
    let told = run_with(&pc, vec![answer], NEVER, false, &[Order::Check], |news, orders| {
        orders.send(Order::Install).unwrap();
        !matches!(news, News::Installed(_))
    });
    assert_eq!(told, ["available", "installing", "installed"]);
    assert_eq!(pc.read("battery-hud.exe"), "7");
}

/// Who asked sees the answer in the panel, and needs no notification about it, now or later.
#[test]
fn an_update_found_by_a_check_is_not_announced() {
    let pc = Pc::new("check quietly");
    for (looking, orders) in [(false, &[Order::Check][..]), (true, &[])] {
        run_with(&pc, vec![list("0.1.0-beta.7")], NEVER, looking, orders, |news, _| {
            assert!(matches!(news, News::Available { first_time: false, .. }), "looking: {looking}");
            false
        });
    }
}

/// The computer is busy at first, so the app waits before it asks by itself. A click does not wait for that.
#[test]
fn a_check_comes_before_the_first_look() {
    let pc = Pc::new("early");
    let asked = |first_check, order: Option<Order>| {
        let asked = Arc::new(AtomicUsize::new(0));
        let count = asked.clone();
        let fetch = move |_: &str| {
            count.fetch_add(1, Ordering::Relaxed);
            Ok(b"[]".to_vec())
        };
        let updates = updates(&pc, fetch, first_check);
        let (orders, inbox) = channel();
        if let Some(order) = order {
            orders.send(order).unwrap();
        }
        let running = std::thread::spawn(move || updates.run(inbox, true, |_| {}));
        std::thread::sleep(Duration::from_millis(100));
        drop(orders);
        running.join().unwrap();
        asked.load(Ordering::Relaxed)
    };
    assert_eq!(asked(NEVER, None), 0);
    assert_eq!(asked(NEVER, Some(Order::Check)), 1);
    assert_eq!(asked(Duration::from_millis(20), None), 1);
}

/// It is on the screen already when the click arrives.
#[test]
fn github_is_not_asked_again_about_an_update_that_is_offered() {
    let pc = Pc::new("twice");
    let told = run_with(&pc, vec![list("0.1.0-beta.7")], NEVER, true, &[], |_, orders| {
        orders.send(Order::Check).unwrap();
        false
    });
    assert_eq!(told, ["available"]);
}
