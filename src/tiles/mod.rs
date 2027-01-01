//! Ready-made emoji images in the size of the screen.

mod file;
mod font;
mod job;

use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::{Arc, LazyLock};
use std::{fs, thread};

use fast_image_resize::Resizer;

use crate::hash::hash;
use crate::log::{self, Step, log, warning};
use file::{Lookup, TileFile};
use font::Font;
use job::Job;

/// The size of an emoji in the grid, before the screen's scale.
const LOGICAL_SIZE: f64 = 32.0;
/// How many unpacked images we keep, and how many bytes they may take. What is visible always stays.
const CACHE_LIMIT: usize = 512;
const CACHE_BYTES: usize = 8 << 20;
/// Below this number of images, starting threads takes longer than it saves.
const MIN_PER_THREAD: usize = 8;

type SharedFont = Arc<LazyLock<Option<Font>, Box<dyn FnOnce() -> Option<Font> + Send>>>;

pub struct Tiles {
    /// Nothing if there is no place for it. Then images are made on the spot every time.
    folder: Option<PathBuf>,
    list_hash: u64,
    /// Searched at the first use, because it is not needed when there is an image file.
    font: SharedFont,
    font_missing: bool,
    px: u32,
    file: Option<TileFile>,
    cache: Cache,
    job: Option<Job>,
    /// One try per size is enough, for example when the disk is full.
    job_tried: bool,
}

impl Tiles {
    pub fn new(folder: Option<PathBuf>, home: Option<PathBuf>, list_hash: u64) -> Self {
        // The screen's scale is not known yet, so this is a guess. If it is wrong, nothing is lost.
        let file = folder
            .as_deref()
            .and_then(newest_file)
            .and_then(|path| TileFile::open(&path, list_hash))
            .filter(TileFile::is_current);
        let find = move || {
            let step = Step::start();
            let font = Font::find(home.as_deref());
            let path = font.as_ref().map(|font| log::short(&font.id().path));
            step.done(100, format_args!("looked for the emoji font: {path:?}"));
            font
        };
        let tiles = Self {
            folder,
            list_hash,
            font: Arc::new(LazyLock::new(Box::new(find))),
            font_missing: false,
            px: 0,
            file,
            cache: Cache::default(),
            job: None,
            job_tried: false,
        };
        match &tiles.file {
            Some(file) => {
                log!("image file for {} pixels", file.px());
                file.read_ahead();
            }
            None => {
                log!("no image file that fits, so this start makes its images");
                tiles.prepare_font();
            }
        }
        tiles
    }

    /// Looks for the font while the window is being created.
    fn prepare_font(&self) {
        let font = Arc::clone(&self.font);
        // Without the thread, the font is searched when it is needed.
        let _ = thread::Builder::new().spawn(move || {
            LazyLock::force(&font);
        });
    }

