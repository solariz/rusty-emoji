//! Makes the image file in the background.

use std::fs::{self, File};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, PoisonError};
use std::thread::{self, JoinHandle};
use std::time::Duration;
use std::{io, process};

use fast_image_resize::Resizer;

use super::SharedFont;
use super::file::Writer;
use super::font::Font;
use crate::data;
use crate::hash::hash;
use crate::log::{self, Step, log, warning};

/// More threads than this hardly help, and the desktop needs some too.
const MAX_THREADS: usize = 8;
/// A temporary file older than this belongs to a picker that was killed.
const LEFTOVER_AGE: Duration = Duration::from_secs(60);

#[derive(Default)]
struct Flags {
    cancelled: AtomicBool,
    finished: AtomicBool,
}

pub struct Job {
    flags: Arc<Flags>,
    thread: JoinHandle<()>,
}

impl Job {
    /// Calls `done` at the end, also after a failure.
    pub fn start(
        font: SharedFont,
        px: u32,
        list_hash: u64,
        path: PathBuf,
        done: fn(),
    ) -> Option<Self> {
        let flags = Arc::new(Flags::default());
        let thread_flags = Arc::clone(&flags);
        let run = move || {
            let step = Step::start();
            if let Some(font) = &**font {
                let cancelled = &thread_flags.cancelled;
                // Without the file, the next start makes its images again. That is no reason to
                // bother anyone.
                match replace(&path, |file| render(file, font, px, list_hash, cancelled)) {
                    Ok(true) => log!("wrote {}", log::short(&path)),
                    Ok(false) => log!("the window closed before the image file was complete"),
                    Err(error) => warning!("cannot write {}: {error}", log::short(&path)),
                }
            }
            step.done(5000, "image file, in the background");
            // The thread itself may live a moment longer than `done`.
            thread_flags.finished.store(true, Ordering::Release);
            done();
        };
        let thread = thread::Builder::new().spawn(run).ok()?;
        Some(Self { flags, thread })
    }

    pub fn is_finished(&self) -> bool {
        self.flags.finished.load(Ordering::Acquire)
    }

    pub fn stop(self) {
        self.flags.cancelled.store(true, Ordering::Relaxed);
        let _ = self.thread.join();
    }
}

/// Renders all images into the file. Returns whether it is complete, and not cancelled.
fn render(
    file: File,
    font: &Font,
    px: u32,
    list_hash: u64,
    cancelled: &AtomicBool,
) -> io::Result<bool> {
    let texts = data::all_texts(&data::load());
    let writer = Writer::new(file, font.id(), px, list_hash, texts.len())?;
    let writer = Mutex::new(writer);
    let next = AtomicUsize::new(0);
    // Each image is written at once. Keeping them until the end would take tens of MB.
    let work = || -> io::Result<()> {
        let mut resizer = Resizer::new();
        while !cancelled.load(Ordering::Relaxed) {
            let Some(text) = texts.get(next.fetch_add(1, Ordering::Relaxed)) else {
                break;
            };
            let image = font.render(text, px, &mut resizer);
            let packed = image.map_or_else(Vec::new, |image| lz4_flex::block::compress(&image));
            let mut writer = writer.lock().unwrap_or_else(PoisonError::into_inner);
            if let Err(error) = writer.add(hash(text.as_bytes()), &packed) {
                // The others need not go on.
                next.store(texts.len(), Ordering::Relaxed);
                return Err(error);
            }
        }
        Ok(())
    };

    let threads = thread::available_parallelism().map_or(1, usize::from);
    let threads = threads.saturating_sub(1).clamp(1, MAX_THREADS);
    thread::scope(|scope| {
        let others: Vec<_> = (1..threads)
            .filter_map(|_| thread::Builder::new().spawn_scoped(scope, work).ok())
            .collect();
        let own = work();
        // If one has crashed, its image is missing, which the end notices.
        let others = others.into_iter().filter_map(|other| other.join().ok());
        others.fold(own, Result::and)
    })?;
    if cancelled.load(Ordering::Relaxed) {
        return Ok(false);
    }
    let writer = writer.into_inner().unwrap_or_else(PoisonError::into_inner);
    writer.finish()?;
    Ok(true)
}

/// Writes to a temporary file, which takes the place of the real one if `write` returns true.
fn replace(path: &Path, write: impl FnOnce(File) -> io::Result<bool>) -> io::Result<bool> {
    let folder = path.parent().ok_or(io::ErrorKind::InvalidInput)?;
    fs::create_dir_all(folder)?;
    remove_leftovers(folder);
    let mut temporary = path.as_os_str().to_owned();
    temporary.push(format!(".tmp.{}", process::id()));
    let result = File::create(&temporary)
        .and_then(write)
        .and_then(|complete| {
            if complete {
                fs::rename(&temporary, path)?;
            }
            Ok(complete)
        });
    if !matches!(result, Ok(true)) {
        let _ = fs::remove_file(&temporary);
    }
    result
}

fn remove_leftovers(folder: &Path) {
    let Ok(entries) = fs::read_dir(folder) else {
        return;
    };
    for entry in entries.flatten() {
        let is_ours = entry
            .file_name()
            .to_str()
            .is_some_and(|name| name.starts_with("tiles-") && name.contains(".tmp."));
        let is_old = entry
            .metadata()
            .and_then(|metadata| metadata.modified())
            .is_ok_and(|modified| modified.elapsed().is_ok_and(|age| age > LEFTOVER_AGE));
        if is_ours && is_old {
            let _ = fs::remove_file(entry.path());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tiles::tests::TempDir;
    use std::time::SystemTime;

    #[test]
    fn only_old_temporary_files_are_removed() {
        let folder = TempDir::new("leftovers");
        let old = SystemTime::now() - 2 * LEFTOVER_AGE;
        for (name, modified) in [
            ("tiles-32.bin.tmp.1", old),
            ("tiles-32.bin.tmp.2", SystemTime::now()),
            ("tiles-64.bin", old),
            ("other.tmp.1", old),
        ] {
            let file = fs::File::create(folder.0.join(name)).unwrap();
            file.set_modified(modified).unwrap();
        }
        let path = folder.0.join("tiles-32.bin");
        assert!(replace(&path, |_| Ok(true)).unwrap());
        // Neither of these may leave anything behind, or touch what is there.
        assert!(!replace(&folder.0.join("tiles-64.bin"), |_| Ok(false)).unwrap());
        assert!(replace(&path, |_| Err(io::ErrorKind::StorageFull.into())).is_err());
        let mut names: Vec<_> = fs::read_dir(&folder.0)
            .unwrap()
            .map(|entry| entry.unwrap().file_name().into_string().unwrap())
            .collect();
        names.sort();
        assert_eq!(
            names,
            [
                "other.tmp.1",
                "tiles-32.bin",
                "tiles-32.bin.tmp.2",
                "tiles-64.bin"
            ]
        );
    }
}
