//! Year/month/day accumulator and ambiguity resolver matching `_ymd`.

use crate::cal::days_in_month;
use crate::parse::lex::{NumToken, parse_digits_u64};

/// Accumulates up to three YMD components with optional explicit labels.
#[derive(Debug, Default)]
pub struct Ymd {
    values: Vec<i64>,
    pub century_specified: bool,
    mstridx: Option<usize>,
    ystridx: Option<usize>,
}

/// Optional label passed to `_ymd.append`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Label {
    Year,
    Month,
}

impl Ymd {
    /// Returns the number of collected components.
    pub fn len(&self) -> usize {
        self.values.len()
    }

    /// Returns whether no components have been collected yet.
    pub fn is_empty(&self) -> bool {
        self.values.is_empty()
    }

    fn set_label(&mut self, label: Option<Label>) -> Option<()> {
        let idx = self.values.len().checked_sub(1)?;
        match label {
            Some(Label::Month) => {
                if self.mstridx.is_some() {
                    return None;
                }
                self.mstridx = Some(idx);
            }
            Some(Label::Year) => {
                if self.ystridx.is_some() {
                    return None;
                }
                self.ystridx = Some(idx);
            }
            None => {}
        }
        Some(())
    }

    /// Appends a string token, matching `_ymd.append(str, label)`.
    pub fn append_str(&mut self, val: &str, mut label: Option<Label>) -> Option<()> {
        let parsed = i64::try_from(parse_digits_u64(val)?).ok()?;
        if val.len() > 2 {
            self.century_specified = true;
            if !matches!(label, None | Some(Label::Year)) {
                return None;
            }
            label = Some(Label::Year);
        }
        self.values.push(parsed);
        self.set_label(label)
    }

    /// Appends an integer value, matching `_ymd.append(int, label)`.
    pub fn append_int(&mut self, val: i64, mut label: Option<Label>) -> Option<()> {
        if val > 100 {
            self.century_specified = true;
            if !matches!(label, None | Some(Label::Year)) {
                return None;
            }
            label = Some(Label::Year);
        }
        self.values.push(val);
        self.set_label(label)
    }

    /// Appends a decimal numeric token, matching `_ymd.append(Decimal)`.
    pub fn append_num(&mut self, num: NumToken) -> Option<()> {
        let val = i64::try_from(num.int_part).ok()?;
        let mut label = None;
        if num.int_part > 100 || (num.int_part == 100 && num.has_nonzero_frac) {
            self.century_specified = true;
            label = Some(Label::Year);
        }
        self.values.push(val);
        self.set_label(label)
    }

    /// Matches `_ymd.could_be_day(Decimal)` using exact decimal comparison.
    pub fn could_be_day(&self, num: NumToken) -> Option<bool> {
        let max_day: u64 = match (self.mstridx, self.ystridx) {
            (None, _) => 31,
            (Some(mi), None) => {
                let month = u8::try_from(*self.values.get(mi)?).ok()?;
                let d = days_in_month(2000, month);
                if d == 0 {
                    return None;
                }
                u64::from(d)
            }
            (Some(mi), Some(yi)) => {
                let month = u8::try_from(*self.values.get(mi)?).ok()?;
                let year = i32::try_from(*self.values.get(yi)?).ok()?;
                let d = days_in_month(year, month);
                if d == 0 {
                    return None;
                }
                u64::from(d)
            }
        };
        let in_range = num.int_part >= 1
            && (num.int_part < max_day || (num.int_part == max_day && !num.has_nonzero_frac));
        Some(in_range)
    }

    fn resolve_from_stridxs(&self) -> (Option<i64>, Option<i64>, Option<i64>) {
        let (y, m) = (self.ystridx, self.mstridx);
        let d = if self.values.len() == 3 && y.is_some() && m.is_some() {
            (0..3).find(|idx| ![y, m].contains(&Some(*idx)))
        } else {
            None
        };
        let value = |index: Option<usize>| index.and_then(|i| self.values.get(i).copied());
        (value(y), value(m), value(d))
    }

