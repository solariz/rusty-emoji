//! Finds the emoji font and makes images from it.

use std::fs::{self, File};
use std::io;
use std::os::unix::ffi::OsStrExt;
use std::os::unix::fs::MetadataExt;
use std::path::{Path, PathBuf};

use fast_image_resize as fir;
use harfrust::font::glyph::bitmap::{BitmapSource, Pixels, Strike};
use harfrust::{Buffer, GlyphId, ShapeOptions, ShaperFont, shape};
use memmap2::Mmap;

const FILE_NAME: &str = "NotoColorEmoji.ttf";
/// Stops at links that point back to a parent folder.
const MAX_DEPTH: u32 = 8;

/// Tells whether a font file is still the same.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FontId {
    pub path: PathBuf,
    pub size: u64,
    pub modified: i64,
    pub modified_nanos: i64,
}

impl FontId {
    pub fn read(path: &Path) -> io::Result<Self> {
        Self::new(path, &fs::metadata(path)?)
    }

    fn new(path: &Path, metadata: &fs::Metadata) -> io::Result<Self> {
        Ok(Self {
            path: path.to_owned(),
            size: metadata.len(),
            modified: metadata.mtime(),
            modified_nanos: metadata.mtime_nsec(),
        })
    }
}

pub struct Font {
    id: FontId,
    font: harfrust::Font,
}

impl Font {
    /// The newest emoji font in the usual folders.
    pub fn find(home: Option<&Path>) -> Option<Self> {
        let mut paths = Vec::new();
        if let Some(home) = home {
            collect(&home.join(".local/share/fonts"), 0, &mut paths);
            collect(&home.join(".fonts"), 0, &mut paths);
        }
        collect(Path::new("/usr/local/share/fonts"), 0, &mut paths);
        collect(Path::new("/usr/share/fonts"), 0, &mut paths);
        Self::newest(&paths)
    }

    fn newest(paths: &[PathBuf]) -> Option<Self> {
        let mut fonts: Vec<_> = paths
            .iter()
            .filter_map(|path| Some((revision(path)?, path)))
            .collect();
        fonts.sort_by_key(|(revision, _)| *revision);
        fonts.iter().rev().find_map(|(_, path)| Self::open(path))
    }

    fn open(path: &Path) -> Option<Self> {
        let file = File::open(path).ok()?;
        let id = FontId::new(path, &file.metadata().ok()?).ok()?;
        // The font is used until the program ends, also by threads, so it is never unmapped.
        let data: &'static Mmap = Box::leak(Box::new(map(&file).ok()?));
        let font = harfrust::Font::new(&data[..], 0)?;
        let font = Self { id, font };
        font.images()?;
        Some(font)
    }

    /// The largest images in the font. Nothing if it has none in colour.
    fn images(&self) -> Option<Strike<'_>> {
        let images = self.font.bitmap_strikes().select(None)?;
        (images.source() == BitmapSource::Cbdt).then_some(images)
    }

    pub fn id(&self) -> &FontId {
        &self.id
    }

    /// A square image as pre-multiplied BGRA. Nothing if the font does not have the emoji.
    pub fn render(&self, text: &str, px: u32, resizer: &mut fir::Resizer) -> Option<Box<[u8]>> {
        let source = decode(self.glyph(text)?)?;

        let scale = f64::from(px) / f64::from(source.width().max(source.height()));
        let scaled = |length: u32| ((f64::from(length) * scale).round() as u32).clamp(1, px);
        let (width, height) = (scaled(source.width()), scaled(source.height()));
        let mut small = fir::images::Image::new(width, height, fir::PixelType::U8x4);
        // Already pre-multiplied, so all four channels are treated the same.
        let options = fir::ResizeOptions::new().use_alpha(false);
        resizer.resize(&source, &mut small, &options).ok()?;

        let (px, width, height) = (px as usize, width as usize, height as usize);
        let mut out = vec![0; px * px * 4].into_boxed_slice();
        let left = (px - width) / 2 * 4;
        let rows = out.chunks_exact_mut(px * 4).skip((px - height) / 2);
        for (to, from) in rows.zip(small.buffer().chunks_exact(width * 4)) {
            to[left..left + width * 4].copy_from_slice(from);
        }
        // The sharp filter overshoots. A colour above its alpha value would show up as a speck.
        for [b, g, r, a] in out.as_chunks_mut().0 {
            *b = (*b).min(*a);
            *g = (*g).min(*a);
            *r = (*r).min(*a);
        }
        Some(out)
    }

    /// The PNG image of an emoji that the font draws as one piece.
    fn glyph(&self, text: &str) -> Option<&[u8]> {
        let mut buffer = Buffer::new();
        buffer.push_str(text);
        buffer.guess_segment_properties();
        let font = ShaperFont::new(&self.font);
        shape(&font, &mut buffer, ShapeOptions::default()).ok()?;
        let images = self.images()?;
        let mut image = None;
        for info in buffer.glyph_infos() {
            if info.glyph_id == 0 {
                return None;
            }
            // Glyphs without an image are invisible, such as a left-over variation selector.
            if let Some(found) = images.get(GlyphId::new(info.glyph_id))
                && image.replace(found).is_some()
            {
                return None;
            }
        }
        match image?.pixels() {
            Pixels::Png(data) => Some(data),
            _ => None,
        }
    }
}

