//! Startup order only. Everything else is in the modules.

mod app;
mod data;
mod ffi;
mod hash;
mod insert;
mod kde;
mod log;
mod picker;
mod search;
mod state;
mod text;
mod tiles;

use std::env;
use std::path::{Path, PathBuf};
use std::process::exit;
use std::time::Instant;

use log::{Step, log};

const USAGE: &str = "\
Usage: rusty-emoji [OPTION]

Opens the emoji picker and inserts what you pick into the window that had the focus.

  -v, --verbose  print what happens and how long it takes
  -V, --version  print the version
  -h, --help     print this help";

fn main() {
    let start = Instant::now();
    for argument in env::args_os().skip(1) {
        match argument.to_str() {
            Some("-v" | "--verbose") => log::turn_on(start),
            Some("-V" | "--version") => {
                println!("{}", text::ABOUT_TITLE);
                return;
            }
            Some("-h" | "--help") => {
                println!("{USAGE}");
                return;
            }
            _ => {
                let argument = argument.to_string_lossy();
                eprintln!("rusty-emoji: unknown option {argument}\n\n{USAGE}");
                exit(2);
            }
        }
    }
    if log::is_on() {
        describe_system();
    }
    if let Err(missing) = find_wayland() {
        eprintln!("rusty-emoji: needs a Wayland session, but {missing}");
        exit(1);
    }

    let step = Step::start();
    let home = folder_from("HOME");
    let folder = |variable, default| {
        let base = folder_from(variable).or_else(|| Some(home.as_ref()?.join(default)));
        base.map(|base| base.join("rusty-emoji"))
    };
    let kdeglobals = folder_from("XDG_CONFIG_HOME")
        .or_else(|| Some(home.as_ref()?.join(".config")))
        .map(|folder| folder.join("kdeglobals"));
    let look = kde::Look::load(kdeglobals.as_deref());
    let folders = app::Folders {
        config: folder("XDG_CONFIG_HOME", ".config"),
        state: folder("XDG_STATE_HOME", ".local/state"),
        cache: folder("XDG_CACHE_HOME", ".cache"),
        home,
    };
    let (position, font_folders) = app::start(folders, &look);
    step.done(20, "settings, emoji list and image file");

    let font_settings = state::font_settings();
    log!("starting Qt");
    let code = ffi::run(&ffi::Init {
        font: &look.font,
        font_folders: &font_folders,
        font_settings: &font_settings,
        position: position.as_ref(),
        verbose: log::is_on(),
    });
    log!("window closed");

    // The window is gone now, so the one the user came from has the focus again.
    let picked = app::finish();
    if !picked.text.is_empty()
        && let Err(error) = insert::insert(&picked.text, picked.shortcut)
    {
        eprintln!("rusty-emoji: cannot insert: {error}");
    }
    log!("end, exit code {code}");
    ffi::exit(code);
}

fn describe_system() {
    log!("{}", text::ABOUT_TITLE);
    if let Some(time) = log::time_before_main() {
        log!("loaded by the system in about {} ms", time.as_millis());
    }
    let os = std::fs::read_to_string("/etc/os-release").unwrap_or_default();
    let name = os
        .lines()
        .find_map(|line| line.strip_prefix("PRETTY_NAME="));
    log!("system: {}", name.unwrap_or("unknown").trim_matches('"'));
    for variable in [
        "XDG_CURRENT_DESKTOP",
        "XDG_SESSION_TYPE",
        "WAYLAND_DISPLAY",
        "LANG",
        "LANGUAGE",
    ] {
        let value = env::var_os(variable);
        log!("{variable}={}", value.unwrap_or_default().to_string_lossy());
    }
}

/// Qt would end with a crash report if there is no Wayland.
fn find_wayland() -> Result<(), String> {
    if env::var_os("WAYLAND_SOCKET").is_some() {
        return Ok(());
    }
    let name = env::var_os("WAYLAND_DISPLAY")
        .filter(|name| !name.is_empty())
        .unwrap_or_else(|| "wayland-0".into());
    let folder = env::var_os("XDG_RUNTIME_DIR").unwrap_or_default();
    let socket = Path::new(&folder).join(name);
    if socket.exists() {
        Ok(())
    } else {
        Err(format!("there is no {}", socket.display()))
    }
}

/// Relative paths are not allowed in these variables, so they do not count.
fn folder_from(variable: &str) -> Option<PathBuf> {
    env::var_os(variable)
        .map(PathBuf::from)
        .filter(|path| path.is_absolute())
}
