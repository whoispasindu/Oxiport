use std::collections::HashMap;

use crate::source::{Result, Source, Stop};

const MAX_BOXES: usize = 100_000;
const MAX_META_DEPTH: usize = 50;

/// Outcome of locating the EXIF TIFF header in an image file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Found {
    /// EXIF header located at `offset` with first endian byte `endian`.
    Exif {
        /// Byte offset of the TIFF header.
        offset: i64,
        /// First byte of the endian marker.
        endian: u8,
        /// Whether JPEG created a fake EXIF beginning.
        fake: bool,
    },
    /// The file format is unrecognized or contains no EXIF data.
    Missing(String),
    /// The file format is recognized but its EXIF structure is invalid.
    Invalid,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Format {
    Tiff,
    Heic,
    Webp,
    Jpeg,
    Png,
    Jxl,
    Unknown,
}

#[derive(Debug, PartialEq, Eq)]
enum JpegBase {
    At(usize),
    Invalid,
    Declined,
}

struct BoxData {
    name: String,
    version: u32,
    size: i128,
    after: i128,
    pos: i64,
    major_brand: [u8; 4],
    minor_version: u32,
    item_id: u32,
    item_type: [u8; 4],
    exif_infe_item_id: Option<u32>,
    locs: HashMap<u32, (usize, Option<u64>)>,
}

impl BoxData {
    fn new(name: String) -> Self {
        Self {
            name,
            version: 0,
            size: 0,
            after: 0,
            pos: 0,
            major_brand: [0; 4],
            minor_version: 0,
            item_id: 0,
            item_type: [0; 4],
            exif_infe_item_id: None,
            locs: HashMap::new(),
        }
    }
}

struct BoxFinder<'a, 'py> {
    source: &'a mut Source<'py>,
    box_count: usize,
    meta_depth: usize,
    subs_iinf: Option<Option<u32>>,
    subs_iloc: Option<HashMap<u32, (usize, Option<u64>)>>,
}

impl<'a, 'py> BoxFinder<'a, 'py> {
    fn new(source: &'a mut Source<'py>) -> Self {
        Self {
            source,
            box_count: 0,
            meta_depth: 0,
            subs_iinf: None,
            subs_iloc: None,
        }
    }

    fn get_array<const N: usize>(&mut self) -> Result<[u8; N]> {
        if N == 0 {
            return Err(Stop::Declined);
        }
        let (buf, n) = self.source.read_array::<N>()?;
        if n != N {
            return Err(Stop::Declined);
        }
        Ok(buf)
    }

    fn get16(&mut self) -> Result<u16> {
        Ok(u16::from_be_bytes(self.get_array::<2>()?))
    }

    fn get32(&mut self) -> Result<u32> {
        Ok(u32::from_be_bytes(self.get_array::<4>()?))
    }

    fn get64(&mut self) -> Result<u64> {
        Ok(u64::from_be_bytes(self.get_array::<8>()?))
    }

    fn get_int4x2(&mut self) -> Result<(u8, u8)> {
        let [num] = self.get_array::<1>()?;
        Ok((num >> 4, num & 0x0F))
    }

    fn get_int(&mut self, size: u8) -> Result<u64> {
        match size {
            0 => Ok(0),
            2 => Ok(u64::from(self.get16()?)),
            4 => Ok(u64::from(self.get32()?)),
            8 => self.get64(),
            _ => Err(Stop::Declined),
        }
    }

    fn skip_string(&mut self) -> Result<()> {
        loop {
            let [byte] = self.get_array::<1>()?;
            if byte == 0 {
                return Ok(());
            }
        }
    }

    fn get_tail6(&mut self, count: u32) -> Result<[u8; 6]> {
        if count < 6 {
            return Err(Stop::Declined);
        }
        let end = self
            .source
            .tell()
            .checked_add(i64::from(count))
            .ok_or(Stop::Declined)?;
        let target = end.checked_sub(6).ok_or(Stop::Declined)?;
        self.source.seek(target)?;
        let (tail, got) = self.source.read_array::<6>()?;
        if got != 6 {
            return Err(Stop::Declined);
        }
        Ok(tail)
    }

