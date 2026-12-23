//! Translated from `greek_stemmer.py` by `generate/translate.py`. Do not edit.
#![allow(
    clippy::all,
    non_snake_case,
    unreachable_code,
    unused_assignments,
    unused_labels
)]
#![allow(unused_mut, unused_parens, unused_variables)]

use crate::among::Among;
use crate::grouping::Grouping;
use crate::machine::{Machine, Step};
use crate::slices::pick;

const G_V: Grouping = Grouping::new(0x0, &['α', 'ε', 'η', 'ι', 'ο', 'υ', 'ω']);

const G_V2: Grouping = Grouping::new(0x0, &['α', 'ε', 'η', 'ι', 'ο', 'ω']);

const A_0: &[Among] = &[
    Among::new("", 0, -1, 25),
    Among::new("Ά", 1, 0, 1),
    Among::new("Έ", 1, 0, 5),
    Among::new("Ή", 1, 0, 7),
    Among::new("Ί", 1, 0, 9),
    Among::new("Ό", 1, 0, 15),
    Among::new("Ύ", 1, 0, 20),
    Among::new("Ώ", 1, 0, 24),
    Among::new("ΐ", 1, 0, 7),
    Among::new("Α", 1, 0, 1),
    Among::new("Β", 1, 0, 2),
    Among::new("Γ", 1, 0, 3),
    Among::new("Δ", 1, 0, 4),
    Among::new("Ε", 1, 0, 5),
    Among::new("Ζ", 1, 0, 6),
    Among::new("Η", 1, 0, 7),
    Among::new("Θ", 1, 0, 8),
    Among::new("Ι", 1, 0, 9),
    Among::new("Κ", 1, 0, 10),
    Among::new("Λ", 1, 0, 11),
    Among::new("Μ", 1, 0, 12),
    Among::new("Ν", 1, 0, 13),
    Among::new("Ξ", 1, 0, 14),
    Among::new("Ο", 1, 0, 15),
    Among::new("Π", 1, 0, 16),
    Among::new("Ρ", 1, 0, 17),
    Among::new("Σ", 1, 0, 18),
    Among::new("Τ", 1, 0, 19),
    Among::new("Υ", 1, 0, 20),
    Among::new("Φ", 1, 0, 21),
    Among::new("Χ", 1, 0, 22),
    Among::new("Ψ", 1, 0, 23),
    Among::new("Ω", 1, 0, 24),
    Among::new("Ϊ", 1, 0, 9),
    Among::new("Ϋ", 1, 0, 20),
    Among::new("ά", 1, 0, 1),
    Among::new("έ", 1, 0, 5),
    Among::new("ή", 1, 0, 7),
    Among::new("ί", 1, 0, 9),
    Among::new("ΰ", 1, 0, 20),
    Among::new("ς", 1, 0, 18),
    Among::new("ϊ", 1, 0, 7),
    Among::new("ϋ", 1, 0, 20),
    Among::new("ό", 1, 0, 15),
    Among::new("ύ", 1, 0, 20),
    Among::new("ώ", 1, 0, 24),
];

const A_1: &[Among] = &[
    Among::new("σκαγια", 6, -1, 2),
    Among::new("φαγια", 5, -1, 1),
    Among::new("ολογια", 6, -1, 3),
    Among::new("σογια", 5, -1, 4),
    Among::new("τατογια", 7, -1, 5),
    Among::new("κρεατα", 6, -1, 6),
    Among::new("περατα", 6, -1, 7),
    Among::new("τερατα", 6, -1, 8),
    Among::new("γεγονοτα", 8, -1, 11),
    Among::new("καθεστωτα", 9, -1, 10),
    Among::new("φωτα", 4, -1, 9),
    Among::new("περατη", 6, -1, 7),
    Among::new("σκαγιων", 7, -1, 2),
    Among::new("φαγιων", 6, -1, 1),
    Among::new("ολογιων", 7, -1, 3),
    Among::new("σογιων", 6, -1, 4),
    Among::new("τατογιων", 8, -1, 5),
    Among::new("κρεατων", 7, -1, 6),
    Among::new("περατων", 7, -1, 7),
    Among::new("τερατων", 7, -1, 8),
    Among::new("γεγονοτων", 9, -1, 11),
    Among::new("καθεστωτων", 10, -1, 10),
    Among::new("φωτων", 5, -1, 9),
    Among::new("κρεασ", 5, -1, 6),
    Among::new("περασ", 5, -1, 7),
    Among::new("τερασ", 5, -1, 8),
    Among::new("γεγονοσ", 7, -1, 11),
    Among::new("κρεατοσ", 7, -1, 6),
    Among::new("περατοσ", 7, -1, 7),
    Among::new("τερατοσ", 7, -1, 8),
    Among::new("γεγονοτοσ", 9, -1, 11),
    Among::new("καθεστωτοσ", 10, -1, 10),
    Among::new("φωτοσ", 5, -1, 9),
    Among::new("καθεστωσ", 8, -1, 10),
    Among::new("φωσ", 3, -1, 9),
    Among::new("σκαγιου", 7, -1, 2),
    Among::new("φαγιου", 6, -1, 1),
    Among::new("ολογιου", 7, -1, 3),
    Among::new("σογιου", 6, -1, 4),
    Among::new("τατογιου", 8, -1, 5),
];

const AS_1: &[&str] = &[
    "φα",
    "σκα",
    "ολο",
    "σο",
    "τατο",
    "κρε",
    "περ",
    "τερ",
    "φω",
    "καθεστ",
    "γεγον",
];

const A_2: &[Among] = &[
    Among::new("πα", 2, -1, 1),
    Among::new("ξαναπα", 6, 0, 1),
    Among::new("επα", 3, 0, 1),
    Among::new("περιπα", 6, 0, 1),
    Among::new("αναμπα", 6, 0, 1),
    Among::new("εμπα", 4, 0, 1),
    Among::new("β", 1, -1, 2),
    Among::new("δανε", 4, -1, 1),
    Among::new("βαθυρι", 6, -1, 2),
    Among::new("βαρκ", 4, -1, 2),
    Among::new("μαρκ", 4, -1, 2),
    Among::new("λ", 1, -1, 2),
    Among::new("μ", 1, -1, 2),
    Among::new("κορν", 4, -1, 2),
    Among::new("αθρο", 4, -1, 1),
    Among::new("συναθρο", 7, 14, 1),
    Among::new("π", 1, -1, 2),
    Among::new("ιμπ", 3, 16, 2),
    Among::new("ρ", 1, -1, 2),
    Among::new("μαρ", 3, 18, 2),
    Among::new("αμπαρ", 5, 18, 2),
    Among::new("γκρ", 3, 18, 2),
    Among::new("βολβορ", 6, 18, 2),
    Among::new("γλυκορ", 6, 18, 2),
    Among::new("πιπερορ", 7, 18, 2),
    Among::new("πρ", 2, 18, 2),
    Among::new("μπρ", 3, 25, 2),
    Among::new("αρρ", 3, 18, 2),
    Among::new("γλυκυρ", 6, 18, 2),
    Among::new("πολυρ", 5, 18, 2),
    Among::new("λου", 3, -1, 2),
];

const AS_2: &[&str] = &["ι", "ιζ"];

const A_3: &[Among] = &[
    Among::new("ιζα", 3, -1, 1),
    Among::new("ιζε", 3, -1, 1),
    Among::new("ιζαμε", 5, -1, 1),
    Among::new("ιζουμε", 6, -1, 1),
    Among::new("ιζανε", 5, -1, 1),
    Among::new("ιζουνε", 6, -1, 1),
    Among::new("ιζατε", 5, -1, 1),
    Among::new("ιζετε", 5, -1, 1),
    Among::new("ιζει", 4, -1, 1),
    Among::new("ιζαν", 4, -1, 1),
    Among::new("ιζουν", 5, -1, 1),
    Among::new("ιζεσ", 4, -1, 1),
    Among::new("ιζεισ", 5, -1, 1),
    Among::new("ιζω", 3, -1, 1),
];

const A_4: &[Among] = &[
    Among::new("βι", 2, -1, 1),
    Among::new("λι", 2, -1, 1),
    Among::new("αλ", 2, -1, 1),
    Among::new("εν", 2, -1, 1),
    Among::new("σ", 1, -1, 1),
    Among::new("χ", 1, -1, 1),
    Among::new("υψ", 2, -1, 1),
    Among::new("ζω", 2, -1, 1),
];

const A_5: &[Among] = &[
    Among::new("ωθηκα", 5, -1, 1),
    Among::new("ωθηκε", 5, -1, 1),
    Among::new("ωθηκαμε", 7, -1, 1),
    Among::new("ωθηκανε", 7, -1, 1),
    Among::new("ωθηκατε", 7, -1, 1),
    Among::new("ωθηκαν", 6, -1, 1),
    Among::new("ωθηκεσ", 6, -1, 1),
];

const A_6: &[Among] = &[
    Among::new("ξαναπα", 6, -1, 1),
    Among::new("επα", 3, -1, 1),
    Among::new("περιπα", 6, -1, 1),
    Among::new("αναμπα", 6, -1, 1),
    Among::new("εμπα", 4, -1, 1),
    Among::new("χαρτοπα", 7, -1, 1),
    Among::new("εξαρχα", 6, -1, 1),
    Among::new("γε", 2, -1, 2),
    Among::new("γκε", 3, -1, 2),
    Among::new("κλε", 3, -1, 1),
    Among::new("εκλε", 4, 9, 1),
    Among::new("απεκλε", 6, 10, 1),
    Among::new("αποκλε", 6, 9, 1),
    Among::new("εσωκλε", 6, 9, 1),
    Among::new("δανε", 4, -1, 1),
    Among::new("πε", 2, -1, 1),
    Among::new("επε", 3, 15, 1),
    Among::new("μετεπε", 6, 16, 1),
    Among::new("εσε", 3, -1, 1),
    Among::new("γκ", 2, -1, 2),
    Among::new("μ", 1, -1, 2),
    Among::new("πουκαμ", 6, 20, 2),
    Among::new("κομ", 3, 20, 2),
    Among::new("αν", 2, -1, 2),
    Among::new("ολο", 3, -1, 2),
    Among::new("αθρο", 4, -1, 1),
    Among::new("συναθρο", 7, 25, 1),
    Among::new("π", 1, -1, 2),
    Among::new("λαρ", 3, -1, 2),
    Among::new("δημοκρατ", 8, -1, 2),
    Among::new("αφ", 2, -1, 2),
    Among::new("γιγαντοαφ", 9, 30, 2),
];