    /// Makes the images of these emojis available for [`Self::get`]. Returns their size in pixels.
    pub fn prepare<'a>(&mut self, scale: f64, texts: impl Iterator<Item = &'a str>) -> u32 {
        let px = (LOGICAL_SIZE * scale).round().clamp(16.0, 256.0) as u32;
        if px != self.px {
            self.change_size(px);
        }

        let texts: Vec<_> = texts.map(|text| (hash(text.as_bytes()), text)).collect();
        let mut missing = Vec::new();
        let mut is_damaged = false;
        for (key, text) in self.cache.make_room(texts, cache_limit(px)) {
            match self.file.as_ref().map(|file| file.get(key)) {
                Some(Lookup::Found(image)) => self.cache.insert(key, Some(image)),
                // The file has all emojis of our list, so the font would not know it either.
                Some(Lookup::Lacking | Lookup::Unknown) => self.cache.insert(key, None),
                Some(Lookup::Damaged) => {
                    is_damaged = true;
                    missing.push((key, text));
                }
                None => missing.push((key, text)),
            }
        }
        if is_damaged {
            warning!("the image file is damaged, so it is made again");
            self.file = None;
            self.job_tried = false;
        }
        if !missing.is_empty() {
            let step = Step::start();
            match &**self.font {
                Some(font) => {
                    for (key, image) in render_all(font, px, &missing) {
                        self.cache.insert(key, image);
                    }
                }
                None => self.font_missing = true,
            }
            step.done(30, format_args!("made {} images", missing.len()));
        }
        px
    }

    /// Only known after an image was needed that is in no file.
    pub fn is_font_missing(&self) -> bool {
        self.font_missing
    }

    /// Nothing if there is no image, or if it was not prepared. Show the emoji as text then.
    pub fn get(&self, text: &str) -> Option<&[u8]> {
        let cached = self.cache.images.get(&hash(text.as_bytes()))?;
        cached.image.as_deref()
    }

    fn change_size(&mut self, px: u32) {
        log!("images need {px} pixels");
        self.px = px;
        self.cache = Cache::default();
        self.stop();
        self.job_tried = false;
        if self.file.as_ref().is_none_or(|file| file.px() != px) {
            self.open_file();
        }
    }

    fn open_file(&mut self) {
        self.file = self
            .path()
            .and_then(|path| TileFile::open(&path, self.list_hash))
            .filter(|file| file.px() == self.px && file.is_current());
    }

    fn path(&self) -> Option<PathBuf> {
        let folder = self.folder.as_ref()?;
        Some(folder.join(format!("tiles-{}.bin", self.px)))
    }

    /// Makes the image file in the background if there is none. Calls `done` from another thread.
    pub fn complete_file(&mut self, done: fn()) {
        if self.px == 0 || self.file.is_some() || self.job_tried {
            return;
        }
        self.job_tried = true;
        if let Some(path) = self.path() {
            let font = Arc::clone(&self.font);
            self.job = Job::start(font, self.px, self.list_hash, path, done);
        }
    }

    /// Call it after the background work is done.
    pub fn file_completed(&mut self) {
        if self.job.as_ref().is_some_and(Job::is_finished) {
            self.stop();
            self.open_file();
            if self.file.is_none() {
                warning!("the new image file cannot be used");
            }
        }
    }

    /// Ends the background work and waits for it, which takes about as long as one image.
    pub fn stop(&mut self) {
        if let Some(job) = self.job.take() {
            job.stop();
        }
    }
}

fn cache_limit(px: u32) -> usize {
    CACHE_LIMIT.min(CACHE_BYTES / (px as usize * px as usize * 4))
}

#[derive(Default)]
struct Cache {
    images: HashMap<u64, Cached>,
    /// Counts the calls of [`Cache::make_room`].
    now: u64,
}

struct Cached {
    /// Nothing if the font does not have the emoji
    image: Option<Box<[u8]>>,
    last_used: u64,
}

impl Cache {
    /// Happens only before a paint, so that no image disappears during one. Keeps everything in
    /// `wanted`, and of the rest what was used last. Returns what is missing.
    fn make_room<'a>(&mut self, wanted: Vec<(u64, &'a str)>, limit: usize) -> Vec<(u64, &'a str)> {
        self.now += 1;
        let mut seen = HashSet::with_capacity(wanted.len());
        let mut missing = wanted;
        missing.retain(|(key, _)| match self.images.get_mut(key) {
            Some(cached) => {
                cached.last_used = self.now;
                false
            }
            None => seen.insert(*key),
        });
        let excess = (self.images.len() + missing.len()).saturating_sub(limit);
        if excess > 0 && !missing.is_empty() {
            let others = self.images.iter();
            let mut others: Vec<_> = others
                .filter(|(_, cached)| cached.last_used != self.now)
                .map(|(key, cached)| (cached.last_used, *key))
                .collect();
            others.sort_unstable();
            for (_, key) in others.into_iter().take(excess) {
                self.images.remove(&key);
            }
        }
        missing
    }

    fn insert(&mut self, key: u64, image: Option<Box<[u8]>>) {
        let last_used = self.now;
        self.images.insert(key, Cached { image, last_used });
    }
}