    fn next_box(&mut self) -> Result<BoxData> {
        self.box_count = self.box_count.checked_add(1).ok_or(Stop::Declined)?;
        if self.box_count > MAX_BOXES {
            return Err(Stop::Declined);
        }
        let pos = self.source.tell();
        let size32 = self.get32()?;
        let kind_bytes = self.get_array::<4>()?;
        if !kind_bytes.is_ascii() {
            return Err(Stop::Declined);
        }
        let kind = std::str::from_utf8(&kind_bytes)
            .map(str::to_owned)
            .map_err(|_| Stop::Declined)?;
        let mut b = BoxData::new(kind);
        if size32 == 0 {
            return Err(Stop::Declined);
        }
        if size32 == 1 {
            let size64 = i128::from(self.get64()?);
            if size64 == 0 {
                return Err(Stop::Declined);
            }
            b.size = size64 - 16;
            b.after = i128::from(pos) + size64;
        } else {
            let size = i128::from(size32);
            b.size = size - 8;
            b.after = i128::from(pos) + size;
        }
        b.pos = self.source.tell();
        Ok(b)
    }

    fn get_full(&mut self, b: &mut BoxData) -> Result<()> {
        let vflags = self.get32()?;
        b.version = vflags >> 24;
        Ok(())
    }

    fn skip(&mut self, b: &BoxData) -> Result<()> {
        let target = i64::try_from(b.after).map_err(|_| Stop::Declined)?;
        self.source.seek(target)
    }

    fn expect_parse(&mut self, name: &str) -> Result<BoxData> {
        loop {
            let mut b = self.next_box()?;
            if b.name == name {
                self.parse_box(&mut b)?;
                return Ok(b);
            }
            self.skip(&b)?;
        }
    }

    fn parse_box(&mut self, b: &mut BoxData) -> Result<()> {
        self.run_parser(b)?;
        self.skip(b)
    }

    fn run_parser(&mut self, b: &mut BoxData) -> Result<()> {
        match b.name.as_str() {
            "ftyp" => self.parse_ftyp(b),
            "meta" => self.parse_meta(b),
            "infe" => self.parse_infe(b),
            "iinf" => self.parse_iinf(b),
            "iloc" => self.parse_iloc(b),
            _ => Ok(()),
        }
    }

    fn parse_ftyp(&mut self, b: &mut BoxData) -> Result<()> {
        b.major_brand = self.get_array::<4>()?;
        b.minor_version = self.get32()?;
        let mut size = b.size - 8;
        while size > 0 {
            let _ = self.get_array::<4>()?;
            size -= 4;
        }
        Ok(())
    }

    fn parse_meta(&mut self, meta: &mut BoxData) -> Result<()> {
        self.meta_depth = self.meta_depth.checked_add(1).ok_or(Stop::Declined)?;
        if self.meta_depth > MAX_META_DEPTH {
            return Err(Stop::Declined);
        }
        self.get_full(meta)?;
        while i128::from(self.source.tell()) < meta.after {
            let mut b = self.next_box()?;
            if has_box_parser(&b.name) {
                self.run_parser(&mut b)?;
                if b.name == "iinf" {
                    self.subs_iinf = Some(b.exif_infe_item_id);
                } else if b.name == "iloc" {
                    self.subs_iloc = Some(std::mem::take(&mut b.locs));
                }
            }
            self.skip(&b)?;
        }
        self.meta_depth -= 1;
        Ok(())
    }

    fn parse_infe(&mut self, b: &mut BoxData) -> Result<()> {
        self.get_full(b)?;
        if b.version >= 2 {
            if b.version == 2 {
                b.item_id = u32::from(self.get16()?);
            } else if b.version == 3 {
                b.item_id = self.get32()?;
            }
            let _ = self.get16()?;
            b.item_type = self.get_array::<4>()?;
            self.skip_string()?;
        }
        Ok(())
    }