const AS_6: &[&str] = &["ι", "ισ"];

const A_7: &[Among] = &[
    Among::new("ισα", 3, -1, 1),
    Among::new("ισαμε", 5, -1, 1),
    Among::new("ισανε", 5, -1, 1),
    Among::new("ισε", 3, -1, 1),
    Among::new("ισατε", 5, -1, 1),
    Among::new("ισαν", 4, -1, 1),
    Among::new("ισεσ", 4, -1, 1),
];

const A_8: &[Among] = &[
    Among::new("ξαναπα", 6, -1, 1),
    Among::new("επα", 3, -1, 1),
    Among::new("περιπα", 6, -1, 1),
    Among::new("αναμπα", 6, -1, 1),
    Among::new("εμπα", 4, -1, 1),
    Among::new("χαρτοπα", 7, -1, 1),
    Among::new("εξαρχα", 6, -1, 1),
    Among::new("κλε", 3, -1, 1),
    Among::new("εκλε", 4, 7, 1),
    Among::new("απεκλε", 6, 8, 1),
    Among::new("αποκλε", 6, 7, 1),
    Among::new("εσωκλε", 6, 7, 1),
    Among::new("δανε", 4, -1, 1),
    Among::new("πε", 2, -1, 1),
    Among::new("επε", 3, 13, 1),
    Among::new("μετεπε", 6, 14, 1),
    Among::new("εσε", 3, -1, 1),
    Among::new("αθρο", 4, -1, 1),
    Among::new("συναθρο", 7, 17, 1),
];

const A_9: &[Among] = &[
    Among::new("ισουμε", 6, -1, 1),
    Among::new("ισουνε", 6, -1, 1),
    Among::new("ισετε", 5, -1, 1),
    Among::new("ισει", 4, -1, 1),
    Among::new("ισουν", 5, -1, 1),
    Among::new("ισεισ", 5, -1, 1),
    Among::new("ισω", 3, -1, 1),
];

const A_10: &[Among] = &[
    Among::new("ατα", 3, -1, 2),
    Among::new("φα", 2, -1, 2),
    Among::new("ηφα", 3, 1, 2),
    Among::new("μεγ", 3, -1, 2),
    Among::new("λυγ", 3, -1, 2),
    Among::new("ηδ", 2, -1, 2),
    Among::new("κλε", 3, -1, 1),
    Among::new("εσωκλε", 6, 6, 1),
    Among::new("πλε", 3, -1, 1),
    Among::new("δανε", 4, -1, 1),
    Among::new("σε", 2, -1, 1),
    Among::new("ασε", 3, 10, 1),
    Among::new("καθ", 3, -1, 2),
    Among::new("εχθ", 3, -1, 2),
    Among::new("κακ", 3, -1, 2),
    Among::new("μακ", 3, -1, 2),
    Among::new("σκ", 2, -1, 2),
    Among::new("φιλ", 3, -1, 2),
    Among::new("κυλ", 3, -1, 2),
    Among::new("μ", 1, -1, 2),
    Among::new("γεμ", 3, 19, 2),
    Among::new("αχν", 3, -1, 2),
    Among::new("συναθρο", 7, -1, 1),
    Among::new("π", 1, -1, 2),
    Among::new("απ", 2, 23, 2),
    Among::new("εμπ", 3, 23, 2),
    Among::new("ευπ", 3, 23, 2),
    Among::new("αρ", 2, -1, 2),
    Among::new("αορ", 3, -1, 2),
    Among::new("γυρ", 3, -1, 2),
    Among::new("χρ", 2, -1, 2),
    Among::new("χωρ", 3, -1, 2),
    Among::new("κτ", 2, -1, 2),
    Among::new("ακτ", 3, 32, 2),
    Among::new("χτ", 2, -1, 2),
    Among::new("αχτ", 3, 34, 2),
    Among::new("ταχ", 3, -1, 2),
    Among::new("σχ", 2, -1, 2),
    Among::new("ασχ", 3, 37, 2),
    Among::new("υψ", 2, -1, 2),
];

const AS_10: &[&str] = &["ι", "ιστ"];

const A_11: &[Among] = &[
    Among::new("ιστα", 4, -1, 1),
    Among::new("ιστε", 4, -1, 1),
    Among::new("ιστη", 4, -1, 1),
    Among::new("ιστοι", 5, -1, 1),
    Among::new("ιστων", 5, -1, 1),
    Among::new("ιστο", 4, -1, 1),
    Among::new("ιστεσ", 5, -1, 1),
    Among::new("ιστησ", 5, -1, 1),
    Among::new("ιστοσ", 5, -1, 1),
    Among::new("ιστουσ", 6, -1, 1),
    Among::new("ιστου", 5, -1, 1),
];

const A_12: &[Among] = &[
    Among::new("εγκλε", 5, -1, 1),
    Among::new("αποκλε", 6, -1, 1),
    Among::new("δανε", 4, -1, 2),
    Among::new("αντιδανε", 8, 2, 2),
    Among::new("σε", 2, -1, 1),
    Among::new("μετασε", 6, 4, 1),
    Among::new("μικροσε", 7, 4, 1),
];

const AS_12: &[&str] = &["ισμ", "ι"];

const A_13: &[Among] = &[
    Among::new("ατομικ", 6, -1, 2),
    Among::new("εθνικ", 5, -1, 4),
    Among::new("τοπικ", 5, -1, 7),
    Among::new("εκλεκτικ", 8, -1, 5),
    Among::new("σκεπτικ", 7, -1, 6),
    Among::new("γνωστικ", 7, -1, 3),
    Among::new("αγνωστικ", 8, 5, 1),
    Among::new("αλεξανδριν", 10, -1, 8),
    Among::new("θεατριν", 7, -1, 10),
    Among::new("βυζαντιν", 8, -1, 9),
];

const AS_13: &[&str] = &[
    "αγνωστ",
    "ατομ",
    "γνωστ",
    "εθν",
    "εκλεκτ",
    "σκεπτ",
    "τοπ",
    "αλεξανδρ",
    "βυζαντ",
    "θεατρ",
];

const A_14: &[Among] = &[
    Among::new("ισμοι", 5, -1, 1),
    Among::new("ισμων", 5, -1, 1),
    Among::new("ισμο", 4, -1, 1),
    Among::new("ισμοσ", 5, -1, 1),
    Among::new("ισμουσ", 6, -1, 1),
    Among::new("ισμου", 5, -1, 1),
];

const A_15: &[Among] = &[Among::new("σ", 1, -1, 1), Among::new("χ", 1, -1, 1)];

const A_16: &[Among] = &[
    Among::new("ουδακια", 7, -1, 1),
    Among::new("αρακια", 6, -1, 1),
    Among::new("ουδακι", 6, -1, 1),
    Among::new("αρακι", 5, -1, 1),
];

const A_17: &[Among] = &[
    Among::new("β", 1, -1, 2),
    Among::new("βαμβ", 4, 0, 1),
    Among::new("σλοβ", 4, 0, 1),
    Among::new("τσεχοσλοβ", 9, 2, 1),
    Among::new("καρδ", 4, -1, 2),
    Among::new("ζ", 1, -1, 2),
    Among::new("τζ", 2, 5, 1),
    Among::new("κ", 1, -1, 1),
    Among::new("καπακ", 5, 7, 1),
    Among::new("σοκ", 3, 7, 1),
    Among::new("σκ", 2, 7, 1),
    Among::new("βαλ", 3, -1, 2),
    Among::new("μαλ", 3, -1, 1),
    Among::new("γλ", 2, -1, 2),
    Among::new("τριπολ", 6, -1, 2),
    Among::new("πλ", 2, -1, 1),
    Among::new("λουλ", 4, -1, 1),
    Among::new("φυλ", 3, -1, 1),
    Among::new("καιμ", 4, -1, 1),
    Among::new("κλιμ", 4, -1, 1),
    Among::new("φαρμ", 4, -1, 1),
    Among::new("γιαν", 4, -1, 2),
    Among::new("σπαν", 4, -1, 1),
    Among::new("ηγουμεν", 7, -1, 2),
    Among::new("κον", 3, -1, 1),
    Among::new("μακρυν", 6, -1, 2),
    Among::new("π", 1, -1, 2),
    Among::new("κατραπ", 6, 26, 1),
    Among::new("ρ", 1, -1, 1),
    Among::new("βρ", 2, 28, 1),
    Among::new("λαβρ", 4, 29, 1),
    Among::new("αμβρ", 4, 29, 1),
    Among::new("μερ", 3, 28, 1),
    Among::new("πατερ", 5, 28, 2),
    Among::new("ανθρ", 4, 28, 1),
    Among::new("κορ", 3, 28, 1),
    Among::new("σ", 1, -1, 1),
    Among::new("ναγκασ", 6, 36, 1),
    Among::new("τοσ", 3, 36, 2),
    Among::new("μουστ", 5, -1, 1),
    Among::new("ρυ", 2, -1, 1),
    Among::new("φ", 1, -1, 1),
    Among::new("σφ", 2, 41, 1),
    Among::new("αλισφ", 5, 42, 1),
    Among::new("νυφ", 3, 41, 2),
    Among::new("χ", 1, -1, 1),
];

const AS_17: &[&str] = &["ακ", "ιτσ"];

const A_18: &[Among] = &[
    Among::new("ακια", 4, -1, 1),
    Among::new("αρακια", 6, 0, 1),
    Among::new("ιτσα", 4, -1, 1),
    Among::new("ακι", 3, -1, 1),
    Among::new("αρακι", 5, 3, 1),
    Among::new("ιτσων", 5, -1, 1),
    Among::new("ιτσασ", 5, -1, 1),
    Among::new("ιτσεσ", 5, -1, 1),
];

const A_19: &[Among] = &[
    Among::new("ψαλ", 3, -1, 1),
    Among::new("αιφν", 4, -1, 1),
    Among::new("ολο", 3, -1, 1),
    Among::new("ιρ", 2, -1, 1),
];

const A_20: &[Among] = &[Among::new("ε", 1, -1, 1), Among::new("παιχν", 5, -1, 1)];

