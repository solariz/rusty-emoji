//! What `--verbose` prints: each step with the time since the start of the program.

use std::fmt::{Arguments, Display};
use std::fs;
use std::path::Path;
use std::sync::OnceLock;
use std::time::{Duration, Instant};

/// Only set with `--verbose`.
static START: OnceLock<Instant> = OnceLock::new();

/// Prints a line, only with `--verbose`. Costs nothing otherwise, not even the formatting.
macro_rules! log {
    ($($text:tt)*) => {
        if $crate::log::is_on() {
            $crate::log::print("", format_args!($($text)*));
        }
    };
}

/// The same for things that are not as they should be.
macro_rules! warning {
    ($($text:tt)*) => {
        if $crate::log::is_on() {
            $crate::log::print("WARNING: ", format_args!($($text)*));
        }
    };
}

pub(crate) use {log, warning};

pub fn turn_on(start: Instant) {
    let _ = START.set(start);
}

pub fn is_on() -> bool {
    START.get().is_some()
}

pub fn print(kind: &str, text: Arguments) {
    let time = START.get().map_or(Duration::ZERO, Instant::elapsed);
    eprintln!("[{:9.2} ms] {kind}{text}", ms(time));
}

fn ms(time: Duration) -> f64 {
    time.as_secs_f64() * 1000.0
}

/// Measures one step.
pub struct Step(Instant);

impl Step {
    pub fn start() -> Self {
        Self(Instant::now())
    }

    /// Prints how long it took, with a warning if that is more than `limit` milliseconds.
    pub fn done(&self, limit: u32, what: impl Display) {
        let time = self.0.elapsed();
        if time > Duration::from_millis(limit.into()) {
            warning!(
                "{what}: {:.2} ms, SLOW, expected at most {limit} ms",
                ms(time)
            );
        } else {
            log!("{what}: {:.2} ms", ms(time));
        }
    }
}

/// How long the system needed to load us, which no clock of our own can see. In steps of 10 ms.
pub fn time_before_main() -> Option<Duration> {
    // The name in the second field may contain spaces, so we count from its end.
    let stat = fs::read_to_string("/proc/self/stat").ok()?;
    let started: f64 = stat
        .rsplit_once(')')?
        .1
        .split_whitespace()
        .nth(19)?
        .parse()
        .ok()?;
    let uptime = fs::read_to_string("/proc/uptime").ok()?;
    let now: f64 = uptime.split_whitespace().next()?.parse().ok()?;
    // Linux always counts 100 of these per second here.
    Duration::try_from_secs_f64(now - started / 100.0).ok()
}

/// With `~` for the home folder, so that a log can be shared.
pub fn short(path: &Path) -> String {
    let home = std::env::var_os("HOME").unwrap_or_default();
    match path.strip_prefix(&home) {
        Ok(rest) if !home.is_empty() => format!("~/{}", rest.display()),
        _ => path.display().to_string(),
    }
}