fn map(file: &File) -> io::Result<Mmap> {
    // SAFETY: package managers and our own code replace files by renaming, which keeps the mapped
    // one intact. Nobody is expected to shorten a font or our cache while it is open.
    unsafe { Mmap::map(file) }
}

fn collect(folder: &Path, depth: u32, found: &mut Vec<PathBuf>) {
    let Ok(entries) = fs::read_dir(folder) else {
        return;
    };
    for entry in entries.flatten() {
        let Ok(kind) = entry.file_type() else {
            continue;
        };
        if entry.file_name().as_bytes() == FILE_NAME.as_bytes() {
            found.push(entry.path());
        } else if depth < MAX_DEPTH && (kind.is_dir() || kind.is_symlink() && entry.path().is_dir())
        {
            collect(&entry.path(), depth + 1, found);
        }
    }
}

/// The version of the font, higher is newer. Nothing if it has no PNG images.
fn revision(path: &Path) -> Option<u32> {
    let data = map(&File::open(path).ok()?).ok()?;
    table(&data, b"CBDT")?;
    let head = table(&data, b"head")?;
    Some(u32::from_be_bytes(*head.get(4..)?.first_chunk()?))
}

/// One table of a font file, which starts with a list of them.
fn table<'a>(data: &'a [u8], name: &[u8; 4]) -> Option<&'a [u8]> {
    let count = u16::from_be_bytes(*data.get(4..)?.first_chunk()?);
    let entries = data.get(12..)?.as_chunks::<16>().0;
    let entry = entries
        .iter()
        .take(count.into())
        .find(|entry| entry.starts_with(name))?;
    let offset = u32::from_be_bytes(*entry[8..].first_chunk()?);
    data.get(offset as usize..)
}

/// Unpacks a PNG to pre-multiplied BGRA.
fn decode(data: &[u8]) -> Option<fir::images::Image<'static>> {
    let mut decoder = png::Decoder::new(io::Cursor::new(data));
    decoder.set_transformations(png::Transformations::EXPAND | png::Transformations::ALPHA);
    let mut reader = decoder.read_info().ok()?;
    let mut pixels = vec![0; reader.output_buffer_size()?];
    let info = reader.next_frame(&mut pixels).ok()?;
    if info.color_type != png::ColorType::Rgba || info.bit_depth != png::BitDepth::Eight {
        return None;
    }
    pixels.truncate(info.buffer_size());
    for pixel in pixels.as_chunks_mut().0 {
        let [r, g, b, a] = *pixel;
        let multiply = |c: u8| ((u32::from(c) * u32::from(a) + 127) / 255) as u8;
        *pixel = [multiply(b), multiply(g), multiply(r), a];
    }
    fir::images::Image::from_vec_u8(info.width, info.height, pixels, fir::PixelType::U8x4).ok()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::data;
    use crate::tiles::tests::TempDir;

    fn system_font() -> Font {
        Font::find(None).expect("these tests need fonts-noto-color-emoji")
    }

    #[test]
    fn newest_font_wins() {
        let system = system_font();
        let system_revision = revision(&system.id.path).unwrap();
        let home = TempDir::new("fonts");
        let folder = home.0.join(".local/share/fonts/sub");
        fs::create_dir_all(&folder).unwrap();
        let copy = folder.join(FILE_NAME);

        // The font's directory says where the head table with the revision is.
        let mut data = fs::read(&system.id.path).unwrap();
        let entry = data.windows(4).position(|w| w == b"head").unwrap();
        let head = u32::from_be_bytes(*data[entry + 8..].first_chunk().unwrap()) as usize;
        let mut write = |revision: u32| {
            data[head + 4..head + 8].copy_from_slice(&revision.to_be_bytes());
            fs::write(&copy, &data).unwrap();
        };

        write(system_revision - 1);
        assert_eq!(Font::find(Some(&home.0)).unwrap().id, system.id);
        write(system_revision + 1);
        assert_eq!(Font::find(Some(&home.0)).unwrap().id.path, copy);

        fs::write(&copy, b"not a font").unwrap();
        assert_eq!(Font::find(Some(&home.0)).unwrap().id, system.id);
    }

    #[test]
    fn links_in_a_circle_are_harmless() {
        let home = TempDir::new("links");
        let folder = home.0.join(".fonts");
        fs::create_dir_all(&folder).unwrap();
        std::os::unix::fs::symlink(&folder, folder.join("again")).unwrap();
        assert!(Font::find(Some(&home.0)).is_some());
    }

    #[test]
    fn every_emoji_has_a_clean_image() {
        let font = system_font();
        let mut resizer = fir::Resizer::new();
        for text in data::all_texts(&data::load()) {
            let image = font
                .render(&text, 32, &mut resizer)
                .unwrap_or_else(|| panic!("no image for {text}"));
            assert_eq!(image.len(), 32 * 32 * 4);
            let pixels = image.as_chunks().0;
            assert!(
                pixels.iter().any(|&[_, _, _, a]| a == 255),
                "{text} is faint"
            );
            assert!(
                pixels
                    .iter()
                    .all(|&[b, g, r, a]| b <= a && g <= a && r <= a),
                "{text} has a colour above its alpha value"
            );
        }
    }

    #[test]
    fn unknown_sequences_have_no_image() {
        let font = system_font();
        let mut resizer = fir::Resizer::new();
        for text in ["", "ツ", "😀😀", "😀\u{200D}🍔"] {
            assert!(font.render(text, 32, &mut resizer).is_none(), "{text}");
        }
    }
}