const A_21: &[Among] = &[
    Among::new("ιδια", 4, -1, 1),
    Among::new("ιδιων", 5, -1, 1),
    Among::new("ιδιο", 4, -1, 1),
];

const A_22: &[Among] = &[
    Among::new("ιβ", 2, -1, 1),
    Among::new("δ", 1, -1, 1),
    Among::new("φραγκ", 5, -1, 1),
    Among::new("λυκ", 3, -1, 1),
    Among::new("οβελ", 4, -1, 1),
    Among::new("μην", 3, -1, 1),
    Among::new("ρ", 1, -1, 1),
];

const A_23: &[Among] = &[
    Among::new("ισκε", 4, -1, 1),
    Among::new("ισκο", 4, -1, 1),
    Among::new("ισκοσ", 5, -1, 1),
    Among::new("ισκου", 5, -1, 1),
];

const A_24: &[Among] = &[Among::new("αδων", 4, -1, 1), Among::new("αδεσ", 4, -1, 1)];

const A_25: &[Among] = &[
    Among::new("γιαγι", 5, -1, -1),
    Among::new("θει", 3, -1, -1),
    Among::new("οκ", 2, -1, -1),
    Among::new("μαμ", 3, -1, -1),
    Among::new("μαν", 3, -1, -1),
    Among::new("μπαμπ", 5, -1, -1),
    Among::new("πεθερ", 5, -1, -1),
    Among::new("πατερ", 5, -1, -1),
    Among::new("κυρ", 3, -1, -1),
    Among::new("νταντ", 5, -1, -1),
];

const A_26: &[Among] = &[Among::new("εδων", 4, -1, 1), Among::new("εδεσ", 4, -1, 1)];

const A_27: &[Among] = &[
    Among::new("μιλ", 3, -1, 1),
    Among::new("δαπ", 3, -1, 1),
    Among::new("γηπ", 3, -1, 1),
    Among::new("ιπ", 2, -1, 1),
    Among::new("εμπ", 3, -1, 1),
    Among::new("οπ", 2, -1, 1),
    Among::new("κρασπ", 5, -1, 1),
    Among::new("υπ", 2, -1, 1),
];

const A_28: &[Among] = &[Among::new("ουδων", 5, -1, 1), Among::new("ουδεσ", 5, -1, 1)];

const A_29: &[Among] = &[
    Among::new("τραγ", 4, -1, 1),
    Among::new("φε", 2, -1, 1),
    Among::new("καλιακ", 6, -1, 1),
    Among::new("αρκ", 3, -1, 1),
    Among::new("σκ", 2, -1, 1),
    Among::new("πεταλ", 5, -1, 1),
    Among::new("βελ", 3, -1, 1),
    Among::new("λουλ", 4, -1, 1),
    Among::new("φλ", 2, -1, 1),
    Among::new("χν", 2, -1, 1),
    Among::new("πλεξ", 4, -1, 1),
    Among::new("σπ", 2, -1, 1),
    Among::new("φρ", 2, -1, 1),
    Among::new("σ", 1, -1, 1),
    Among::new("λιχ", 3, -1, 1),
];

const A_30: &[Among] = &[Among::new("εων", 3, -1, 1), Among::new("εωσ", 3, -1, 1)];

const A_31: &[Among] = &[
    Among::new("δ", 1, -1, 1),
    Among::new("ιδ", 2, 0, 1),
    Among::new("θ", 1, -1, 1),
    Among::new("γαλ", 3, -1, 1),
    Among::new("ελ", 2, -1, 1),
    Among::new("ν", 1, -1, 1),
    Among::new("π", 1, -1, 1),
    Among::new("παρ", 3, -1, 1),
];

const A_32: &[Among] = &[
    Among::new("ια", 2, -1, 1),
    Among::new("ιων", 3, -1, 1),
    Among::new("ιου", 3, -1, 1),
];

const A_33: &[Among] = &[
    Among::new("ικα", 3, -1, 1),
    Among::new("ικων", 4, -1, 1),
    Among::new("ικο", 3, -1, 1),
    Among::new("ικου", 4, -1, 1),
];

const A_34: &[Among] = &[
    Among::new("αδ", 2, -1, 1),
    Among::new("συναδ", 5, 0, 1),
    Among::new("καταδ", 5, 0, 1),
    Among::new("αντιδ", 5, -1, 1),
    Among::new("ενδ", 3, -1, 1),
    Among::new("φυλοδ", 5, -1, 1),
    Among::new("υποδ", 4, -1, 1),
    Among::new("πρωτοδ", 6, -1, 1),
    Among::new("εξωδ", 4, -1, 1),
    Among::new("ηθ", 2, -1, 1),
    Among::new("ανηθ", 4, 9, 1),
    Among::new("ξικ", 3, -1, 1),
    Among::new("αλ", 2, -1, 1),
    Among::new("αμμοχαλ", 7, 12, 1),
    Among::new("συνομηλ", 7, -1, 1),
    Among::new("μπολ", 4, -1, 1),
    Among::new("μουλ", 4, -1, 1),
    Among::new("τσαμ", 4, -1, 1),
    Among::new("βρωμ", 4, -1, 1),
    Among::new("αμαν", 4, -1, 1),
    Among::new("μπαν", 4, -1, 1),
    Among::new("καλλιν", 6, -1, 1),
    Among::new("ποστελν", 7, -1, 1),
    Among::new("φιλον", 5, -1, 1),
    Among::new("καλπ", 4, -1, 1),
    Among::new("γερ", 3, -1, 1),
    Among::new("χασ", 3, -1, 1),
    Among::new("μποσ", 4, -1, 1),
    Among::new("πλιατσ", 6, -1, 1),
    Among::new("πετσ", 4, -1, 1),
    Among::new("πιτσ", 4, -1, 1),
    Among::new("φυσ", 3, -1, 1),
    Among::new("μπαγιατ", 7, -1, 1),
    Among::new("νιτ", 3, -1, 1),
    Among::new("πικαντ", 6, -1, 1),
    Among::new("σερτ", 4, -1, 1),
];

const A_35: &[Among] = &[
    Among::new("αγαμε", 5, -1, 1),
    Among::new("ηκαμε", 5, -1, 1),
    Among::new("ηθηκαμε", 7, 1, 1),
    Among::new("ησαμε", 5, -1, 1),
    Among::new("ουσαμε", 6, -1, 1),
];

const A_36: &[Among] = &[
    Among::new("βουβ", 4, -1, 1),
    Among::new("ξεθ", 3, -1, 1),
    Among::new("πεθ", 3, -1, 1),
    Among::new("αποθ", 4, -1, 1),
    Among::new("αποκ", 4, -1, 1),
    Among::new("ουλ", 3, -1, 1),
    Among::new("αναπ", 4, -1, 1),
    Among::new("πικρ", 4, -1, 1),
    Among::new("ποτ", 3, -1, 1),
    Among::new("αποστ", 5, -1, 1),
    Among::new("χ", 1, -1, 1),
    Among::new("σιχ", 3, 10, 1),
];

const A_37: &[Among] = &[Among::new("τρ", 2, -1, 1), Among::new("τσ", 2, -1, 1)];

const A_38: &[Among] = &[
    Among::new("αγανε", 5, -1, 1),
    Among::new("ηκανε", 5, -1, 1),
    Among::new("ηθηκανε", 7, 1, 1),
    Among::new("ησανε", 5, -1, 1),
    Among::new("ουσανε", 6, -1, 1),
    Among::new("οντανε", 6, -1, 1),
    Among::new("ιοντανε", 7, 5, 1),
    Among::new("ουντανε", 7, -1, 1),
    Among::new("ιουντανε", 8, 7, 1),
    Among::new("οτανε", 5, -1, 1),
    Among::new("ιοτανε", 6, 9, 1),
];

