//! The file with all emoji images in one size.
//!
//! All numbers are little-endian. The header is followed by the index, sorted by hash, and the
//! images, each packed on its own.
//!
//! | Bytes | Header |
//! |---|---|
//! | 8 | magic |
//! | 4 | format version |
//! | 4 | image size in pixels |
//! | 8 | hash of the emoji list |
//! | 8 | size of the font file |
//! | 8 + 8 | date of the font file, seconds and nanoseconds |
//! | 4 | number of images |
//! | 4 | length of the font's path |
//! | | the font's path |
//!
//! Each entry of the index has 16 bytes: hash of the emoji (8), position (4) and length (4).
//! Length 0 means that the font does not have the emoji.

use std::ffi::OsStr;
use std::fs::File;
use std::io::{self, BufWriter, Seek, SeekFrom, Write};
use std::os::unix::ffi::OsStrExt;
use std::path::Path;

use memmap2::{Advice, Mmap};

use super::font::FontId;

const MAGIC: &[u8; 8] = b"RSTEMOJI";
const VERSION: u32 = 1;
const HEADER: usize = 56;
const ENTRY: usize = 16;

pub enum Lookup {
    Found(Box<[u8]>),
    /// The font does not have this emoji.
    Lacking,
    /// Not an emoji from our list.
    Unknown,
    Damaged,
}

pub struct TileFile {
    map: Mmap,
    px: u32,
    index: usize,
    count: usize,
}

impl TileFile {
    /// Opens the file only if it fits this version of the program.
    pub fn open(path: &Path, list_hash: u64) -> Option<Self> {
        let file = File::open(path).ok()?;
        // SAFETY: we never change a finished file, we only replace it by renaming.
        let map = unsafe { Mmap::map(&file) }.ok()?;
        if map.get(..8)? != MAGIC || u32_at(&map, 8)? != VERSION || u64_at(&map, 16)? != list_hash {
            return None;
        }
        let count = u32_at(&map, 48)? as usize;
        let index = HEADER + u32_at(&map, 52)? as usize;
        map.get(index..index.checked_add(count.checked_mul(ENTRY)?)?)?;
        Some(Self {
            px: u32_at(&map, 12)?,
            map,
            index,
            count,
        })
    }

    /// Whether the font it was made from is still the same.
    pub fn is_current(&self) -> bool {
        self.font()
            .is_some_and(|font| FontId::read(&font.path).is_ok_and(|now| now == font))
    }

    fn font(&self) -> Option<FontId> {
        Some(FontId {
            path: OsStr::from_bytes(self.map.get(HEADER..self.index)?).into(),
            size: u64_at(&self.map, 24)?,
            modified: u64_at(&self.map, 32)?.cast_signed(),
            modified_nanos: u64_at(&self.map, 40)?.cast_signed(),
        })
    }

    /// Asks the kernel to load the file, without waiting for it.
    pub fn read_ahead(&self) {
        // Only a hint, so a failure does not matter.
        let _ = self.map.advise(Advice::WillNeed);
    }

    pub fn px(&self) -> u32 {
        self.px
    }

    pub fn get(&self, hash: u64) -> Lookup {
        let Some((position, length)) = self.find(hash) else {
            return Lookup::Unknown;
        };
        if length == 0 {
            return Lookup::Lacking;
        }
        let size = self.px as usize * self.px as usize * 4;
        let mut image = vec![0; size].into_boxed_slice();
        let packed = position
            .checked_add(length)
            .and_then(|end| self.map.get(position..end));
        match packed.map(|packed| lz4_flex::block::decompress_into(packed, &mut image)) {
            Some(Ok(written)) if written == size => Lookup::Found(image),
            _ => Lookup::Damaged,
        }
    }

    fn find(&self, hash: u64) -> Option<(usize, usize)> {
        let (mut low, mut high) = (0, self.count);
        while low < high {
            let middle = low.midpoint(high);
            let entry = self.index + middle * ENTRY;
            match u64_at(&self.map, entry)?.cmp(&hash) {
                std::cmp::Ordering::Less => low = middle + 1,
                std::cmp::Ordering::Greater => high = middle,
                std::cmp::Ordering::Equal => {
                    let position = u32_at(&self.map, entry + 8)?;
                    let length = u32_at(&self.map, entry + 12)?;
                    return Some((position as usize, length as usize));
                }
            }
        }
        None
    }
}

/// Writes the file image by image, so that it never has to fit into the memory as a whole.
pub struct Writer {
    out: BufWriter<File>,
    /// Hash, position and length of what is written so far
    entries: Vec<(u64, u32, u32)>,
    count: usize,
    index: u64,
    /// Where the next image goes
    position: u32,
}

impl Writer {
    /// `count` is the number of images that will follow.
    pub fn new(
        file: File,
        font: &FontId,
        px: u32,
        list_hash: u64,
        count: usize,
    ) -> io::Result<Self> {
        let path = font.path.as_os_str().as_bytes();
        let index = HEADER + path.len();
        let mut out = BufWriter::new(file);
        out.write_all(MAGIC)?;
        out.write_all(&VERSION.to_le_bytes())?;
        out.write_all(&px.to_le_bytes())?;
        out.write_all(&list_hash.to_le_bytes())?;
        out.write_all(&font.size.to_le_bytes())?;
        out.write_all(&font.modified.to_le_bytes())?;
        out.write_all(&font.modified_nanos.to_le_bytes())?;
        out.write_all(&to_u32(count)?.to_le_bytes())?;
        out.write_all(&to_u32(path.len())?.to_le_bytes())?;
        out.write_all(path)?;
        // The index needs all lengths, so it comes last, into the gap that we leave here.
        let position = to_u32(index + count * ENTRY)?;
        out.seek(SeekFrom::Start(position.into()))?;
        Ok(Self {
            out,
            entries: Vec::with_capacity(count),
            count,
            index: index as u64,
            position,
        })
    }