    fn parse_iinf(&mut self, b: &mut BoxData) -> Result<()> {
        self.get_full(b)?;
        let count = self.get16()?;
        b.exif_infe_item_id = None;
        for _ in 0..count {
            let infe = self.expect_parse("infe")?;
            if &infe.item_type == b"Exif" {
                b.exif_infe_item_id = Some(infe.item_id);
                break;
            }
        }
        Ok(())
    }

    fn parse_iloc(&mut self, b: &mut BoxData) -> Result<()> {
        self.get_full(b)?;
        let (offset_size, length_size) = self.get_int4x2()?;
        let (base_offset_size, index_size) = self.get_int4x2()?;
        let item_count = match b.version {
            0 | 1 => u32::from(self.get16()?),
            2 => self.get32()?,
            _ => return Err(Stop::Declined),
        };
        b.locs.clear();
        for _ in 0..item_count {
            let item_id = match b.version {
                0 | 1 => u32::from(self.get16()?),
                2 => self.get32()?,
                _ => return Err(Stop::Declined),
            };
            if matches!(b.version, 1 | 2) {
                let _ = self.get16()?;
            }
            let _ = self.get16()?;
            let _ = self.get_int(base_offset_size)?;
            let extent_count = self.get16()?;
            let mut first_offset = None;
            let extents_have_bytes = offset_size > 0
                || length_size > 0
                || (matches!(b.version, 1 | 2) && index_size > 0);
            let extents_to_read = if extents_have_bytes {
                extent_count
            } else {
                extent_count.min(1)
            };
            for idx in 0..extents_to_read {
                if matches!(b.version, 1 | 2) && index_size > 0 {
                    let _ = self.get_int(index_size)?;
                }
                let extent_offset = self.get_int(offset_size)?;
                let _ = self.get_int(length_size)?;
                if idx == 0 {
                    first_offset = Some(extent_offset);
                }
            }
            b.locs
                .insert(item_id, (usize::from(extent_count), first_offset));
        }
        Ok(())
    }

    fn find_heic_exif(&mut self) -> Result<Option<Found>> {
        let ftyp = self.expect_parse("ftyp")?;
        if !matches!(&ftyp.major_brand, b"heic" | b"avif" | b"mif1") || ftyp.minor_version != 0 {
            return Ok(None);
        }
        let _meta = self.expect_parse("meta")?;
        let Some(exif_infe_id) = self.subs_iinf else {
            return Err(Stop::Declined);
        };
        let Some(item_id) = exif_infe_id else {
            return Ok(None);
        };
        let Some(locs) = self.subs_iloc.as_ref() else {
            return Err(Stop::Declined);
        };
        let Some(&(extent_count, first_offset)) = locs.get(&item_id) else {
            return Err(Stop::Declined);
        };
        if extent_count != 1 {
            return Err(Stop::Declined);
        }
        let Some(pos) = first_offset else {
            return Err(Stop::Declined);
        };
        let seek_pos = i64::try_from(pos).map_err(|_| Stop::Declined)?;
        self.source.seek(seek_pos)?;
        let exif_tiff_header_offset = self.get32()?;
        if exif_tiff_header_offset == 0 {
            return Ok(None);
        }
        let tail = self.get_tail6(exif_tiff_header_offset)?;
        if &tail != b"Exif\x00\x00" {
            return Err(Stop::Declined);
        }
        let offset = self.source.tell();
        let endian = read_endian(self.source)?;
        Ok(Some(Found::Exif {
            offset,
            endian,
            fake: false,
        }))
    }