const A_39: &[Among] = &[
    Among::new("ταβ", 3, -1, 1),
    Among::new("νταβ", 4, 0, 1),
    Among::new("ψηλοταβ", 7, 0, 1),
    Among::new("λιβ", 3, -1, 1),
    Among::new("κλιβ", 4, 3, 1),
    Among::new("ξηροκλιβ", 8, 4, 1),
    Among::new("γ", 1, -1, 1),
    Among::new("αγ", 2, 6, 1),
    Among::new("τραγ", 4, 7, 1),
    Among::new("τσαγ", 4, 7, 1),
    Among::new("αθιγγ", 5, 6, 1),
    Among::new("τσιγγ", 5, 6, 1),
    Among::new("ατσιγγ", 6, 11, 1),
    Among::new("στεγ", 4, 6, 1),
    Among::new("απηγ", 4, 6, 1),
    Among::new("σιγ", 3, 6, 1),
    Among::new("ανοργ", 5, 6, 1),
    Among::new("ενοργ", 5, 6, 1),
    Among::new("καλπουζ", 7, -1, 1),
    Among::new("θ", 1, -1, 1),
    Among::new("μωαμεθ", 6, 19, 1),
    Among::new("πιθ", 3, 19, 1),
    Among::new("απιθ", 4, 21, 1),
    Among::new("δεκ", 3, -1, 1),
    Among::new("πελεκ", 5, -1, 1),
    Among::new("ικ", 2, -1, 1),
    Among::new("ανικ", 4, 25, 1),
    Among::new("βουλκ", 5, -1, 1),
    Among::new("βασκ", 4, -1, 1),
    Among::new("βραχυκ", 6, -1, 1),
    Among::new("γαλ", 3, -1, 1),
    Among::new("καταγαλ", 7, 30, 1),
    Among::new("ολογαλ", 6, 30, 1),
    Among::new("βαθυγαλ", 7, 30, 1),
    Among::new("μελ", 3, -1, 1),
    Among::new("καστελ", 6, -1, 1),
    Among::new("πορτολ", 6, -1, 1),
    Among::new("πλ", 2, -1, 1),
    Among::new("διπλ", 4, 37, 1),
    Among::new("λαοπλ", 5, 37, 1),
    Among::new("ψυχοπλ", 6, 37, 1),
    Among::new("ουλ", 3, -1, 1),
    Among::new("μ", 1, -1, 1),
    Among::new("ολιγοδαμ", 8, 42, 1),
    Among::new("μουσουλμ", 8, 42, 1),
    Among::new("δραδουμ", 7, 42, 1),
    Among::new("βραχμ", 5, 42, 1),
    Among::new("ν", 1, -1, 1),
    Among::new("αμερικαν", 8, 47, 1),
    Among::new("π", 1, -1, 1),
    Among::new("αδαπ", 4, 49, 1),
    Among::new("χαμηλοδαπ", 9, 49, 1),
    Among::new("πολυδαπ", 7, 49, 1),
    Among::new("κοπ", 3, 49, 1),
    Among::new("υποκοπ", 6, 53, 1),
    Among::new("τσοπ", 4, 49, 1),
    Among::new("σπ", 2, 49, 1),
    Among::new("ερ", 2, -1, 1),
    Among::new("γερ", 3, 57, 1),
    Among::new("βετερ", 5, 57, 1),
    Among::new("λουθηρ", 6, -1, 1),
    Among::new("κορμορ", 6, -1, 1),
    Among::new("περιτρ", 6, -1, 1),
    Among::new("ουρ", 3, -1, 1),
    Among::new("σ", 1, -1, 1),
    Among::new("βασ", 3, 64, 1),
    Among::new("πολισ", 5, 64, 1),
    Among::new("σαρακατσ", 8, 64, 1),
    Among::new("θυσ", 3, 64, 1),
    Among::new("διατ", 4, -1, 1),
    Among::new("πλατ", 4, -1, 1),
    Among::new("τσαρλατ", 7, -1, 1),
    Among::new("τετ", 3, -1, 1),
    Among::new("πουριτ", 6, -1, 1),
    Among::new("σουλτ", 5, -1, 1),
    Among::new("μαιντ", 5, -1, 1),
    Among::new("ζωντ", 4, -1, 1),
    Among::new("καστ", 4, -1, 1),
    Among::new("φ", 1, -1, 1),
    Among::new("διαφ", 4, 78, 1),
    Among::new("στεφ", 4, 78, 1),
    Among::new("φωτοστεφ", 8, 80, 1),
    Among::new("περηφ", 5, 78, 1),
    Among::new("υπερηφ", 6, 82, 1),
    Among::new("κοιλαρφ", 7, 78, 1),
    Among::new("πενταρφ", 7, 78, 1),
    Among::new("ορφ", 3, 78, 1),
    Among::new("χ", 1, -1, 1),
    Among::new("αμηχ", 4, 87, 1),
    Among::new("βιομηχ", 6, 87, 1),
    Among::new("μεγλοβιομηχ", 11, 89, 1),
    Among::new("καπνοβιομηχ", 11, 89, 1),
    Among::new("μικροβιομηχ", 11, 89, 1),
    Among::new("πολυμηχ", 7, 87, 1),
    Among::new("λιχ", 3, 87, 1),
];

const A_40: &[Among] = &[
    Among::new("ενδ", 3, -1, 1),
    Among::new("συνδ", 4, -1, 1),
    Among::new("οδ", 2, -1, 1),
    Among::new("διαθ", 4, -1, 1),
    Among::new("καθ", 3, -1, 1),
    Among::new("ραθ", 3, -1, 1),
    Among::new("ταθ", 3, -1, 1),
    Among::new("τιθ", 3, -1, 1),
    Among::new("εκθ", 3, -1, 1),
    Among::new("ενθ", 3, -1, 1),
    Among::new("συνθ", 4, -1, 1),
    Among::new("ροθ", 3, -1, 1),
    Among::new("υπερθ", 5, -1, 1),
    Among::new("σθ", 2, -1, 1),
    Among::new("ευθ", 3, -1, 1),
    Among::new("αρκ", 3, -1, 1),
    Among::new("ωφελ", 4, -1, 1),
    Among::new("βολ", 3, -1, 1),
    Among::new("αιν", 3, -1, 1),
    Among::new("πον", 3, -1, 1),
    Among::new("ρον", 3, -1, 1),
    Among::new("συν", 3, -1, 1),
    Among::new("βαρ", 3, -1, 1),
    Among::new("βρ", 2, -1, 1),
    Among::new("αιρ", 3, -1, 1),
    Among::new("φορ", 3, -1, 1),
    Among::new("ευρ", 3, -1, 1),
    Among::new("πυρ", 3, -1, 1),
    Among::new("χωρ", 3, -1, 1),
    Among::new("νετ", 3, -1, 1),
    Among::new("σχ", 2, -1, 1),
];

const A_41: &[Among] = &[
    Among::new("παγ", 3, -1, 1),
    Among::new("δ", 1, -1, 1),
    Among::new("αδ", 2, 1, 1),
    Among::new("θ", 1, -1, 1),
    Among::new("αθ", 2, 3, 1),
    Among::new("τοκ", 3, -1, 1),
    Among::new("σκ", 2, -1, 1),
    Among::new("παρακαλ", 7, -1, 1),
    Among::new("σκελ", 4, -1, 1),
    Among::new("απλ", 3, -1, 1),
    Among::new("εμ", 2, -1, 1),
    Among::new("αν", 2, -1, 1),
    Among::new("βεν", 3, -1, 1),
    Among::new("βαρον", 5, -1, 1),
    Among::new("κοπ", 3, -1, 1),
    Among::new("σερπ", 4, -1, 1),
    Among::new("αβαρ", 4, -1, 1),
    Among::new("εναρ", 4, -1, 1),
    Among::new("αβρ", 3, -1, 1),
    Among::new("μπορ", 4, -1, 1),
    Among::new("θαρρ", 4, -1, 1),
    Among::new("ντρ", 3, -1, 1),
    Among::new("υ", 1, -1, 1),
    Among::new("νιφ", 3, -1, 1),
    Among::new("συρφ", 4, -1, 1),
];

const A_42: &[Among] = &[Among::new("οντασ", 5, -1, 1), Among::new("ωντασ", 5, -1, 1)];

const A_43: &[Among] = &[
    Among::new("ομαστε", 6, -1, 1),
    Among::new("ιομαστε", 7, 0, 1),
];

const A_44: &[Among] = &[
    Among::new("π", 1, -1, 1),
    Among::new("απ", 2, 0, 1),
    Among::new("ακαταπ", 6, 1, 1),
    Among::new("συμπ", 4, 0, 1),
    Among::new("ασυμπ", 5, 3, 1),
    Among::new("αμεταμφ", 7, -1, 1),
];

const A_45: &[Among] = &[
    Among::new("ζ", 1, -1, 1),
    Among::new("αλ", 2, -1, 1),
    Among::new("παρακαλ", 7, 1, 1),
    Among::new("εκτελ", 5, -1, 1),
    Among::new("μ", 1, -1, 1),
    Among::new("ξ", 1, -1, 1),
    Among::new("προ", 3, -1, 1),
    Among::new("αρ", 2, -1, 1),
    Among::new("νισ", 3, -1, 1),
];

const A_46: &[Among] = &[
    Among::new("ηθηκα", 5, -1, 1),
    Among::new("ηθηκε", 5, -1, 1),
    Among::new("ηθηκεσ", 6, -1, 1),
];

const A_47: &[Among] = &[
    Among::new("πιθ", 3, -1, 1),
    Among::new("οθ", 2, -1, 1),
    Among::new("ναρθ", 4, -1, 1),
    Among::new("σκουλ", 5, -1, 1),
    Among::new("σκωλ", 4, -1, 1),
    Among::new("σφ", 2, -1, 1),
];

const A_48: &[Among] = &[
    Among::new("θ", 1, -1, 1),
    Among::new("διαθ", 4, 0, 1),
    Among::new("παρακαταθ", 9, 0, 1),
    Among::new("συνθ", 4, 0, 1),
    Among::new("προσθ", 5, 0, 1),
];

const A_49: &[Among] = &[
    Among::new("ηκα", 3, -1, 1),
    Among::new("ηκε", 3, -1, 1),
    Among::new("ηκεσ", 4, -1, 1),
];

const A_50: &[Among] = &[
    Among::new("φαγ", 3, -1, 1),
    Among::new("ληγ", 3, -1, 1),
    Among::new("φρυδ", 4, -1, 1),
    Among::new("μαντιλ", 6, -1, 1),
    Among::new("μαλλ", 4, -1, 1),
    Among::new("ομ", 2, -1, 1),
    Among::new("βλεπ", 4, -1, 1),
    Among::new("ποδαρ", 5, -1, 1),
    Among::new("κυματ", 5, -1, 1),
    Among::new("πρωτ", 4, -1, 1),
    Among::new("λαχ", 3, -1, 1),
    Among::new("πανταχ", 6, -1, 1),
];

const A_51: &[Among] = &[
    Among::new("τσα", 3, -1, 1),
    Among::new("χαδ", 3, -1, 1),
    Among::new("μεδ", 3, -1, 1),
    Among::new("λαμπιδ", 6, -1, 1),
    Among::new("δε", 2, -1, 1),
    Among::new("πλε", 3, -1, 1),
    Among::new("μεσαζ", 5, -1, 1),
    Among::new("δεσποζ", 6, -1, 1),
    Among::new("αιθ", 3, -1, 1),
    Among::new("φαρμακ", 6, -1, 1),
    Among::new("αγκ", 3, -1, 1),
    Among::new("ανηκ", 4, -1, 1),
    Among::new("λ", 1, -1, 1),
    Among::new("μ", 1, -1, 1),
    Among::new("αμ", 2, 13, 1),
    Among::new("βρομ", 4, 13, 1),
    Among::new("υποτειν", 7, -1, 1),
    Among::new("εκλιπ", 5, -1, 1),
    Among::new("ρ", 1, -1, 1),
    Among::new("ενδιαφερ", 8, 18, 1),
    Among::new("αναρρ", 5, 18, 1),
    Among::new("πατ", 3, -1, 1),
    Among::new("καθαρευ", 7, -1, 1),
    Among::new("δευτερευ", 8, -1, 1),
    Among::new("λεχ", 3, -1, 1),
];

const A_52: &[Among] = &[
    Among::new("ουσα", 4, -1, 1),
    Among::new("ουσε", 4, -1, 1),
    Among::new("ουσεσ", 5, -1, 1),
];

