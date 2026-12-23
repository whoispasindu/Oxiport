//! Files that are not text, by their first bytes.

use crate::bytes::find;
use crate::found::Found;

const SIGNATURES: [(&[u8], &str); 40] = [
    (b"\x89PNG\r\n\x1a\n", "image/png"),
    (b"GIF87a", "image/gif"),
    (b"GIF89a", "image/gif"),
    (b"MM\x00*", "image/tiff"),
    (b"II*\x00", "image/tiff"),
    (b"8BPS", "image/vnd.adobe.photoshop"),
    (b"qoif", "image/qoi"),
    (b"BM", "image/bmp"),
    (b"\xff\xd8\xff", "image/jpeg"),
    (b"\x00\x00\x00\x0cJXL \r\n\x87\n", "image/jxl"),
    (b"\xff\n", "image/jxl"),
    (b"\x00\x00\x01\x00", "image/vnd.microsoft.icon"),
    (b"ID3", "audio/mpeg"),
    (b"MThd", "audio/midi"),
    (b"OggS", "audio/ogg"),
    (b"fLaC", "audio/flac"),
    (b"\x1aE\xdf\xa3", "video/webm"),
    (b"\x1f\x8b", "application/gzip"),
    (b"BZh", "application/x-bzip2"),
    (b"\xfd7zXZ\x00", "application/x-xz"),
    (b"7z\xbc\xaf'\x1c", "application/x-7z-compressed"),
    (b"Rar!\x1a\x07\x01\x00", "application/vnd.rar"),
    (b"Rar!\x1a\x07\x00", "application/vnd.rar"),
    (b"(\xb5/\xfd", "application/zstd"),
    (b"%PDF-", "application/pdf"),
    (b"SQLite format 3\x00", "application/x-sqlite3"),
    (b"ARROW1", "application/vnd.apache.arrow.file"),
    (b"PAR1", "application/vnd.apache.parquet"),
    (b"\x00asm", "application/wasm"),
    (b"dex\n", "application/vnd.android.dex"),
    (b"\x7fELF", "application/x-elf"),
    (b"\xfe\xed\xfa\xce", MACH),
    (b"\xfe\xed\xfa\xcf", MACH),
    (b"\xce\xfa\xed\xfe", MACH),
    (b"\xcf\xfa\xed\xfe", MACH),
    (b"MZ", "application/vnd.microsoft.portable-executable"),
    (b"wOFF", "font/woff"),
    (b"wOF2", "font/woff2"),
    (b"OTTO", "font/otf"),
    (b"\x00\x01\x00\x00", "font/ttf"),
];
const MACH: &str = "application/x-mach-binary";
const MAX_ARCHITECTURES: u32 = 20;

const TAR: usize = 257;

const ZIP: &[u8] = b"PK\x03\x04";
const ZIP_MAX: usize = 4096;
const ZIP_HEADER: usize = 30;
const ZIP_NAMES: [(&[u8], &str); 6] = [
    (
        b"xl/",
        "application/vnd.openxmlformats-officedocument.spreadsheetml.sheet",
    ),
    (
        b"word/",
        "application/vnd.openxmlformats-officedocument.wordprocessingml.document",
    ),
    (
        b"ppt/",
        "application/vnd.openxmlformats-officedocument.presentationml.presentation",
    ),
    (b"META-INF/MANIFEST.MF", "application/java-archive"),
    (
        b"AndroidManifest.xml",
        "application/vnd.android.package-archive",
    ),
    (b"META-INF/container.xml", "application/epub+zip"),
];
const OPEN_DOCUMENTS: [&str; 4] = [
    "application/vnd.oasis.opendocument.text",
    "application/vnd.oasis.opendocument.spreadsheet",
    "application/vnd.oasis.opendocument.presentation",
    "application/vnd.oasis.opendocument.graphics",
];

/// Finds the type of a file that is not text.
pub fn detect(data: &[u8]) -> Option<Found> {
    let prefix = |entry: &&(&[u8], &'static str)| data.starts_with(entry.0);
    let mime = container(data).or_else(|| {
        let known = SIGNATURES.iter().find(prefix).map(|entry| entry.1);
        known.or_else(|| tar(data))
    });
    mime.map(|mime| Found::file(mime, 1.0))
}

fn tar(data: &[u8]) -> Option<&'static str> {
    let signature = data.get(TAR..TAR + 6)?;
    [b"ustar\x00", b"ustar "]
        .iter()
        .any(|known| signature == *known)
        .then_some("application/x-tar")
}

/// Finds the type of a file that says more about its contents after the first bytes.
fn container(data: &[u8]) -> Option<&'static str> {
    if let Some(mime) = media(data) {
        return Some(mime);
    }
    if data.starts_with(ZIP) {
        return Some(zip(&data[..data.len().min(ZIP_MAX)]));
    }
    let &[b'\xca', b'\xfe', b'\xba', b'\xbe', a, b, c, d] = data.first_chunk()? else {
        return None;
    };
    let is_mach = u32::from_be_bytes([a, b, c, d]) <= MAX_ARCHITECTURES;
    Some(if is_mach { MACH } else { "application/java-vm" })
}

fn media(data: &[u8]) -> Option<&'static str> {
    let start = data.first_chunk::<12>()?;
    let size = u32::from_be_bytes([start[0], start[1], start[2], start[3]]) as usize;
    let kind = &start[8..];
    if &start[4..8] == b"ftyp" && (8..=data.len()).contains(&size) {
        return Some(match kind {
            b"avif" | b"avis" => "image/avif",
            b"heic" | b"heix" => "image/heic",
            b"mif1" | b"msf1" => "image/heif",
            b"M4A " | b"M4B " | b"F4A " => "audio/mp4",
            b"qt  " => "video/quicktime",
            _ => "video/mp4",
        });
    }
    match (&start[..4], kind) {
        (b"RIFF", b"WEBP") => Some("image/webp"),
        (b"RIFF", b"WAVE") => Some("audio/wav"),
        (b"RIFF", b"AVI ") => Some("video/x-msvideo"),
        (b"FORM", b"AIFF" | b"AIFC") => Some("audio/aiff"),
        _ => None,
    }
}

/// Finds out what is in a ZIP file by the names in it.
fn zip(data: &[u8]) -> &'static str {
    let mut position = 0;
    while let Some(start) = find(data, ZIP, position) {
        let number = |at: usize, size: usize| {
            let bytes = data[start + at..start + at + size].iter().rev();
            bytes.fold(0, |all, &byte| all << 8 | byte as usize)
        };
        if data.len() < start + ZIP_HEADER {
            break;
        }
        let name_start = start + ZIP_HEADER;
        let Some(name) = data.get(name_start..name_start + number(26, 2)) else {
            break;
        };
        let known = ZIP_NAMES.iter().find(|entry| name.starts_with(entry.0));
        if let Some((_, mime)) = known {
            return mime;
        }
        if find(name, b".dist-info/", 0).is_some() {
            return "application/x-wheel+zip";
        }
        let content = name_start + name.len() + number(28, 2);
        if name == b"mimetype"
            && number(8, 2) == 0
            && let Some(mime) = content
                .checked_add(number(22, 4))
                .and_then(|end| data.get(content..end))
            && let Some(known) = OPEN_DOCUMENTS.iter().find(|it| it.as_bytes() == mime)
        {
            return known;
        }
        let has_size = number(6, 2) & 8 == 0;
        position = content.saturating_add(if has_size { number(18, 4) } else { 0 });
    }
    "application/zip"
}