    fn find_jxl_exif(&mut self) -> Result<Found> {
        let ftyp = self.expect_parse("ftyp")?;
        if &ftyp.major_brand != b"jxl " || ftyp.minor_version != 0 {
            return Err(Stop::Declined);
        }
        let exif = self.expect_parse("Exif")?;
        let offset = exif.pos.checked_add(4).ok_or(Stop::Declined)?;
        let seek_pos = offset.checked_sub(8).ok_or(Stop::Declined)?;
        self.source.seek(seek_pos)?;
        let header = self.get_array::<8>()?;
        if header.get(..6) != Some(b"Exif\x00\x00") {
            return Err(Stop::Declined);
        }
        let endian = read_endian(self.source)?;
        if offset > 0 {
            Ok(Found::Exif {
                offset,
                endian,
                fake: false,
            })
        } else {
            Ok(Found::Missing(
                "JPEG XL file does not have exif data.".to_owned(),
            ))
        }
    }
}

/// Locate the EXIF TIFF header starting from the current cursor position.
pub fn find(source: &mut Source<'_>) -> Result<Found> {
    let (buf, n) = source.read_array::<12>()?;
    let data = buf.get(..n).unwrap_or(&[]);
    match detect_format(data) {
        Format::Tiff => find_tiff(source),
        Format::Heic => find_heic(source),
        Format::Webp => find_webp(source),
        Format::Jpeg => find_jpeg(source, data),
        Format::Png => find_png(source),
        Format::Jxl => find_jxl(source),
        Format::Unknown => Ok(Found::Missing("File format not recognized.".to_owned())),
    }
}

fn detect_format(data: &[u8]) -> Format {
    if matches!(data.get(0..2), Some(b"II" | b"MM")) {
        Format::Tiff
    } else if matches!(
        data.get(4..12),
        Some(b"ftypheic" | b"ftypavif" | b"ftypmif1")
    ) {
        Format::Heic
    } else if data.get(0..4) == Some(b"RIFF") && data.get(8..12) == Some(b"WEBP") {
        Format::Webp
    } else if data.get(0..2) == Some(b"\xff\xd8") {
        Format::Jpeg
    } else if data.get(0..8) == Some(b"\x89PNG\r\n\x1a\n") {
        Format::Png
    } else if data == b"\0\0\0\x0cJXL\x20\x0d\x0a\x87\x0a" {
        Format::Jxl
    } else {
        Format::Unknown
    }
}

fn has_box_parser(name: &str) -> bool {
    matches!(
        name,
        "ftyp"
            | "meta"
            | "infe"
            | "iinf"
            | "iloc"
            | "hdlr"
            | "pitm"
            | "iref"
            | "idat"
            | "dinf"
            | "iprp"
    )
}

fn read_endian(source: &mut Source<'_>) -> Result<u8> {
    let ([endian], n) = source.read_array::<1>()?;
    if n == 0 {
        return Err(Stop::Declined);
    }
    Ok(endian)
}

fn seek_rel(source: &mut Source<'_>, delta: i64) -> Result<()> {
    let next = source.tell().checked_add(delta).ok_or(Stop::Declined)?;
    source.seek(next)
}

fn find_tiff(source: &mut Source<'_>) -> Result<Found> {
    source.seek(0)?;
    let endian = read_endian(source)?;
    let _ = source.read_array::<1>()?;
    Ok(Found::Exif {
        offset: 0,
        endian,
        fake: false,
    })
}

fn find_heic(source: &mut Source<'_>) -> Result<Found> {
    source.seek(0)?;
    let mut finder = BoxFinder::new(source);
    match finder.find_heic_exif()? {
        Some(found) => Ok(found),
        None => find_heic_tiff(finder.source),
    }
}

fn find_heic_tiff(source: &mut Source<'_>) -> Result<Found> {
    let (data, n) = source.read_array::<4>()?;
    if matches!(data.get(..n.min(2)), Some(b"II" | b"MM")) {
        let Some(&b2) = data.get(2).filter(|_| n >= 3) else {
            return Err(Stop::Declined);
        };
        let Some(&b3) = data.get(3).filter(|_| n >= 4) else {
            return Err(Stop::Declined);
        };
        if b2 == 42 && b3 == 0 {
            let offset = source.tell().checked_sub(4).ok_or(Stop::Declined)?;
            source.seek(offset)?;
            let endian = *data.first().ok_or(Stop::Declined)?;
            return Ok(Found::Exif {
                offset,
                endian,
                fake: false,
            });
        }
    }
    Ok(Found::Invalid)
}

