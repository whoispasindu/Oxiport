//! Content stream stretch parser matching `ContentStream._parse_content_stream`.

pub mod build;
pub mod classes;
mod pdfdoc;
pub mod tokens;

pub use classes::ContentClasses;

use pyo3::prelude::*;
use pyo3::types::{PyBytes, PyList};

use crate::content::build::{ParseState, parse_stretch};
use crate::content::classes::encoding_mode;
use crate::library::convert::exact_usize;
use crate::stop::{Found, Stop};

/// Return type of `parse`: `(position, operands, remaining_budget)`.
pub type ParseResult<'py> = (usize, Bound<'py, PyList>, usize);

/// Input arguments for a single content stream stretch call.
pub struct ParseArgs<'a, 'py> {
    pub data: &'a Bound<'py, PyAny>,
    pub position: &'a Bound<'py, PyAny>,
    pub operands: &'a Bound<'py, PyAny>,
    pub operations: &'a Bound<'py, PyAny>,
    pub remaining_budget: &'a Bound<'py, PyAny>,
    pub forced_encoding: Option<&'a Bound<'py, PyAny>>,
    pub array_limit: Option<&'a Bound<'py, PyAny>>,
}

/// Validates arguments and parses one stretch of `data`, appending to `operands` and `operations`.
pub fn parse<'py>(classes: &ContentClasses, args: ParseArgs<'_, 'py>) -> Found<ParseResult<'py>> {
    let py = args.data.py();
    let bytes = args
        .data
        .cast_exact::<PyBytes>()
        .map_err(|_| Stop::NotMine)?;
    let pos = exact_usize(args.position)?;
    if pos > bytes.as_bytes().len() {
        return Err(Stop::NotMine);
    }
    let operands = args
        .operands
        .cast_exact::<PyList>()
        .map_err(|_| Stop::NotMine)?;
    let operations = args
        .operations
        .cast_exact::<PyList>()
        .map_err(|_| Stop::NotMine)?;
    let budget = exact_usize(args.remaining_budget)?;
    let array_limit = match args.array_limit {
        Some(limit) if !limit.is_none() => exact_usize(limit)?,
        _ => classes.array_limit(py)?,
    };
    let state = ParseState {
        pos,
        operands: operands.clone(),
        operations: operations.clone(),
        budget,
        array_limit,
        encoding: encoding_mode(args.forced_encoding),
    };
    parse_stretch(py, classes, bytes.as_bytes(), state)
}

#[cfg(test)]
mod tests {
    use crate::content::tokens::{
        ArrayItem, NumberKind, scan_flat_array, scan_number, scan_operator, scan_simple_name,
    };
    use crate::stop::Watch;

    #[test]
    fn scans_numbers_and_rejects_ambiguous_or_indirect() {
        assert_eq!(scan_number(b"42 ", 0), Some((NumberKind::IntSmall(42), 2)));
        assert_eq!(scan_number(b"-0 ", 0), Some((NumberKind::IntSmall(0), 2)));
        assert_eq!(scan_number(b"+1.5/", 0), Some((NumberKind::Float(1.5), 4)));
        assert_eq!(scan_number(b".5 ", 0), Some((NumberKind::Float(0.5), 2)));
        assert_eq!(scan_number(b"1. ", 0), Some((NumberKind::Float(1.0), 2)));
        assert!(matches!(
            scan_number(b"-0.0", 0),
            Some((NumberKind::Float(v), 4)) if v == 0.0 && v.is_sign_negative()
        ));
        let big = b"123456789012345678901234567890";
        assert_eq!(scan_number(big, 0), Some((NumberKind::IntBig(big), 30)));
        assert_eq!(scan_number(b"1.2.3 ", 0), None);
        assert_eq!(scan_number(b"1,5 ", 0), None);
        assert_eq!(scan_number(b"1-2 ", 0), None);
        assert_eq!(scan_number(b". ", 0), None);
        assert_eq!(scan_number(b"1 0 R ", 0), None);
        assert_eq!(scan_number(b"1 0 R", 0), None);
        assert_eq!(
            scan_number(b"1 0 RG", 0),
            Some((NumberKind::IntSmall(1), 1))
        );
        let too_long = vec![b'1'; 48];
        assert_eq!(scan_number(&too_long, 0), None);
    }

    #[test]
    fn scans_names_and_operators() {
        assert_eq!(scan_simple_name(b"/F1 12", 0), Some(("/F1", 3)));
        assert_eq!(scan_simple_name(b"/ ", 0), Some(("/", 1)));
        assert_eq!(scan_simple_name(b"/A#20B ", 0), None);
        assert_eq!(scan_simple_name(b"/A\x00B ", 0), None);
        assert_eq!(scan_operator(b"TJ ", 0), Some((&b"TJ"[..], 2)));
        assert_eq!(scan_operator(b"' ", 0), Some((&b"'"[..], 1)));
        assert_eq!(scan_operator(b"\" ", 0), Some((&b"\""[..], 1)));
        assert_eq!(scan_operator(b"BI ", 0), None);
        assert_eq!(scan_operator(b"BI", 0), None);
        assert_eq!(scan_operator(b"BIx ", 0), Some((&b"BIx"[..], 3)));
    }

    #[test]
    fn scans_flat_arrays_and_declines_complex_ones() {
        let mut watch = Watch::default();
        let got = scan_flat_array(b"[(Hi) -120 <4142> 2.5 /F1]", 0, true, 10, &mut watch);
        assert_eq!(
            got.ok(),
            Some(Some((
                vec![
                    ArrayItem::RawString(b"Hi".to_vec()),
                    ArrayItem::Number(NumberKind::IntSmall(-120)),
                    ArrayItem::RawString(b"AB".to_vec()),
                    ArrayItem::Number(NumberKind::Float(2.5)),
                    ArrayItem::Name("/F1"),
                ],
                26
            )))
        );
        assert_eq!(
            scan_flat_array(b"[[1]]", 0, true, 10, &mut watch).ok(),
            Some(None)
        );
        assert_eq!(
            scan_flat_array(b"[<</A 1>>]", 0, true, 10, &mut watch).ok(),
            Some(None)
        );
        assert_eq!(
            scan_flat_array(b"[1 2 3]", 0, true, 2, &mut watch).ok(),
            Some(None)
        );
        assert_eq!(
            scan_flat_array(b"[1 2", 0, true, 10, &mut watch).ok(),
            Some(None)
        );
        assert_eq!(
            scan_flat_array(b"[(a)]", 0, false, 10, &mut watch).ok(),
            Some(None)
        );
    }
}
