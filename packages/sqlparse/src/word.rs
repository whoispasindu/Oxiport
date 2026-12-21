//! The words that the splitter, the grouping and the filters look for.

macro_rules! words {
    ($($name:ident $text:literal)*) => {
        /// A word in upper case, or `Other`.
        #[derive(Clone, Copy, Debug, PartialEq, Eq)]
        pub enum Word { Other, $($name),* }

        fn from_upper(text: &str) -> Word {
            match text {
                $($text => Word::$name,)*
                _ => Word::Other,
            }
        }
    };
}

words! {
    All "UNION ALL"
    And "AND"
    As "AS"
    Begin "BEGIN"
    Between "BETWEEN"
    Case "CASE"
    Create "CREATE"
    CurrentDate "CURRENT_DATE"
    CurrentTime "CURRENT_TIME"
    CurrentTimestamp "CURRENT_TIMESTAMP"
    Day "DAY"
    Declare "DECLARE"
    Deferred "DEFERRED"
    Distributed "DISTRIBUTED"
    Do "DO"
    Else "ELSE"
    End "END"
    EndCase "END CASE"
    EndFor "END FOR"
    EndIf "END IF"
    EndLoop "END LOOP"
    EndWhile "END WHILE"
    Except "EXCEPT"
    Exclusive "EXCLUSIVE"
    For "FOR"
    Foreach "FOREACH"
    GroupBy "GROUP BY"
    Having "HAVING"
    Hour "HOUR"
    If "IF"
    Immediate "IMMEDIATE"
    Intersect "INTERSECT"
    Into "INTO"
    Limit "LIMIT"
    Loop "LOOP"
    Minute "MINUTE"
    Month "MONTH"
    Null "NULL"
    OrderBy "ORDER BY"
    Over "OVER"
    Returning "RETURNING"
    Second "SECOND"
    Select "SELECT"
    Table "TABLE"
    Then "THEN"
    Timestamp "TIMESTAMP"
    Tran "TRAN"
    Transaction "TRANSACTION"
    Union "UNION"
    Values "VALUES"
    When "WHEN"
    Where "WHERE"
    While "WHILE"
    Work "WORK"
    Year "YEAR"
}

const LONGEST: usize = 17;

impl Word {
    /// Find the word for some text, whatever its case.
    pub fn of(text: &str) -> Self {
        if !text.is_ascii() {
            return from_upper(&text.to_uppercase());
        }
        let mut upper = [0; LONGEST];
        let Some(upper) = upper.get_mut(..text.len()) else {
            return Self::Other;
        };
        upper.copy_from_slice(text.as_bytes());
        upper.make_ascii_uppercase();
        std::str::from_utf8(upper).map_or(Self::Other, from_upper)
    }
}