    /// Resolves accumulated values into `(year, month, day)`.
    pub fn resolve(
        &self,
        yearfirst: bool,
        dayfirst: bool,
    ) -> Option<(Option<i64>, Option<i64>, Option<i64>)> {
        let len = self.values.len();
        let strids = usize::from(self.ystridx.is_some()) + usize::from(self.mstridx.is_some());
        if (len == strids && len > 0) || (len == 3 && strids == 2) {
            return Some(self.resolve_from_stridxs());
        }
        match len {
            0 => Some((None, None, None)),
            1 => {
                let v = *self.values.first()?;
                if v > 31 {
                    Some((Some(v), None, None))
                } else {
                    Some((None, None, Some(v)))
                }
            }
            2 => self.resolve_two(dayfirst),
            3 => self.resolve_three(yearfirst, dayfirst),
            _ => None,
        }
    }

    fn resolve_two(&self, dayfirst: bool) -> Option<(Option<i64>, Option<i64>, Option<i64>)> {
        let a = *self.values.first()?;
        let b = *self.values.get(1)?;
        if let Some(mi) = self.mstridx {
            let month = *self.values.get(mi)?;
            let other = *self.values.get(1 - mi)?;
            return if other > 31 {
                Some((Some(other), Some(month), None))
            } else {
                Some((None, Some(month), Some(other)))
            };
        }
        if a > 31 {
            Some((Some(a), Some(b), None))
        } else if b > 31 {
            Some((Some(b), Some(a), None))
        } else if dayfirst && b <= 12 {
            Some((None, Some(b), Some(a)))
        } else {
            Some((None, Some(a), Some(b)))
        }
    }

    fn resolve_three(
        &self,
        yearfirst: bool,
        dayfirst: bool,
    ) -> Option<(Option<i64>, Option<i64>, Option<i64>)> {
        let a = *self.values.first()?;
        let b = *self.values.get(1)?;
        let c = *self.values.get(2)?;
        let (y, m, d) = match self.mstridx {
            Some(0) => {
                if b > 31 {
                    (b, a, c)
                } else {
                    (c, a, b)
                }
            }
            Some(1) => {
                if a > 31 || (yearfirst && c <= 31) {
                    (a, b, c)
                } else {
                    (c, b, a)
                }
            }
            Some(2) => {
                if b > 31 {
                    (b, c, a)
                } else {
                    (a, c, b)
                }
            }
            _ => {
                if a > 31 || self.ystridx == Some(0) || (yearfirst && b <= 12 && c <= 31) {
                    if dayfirst && c <= 12 {
                        (a, c, b)
                    } else {
                        (a, b, c)
                    }
                } else if a > 12 || (dayfirst && b <= 12) {
                    (c, b, a)
                } else {
                    (c, a, b)
                }
            }
        };
        Some((Some(y), Some(m), Some(d)))
    }
}

#[cfg(test)]
mod tests {
    use super::{Label, Ymd};
    use crate::parse::lex::NumToken;

    #[test]
    fn resolves_ambiguous_and_labeled() {
        let mut y = Ymd::default();
        y.append_str("0031", None);
        y.append_str("01", None);
        y.append_str("02", None);
        assert!(y.century_specified);
        assert_eq!(y.resolve(false, false), Some((Some(31), Some(1), Some(2))));

        let mut d = Ymd::default();
        d.append_int(12, Some(Label::Month));
        d.append_str("0031", None);
        d.append_str("30", None);
        assert_eq!(
            d.resolve(false, false),
            Some((Some(31), Some(12), Some(30)))
        );

        let n = Ymd::default();
        assert_eq!(
            n.could_be_day(NumToken {
                int_part: 31,
                has_nonzero_frac: true
            }),
            Some(false)
        );
        assert_eq!(
            n.could_be_day(NumToken {
                int_part: 31,
                has_nonzero_frac: false
            }),
            Some(true)
        );
    }
}