const A_53: &[Among] = &[
    Among::new("πελ", 3, -1, 1),
    Among::new("λλ", 2, -1, 1),
    Among::new("σμην", 4, -1, 1),
    Among::new("ρπ", 2, -1, 1),
    Among::new("πρ", 2, -1, 1),
    Among::new("φρ", 2, -1, 1),
    Among::new("χορτ", 4, -1, 1),
    Among::new("οφ", 2, -1, 1),
    Among::new("ψοφ", 3, 7, -1),
    Among::new("σφ", 2, -1, 1),
    Among::new("λοχ", 3, -1, 1),
    Among::new("ναυλοχ", 6, 10, -1),
];

const A_54: &[Among] = &[
    Among::new("αμαλλι", 6, -1, 1),
    Among::new("λ", 1, -1, 1),
    Among::new("αμαλ", 4, 1, 1),
    Among::new("μ", 1, -1, 1),
    Among::new("ουλαμ", 5, 3, 1),
    Among::new("εν", 2, -1, 1),
    Among::new("δερβεν", 6, 5, 1),
    Among::new("π", 1, -1, 1),
    Among::new("αειπ", 4, 7, 1),
    Among::new("αρτιπ", 5, 7, 1),
    Among::new("συμπ", 4, 7, 1),
    Among::new("νεοπ", 4, 7, 1),
    Among::new("κροκαλοπ", 8, 7, 1),
    Among::new("ολοπ", 4, 7, 1),
    Among::new("προσωποπ", 8, 7, 1),
    Among::new("σιδηροπ", 7, 7, 1),
    Among::new("δροσοπ", 6, 7, 1),
    Among::new("ασπ", 3, 7, 1),
    Among::new("ανυπ", 4, 7, 1),
    Among::new("ρ", 1, -1, 1),
    Among::new("ασπαρ", 5, 19, 1),
    Among::new("χαρ", 3, 19, 1),
    Among::new("αχαρ", 4, 21, 1),
    Among::new("απερ", 4, 19, 1),
    Among::new("τρ", 2, 19, 1),
    Among::new("ουρ", 3, 19, 1),
    Among::new("τ", 1, -1, 1),
    Among::new("διατ", 4, 26, 1),
    Among::new("επιτ", 4, 26, 1),
    Among::new("συντ", 4, 26, 1),
    Among::new("ομοτ", 4, 26, 1),
    Among::new("νομοτ", 5, 30, 1),
    Among::new("αποτ", 4, 26, 1),
    Among::new("υποτ", 4, 26, 1),
    Among::new("αβαστ", 5, 26, 1),
    Among::new("αιμοστ", 6, 26, 1),
    Among::new("προστ", 5, 26, 1),
    Among::new("ανυστ", 5, 26, 1),
    Among::new("ναυ", 3, -1, 1),
    Among::new("αφ", 2, -1, 1),
    Among::new("ξεφ", 3, -1, 1),
    Among::new("αδηφ", 4, -1, 1),
    Among::new("παμφ", 4, -1, 1),
    Among::new("πολυφ", 5, -1, 1),
];

const A_55: &[Among] = &[
    Among::new("αγα", 3, -1, 1),
    Among::new("αγε", 3, -1, 1),
    Among::new("αγεσ", 4, -1, 1),
];

const A_56: &[Among] = &[
    Among::new("ησα", 3, -1, 1),
    Among::new("ησε", 3, -1, 1),
    Among::new("ησου", 4, -1, 1),
];

const A_57: &[Among] = &[
    Among::new("ν", 1, -1, 1),
    Among::new("δωδεκαν", 7, 0, 1),
    Among::new("επταν", 5, 0, 1),
    Among::new("μεγαλον", 7, 0, 1),
    Among::new("ερημον", 6, 0, 1),
    Among::new("χερσον", 6, 0, 1),
];

const A_58: &[Among] = &[
    Among::new("σβ", 2, -1, 1),
    Among::new("ασβ", 3, 0, 1),
    Among::new("απλ", 3, -1, 1),
    Among::new("αειμν", 5, -1, 1),
    Among::new("χρ", 2, -1, 1),
    Among::new("αχρ", 3, 4, 1),
    Among::new("κοινοχρ", 7, 4, 1),
    Among::new("δυσχρ", 5, 4, 1),
    Among::new("ευχρ", 4, 4, 1),
    Among::new("παλιμψ", 6, -1, 1),
];

const A_59: &[Among] = &[
    Among::new("ουνε", 4, -1, 1),
    Among::new("ηθουνε", 6, 0, 1),
    Among::new("ησουνε", 6, 0, 1),
];

const A_60: &[Among] = &[
    Among::new("σπι", 3, -1, 1),
    Among::new("ν", 1, -1, 1),
    Among::new("εξων", 4, 1, 1),
    Among::new("ρ", 1, -1, 1),
    Among::new("στραβομουτσ", 11, -1, 1),
    Among::new("κακομουτσ", 9, -1, 1),
];

const A_61: &[Among] = &[
    Among::new("ουμε", 4, -1, 1),
    Among::new("ηθουμε", 6, 0, 1),
    Among::new("ησουμε", 6, 0, 1),
];

const A_62: &[Among] = &[
    Among::new("αζ", 2, -1, 1),
    Among::new("ωριοπλ", 6, -1, 1),
    Among::new("ασουσ", 5, -1, 1),
    Among::new("παρασουσ", 8, 2, 1),
    Among::new("αλλοσουσ", 8, -1, 1),
    Among::new("φ", 1, -1, 1),
    Among::new("χ", 1, -1, 1),
];

const A_63: &[Among] = &[
    Among::new("ματα", 4, -1, 1),
    Among::new("ματων", 5, -1, 1),
    Among::new("ματοσ", 5, -1, 1),
];

const A_64: &[Among] = &[
    Among::new("α", 1, -1, 1),
    Among::new("ιουμα", 5, 0, 1),
    Among::new("ομουνα", 6, 0, 1),
    Among::new("ιομουνα", 7, 2, 1),
    Among::new("οσουνα", 6, 0, 1),
    Among::new("ιοσουνα", 7, 4, 1),
    Among::new("ε", 1, -1, 1),
    Among::new("αγατε", 5, 6, 1),
    Among::new("ηκατε", 5, 6, 1),
    Among::new("ηθηκατε", 7, 8, 1),
    Among::new("ησατε", 5, 6, 1),
    Among::new("ουσατε", 6, 6, 1),
    Among::new("ειτε", 4, 6, 1),
    Among::new("ηθειτε", 6, 12, 1),
    Among::new("ιεμαστε", 7, 6, 1),
    Among::new("ουμαστε", 7, 6, 1),
    Among::new("ιουμαστε", 8, 15, 1),
    Among::new("ιεσαστε", 7, 6, 1),
    Among::new("οσαστε", 6, 6, 1),
    Among::new("ιοσαστε", 7, 18, 1),
    Among::new("η", 1, -1, 1),
    Among::new("ι", 1, -1, 1),
    Among::new("αμαι", 4, 21, 1),
    Among::new("ιεμαι", 5, 21, 1),
    Among::new("ομαι", 4, 21, 1),
    Among::new("ουμαι", 5, 21, 1),
    Among::new("ασαι", 4, 21, 1),
    Among::new("εσαι", 4, 21, 1),
    Among::new("ιεσαι", 5, 27, 1),
    Among::new("αται", 4, 21, 1),
    Among::new("εται", 4, 21, 1),
    Among::new("ιεται", 5, 30, 1),
    Among::new("ονται", 5, 21, 1),
    Among::new("ουνται", 6, 21, 1),
    Among::new("ιουνται", 7, 33, 1),
    Among::new("ει", 2, 21, 1),
    Among::new("αει", 3, 35, 1),
    Among::new("ηθει", 4, 35, 1),
    Among::new("ησει", 4, 35, 1),
    Among::new("οι", 2, 21, 1),
    Among::new("αν", 2, -1, 1),
    Among::new("αγαν", 4, 40, 1),
    Among::new("ηκαν", 4, 40, 1),
    Among::new("ηθηκαν", 6, 42, 1),
    Among::new("ησαν", 4, 40, 1),
    Among::new("ουσαν", 5, 40, 1),
    Among::new("οντουσαν", 8, 45, 1),
    Among::new("ιοντουσαν", 9, 46, 1),
    Among::new("ονταν", 5, 40, 1),
    Among::new("ιονταν", 6, 48, 1),
    Among::new("ουνταν", 6, 40, 1),
    Among::new("ιουνταν", 7, 50, 1),
    Among::new("οταν", 4, 40, 1),
    Among::new("ιοταν", 5, 52, 1),
    Among::new("ομασταν", 7, 40, 1),
    Among::new("ιομασταν", 8, 54, 1),
    Among::new("οσασταν", 7, 40, 1),
    Among::new("ιοσασταν", 8, 56, 1),
    Among::new("ουν", 3, -1, 1),
    Among::new("ηθουν", 5, 58, 1),
    Among::new("ομουν", 5, 58, 1),
    Among::new("ιομουν", 6, 60, 1),
    Among::new("ησουν", 5, 58, 1),
    Among::new("οσουν", 5, 58, 1),
    Among::new("ιοσουν", 6, 63, 1),
    Among::new("ων", 2, -1, 1),
    Among::new("ηδων", 4, 65, 1),
    Among::new("ο", 1, -1, 1),
    Among::new("ασ", 2, -1, 1),
    Among::new("εσ", 2, -1, 1),
    Among::new("ηδεσ", 4, 69, 1),
    Among::new("ησεσ", 4, 69, 1),
    Among::new("ησ", 2, -1, 1),
    Among::new("εισ", 3, -1, 1),
    Among::new("ηθεισ", 5, 73, 1),
    Among::new("οσ", 2, -1, 1),
    Among::new("υσ", 2, -1, 1),
    Among::new("ουσ", 3, 76, 1),
    Among::new("υ", 1, -1, 1),
    Among::new("ου", 2, 78, 1),
    Among::new("ω", 1, -1, 1),
    Among::new("αω", 2, 80, 1),
    Among::new("ηθω", 3, 80, 1),
    Among::new("ησω", 3, 80, 1),
];

const A_65: &[Among] = &[
    Among::new("οτερ", 4, -1, 1),
    Among::new("εστερ", 5, -1, 1),
    Among::new("υτερ", 4, -1, 1),
    Among::new("ωτερ", 4, -1, 1),
    Among::new("οτατ", 4, -1, 1),
    Among::new("εστατ", 5, -1, 1),
    Among::new("υτατ", 4, -1, 1),
    Among::new("ωτατ", 4, -1, 1),
];

