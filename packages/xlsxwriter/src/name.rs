//! Names of cells such as `B7`.

/// Writes the name of a cell. Both numbers start at zero.
pub fn push(text: &mut String, row: i64, column: i64) {
    let mut letters = [0; 14];
    let mut left = column + 1;
    let mut count = 0;
    for letter in &mut letters {
        if left <= 0 {
            break;
        }
        left -= 1;
        *letter = u8::try_from(left % 26).unwrap_or(0) + b'A';
        left /= 26;
        count += 1;
    }
    text.extend(
        letters
            .iter()
            .take(count)
            .rev()
            .map(|letter| char::from(*letter)),
    );
    push_integer(text, row + 1);
}

/// Writes a whole number.
pub fn push_integer(text: &mut String, number: i64) {
    let mut digits = [0; 20];
    let mut left = number.unsigned_abs();
    let mut count = 0;
    for digit in &mut digits {
        *digit = u8::try_from(left % 10).unwrap_or(0) + b'0';
        left /= 10;
        count += 1;
        if left == 0 {
            break;
        }
    }
    if number < 0 {
        text.push('-');
    }
    text.extend(
        digits
            .iter()
            .take(count)
            .rev()
            .map(|digit| char::from(*digit)),
    );
}

/// Reads the name of a cell without dollar signs. Gives nothing for unusual ones.
pub fn read(name: &str) -> Option<(i64, i64)> {
    let split = name.find(|letter: char| !letter.is_ascii_uppercase())?;
    let (letters, digits) = name.split_at_checked(split)?;
    let is_usual = (1..=3).contains(&letters.len())
        && (1..=7).contains(&digits.len())
        && digits.bytes().all(|digit| digit.is_ascii_digit());
    if !is_usual {
        return None;
    }
    let column = letters.bytes().fold(0, |column, letter| {
        column * 26 + i64::from(letter - b'A') + 1
    });
    let row = digits.parse::<i64>().ok()?;
    (row > 0).then_some((row - 1, column - 1))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_are_written_and_read() {
        for (row, column, name) in [
            (0, 0, "A1"),
            (6, 25, "Z7"),
            (9, 26, "AA10"),
            (1_048_575, 16_383, "XFD1048576"),
        ] {
            let mut text = String::new();
            push(&mut text, row, column);
            assert_eq!(text, name);
            assert_eq!(read(name), Some((row, column)));
        }
        for name in ["", "A", "1", "A0", "a1", "$A$1", "ABCD1", "A1:B2", "A1 "] {
            assert_eq!(read(name), None);
        }
    }

    #[test]
    fn integers() {
        for number in [0, 7, -10, i64::MAX, i64::MIN] {
            let mut text = String::new();
            push_integer(&mut text, number);
            assert_eq!(text, number.to_string());
        }
    }
}