fn find_webp(source: &mut Source<'_>) -> Result<Found> {
    let (data, n) = source.read_array::<5>()?;
    if data.get(..n.min(4)) == Some(b"VP8X") {
        let Some(&flags) = data.get(4).filter(|_| n >= 5) else {
            return Err(Stop::Declined);
        };
        if flags & 8 != 0 {
            seek_rel(source, 13)?;
            loop {
                let ([b0, b1, b2, b3, b4, b5, b6, b7], got) = source.read_array::<8>()?;
                if got != 8 {
                    return Ok(Found::Invalid);
                }
                if [b0, b1, b2, b3] == *b"EXIF" {
                    seek_rel(source, 6)?;
                    let offset = source.tell();
                    let endian = read_endian(source)?;
                    return Ok(Found::Exif {
                        offset,
                        endian,
                        fake: false,
                    });
                }
                let size = u32::from_le_bytes([b4, b5, b6, b7]);
                seek_rel(source, i64::from(size))?;
            }
        }
    }
    Ok(Found::Missing(
        "Webp file does not have exif data.".to_owned(),
    ))
}

fn find_png(source: &mut Source<'_>) -> Result<Found> {
    source.seek(8)?;
    loop {
        let (buf, n) = source.read_array::<8>()?;
        let chunk = buf.get(4..n).unwrap_or(&[]);
        if !chunk.is_ascii() {
            return Err(Stop::Declined);
        }
        if chunk.is_empty() || chunk == b"IEND" {
            return Ok(Found::Missing(
                "PNG file does not have exif data.".to_owned(),
            ));
        }
        if chunk == b"eXIf" {
            let offset = source.tell();
            let endian = read_endian(source)?;
            return Ok(Found::Exif {
                offset,
                endian,
                fake: false,
            });
        }
        let chunk_size = parse_png_chunk_size(buf.get(..n).unwrap_or(&[]));
        let skip = i64::try_from(chunk_size)
            .ok()
            .and_then(|s| s.checked_add(4))
            .and_then(|s| source.tell().checked_add(s))
            .ok_or(Stop::Declined)?;
        source.seek(skip)?;
    }
}

fn parse_png_chunk_size(data: &[u8]) -> u64 {
    let mut size: u64 = 0;
    for &byte in data.iter().take(4) {
        size = (size << 8) | u64::from(byte);
    }
    size
}

fn find_jxl(source: &mut Source<'_>) -> Result<Found> {
    source.seek(0)?;
    let mut finder = BoxFinder::new(source);
    finder.find_jxl_exif()
}

fn find_jpeg(source: &mut Source<'_>, initial: &[u8]) -> Result<Found> {
    let (base, fake) = jpeg_initial_base(source, initial)?;
    source.seek(0)?;
    let read_len = base.checked_add(4000).ok_or(Stop::Declined)?;
    let data = source.read(read_len)?;
    let base = match jpeg_get_base(base, &data) {
        JpegBase::At(value) => value,
        JpegBase::Invalid => return Ok(Found::Invalid),
        JpegBase::Declined => return Err(Stop::Declined),
    };
    let seek_pos = base
        .checked_add(12)
        .and_then(|v| i64::try_from(v).ok())
        .ok_or(Stop::Declined)?;
    source.seek(seek_pos)?;
    if !jpeg_has_exif_header(base, &data)? {
        return Ok(Found::Invalid);
    }
    let offset = source.tell();
    let endian = read_endian(source)?;
    Ok(Found::Exif {
        offset,
        endian,
        fake,
    })
}

