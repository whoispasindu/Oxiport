//! Whether Python can decode bytes.

use pyo3::PyResult;

use crate::bytes::{ByteSet, Counts};
use crate::host::Host;
use crate::multibyte::{Codec, End};
use crate::tables::Id;
use crate::wide::Wide;

const UTF_8: Id = Id::named("utf-8");
const UTF_8_SIG: Id = Id::named("utf-8-sig");

/// Encodings whose decoders keep a state, or look at the first bytes to choose the byte order.
const STATEFUL: [Id; 8] = [
    Id::named("hz"),
    Id::named("iso2022_jp_2"),
    Id::named("iso2022_jp_2004"),
    Id::named("iso2022_jp_ext"),
    Id::named("iso2022_kr"),
    Id::named("utf-16"),
    Id::named("utf-32"),
    Id::named("utf-7"),
];

/// How an encoding is decoded.
#[derive(Clone, Copy)]
pub enum Decoder {
    /// Every byte is a character, except for these.
    Single(ByteSet),
    Utf8,
    Multi(Codec),
    Wide(Wide),
    /// Only Python can tell.
    Python,
}

impl Decoder {
    pub fn of(encoding: Id) -> Self {
        if let Some(codec) = Codec::of(encoding) {
            return Self::Multi(codec);
        }
        if let Some(wide) = Wide::of(encoding) {
            return Self::Wide(wide);
        }
        match encoding {
            UTF_8 | UTF_8_SIG => Self::Utf8,
            _ if STATEFUL.contains(&encoding) => Self::Python,
            _ => Self::Single(ByteSet(encoding.info().undefined)),
        }
    }
}

/// Whether all bytes can be decoded, except for an unfinished character at the end. `None` if only Python can tell.
pub fn can(decoder: Decoder, data: &[u8], present: &ByteSet) -> Option<bool> {
    Some(match decoder {
        Decoder::Single(undefined) => present.and(&undefined).is_empty(),
        Decoder::Utf8 => is_utf8(data),
        Decoder::Multi(codec) => codec.check(data) != End::Wrong,
        Decoder::Wide(wide) => wide.can_decode(data),
        Decoder::Python => return None,
    })
}

/// Whether the bytes are UTF-8, except for an unfinished character at the end.
///
/// Python only sees with the third byte that a character is half of a surrogate pair.
fn is_utf8(data: &[u8]) -> bool {
    let Err(error) = std::str::from_utf8(data) else {
        return true;
    };
    let rest = &data[error.valid_up_to()..];
    error.error_len().is_none() || matches!(rest, [0xED, 0xA0..=0xBF])
}

/// Whether Python can decode the whole input, except for an unfinished character at the end.
pub fn can_all(host: &Host, encoding: Id, counts: &Counts) -> PyResult<bool> {
    let decoder = Decoder::of(encoding);
    match with(host, decoder, counts)? {
        Some(answer) => Ok(answer),
        None => host.decodes(encoding),
    }
}

/// Like `can` for the whole input. Other Python threads run during long work.
pub fn with(host: &Host, decoder: Decoder, counts: &Counts) -> PyResult<Option<bool>> {
    use pyo3::types::PyBytesMethods;
    let data = host.data.as_bytes();
    let present = counts.set();
    host.free(data.len(), || can(decoder, data, &present))
}