type Rendered = (u64, Option<Box<[u8]>>);

fn render_all(font: &Font, px: u32, texts: &[(u64, &str)]) -> Vec<Rendered> {
    let render = |texts: &[(u64, &str)]| -> Vec<Rendered> {
        let mut resizer = Resizer::new();
        texts
            .iter()
            .map(|(key, text)| (*key, font.render(text, px, &mut resizer)))
            .collect()
    };
    let threads = thread::available_parallelism().map_or(1, usize::from);
    let threads = threads.min(texts.len() / MIN_PER_THREAD).max(1);
    let mut parts = texts.chunks(texts.len().div_ceil(threads).max(1));
    let own = parts.next().unwrap_or_default();
    thread::scope(|scope| {
        let others: Vec<_> = parts
            .map(|part| {
                let other = thread::Builder::new().spawn_scoped(scope, || render(part));
                (part, other)
            })
            .collect();
        let mut images = render(own);
        for (part, other) in others {
            images.extend(match other.map(thread::ScopedJoinHandle::join) {
                Ok(Ok(images)) => images,
                // No thread to be had, so we do it ourselves.
                _ => render(part),
            });
        }
        images
    })
}

fn newest_file(folder: &Path) -> Option<PathBuf> {
    fs::read_dir(folder)
        .ok()?
        .flatten()
        .filter(|entry| {
            let name = entry.file_name();
            name.to_str()
                .is_some_and(|name| name.starts_with("tiles-") && name.ends_with(".bin"))
        })
        .filter_map(|entry| Some((entry.metadata().ok()?.modified().ok()?, entry.path())))
        .max()
        .map(|(_, path)| path)
}

#[cfg(test)]
pub mod tests {
    use super::*;
    use crate::data;
    use std::time::{Duration, Instant};

    /// A folder that disappears after the test.
    pub struct TempDir(pub PathBuf);

    impl TempDir {
        pub fn new(name: &str) -> Self {
            let name = format!("rusty-emoji-test-{name}-{}", std::process::id());
            let path = std::env::temp_dir().join(name);
            fs::create_dir_all(&path).unwrap();
            Self(path)
        }
    }

    impl Drop for TempDir {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    fn tiles(folder: &TempDir) -> Tiles {
        Tiles::new(Some(folder.0.join("cache")), None, data::LIST_HASH)
    }

    fn complete(tiles: &mut Tiles) {
        tiles.complete_file(|| {});
        let start = Instant::now();
        while !tiles.job.as_ref().unwrap().is_finished() {
            assert!(start.elapsed() < Duration::from_secs(60));
            thread::sleep(Duration::from_millis(5));
        }
        tiles.file_completed();
    }

    #[test]
    fn file_and_fresh_images_are_the_same() {
        let folder = TempDir::new("same");
        let texts = data::all_texts(&data::load());
        let some = || texts.iter().step_by(40).map(|text| &**text);

        let mut first = tiles(&folder);
        assert!(first.file.is_none());
        assert_eq!(first.prepare(1.25, some()), 40);
        complete(&mut first);
        assert!(first.file.is_some());

        let mut second = tiles(&folder);
        assert_eq!(second.file.as_ref().unwrap().px(), 40);
        second.prepare(1.25, some());
        for text in some() {
            assert!(first.get(text).is_some(), "{text}");
            assert!(first.get(text) == second.get(text), "{text}");
        }
        let file = second.file.as_ref().unwrap();
        for text in &texts {
            assert!(
                matches!(file.get(hash(text.as_bytes())), Lookup::Found(_)),
                "{text}"
            );
        }

        // A new scale needs a new file, and the old one stays.
        assert_eq!(second.prepare(2.0, some()), 64);
        assert!(second.file.is_none());
        assert_eq!(second.get("😀").unwrap().len(), 64 * 64 * 4);
        assert_eq!(second.prepare(1.25, some()), 40);
        assert!(second.file.is_some());
    }