fn jpeg_initial_base(source: &mut Source<'_>, initial: &[u8]) -> Result<(usize, bool)> {
    let _ = initial.get(2).ok_or(Stop::Declined)?;
    let _ = initial.get(3).ok_or(Stop::Declined)?;
    let (mut buf, mut len) = copy_initial_jpeg(initial);
    let mut base: usize = 2;
    let mut fake = false;

    loop {
        let data = buf.get(..len).unwrap_or(&[]);
        let b2 = *data.get(2).ok_or(Stop::Declined)?;
        if b2 != 0xFF {
            break;
        }
        let Some(tag) = data.get(6..10) else {
            break;
        };
        if !matches!(tag, b"JFIF" | b"JFXX" | b"OLYM" | b"Phot") {
            break;
        }
        let b4 = *data.get(4).ok_or(Stop::Declined)?;
        let b5 = *data.get(5).ok_or(Stop::Declined)?;
        let length = usize::from(b4) * 256 + usize::from(b5);
        let skip = length.checked_sub(8).ok_or(Stop::Declined)?;
        let _ = source.read(skip)?;
        let (rest, got) = source.read_array::<10>()?;
        buf = [0u8; 12];
        if let Some(prefix) = buf.get_mut(..2) {
            prefix.copy_from_slice(&[0xFF, 0x00]);
        }
        if let (Some(dst), Some(src)) = (buf.get_mut(2..2 + got), rest.get(..got)) {
            dst.copy_from_slice(src);
        }
        len = 2 + got;
        fake = true;
        base = if base > 2 {
            base.checked_add(length)
                .and_then(|v| v.checked_add(2))
                .ok_or(Stop::Declined)?
        } else {
            length.checked_add(4).ok_or(Stop::Declined)?
        };
    }

    Ok((base, fake))
}

fn copy_initial_jpeg(initial: &[u8]) -> ([u8; 12], usize) {
    let mut buf = [0u8; 12];
    let len = initial.len().min(12);
    if let (Some(dst), Some(src)) = (buf.get_mut(..len), initial.get(..len)) {
        dst.copy_from_slice(src);
    }
    (buf, len)
}

fn jpeg_increment_base(data: &[u8], base: usize) -> Option<usize> {
    let b2 = usize::from(*data.get(base.checked_add(2)?)?);
    let b3 = usize::from(*data.get(base.checked_add(3)?)?);
    b2.checked_mul(256)?.checked_add(b3)?.checked_add(2)
}

fn slice_eq(data: &[u8], base: usize, offset: usize, len: usize, expected: &[u8]) -> bool {
    let Some(start) = base.checked_add(offset) else {
        return false;
    };
    let Some(end) = start.checked_add(len) else {
        return false;
    };
    data.get(start..end) == Some(expected)
}

fn jpeg_get_base(mut base: usize, data: &[u8]) -> JpegBase {
    loop {
        let Some(end) = base.checked_add(2) else {
            return JpegBase::Declined;
        };
        match data.get(base..end) {
            Some(b"\xff\xe1") => {
                let Some(inc) = jpeg_increment_base(data, base) else {
                    return JpegBase::Declined;
                };
                if slice_eq(data, base, 4, 4, b"Exif") {
                    return match base.checked_sub(2) {
                        Some(v) => JpegBase::At(v),
                        None => JpegBase::Declined,
                    };
                }
                match base.checked_add(inc) {
                    Some(next) => base = next,
                    None => return JpegBase::Declined,
                }
            }
            Some(b"\xff\xe0" | b"\xff\xe2" | b"\xff\xee" | b"\xff\xd8" | b"\xff\xec") => {
                match jpeg_increment_base(data, base).and_then(|inc| base.checked_add(inc)) {
                    Some(next) => base = next,
                    None => return JpegBase::Declined,
                }
            }
            Some(b"\xff\xdb") => return JpegBase::At(base),
            _ => {
                let Some(inc) = jpeg_increment_base(data, base) else {
                    return JpegBase::Invalid;
                };
                let has_b0 = data.get(base).is_some();
                let has_b1 = base.checked_add(1).and_then(|i| data.get(i)).is_some();
                if !has_b0 || !has_b1 {
                    return JpegBase::Invalid;
                }
                match base.checked_add(inc) {
                    Some(next) => base = next,
                    None => return JpegBase::Declined,
                }
            }
        }
    }
}