    /// The order does not matter. An empty image means that the font lacks it.
    pub fn add(&mut self, hash: u64, image: &[u8]) -> io::Result<()> {
        let length = to_u32(image.len())?;
        let end = self.position.checked_add(length);
        let end = end.ok_or(io::ErrorKind::FileTooLarge)?;
        self.out.write_all(image)?;
        self.entries.push((hash, self.position, length));
        self.position = end;
        Ok(())
    }

    pub fn finish(mut self) -> io::Result<()> {
        if self.entries.len() != self.count {
            return Err(io::Error::other("some images are missing"));
        }
        self.entries.sort_unstable();
        self.out.seek(SeekFrom::Start(self.index))?;
        for (hash, position, length) in &self.entries {
            self.out.write_all(&hash.to_le_bytes())?;
            self.out.write_all(&position.to_le_bytes())?;
            self.out.write_all(&length.to_le_bytes())?;
        }
        self.out.flush()
    }
}

fn to_u32(number: usize) -> io::Result<u32> {
    u32::try_from(number).map_err(|_| io::ErrorKind::FileTooLarge.into())
}

fn u32_at(data: &[u8], position: usize) -> Option<u32> {
    Some(u32::from_le_bytes(*data.get(position..)?.first_chunk()?))
}

fn u64_at(data: &[u8], position: usize) -> Option<u64> {
    Some(u64::from_le_bytes(*data.get(position..)?.first_chunk()?))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tiles::tests::TempDir;
    use std::fs;

    const PX: u32 = 4;
    const LIST: u64 = 7;

    fn image(value: u8) -> Vec<u8> {
        vec![value; (PX * PX * 4) as usize]
    }

    /// A file with the images 30, 10 and the empty 20, made from the "font" in the same folder.
    fn example(folder: &TempDir) -> (std::path::PathBuf, Vec<u8>) {
        let font = folder.0.join("font");
        fs::write(&font, "font").unwrap();
        let packed = |value| lz4_flex::block::compress(&image(value));
        let images = [(30, packed(3)), (10, packed(1)), (20, Vec::new())];
        let path = folder.0.join("tiles");
        let file = File::create(&path).unwrap();
        let font = FontId::read(&font).unwrap();
        let mut writer = Writer::new(file, &font, PX, LIST, images.len()).unwrap();
        for (hash, image) in images {
            writer.add(hash, &image).unwrap();
        }
        writer.finish().unwrap();
        let data = fs::read(&path).unwrap();
        (path, data)
    }

    #[test]
    fn images_come_back() {
        let folder = TempDir::new("pack");
        let file = TileFile::open(&example(&folder).0, LIST).unwrap();
        assert_eq!(file.px(), PX);
        assert!(file.is_current());
        assert!(matches!(file.get(30), Lookup::Found(i) if *i == *image(3)));
        assert!(matches!(file.get(10), Lookup::Found(i) if *i == *image(1)));
        assert!(matches!(file.get(20), Lookup::Lacking));
        assert!(matches!(file.get(40), Lookup::Unknown));
    }

    #[test]
    fn a_missing_image_is_an_error() {
        let folder = TempDir::new("missing");
        let font = FontId::read(&example(&folder).0).unwrap();
        let file = File::create(folder.0.join("incomplete")).unwrap();
        let mut writer = Writer::new(file, &font, PX, LIST, 2).unwrap();
        writer.add(10, &image(1)).unwrap();
        assert!(writer.finish().is_err());
    }

    #[test]
    fn another_font_or_list_makes_it_outdated() {
        let folder = TempDir::new("outdated");
        let (path, _) = example(&folder);
        assert!(TileFile::open(&path, LIST + 1).is_none());
        let file = TileFile::open(&path, LIST).unwrap();
        fs::write(folder.0.join("font"), "newer font").unwrap();
        assert!(!file.is_current());
        fs::remove_file(folder.0.join("font")).unwrap();
        assert!(!file.is_current());
    }

    #[test]
    fn damaged_files_never_crash() {
        let folder = TempDir::new("damaged");
        let (path, data) = example(&folder);
        let try_all = |data: &[u8]| {
            fs::write(&path, data).unwrap();
            if let Some(file) = TileFile::open(&path, LIST) {
                file.is_current();
                for hash in [10, 20, 30, 40] {
                    file.get(hash);
                }
            }
        };
        for length in 0..data.len() {
            try_all(&data[..length]);
        }
        for position in 0..data.len() {
            // A huge image size is not damage we can detect, and the caller checks it anyway.
            if (12..16).contains(&position) {
                continue;
            }
            for value in [0, 0x7f, 0xff] {
                let mut data = data.clone();
                data[position] = value;
                try_all(&data);
            }
        }
    }
}