    #[test]
    fn a_damaged_file_is_made_again() {
        let folder = TempDir::new("repair");
        let texts = data::all_texts(&data::load());
        let last = || texts.iter().rev().take(1).map(|text| &**text);
        let mut first = tiles(&folder);
        first.prepare(1.0, ["😀"].into_iter());
        complete(&mut first);
        let path = first.path().unwrap();
        let data = fs::read(&path).unwrap();
        // Written anew, because the first one still uses the old file.
        fs::remove_file(&path).unwrap();
        fs::write(&path, &data[..data.len() / 2]).unwrap();

        let mut second = tiles(&folder);
        second.prepare(1.0, last());
        assert!(last().all(|text| second.get(text).is_some()));
        assert!(second.file.is_none());
        complete(&mut second);
        assert_eq!(fs::read(&path).unwrap().len(), data.len());
        let file = second.file.as_ref().unwrap();
        for text in &texts {
            assert!(matches!(file.get(hash(text.as_bytes())), Lookup::Found(_)));
        }
    }

    #[test]
    fn stopping_leaves_nothing_behind() {
        let folder = TempDir::new("stop");
        let mut tiles = tiles(&folder);
        tiles.prepare(1.0, ["😀"].into_iter());
        tiles.complete_file(|| {});
        tiles.stop();
        let files = fs::read_dir(folder.0.join("cache")).map_or(0, Iterator::count);
        assert_eq!(files, 0);
    }

    #[test]
    fn works_without_a_writable_folder() {
        let mut tiles = Tiles::new(Some("/proc/nowhere".into()), None, data::LIST_HASH);
        tiles.prepare(1.0, ["😀"].into_iter());
        assert!(tiles.get("😀").is_some());
        complete(&mut tiles);
        assert!(tiles.file.is_none());

        let mut tiles = Tiles::new(None, None, data::LIST_HASH);
        tiles.prepare(1.0, ["😀", "ツ"].into_iter());
        tiles.complete_file(|| {});
        assert!(tiles.get("😀").is_some());
        assert!(tiles.get("ツ").is_none());
    }

    #[test]
    fn cache_keeps_its_limit_and_what_is_visible() {
        let folder = TempDir::new("limit");
        let texts = data::all_texts(&data::load());
        let mut tiles = tiles(&folder);
        for visible in texts[..1000].chunks(90) {
            // The first one is always visible, and always the oldest.
            let visible = || [&texts[0]].into_iter().chain(visible).map(|text| &**text);
            tiles.prepare(0.5, visible());
            assert!(visible().all(|text| tiles.get(text).is_some()));
            assert!(tiles.cache.images.len() <= CACHE_LIMIT);
        }
    }

    #[test]
    fn cache_forgets_what_was_not_used_for_the_longest_time() {
        let mut cache = Cache::default();
        let mut show = |keys: &[u64]| {
            let missing = cache.make_room(keys.iter().map(|key| (*key, "")).collect(), 4);
            for (key, _) in &missing {
                cache.insert(*key, None);
            }
            let missing: Vec<_> = missing.into_iter().map(|(key, _)| key).collect();
            (missing, cache.images.len())
        };
        // Twice in one view counts once.
        assert_eq!(show(&[1, 2, 1]), (vec![1, 2], 2));
        assert_eq!(show(&[3, 4]), (vec![3, 4], 4));
        // Everything is there, so nothing has to go.
        assert_eq!(show(&[1, 2]), (vec![], 4));
        assert_eq!(show(&[5, 6]), (vec![5, 6], 4));
        assert_eq!(show(&[1, 2]), (vec![], 4));
        // A view that is larger than the limit still gets all its images.
        assert_eq!(show(&[1, 2, 3, 4, 5, 6]), (vec![3, 4], 6));
        assert_eq!(show(&[7]), (vec![7], 4));
    }

    #[test]
    fn cache_takes_little_memory_on_every_screen() {
        for (px, limit) in [(32, 512), (64, 512), (96, 227), (128, 128)] {
            assert_eq!(cache_limit(px), limit);
        }
    }
}
