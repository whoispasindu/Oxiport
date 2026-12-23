//! Byte order marks.

use pyo3::PyResult;

use crate::bytes::Counts;
use crate::decode::{self, Decoder};
use crate::found::Found;
use crate::host::Host;
use crate::tables::Id;
use crate::wide::Wide;

const UTF_8_SIG: Id = Id::named("utf-8-sig");
const UTF_16: Id = Id::named("utf-16");
const UTF_32: Id = Id::named("utf-32");
const UTF_7: Id = Id::named("utf-7");

const MARKS: [(&[u8], Id); 9] = [
    (b"\x00\x00\xfe\xff", UTF_32),
    (b"\xff\xfe\x00\x00", UTF_32),
    (b"\xef\xbb\xbf", UTF_8_SIG),
    (b"\xfe\xff", UTF_16),
    (b"\xff\xfe", UTF_16),
    (b"+/v8", UTF_7),
    (b"+/v9", UTF_7),
    (b"+/v+", UTF_7),
    (b"+/v/", UTF_7),
];

/// Finds the mark that the bytes begin with, if they can be decoded with its encoding.
pub fn detect(
    host: &Host,
    data: &[u8],
    counts: &Counts,
    is_truncated: bool,
) -> PyResult<Option<Found>> {
    for (mark, encoding) in MARKS {
        let Some(body) = data.strip_prefix(mark) else {
            continue;
        };
        let is_uneven = encoding == UTF_32 && body.len() % 4 != 0;
        if is_uneven && !is_truncated {
            continue;
        }
        let is_little = mark[0] == 0xFF;
        let is_valid = match encoding {
            UTF_7 => host.decodes(encoding)?,
            UTF_8_SIG => decode::with(host, Decoder::Utf8, counts)? == Some(true),
            _ => {
                let wide = Wide::new(mark.len(), is_little);
                host.free(data.len(), || wide.can_decode(body))?
            }
        };
        if is_valid {
            return Ok(Some(Found::new(encoding, 1.0)));
        }
        if !is_uneven {
            return Ok(None);
        }
    }
    Ok(None)
}