pub fn stem(m: &mut Machine) -> Step<bool> {
    let mut v_1: isize;
    let mut v_2: isize;
    let mut among_var: isize;
    let mut B_test1: bool;
    let mut v_3: isize;
    let mut v_4: isize;
    let mut v_5: isize;
    let mut v_6: isize;
    let mut v_7: isize;
    let mut v_8: isize;
    let mut v_9: isize;
    let mut v_10: isize;
    let mut v_11: isize;
    let mut v_12: isize;
    let mut v_13: isize;
    let mut v_14: isize;
    let mut v_15: isize;
    let mut v_16: isize;
    let mut v_17: isize;
    let mut v_18: isize;
    let mut v_19: isize;
    let mut c: isize;
    let mut v_20: isize;
    let mut v_21: isize;
    let mut v_22: isize;
    let mut v_23: isize;
    let mut v_24: isize;
    let mut v_25: isize;
    let mut v_26: isize;
    let mut v_27: isize;
    let mut v_28: isize;
    let mut v_29: isize;
    let mut v_30: isize;
    let mut v_31: isize;
    let mut v_32: isize;
    let mut v_33: isize;
    let mut v_34: isize;
    let mut v_35: isize;
    let mut v_36: isize;
    let mut v_37: isize;
    let mut v_38: isize;
    let mut v_39: isize;
    let mut v_40: isize;
    let mut v_41: isize;
    let mut v_42: isize;
    let mut v_43: isize;
    let mut v_44: isize;
    let mut v_45: isize;
    let mut v_46: isize;
    let mut v_47: isize;
    let mut v_48: isize;
    let mut v_49: isize;
    let mut v_50: isize;
    let mut v_51: isize;
    let mut v_52: isize;
    let mut v_53: isize;
    let mut v_54: isize;
    m.limit_backward = m.cursor;
    m.cursor = m.limit;
    v_1 = m.limit - m.cursor;
    'lab0_1: {
        'repeat2: loop {
            v_2 = m.limit - m.cursor;
            'lab1_3: {
                m.ket = m.cursor;
                among_var = m.find_among_b(A_0)?;
                m.bra = m.cursor;
                if among_var == 1 {
                    m.slice_from("α")?;
                } else {
                    if among_var == 2 {
                        m.slice_from("β")?;
                    } else {
                        if among_var == 3 {
                            m.slice_from("γ")?;
                        } else {
                            if among_var == 4 {
                                m.slice_from("δ")?;
                            } else {
                                if among_var == 5 {
                                    m.slice_from("ε")?;
                                } else {
                                    if among_var == 6 {
                                        m.slice_from("ζ")?;
                                    } else {
                                        if among_var == 7 {
                                            m.slice_from("η")?;
                                        } else {
                                            if among_var == 8 {
                                                m.slice_from("θ")?;
                                            } else {
                                                if among_var == 9 {
                                                    m.slice_from("ι")?;
                                                } else {
                                                    if among_var == 10 {
                                                        m.slice_from("κ")?;
                                                    } else {
                                                        if among_var == 11 {
                                                            m.slice_from("λ")?;
                                                        } else {
                                                            if among_var == 12 {
                                                                m.slice_from("μ")?;
                                                            } else {
                                                                if among_var == 13 {
                                                                    m.slice_from("ν")?;
                                                                } else {
                                                                    if among_var == 14 {
                                                                        m.slice_from("ξ")?;
                                                                    } else {
                                                                        if among_var == 15 {
                                                                            m.slice_from("ο")?;
                                                                        } else {
                                                                            if among_var == 16 {
                                                                                m.slice_from("π")?;
                                                                            } else {
                                                                                if among_var == 17 {
                                                                                    m.slice_from(
                                                                                        "ρ",
                                                                                    )?;
                                                                                } else {
                                                                                    if among_var
                                                                                        == 18
                                                                                    {
                                                                                        m.slice_from("σ")?;
                                                                                    } else {
                                                                                        if among_var
                                                                                            == 19
                                                                                        {
                                                                                            m.slice_from("τ")?;
                                                                                        } else {
                                                                                            if among_var == 20 {
m.slice_from("υ")?;
} else {
if among_var == 21 {
m.slice_from("φ")?;
} else {
if among_var == 22 {
m.slice_from("χ")?;
} else {
if among_var == 23 {
m.slice_from("ψ")?;
} else {
if among_var == 24 {
m.slice_from("ω")?;
} else {
if m.cursor <= m.limit_backward {
break 'lab1_3;
}
m.cursor -= 1;
}
}
}
}
}
                                                                                        }
                                                                                    }
                                                                                }
                                                                            }
                                                                        }
                                                                    }
                                                                }
                                                            }
                                                        }
                                                    }
                                                }
                                            }
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
                continue 'repeat2;
            }
            m.cursor = m.limit - v_2;
            break 'repeat2;
        }
    }
    m.cursor = m.limit - v_1;
    if m.len() < 3 {
        return Ok(false);
    }
    B_test1 = true;
    v_3 = m.limit - m.cursor;
    'lab0_4: {
        m.ket = m.cursor;
        among_var = m.find_among_b(A_1)?;
        if among_var == 0 {
            break 'lab0_4;
        }
        m.bra = m.cursor;
        m.slice_from(pick(AS_1, among_var - 1)?)?;
        B_test1 = false;
    }
    m.cursor = m.limit - v_3;
    v_4 = m.limit - m.cursor;
    'lab0_5: {
        m.ket = m.cursor;
        if m.find_among_b(A_3)? == 0 {
            break 'lab0_5;
        }
        m.bra = m.cursor;
        m.slice_from("")?;
        B_test1 = false;
        m.ket = m.cursor;
        m.bra = m.cursor;
        among_var = m.find_among_b(A_2)?;
        if among_var == 0 {
            break 'lab0_5;
        }
        if m.cursor > m.limit_backward {
            break 'lab0_5;
        }
        m.slice_from(pick(AS_2, among_var - 1)?)?;
    }
    m.cursor = m.limit - v_4;
    v_5 = m.limit - m.cursor;
    'lab0_6: {
        m.ket = m.cursor;
        if m.find_among_b(A_5)? == 0 {
            break 'lab0_6;
        }
        m.bra = m.cursor;
        m.slice_from("")?;
        B_test1 = false;
        m.ket = m.cursor;
        m.bra = m.cursor;
        if m.find_among_b(A_4)? == 0 {
            break 'lab0_6;
        }
        if m.cursor > m.limit_backward {
            break 'lab0_6;
        }
        m.slice_from("ων")?;
    }
    m.cursor = m.limit - v_5;
    v_6 = m.limit - m.cursor;
    'lab0_7: {
        'repeat8: {
            v_7 = m.limit - m.cursor;
            'lab1_9: {
                m.ket = m.cursor;
                if !m.eq_s_b("ισα")? {
                    break 'lab1_9;
                }
                m.bra = m.cursor;
                if m.cursor > m.limit_backward {
                    break 'lab1_9;
                }
                m.slice_from("ισ")?;
                break 'repeat8;
            }
            m.cursor = m.limit - v_7;
            m.ket = m.cursor;
        }
        if m.find_among_b(A_7)? == 0 {
            break 'lab0_7;
        }
        m.bra = m.cursor;
        m.slice_from("")?;
        B_test1 = false;
        m.ket = m.cursor;
        m.bra = m.cursor;
        among_var = m.find_among_b(A_6)?;
        if among_var == 0 {
            break 'lab0_7;
        }
        if m.cursor > m.limit_backward {
            break 'lab0_7;
        }
        m.slice_from(pick(AS_6, among_var - 1)?)?;
    }
    m.cursor = m.limit - v_6;
    v_8 = m.limit - m.cursor;
    'lab0_10: {
        m.ket = m.cursor;
        if m.find_among_b(A_9)? == 0 {
            break 'lab0_10;
        }
        m.bra = m.cursor;
        m.slice_from("")?;
        B_test1 = false;
        m.ket = m.cursor;
        m.bra = m.cursor;
        if m.find_among_b(A_8)? == 0 {
            break 'lab0_10;
        }
        if m.cursor > m.limit_backward {
            break 'lab0_10;
        }
        m.slice_from("ι")?;
    }
    m.cursor = m.limit - v_8;
    v_9 = m.limit - m.cursor;
    'lab0_11: {
        m.ket = m.cursor;
        if m.find_among_b(A_11)? == 0 {
            break 'lab0_11;
        }
        m.bra = m.cursor;
        m.slice_from("")?;
        B_test1 = false;
        m.ket = m.cursor;
        m.bra = m.cursor;
        among_var = m.find_among_b(A_10)?;
        if among_var == 0 {
            break 'lab0_11;
        }
        if m.cursor > m.limit_backward {
            break 'lab0_11;
        }
        m.slice_from(pick(AS_10, among_var - 1)?)?;
    }
    m.cursor = m.limit - v_9;
    v_10 = m.limit - m.cursor;
    'lab0_12: {
        m.ket = m.cursor;
        if m.find_among_b(A_14)? == 0 {
            break 'lab0_12;
        }
        m.bra = m.cursor;
        m.slice_from("")?;
        B_test1 = false;
        'repeat13: {
            v_11 = m.limit - m.cursor;
            'lab1_14: {
                m.ket = m.cursor;
                m.bra = m.cursor;
                among_var = m.find_among_b(A_12)?;
                if among_var == 0 {
                    break 'lab1_14;
                }
                if m.cursor > m.limit_backward {
                    break 'lab1_14;
                }
                m.slice_from(pick(AS_12, among_var - 1)?)?;
                break 'repeat13;
            }
            m.cursor = m.limit - v_11;
            m.ket = m.cursor;
            among_var = m.find_among_b(A_13)?;
            if among_var == 0 {
                break 'lab0_12;
            }
            m.bra = m.cursor;
            m.slice_from(pick(AS_13, among_var - 1)?)?;
        }
    }
    m.cursor = m.limit - v_10;
    v_12 = m.limit - m.cursor;
    'lab0_15: {
        m.ket = m.cursor;
        if m.find_among_b(A_16)? == 0 {
            break 'lab0_15;
        }
        m.bra = m.cursor;
        m.slice_from("")?;
        B_test1 = false;
        m.ket = m.cursor;
        m.bra = m.cursor;
        if m.find_among_b(A_15)? == 0 {
            break 'lab0_15;
        }
        if m.cursor > m.limit_backward {
            break 'lab0_15;
        }
        m.slice_from("αρακ")?;
    }
    m.cursor = m.limit - v_12;
    v_13 = m.limit - m.cursor;
    'lab0_16: {
        m.ket = m.cursor;
        if m.find_among_b(A_18)? == 0 {
            break 'lab0_16;
        }
        m.bra = m.cursor;
        m.slice_from("")?;
        B_test1 = false;
        'repeat17: {
            v_14 = m.limit - m.cursor;
            'lab1_18: {
                m.ket = m.cursor;
                m.bra = m.cursor;
                among_var = m.find_among_b(A_17)?;
                if among_var == 0 {
                    break 'lab1_18;
                }
                if m.cursor > m.limit_backward {
                    break 'lab1_18;
                }
                m.slice_from(pick(AS_17, among_var - 1)?)?;
                break 'repeat17;
            }
            m.cursor = m.limit - v_14;
            m.ket = m.cursor;
            m.bra = m.cursor;
            if !m.eq_s_b("κορ")? {
                break 'lab0_16;
            }
            m.slice_from("ιτσ")?;
        }
    }
    m.cursor = m.limit - v_13;
    v_15 = m.limit - m.cursor;
    'lab0_19: {
        m.ket = m.cursor;
        if m.find_among_b(A_21)? == 0 {
            break 'lab0_19;
        }
        m.bra = m.cursor;
        m.slice_from("")?;
        B_test1 = false;
        'repeat20: {
            v_16 = m.limit - m.cursor;
            'lab1_21: {
                m.ket = m.cursor;
                m.bra = m.cursor;
                if m.find_among_b(A_19)? == 0 {
                    break 'lab1_21;
                }
                if m.cursor > m.limit_backward {
                    break 'lab1_21;
                }
                m.slice_from("ιδ")?;
                break 'repeat20;
            }
            m.cursor = m.limit - v_16;
            m.ket = m.cursor;
            m.bra = m.cursor;
            if m.find_among_b(A_20)? == 0 {
                break 'lab0_19;
            }
            m.slice_from("ιδ")?;
        }
    }
    m.cursor = m.limit - v_15;
    v_17 = m.limit - m.cursor;
    'lab0_22: {
        m.ket = m.cursor;
        if m.find_among_b(A_23)? == 0 {
            break 'lab0_22;
        }
        m.bra = m.cursor;
        m.slice_from("")?;
        B_test1 = false;
        m.ket = m.cursor;
        m.bra = m.cursor;
        if m.find_among_b(A_22)? == 0 {
            break 'lab0_22;
        }
        if m.cursor > m.limit_backward {
            break 'lab0_22;
        }
        m.slice_from("ισκ")?;
    }
    m.cursor = m.limit - v_17;
    v_18 = m.limit - m.cursor;
    'lab0_23: {
        m.ket = m.cursor;
        if m.find_among_b(A_24)? == 0 {
            break 'lab0_23;
        }
        m.bra = m.cursor;
        m.slice_from("")?;
        v_19 = m.limit - m.cursor;
        'lab1_24: {
            if m.find_among_b(A_25)? == 0 {
                break 'lab1_24;
            }
            break 'lab0_23;
        }
        m.cursor = m.limit - v_19;
        c = m.cursor;
        m.insert(m.cursor, m.cursor, "αδ")?;
        m.cursor = c;
    }
    m.cursor = m.limit - v_18;
    v_20 = m.limit - m.cursor;
    'lab0_25: {
        m.ket = m.cursor;
        if m.find_among_b(A_26)? == 0 {
            break 'lab0_25;
        }
        m.bra = m.cursor;
        m.slice_from("")?;
        m.ket = m.cursor;
        m.bra = m.cursor;
        if m.find_among_b(A_27)? == 0 {
            break 'lab0_25;
        }
        m.slice_from("εδ")?;
    }
    m.cursor = m.limit - v_20;
    v_21 = m.limit - m.cursor;
    'lab0_26: {
        m.ket = m.cursor;
        if m.find_among_b(A_28)? == 0 {
            break 'lab0_26;
        }
        m.bra = m.cursor;
        m.slice_from("")?;
        m.ket = m.cursor;
        m.bra = m.cursor;
        if m.find_among_b(A_29)? == 0 {
            break 'lab0_26;
        }
        m.slice_from("ουδ")?;
    }
    m.cursor = m.limit - v_21;
    v_22 = m.limit - m.cursor;
    'lab0_27: {
        m.ket = m.cursor;
        if m.find_among_b(A_30)? == 0 {
            break 'lab0_27;
        }
        m.bra = m.cursor;
        m.slice_from("")?;
        B_test1 = false;
        m.ket = m.cursor;
        m.bra = m.cursor;
        if m.find_among_b(A_31)? == 0 {
            break 'lab0_27;
        }
        if m.cursor > m.limit_backward {
            break 'lab0_27;
        }
        m.slice_from("ε")?;
    }
    m.cursor = m.limit - v_22;
    v_23 = m.limit - m.cursor;
    'lab0_28: {
        m.ket = m.cursor;
        if m.find_among_b(A_32)? == 0 {
            break 'lab0_28;
        }
        m.bra = m.cursor;
        m.slice_from("")?;
        B_test1 = false;
        m.ket = m.cursor;
        m.bra = m.cursor;
        if !m.in_grouping_b(&G_V)? {
            break 'lab0_28;
        }
        m.slice_from("ι")?;
    }
    m.cursor = m.limit - v_23;
    v_24 = m.limit - m.cursor;
    'lab0_29: {
        m.ket = m.cursor;
        if m.find_among_b(A_33)? == 0 {
            break 'lab0_29;
        }
        m.bra = m.cursor;
        m.slice_from("")?;
        B_test1 = false;
        'repeat30: {
            v_25 = m.limit - m.cursor;
            'lab1_31: {
                m.ket = m.cursor;
                m.bra = m.cursor;
                if !m.in_grouping_b(&G_V)? {
                    break 'lab1_31;
                }
                m.slice_from("ικ")?;
                break 'repeat30;
            }
            m.cursor = m.limit - v_25;
            m.ket = m.cursor;
        }
        m.bra = m.cursor;
        if m.find_among_b(A_34)? == 0 {
            break 'lab0_29;
        }
        if m.cursor > m.limit_backward {
            break 'lab0_29;
        }
        m.slice_from("ικ")?;
    }
    m.cursor = m.limit - v_24;
    v_26 = m.limit - m.cursor;
    'lab0_32: {
        v_27 = m.limit - m.cursor;
        'lab1_33: {
            m.ket = m.cursor;
            if !m.eq_s_b("αγαμε")? {
                break 'lab1_33;
            }
            m.bra = m.cursor;
            if m.cursor > m.limit_backward {
                break 'lab1_33;
            }
            m.slice_from("αγαμ")?;
        }
        m.cursor = m.limit - v_27;
        v_28 = m.limit - m.cursor;
        'lab1_34: {
            m.ket = m.cursor;
            if m.find_among_b(A_35)? == 0 {
                break 'lab1_34;
            }
            m.bra = m.cursor;
            m.slice_from("")?;
            B_test1 = false;
        }
        m.cursor = m.limit - v_28;
        m.ket = m.cursor;
        if !m.eq_s_b("αμε")? {
            break 'lab0_32;
        }
        m.bra = m.cursor;
        m.slice_from("")?;
        B_test1 = false;
        m.ket = m.cursor;
        m.bra = m.cursor;
        if m.find_among_b(A_36)? == 0 {
            break 'lab0_32;
        }
        if m.cursor > m.limit_backward {
            break 'lab0_32;
        }
        m.slice_from("αμ")?;
    }
    m.cursor = m.limit - v_26;
    v_29 = m.limit - m.cursor;
    'lab0_35: {
        v_30 = m.limit - m.cursor;
        'lab1_36: {
            m.ket = m.cursor;
            if m.find_among_b(A_38)? == 0 {
                break 'lab1_36;
            }
            m.bra = m.cursor;
            m.slice_from("")?;
            B_test1 = false;
            m.ket = m.cursor;
            m.bra = m.cursor;
            if m.find_among_b(A_37)? == 0 {
                break 'lab1_36;
            }
            if m.cursor > m.limit_backward {
                break 'lab1_36;
            }
            m.slice_from("αγαν")?;
        }
        m.cursor = m.limit - v_30;
        m.ket = m.cursor;
        if !m.eq_s_b("ανε")? {
            break 'lab0_35;
        }
        m.bra = m.cursor;
        m.slice_from("")?;
        B_test1 = false;
        'repeat37: {
            v_31 = m.limit - m.cursor;
            'lab1_38: {
                m.ket = m.cursor;
                m.bra = m.cursor;
                if !m.in_grouping_b(&G_V2)? {
                    break 'lab1_38;
                }
                m.slice_from("αν")?;
                break 'repeat37;
            }
            m.cursor = m.limit - v_31;
            m.ket = m.cursor;
        }
        m.bra = m.cursor;
        if m.find_among_b(A_39)? == 0 {
            break 'lab0_35;
        }
        if m.cursor > m.limit_backward {
            break 'lab0_35;
        }
        m.slice_from("αν")?;
    }
    m.cursor = m.limit - v_29;
    v_32 = m.limit - m.cursor;
    'lab0_39: {
        v_33 = m.limit - m.cursor;
        'lab1_40: {
            m.ket = m.cursor;
            if !m.eq_s_b("ησετε")? {
                break 'lab1_40;
            }
            m.bra = m.cursor;
            m.slice_from("")?;
            B_test1 = false;
        }
        m.cursor = m.limit - v_33;
        m.ket = m.cursor;
        if !m.eq_s_b("ετε")? {
            break 'lab0_39;
        }
        m.bra = m.cursor;
        m.slice_from("")?;
        B_test1 = false;
        'repeat41: {
            v_34 = m.limit - m.cursor;
            'lab1_42: {
                m.ket = m.cursor;
                m.bra = m.cursor;
                if !m.in_grouping_b(&G_V2)? {
                    break 'lab1_42;
                }
                m.slice_from("ετ")?;
                break 'repeat41;
            }
            m.cursor = m.limit - v_34;
            'lab1_43: {
                m.ket = m.cursor;
                m.bra = m.cursor;
                if m.find_among_b(A_40)? == 0 {
                    break 'lab1_43;
                }
                m.slice_from("ετ")?;
                break 'repeat41;
            }
            m.cursor = m.limit - v_34;
            m.ket = m.cursor;
        }
        m.bra = m.cursor;
        if m.find_among_b(A_41)? == 0 {
            break 'lab0_39;
        }
        if m.cursor > m.limit_backward {
            break 'lab0_39;
        }
        m.slice_from("ετ")?;
    }
    m.cursor = m.limit - v_32;
    v_35 = m.limit - m.cursor;
    'lab0_44: {
        m.ket = m.cursor;
        if m.find_among_b(A_42)? == 0 {
            break 'lab0_44;
        }
        m.bra = m.cursor;
        m.slice_from("")?;
        B_test1 = false;
        'repeat45: {
            v_36 = m.limit - m.cursor;
            'lab1_46: {
                m.ket = m.cursor;
                m.bra = m.cursor;
                if !m.eq_s_b("αρχ")? {
                    break 'lab1_46;
                }
                if m.cursor > m.limit_backward {
                    break 'lab1_46;
                }
                m.slice_from("οντ")?;
                break 'repeat45;
            }
            m.cursor = m.limit - v_36;
            m.ket = m.cursor;
            m.bra = m.cursor;
            if !m.eq_s_b("κρε")? {
                break 'lab0_44;
            }
            m.slice_from("ωντ")?;
        }
    }
    m.cursor = m.limit - v_35;
    v_37 = m.limit - m.cursor;
    'lab0_47: {
        m.ket = m.cursor;
        if m.find_among_b(A_43)? == 0 {
            break 'lab0_47;
        }
        m.bra = m.cursor;
        m.slice_from("")?;
        B_test1 = false;
        m.ket = m.cursor;
        m.bra = m.cursor;
        if !m.eq_s_b("ον")? {
            break 'lab0_47;
        }
        if m.cursor > m.limit_backward {
            break 'lab0_47;
        }
        m.slice_from("ομαστ")?;
    }
    m.cursor = m.limit - v_37;
    v_38 = m.limit - m.cursor;
    'lab0_48: {
        v_39 = m.limit - m.cursor;
        'lab1_49: {
            m.ket = m.cursor;
            if !m.eq_s_b("ιεστε")? {
                break 'lab1_49;
            }
            m.bra = m.cursor;
            m.slice_from("")?;
            B_test1 = false;
            m.ket = m.cursor;
            m.bra = m.cursor;
            if m.find_among_b(A_44)? == 0 {
                break 'lab1_49;
            }
            if m.cursor > m.limit_backward {
                break 'lab1_49;
            }
            m.slice_from("ιεστ")?;
        }
        m.cursor = m.limit - v_39;
        m.ket = m.cursor;
        if !m.eq_s_b("εστε")? {
            break 'lab0_48;
        }
        m.bra = m.cursor;
        m.slice_from("")?;
        B_test1 = false;
        m.ket = m.cursor;
        m.bra = m.cursor;
        if m.find_among_b(A_45)? == 0 {
            break 'lab0_48;
        }
        if m.cursor > m.limit_backward {
            break 'lab0_48;
        }
        m.slice_from("ιεστ")?;
    }
    m.cursor = m.limit - v_38;
    v_40 = m.limit - m.cursor;
    'lab0_50: {
        v_41 = m.limit - m.cursor;
        'lab1_51: {
            m.ket = m.cursor;
            if m.find_among_b(A_46)? == 0 {
                break 'lab1_51;
            }
            m.bra = m.cursor;
            m.slice_from("")?;
            B_test1 = false;
        }
        m.cursor = m.limit - v_41;
        m.ket = m.cursor;
        if m.find_among_b(A_49)? == 0 {
            break 'lab0_50;
        }
        m.bra = m.cursor;
        m.slice_from("")?;
        B_test1 = false;
        'repeat52: {
            v_42 = m.limit - m.cursor;
            'lab1_53: {
                m.ket = m.cursor;
                m.bra = m.cursor;
                if m.find_among_b(A_47)? == 0 {
                    break 'lab1_53;
                }
                m.slice_from("ηκ")?;
                break 'repeat52;
            }
            m.cursor = m.limit - v_42;
            m.ket = m.cursor;
            m.bra = m.cursor;
            if m.find_among_b(A_48)? == 0 {
                break 'lab0_50;
            }
            if m.cursor > m.limit_backward {
                break 'lab0_50;
            }
            m.slice_from("ηκ")?;
        }
    }
    m.cursor = m.limit - v_40;
    v_43 = m.limit - m.cursor;
    'lab0_54: {
        m.ket = m.cursor;
        if m.find_among_b(A_52)? == 0 {
            break 'lab0_54;
        }
        m.bra = m.cursor;
        m.slice_from("")?;
        B_test1 = false;
        'repeat55: {
            v_44 = m.limit - m.cursor;
            'lab1_56: {
                m.ket = m.cursor;
                m.bra = m.cursor;
                if m.find_among_b(A_50)? == 0 {
                    break 'lab1_56;
                }
                m.slice_from("ουσ")?;
                break 'repeat55;
            }
            m.cursor = m.limit - v_44;
            m.ket = m.cursor;
            m.bra = m.cursor;
            if m.find_among_b(A_51)? == 0 {
                break 'lab0_54;
            }
            if m.cursor > m.limit_backward {
                break 'lab0_54;
            }
            m.slice_from("ουσ")?;
        }
    }
    m.cursor = m.limit - v_43;
    v_45 = m.limit - m.cursor;
    'lab0_57: {
        m.ket = m.cursor;
        if m.find_among_b(A_56)? == 0 {
            break 'lab0_57;
        }
        m.bra = m.cursor;
        m.slice_from("")?;
        B_test1 = false;
        m.ket = m.cursor;
        m.bra = m.cursor;
        if m.find_among_b(A_57)? == 0 {
            break 'lab0_57;
        }
        if m.cursor > m.limit_backward {
            break 'lab0_57;
        }
        m.slice_from("ησ")?;
    }
    m.cursor = m.limit - v_45;
    v_46 = m.limit - m.cursor;
    'lab0_58: {
        m.ket = m.cursor;
        if m.find_among_b(A_55)? == 0 {
            break 'lab0_58;
        }
        m.bra = m.cursor;
        m.slice_from("")?;
        B_test1 = false;
        'repeat59: {
            v_47 = m.limit - m.cursor;
            'lab1_60: {
                m.ket = m.cursor;
                m.bra = m.cursor;
                if !m.eq_s_b("κολλ")? {
                    break 'lab1_60;
                }
                m.slice_from("αγ")?;
                break 'repeat59;
            }
            m.cursor = m.limit - v_47;
            'repeat61: {
                v_48 = m.limit - m.cursor;
                'lab1_62: {
                    m.ket = m.cursor;
                    m.bra = m.cursor;
                    among_var = m.find_among_b(A_53)?;
                    if among_var == 0 {
                        break 'lab1_62;
                    }
                    if among_var == 1 {
                        m.slice_from("αγ")?;
                    }
                    break 'repeat61;
                }
                m.cursor = m.limit - v_48;
                m.ket = m.cursor;
                m.bra = m.cursor;
                if m.find_among_b(A_54)? == 0 {
                    break 'lab0_58;
                }
                if m.cursor > m.limit_backward {
                    break 'lab0_58;
                }
                m.slice_from("αγ")?;
            }
        }
    }
    m.cursor = m.limit - v_46;
    v_49 = m.limit - m.cursor;
    'lab0_63: {
        m.ket = m.cursor;
        if !m.eq_s_b("ηστε")? {
            break 'lab0_63;
        }
        m.bra = m.cursor;
        m.slice_from("")?;
        B_test1 = false;
        m.ket = m.cursor;
        m.bra = m.cursor;
        if m.find_among_b(A_58)? == 0 {
            break 'lab0_63;
        }
        if m.cursor > m.limit_backward {
            break 'lab0_63;
        }
        m.slice_from("ηστ")?;
    }
    m.cursor = m.limit - v_49;
    v_50 = m.limit - m.cursor;
    'lab0_64: {
        m.ket = m.cursor;
        if m.find_among_b(A_59)? == 0 {
            break 'lab0_64;
        }
        m.bra = m.cursor;
        m.slice_from("")?;
        B_test1 = false;
        m.ket = m.cursor;
        m.bra = m.cursor;
        if m.find_among_b(A_60)? == 0 {
            break 'lab0_64;
        }
        if m.cursor > m.limit_backward {
            break 'lab0_64;
        }
        m.slice_from("ουν")?;
    }
    m.cursor = m.limit - v_50;
    v_51 = m.limit - m.cursor;
    'lab0_65: {
        m.ket = m.cursor;
        if m.find_among_b(A_61)? == 0 {
            break 'lab0_65;
        }
        m.bra = m.cursor;
        m.slice_from("")?;
        B_test1 = false;
        m.ket = m.cursor;
        m.bra = m.cursor;
        if m.find_among_b(A_62)? == 0 {
            break 'lab0_65;
        }
        if m.cursor > m.limit_backward {
            break 'lab0_65;
        }
        m.slice_from("ουμ")?;
    }
    m.cursor = m.limit - v_51;
    v_52 = m.limit - m.cursor;
    'lab0_66: {
        v_53 = m.limit - m.cursor;
        'lab1_67: {
            m.ket = m.cursor;
            if m.find_among_b(A_63)? == 0 {
                break 'lab1_67;
            }
            m.bra = m.cursor;
            m.slice_from("μα")?;
        }
        m.cursor = m.limit - v_53;
        if !B_test1 {
            break 'lab0_66;
        }
        m.ket = m.cursor;
        if m.find_among_b(A_64)? == 0 {
            break 'lab0_66;
        }
        m.bra = m.cursor;
        m.slice_from("")?;
    }
    m.cursor = m.limit - v_52;
    v_54 = m.limit - m.cursor;
    'lab0_68: {
        m.ket = m.cursor;
        if m.find_among_b(A_65)? == 0 {
            break 'lab0_68;
        }
        m.bra = m.cursor;
        m.slice_from("")?;
    }
    m.cursor = m.limit - v_54;
    m.cursor = m.limit_backward;
    return Ok(true);
}
