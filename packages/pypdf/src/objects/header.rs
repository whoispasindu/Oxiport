//! The common single-space form of an indirect object header.

use crate::content::tokens::skip_pdf_ws;
use crate::scan::Scan;

fn part(data: &[u8]) -> Option<(u64, &[u8])> {
    let end = data.iter().position(|b| !b.is_ascii_digit())?;
    if end > 18 || data.get(end) != Some(&b' ') {
        return None;
    }
    let value = std::str::from_utf8(data.get(..end)?).ok()?.parse().ok()?;
    Some((value, data.get(end + 1..)?))
}

pub fn scan(data: &[u8], _: bool) -> Scan<(u64, u64)> {
    let Some((id, tail)) = part(data) else {
        return Scan::NotMine;
    };
    let Some((generation, tail)) = part(tail) else {
        return Scan::NotMine;
    };
    if !tail.starts_with(b"obj") {
        return Scan::NotMine;
    }
    let start = skip_pdf_ws(tail, 3);
    if start == tail.len() {
        return Scan::NotMine;
    }
    Scan::Done((id, generation), data.len() - tail.len() + start)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn stops_at_the_first_object_byte() {
        assert_eq!(scan(b"123 0 obj\r\n<<", false), Scan::Done((123, 0), 11));
        for data in [
            b"1  0 obj[0]".as_slice(),
            b"1 0 obj ",
            b" 1 0 obj x",
            b"1 0 x",
        ] {
            assert_eq!(scan(data, true), Scan::NotMine)
        }
    }
}