fn jpeg_has_exif_header(base: usize, data: &[u8]) -> Result<bool> {
    let marker = *data
        .get(base.checked_add(2).ok_or(Stop::Declined)?)
        .ok_or(Stop::Declined)?;
    if marker != 0xFF {
        return Ok(false);
    }
    Ok(slice_eq(data, base, 6, 4, b"Exif")
        || slice_eq(data, base, 6, 5, b"Ducky")
        || slice_eq(data, base, 6, 5, b"Adobe"))
}

#[cfg(test)]
mod tests {
    use super::{
        Format, JpegBase, detect_format, jpeg_get_base, jpeg_has_exif_header, parse_png_chunk_size,
    };

    #[test]
    fn detects_all_supported_formats() {
        assert_eq!(detect_format(b"II\x2a\x00"), Format::Tiff);
        assert_eq!(detect_format(b"MM\x00\x2a"), Format::Tiff);
        assert_eq!(detect_format(b"\x00\x00\x00\x18ftypheic"), Format::Heic);
        assert_eq!(detect_format(b"\x00\x00\x00\x18ftypavif"), Format::Heic);
        assert_eq!(detect_format(b"\x00\x00\x00\x18ftypmif1"), Format::Heic);
        assert_eq!(detect_format(b"RIFF\x00\x00\x00\x00WEBP"), Format::Webp);
        assert_eq!(detect_format(b"\xff\xd8\xff\xe0"), Format::Jpeg);
        assert_eq!(detect_format(b"\x89PNG\r\n\x1a\n\x00\x00"), Format::Png);
        assert_eq!(
            detect_format(b"\0\0\0\x0cJXL\x20\x0d\x0a\x87\x0a"),
            Format::Jxl
        );
        assert_eq!(detect_format(b"\x00\x00\x00\x18ftypheix"), Format::Unknown);
        assert_eq!(detect_format(b"RIFF\x00\x00\x00\x00AVI "), Format::Unknown);
        assert_eq!(detect_format(b"I"), Format::Unknown);
        assert_eq!(detect_format(b""), Format::Unknown);
    }

    #[test]
    fn parses_short_and_full_png_chunk_sizes() {
        assert_eq!(parse_png_chunk_size(b""), 0);
        assert_eq!(parse_png_chunk_size(b"\x01\x02"), 0x0102);
        assert_eq!(parse_png_chunk_size(b"\x00\x01\x02\x03rest"), 0x0001_0203);
    }

    #[test]
    fn jpeg_base_preserves_index_error_distinctions() {
        assert_eq!(jpeg_get_base(2, b"\xff\xd8\xff\xe1"), JpegBase::Declined);
        assert_eq!(jpeg_get_base(2, b"\xff\xd8\xff\xe0"), JpegBase::Declined);
        assert_eq!(jpeg_get_base(2, b"\xff\xd8\xff\xdb"), JpegBase::At(2));
        assert_eq!(jpeg_get_base(2, b"\xff\xd8\xff\xaa"), JpegBase::Invalid);
        assert_eq!(
            jpeg_get_base(2, b"\xff\xd8\xff\xe1\x00\x08Exif\x00\x00"),
            JpegBase::At(0)
        );
        assert_eq!(
            jpeg_has_exif_header(0, b"\xff\xd8\xff\xe1\x00\x08Exif\x00\x00").ok(),
            Some(true)
        );
        assert_eq!(jpeg_has_exif_header(0, b"\xff\xd8").ok(), None);
    }
}
