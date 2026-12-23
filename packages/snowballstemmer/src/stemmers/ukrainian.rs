//! Translated from `ukrainian_stemmer.py` by `generate/translate.py`. Do not edit.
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

const G_V: Grouping = Grouping::new(0x0, &['а', 'е', 'и', 'о', 'у', 'ю', 'я', 'є', 'і', 'ї']);

const A_0: &[Among] = &[
    Among::new("ачи", 3, -1, 3),
    Among::new("учи", 3, -1, 3),
    Among::new("аючи", 4, -1, 3),
    Among::new("уючи", 4, -1, 4),
    Among::new("юючи", 4, -1, 5),
    Among::new("яючи", 4, -1, 3),
    Among::new("іючи", 4, -1, 3),
    Among::new("ячи", 3, -1, 3),
    Among::new("вши", 3, -1, 1),
    Among::new("ивши", 4, 8, 2),
    Among::new("вшись", 5, -1, 1),
    Among::new("ившись", 6, 10, 2),
];

const A_1: &[Among] = &[
    Among::new("еться", 5, -1, 1),
    Among::new("иться", 5, -1, 1),
    Among::new("аються", 6, -1, 1),
    Among::new("уються", 6, -1, 2),
    Among::new("юються", 6, -1, 3),
    Among::new("яються", 6, -1, 1),
    Among::new("ється", 5, -1, 1),
    Among::new("ається", 6, 6, 1),
    Among::new("ується", 6, 6, 2),
    Among::new("юється", 6, 6, 3),
    Among::new("яється", 6, 6, 1),
];

const AS_1: &[&str] = &["", "ув", "юв"];

const A_2: &[Among] = &[
    Among::new("сь", 2, -1, 1),
    Among::new("лась", 4, 0, 1),
    Among::new("всь", 3, 0, 1),
    Among::new("тись", 4, 0, 1),
    Among::new("ся", 2, -1, 1),
    Among::new("вся", 3, 4, 1),
    Among::new("тися", 4, 4, 1),
];

const A_3: &[Among] = &[
    Among::new("ійна", 4, -1, 1),
    Among::new("аційна", 6, 0, 1),
    Among::new("ична", 4, -1, 1),
    Among::new("ічна", 4, -1, 1),
    Among::new("уальна", 6, -1, 1),
    Among::new("іа", 2, -1, 1),
    Among::new("ійне", 4, -1, 1),
    Among::new("аційне", 6, 6, 1),
    Among::new("ичне", 4, -1, 1),
    Among::new("ічне", 4, -1, 1),
    Among::new("уальне", 6, -1, 1),
    Among::new("ійними", 6, -1, 1),
    Among::new("аційними", 8, 11, 1),
    Among::new("ичними", 6, -1, 1),
    Among::new("ічними", 6, -1, 1),
    Among::new("уальними", 8, -1, 1),
    Among::new("іями", 4, -1, 1),
    Among::new("аціями", 6, 16, 1),
    Among::new("ичностей", 8, -1, 1),
    Among::new("уальностей", 10, -1, 1),
    Among::new("ійний", 5, -1, 1),
    Among::new("аційний", 7, 20, 1),
    Among::new("ичний", 5, -1, 1),
    Among::new("ічний", 5, -1, 1),
    Among::new("уальний", 7, -1, 1),
    Among::new("ій", 2, -1, 1),
    Among::new("ійній", 5, 25, 1),
    Among::new("аційній", 7, 26, 1),
    Among::new("ичній", 5, 25, 1),
    Among::new("ічній", 5, 25, 1),
    Among::new("уальній", 7, 25, 1),
    Among::new("ацій", 4, 25, 1),
    Among::new("ійним", 5, -1, 1),
    Among::new("аційним", 7, 32, 1),
    Among::new("ичним", 5, -1, 1),
    Among::new("ічним", 5, -1, 1),
    Among::new("уальним", 7, -1, 1),
    Among::new("іям", 3, -1, 1),
    Among::new("аціям", 5, 37, 1),
    Among::new("ієм", 3, -1, 1),
    Among::new("ійного", 6, -1, 1),
    Among::new("аційного", 8, 40, 1),
    Among::new("ичного", 6, -1, 1),
    Among::new("ічного", 6, -1, 1),
    Among::new("уального", 8, -1, 1),
    Among::new("ійно", 4, -1, 1),
    Among::new("аційно", 6, 45, 1),
    Among::new("ично", 4, -1, 1),
    Among::new("ічно", 4, -1, 1),
    Among::new("уально", 6, -1, 1),
    Among::new("ійному", 6, -1, 1),
    Among::new("аційному", 8, 50, 1),
    Among::new("ичному", 6, -1, 1),
    Among::new("ічному", 6, -1, 1),
    Among::new("уальному", 8, -1, 1),
    Among::new("ійну", 4, -1, 1),
    Among::new("аційну", 6, 55, 1),
    Among::new("ичну", 4, -1, 1),
    Among::new("ічну", 4, -1, 1),
    Among::new("уальну", 6, -1, 1),
    Among::new("ійних", 5, -1, 1),
    Among::new("аційних", 7, 60, 1),
    Among::new("ичних", 5, -1, 1),
    Among::new("ічних", 5, -1, 1),
    Among::new("уальних", 7, -1, 1),
    Among::new("іях", 3, -1, 1),
    Among::new("аціях", 5, 65, 1),
    Among::new("ійність", 7, -1, 1),
    Among::new("аційність", 9, 67, 1),
    Among::new("ичність", 7, -1, 1),
    Among::new("ічність", 7, -1, 1),
    Among::new("уальність", 9, -1, 1),
    Among::new("ійною", 5, -1, 1),
    Among::new("аційною", 7, 72, 1),
    Among::new("ичною", 5, -1, 1),
    Among::new("ічною", 5, -1, 1),
    Among::new("уальною", 7, -1, 1),
    Among::new("ійністю", 7, -1, 1),
    Among::new("аційністю", 9, 77, 1),
    Among::new("ичністю", 7, -1, 1),
    Among::new("ічністю", 7, -1, 1),
    Among::new("уальністю", 9, -1, 1),
    Among::new("ією", 3, -1, 1),
    Among::new("ацією", 5, 82, 1),
    Among::new("ію", 2, -1, 1),
    Among::new("ацію", 4, 84, 1),
    Among::new("ія", 2, -1, 1),
    Among::new("ація", 4, 86, 1),
    Among::new("ійні", 4, -1, 1),
    Among::new("аційні", 6, 88, 1),
    Among::new("ичні", 4, -1, 1),
    Among::new("ічні", 4, -1, 1),
    Among::new("уальні", 6, -1, 1),
    Among::new("ійності", 7, -1, 1),
    Among::new("аційності", 9, 93, 1),
    Among::new("ичності", 7, -1, 1),
    Among::new("ічності", 7, -1, 1),
    Among::new("уальності", 9, -1, 1),
    Among::new("ійної", 5, -1, 1),
    Among::new("аційної", 7, 98, 1),
    Among::new("ичної", 5, -1, 1),
    Among::new("ічної", 5, -1, 1),
    Among::new("уальної", 7, -1, 1),
    Among::new("ії", 2, -1, 1),
    Among::new("ації", 4, 103, 1),
];

const A_4: &[Among] = &[
    Among::new("ована", 5, -1, 1),
    Among::new("увана", 5, -1, 1),
    Among::new("уча", 3, -1, 1),
    Among::new("юча", 3, -1, 1),
    Among::new("оване", 5, -1, 1),
    Among::new("уване", 5, -1, 1),
    Among::new("уче", 3, -1, 1),
    Among::new("юче", 3, -1, 1),
    Among::new("ими", 3, -1, 1),
    Among::new("іми", 3, -1, 1),
    Among::new("їми", 3, -1, 1),
    Among::new("ий", 2, -1, 1),
    Among::new("ований", 6, 11, 1),
    Among::new("уваний", 6, 11, 1),
    Among::new("учий", 4, 11, 1),
    Among::new("ючий", 4, 11, 1),
    Among::new("ій", 2, -1, 1),
    Among::new("им", 2, -1, 1),
    Among::new("ім", 2, -1, 1),
    Among::new("їм", 2, -1, 1),
    Among::new("ого", 3, -1, 1),
    Among::new("ього", 4, 20, 1),
    Among::new("овано", 5, -1, 1),
    Among::new("увано", 5, -1, 1),
    Among::new("ому", 3, -1, 1),
    Among::new("ьому", 4, 24, 1),
    Among::new("ішу", 3, -1, 1),
    Among::new("их", 2, -1, 1),
    Among::new("іх", 2, -1, 1),
    Among::new("їх", 2, -1, 1),
    Among::new("ею", 2, -1, 2),
    Among::new("ою", 2, -1, 1),
    Among::new("ьою", 3, 31, 1),
    Among::new("єю", 2, -1, 1),
    Among::new("овані", 5, -1, 1),
    Among::new("увані", 5, -1, 1),
    Among::new("учі", 3, -1, 1),
    Among::new("ючі", 3, -1, 1),
    Among::new("ої", 2, -1, 1),
    Among::new("ьої", 3, 38, 1),
];

const A_5: &[Among] = &[
    Among::new("ла", 2, -1, 10),
    Among::new("ала", 3, 0, 4),
    Among::new("ила", 3, 0, 1),
    Among::new("яла", 3, 0, 1),
    Among::new("іла", 3, 0, 1),
    Among::new("в", 1, -1, 8),
    Among::new("ав", 2, 5, 3),
    Among::new("ив", 2, 5, 3),
    Among::new("яв", 2, 5, 1),
    Among::new("ів", 2, 5, 3),
    Among::new("атиме", 5, -1, 1),
    Among::new("итиме", 5, -1, 1),
    Among::new("ятиме", 5, -1, 1),
    Among::new("ітиме", 5, -1, 1),
    Among::new("ете", 3, -1, 1),
    Among::new("ите", 3, -1, 1),
    Among::new("йте", 3, -1, 1),
    Among::new("єте", 3, -1, 1),
    Among::new("аєте", 4, 17, 1),
    Among::new("уєте", 4, 17, 6),
    Among::new("юєте", 4, 17, 7),
    Among::new("яєте", 4, 17, 1),
    Among::new("іте", 3, -1, 1),
    Among::new("ли", 2, -1, 10),
    Among::new("али", 3, 23, 4),
    Among::new("или", 3, 23, 1),
    Among::new("яли", 3, 23, 1),
    Among::new("іли", 3, 23, 1),
    Among::new("ти", 2, -1, 12),
    Among::new("ати", 3, 28, 1),
    Among::new("ити", 3, 28, 1),
    Among::new("яти", 3, 28, 5),
    Among::new("іти", 3, 28, 1),
    Among::new("й", 1, -1, 1),
    Among::new("ей", 2, 33, 2),
    Among::new("єм", 2, -1, 1),
    Among::new("ло", 2, -1, 10),
    Among::new("ало", 3, 36, 4),
    Among::new("ило", 3, 36, 1),
    Among::new("яло", 3, 36, 1),
    Among::new("іло", 3, 36, 1),
    Among::new("емо", 3, -1, 1),
    Among::new("атимемо", 7, 41, 1),
    Among::new("имо", 3, -1, 1),
    Among::new("ємо", 3, -1, 1),
    Among::new("аємо", 4, 44, 1),
    Among::new("уємо", 4, 44, 6),
    Among::new("юємо", 4, 44, 7),
    Among::new("яємо", 4, 44, 1),
    Among::new("імо", 3, -1, 1),
    Among::new("у", 1, -1, 9),
    Among::new("атиму", 5, 50, 1),
    Among::new("итиму", 5, 50, 1),
    Among::new("еш", 2, -1, 1),
    Among::new("иш", 2, -1, 1),
    Among::new("єш", 2, -1, 1),
    Among::new("аєш", 3, 55, 1),
    Among::new("уєш", 3, 55, 6),
    Among::new("юєш", 3, 55, 7),
    Among::new("яєш", 3, 55, 1),
    Among::new("ить", 3, -1, 1),
    Among::new("уть", 3, -1, 1),
    Among::new("атимуть", 7, 61, 1),
    Among::new("итимуть", 7, 61, 1),
    Among::new("ятимуть", 7, 61, 1),
    Among::new("ють", 3, -1, 1),
    Among::new("ають", 4, 65, 1),
    Among::new("ують", 4, 65, 6),
    Among::new("юють", 4, 65, 7),
    Among::new("яють", 4, 65, 1),
    Among::new("ять", 3, -1, 5),
    Among::new("їть", 3, -1, 1),
    Among::new("ю", 1, -1, 11),
    Among::new("аю", 2, 72, 1),
    Among::new("є", 1, -1, 1),
    Among::new("ає", 2, 74, 1),
    Among::new("ує", 2, 74, 6),
    Among::new("ює", 2, 74, 7),
    Among::new("яє", 2, 74, 1),
];

const A_6: &[Among] = &[
    Among::new("ість", 4, -1, 1),
    Among::new("істю", 4, -1, 1),
    Among::new("ості", 4, -1, 1),
    Among::new("істі", 4, -1, 1),
];

const A_7: &[Among] = &[
    Among::new("а", 1, -1, 3),
    Among::new("ства", 4, 0, 3),
    Among::new("цтва", 4, 0, 2),
    Among::new("ств", 3, -1, 3),
    Among::new("цтв", 3, -1, 2),
    Among::new("е", 1, -1, 3),
    Among::new("и", 1, -1, 3),
    Among::new("ами", 3, 6, 3),
    Among::new("ствами", 6, 7, 3),
    Among::new("цтвами", 6, 7, 2),
    Among::new("ями", 3, 6, 3),
    Among::new("ам", 2, -1, 3),
    Among::new("ствам", 5, 11, 3),
    Among::new("цтвам", 5, 11, 2),
    Among::new("ем", 2, -1, 3),
    Among::new("ом", 2, -1, 3),
    Among::new("ством", 5, 15, 3),
    Among::new("цтвом", 5, 15, 2),
    Among::new("ям", 2, -1, 3),
    Among::new("о", 1, -1, 3),
    Among::new("тво", 3, 19, 3),
    Among::new("ство", 4, 20, 3),
    Among::new("ству", 4, -1, 3),
    Among::new("цтву", 4, -1, 2),
    Among::new("ах", 2, -1, 3),
    Among::new("ствах", 5, 24, 3),
    Among::new("цтвах", 5, 24, 2),
    Among::new("ях", 2, -1, 3),
    Among::new("ець", 3, -1, 2),
    Among::new("істю", 4, -1, 1),
    Among::new("я", 1, -1, 3),
    Among::new("і", 1, -1, 3),
    Among::new("еві", 3, 31, 3),
    Among::new("ові", 3, 31, 3),
    Among::new("стві", 4, 31, 3),
    Among::new("цтві", 4, 31, 2),
    Among::new("ї", 1, -1, 3),
];

const AS_7: &[&str] = &["ість", "ц", ""];

const A_8: &[Among] = &[
    Among::new("ник", 3, -1, 1),
    Among::new("івник", 5, 0, 1),
    Among::new("альник", 6, 0, 1),
    Among::new("ельник", 6, 0, 1),
    Among::new("ар", 2, -1, 2),
    Among::new("яр", 2, -1, 1),
    Among::new("ач", 2, -1, 1),
];

const A_9: &[Among] = &[
    Among::new("ечка", 4, -1, 1),
    Among::new("очечка", 6, 0, 1),
    Among::new("очка", 4, -1, 1),
    Among::new("ічка", 4, -1, 1),
    Among::new("енька", 5, -1, 1),
    Among::new("есенька", 7, 4, 1),
    Among::new("онька", 5, -1, 1),
    Among::new("інька", 5, -1, 1),
    Among::new("юсінька", 7, 7, 1),
    Among::new("ісінька", 7, 7, 1),
    Among::new("ечки", 4, -1, 1),
    Among::new("очечки", 6, 10, 1),
    Among::new("очки", 4, -1, 1),
    Among::new("ічки", 4, -1, 1),
    Among::new("еньки", 5, -1, 1),
    Among::new("есеньки", 7, 14, 1),
    Among::new("оньки", 5, -1, 1),
    Among::new("іньки", 5, -1, 1),
    Among::new("юсіньки", 7, 17, 1),
    Among::new("ісіньки", 7, 17, 1),
    Among::new("ок", 2, -1, 2),
    Among::new("ечок", 4, 20, 1),
    Among::new("очечок", 6, 21, 1),
    Among::new("очок", 4, 20, 1),
    Among::new("ічок", 4, 20, 1),
    Among::new("атко", 4, -1, 1),
    Among::new("ятко", 4, -1, 1),
    Among::new("ітко", 4, -1, 1),
    Among::new("ечко", 4, -1, 1),
    Among::new("очечко", 6, 28, 1),
    Among::new("очко", 4, -1, 1),
    Among::new("ічко", 4, -1, 1),
    Among::new("енько", 5, -1, 1),
    Among::new("есенько", 7, 32, 1),
    Among::new("онько", 5, -1, 1),
    Among::new("інько", 5, -1, 1),
    Among::new("юсінько", 7, 35, 1),
    Among::new("ісінько", 7, 35, 1),
    Among::new("еньку", 5, -1, 1),
    Among::new("унь", 3, -1, 1),
    Among::new("ечкі", 4, -1, 1),
    Among::new("очечкі", 6, 40, 1),
    Among::new("очкі", 4, -1, 1),
    Among::new("ічкі", 4, -1, 1),
    Among::new("енькі", 5, -1, 1),
    Among::new("есенькі", 7, 44, 1),
    Among::new("онькі", 5, -1, 1),
    Among::new("інькі", 5, -1, 1),
    Among::new("юсінькі", 7, 47, 1),
    Among::new("ісінькі", 7, 47, 1),
];

const AS_9: &[&str] = &["", "к"];

const A_10: &[Among] = &[
    Among::new("еньк", 4, -1, 1),
    Among::new("есеньк", 6, 0, 1),
    Among::new("оньк", 4, -1, 1),
    Among::new("іньк", 4, -1, 1),
    Among::new("юсіньк", 6, 3, 1),
    Among::new("ісіньк", 6, 3, 1),
];

const A_11: &[Among] = &[
    Among::new("іннями", 6, -1, 1),
    Among::new("інням", 5, -1, 1),
    Among::new("іннях", 5, -1, 1),
    Among::new("інь", 3, -1, 1),
    Among::new("інню", 4, -1, 1),
    Among::new("іння", 4, -1, 1),
    Among::new("інні", 4, -1, 1),
];

const A_12: &[Among] = &[
    Among::new("аннями", 6, -1, 1),
    Among::new("еннями", 6, -1, 1),
    Among::new("яннями", 6, -1, 1),
    Among::new("анням", 5, -1, 1),
    Among::new("енням", 5, -1, 1),
    Among::new("янням", 5, -1, 1),
    Among::new("аннях", 5, -1, 1),
    Among::new("еннях", 5, -1, 1),
    Among::new("яннях", 5, -1, 1),
    Among::new("ань", 3, -1, 1),
    Among::new("ень", 3, -1, 1),
    Among::new("янь", 3, -1, 1),
    Among::new("анню", 4, -1, 1),
    Among::new("енню", 4, -1, 1),
    Among::new("янню", 4, -1, 1),
    Among::new("ання", 4, -1, 1),
    Among::new("ення", 4, -1, 1),
    Among::new("яння", 4, -1, 1),
    Among::new("анні", 4, -1, 1),
    Among::new("енні", 4, -1, 1),
    Among::new("янні", 4, -1, 1),
];

const A_13: &[Among] = &[
    Among::new("ов", 2, -1, 1),
    Among::new("ув", 2, -1, 1),
    Among::new("овув", 4, 1, 1),
    Among::new("юв", 2, -1, 1),
    Among::new("зьк", 3, -1, 1),
    Among::new("ськ", 3, -1, 1),
    Among::new("ізм", 3, -1, 1),
    Among::new("ан", 2, -1, 4),
    Among::new("ован", 4, 7, 1),
    Among::new("уван", 4, 7, 1),
    Among::new("юван", 4, 7, 1),
    Among::new("івн", 3, -1, 1),
    Among::new("ьн", 2, -1, 1),
    Among::new("альн", 4, 12, 3),
    Among::new("ельн", 4, 12, 2),
    Among::new("ян", 2, -1, 1),
    Among::new("уват", 4, -1, 1),
    Among::new("іст", 3, -1, 1),
    Among::new("ищ", 2, -1, 1),
];

const A_14: &[Among] = &[
    Among::new("л", 1, -1, 2),
    Among::new("н", 1, -1, 3),
    Among::new("іш", 2, -1, 1),
    Among::new("ь", 1, -1, 4),
];

const A_15: &[Among] = &[
    Among::new("агрегати", 8, -1, 96),
    Among::new("агроном", 7, -1, 49),
    Among::new("адмірала", 8, -1, 17),
    Among::new("аеродром", 8, -1, 46),
    Among::new("аеродрому", 9, 3, 46),
    Among::new("альбом", 6, -1, 39),
    Among::new("альбому", 7, 5, 39),
    Among::new("америці", 7, -1, 188),
    Among::new("амстердам", 9, -1, 60),
    Among::new("апарати", 7, -1, 79),
    Among::new("артем", 5, -1, 57),
    Among::new("архів", 5, -1, -1),
    Among::new("астрахань", 9, -1, 155),
    Among::new("астроном", 8, -1, 48),
    Among::new("африці", 6, -1, 191),
    Among::new("барабанні", 9, -1, 182),
    Among::new("березань", 8, -1, 154),
    Among::new("березень", 8, -1, 123),
    Among::new("бориспіль", 9, -1, 153),
    Among::new("ботошань", 8, -1, 156),
    Among::new("бретань", 7, -1, 166),
    Among::new("бруней", 6, -1, 112),
    Among::new("будівель", 8, -1, 144),
    Among::new("бібліотеці", 10, -1, 194),
    Among::new("біля", 4, -1, -1),
    Among::new("в'єтнам", 7, -1, 59),
    Among::new("вадим", 5, -1, 56),
    Among::new("вазі", 4, -1, 200),
    Among::new("вартостей", 9, -1, 1),
    Among::new("вартості", 8, -1, 1),
    Among::new("вартість", 8, -1, 1),
    Among::new("вартістю", 8, -1, 1),
    Among::new("вдерлися", 8, -1, 37),
    Among::new("вересень", 8, -1, 129),
    Among::new("верств", 6, -1, 29),
    Among::new("верства", 7, 34, 29),
    Among::new("верстви", 7, 34, 29),
    Among::new("верствою", 8, 34, 29),
    Among::new("верству", 7, 34, 29),
    Among::new("верстві", 7, 34, 29),
    Among::new("весь", 4, -1, -1),
    Among::new("вимерла", 7, -1, 36),
    Among::new("вимерли", 7, -1, 36),
    Among::new("виплати", 7, -1, 86),
    Among::new("виставці", 8, -1, 201),
    Among::new("витрати", 7, -1, 67),
    Among::new("вплив", 5, -1, -1),
    Among::new("втекти", 6, -1, 33),
    Among::new("втрати", 6, -1, 63),
    Among::new("відання", 7, -1, 177),
    Among::new("віданні", 7, -1, 177),
    Among::new("відстанню", 9, -1, 163),
    Among::new("відстань", 8, -1, 163),
    Among::new("відтоді", 7, -1, -1),
    Among::new("вільям", 6, -1, 54),
    Among::new("віці", 4, -1, 185),
    Among::new("гавань", 6, -1, 165),
    Among::new("галілей", 7, -1, 120),
    Among::new("гармати", 7, -1, 65),
    Among::new("генерала", 8, -1, 16),
    Among::new("генерали", 8, -1, 16),
    Among::new("геном", 5, -1, 41),
    Among::new("геному", 6, 61, 41),
    Among::new("голів", 5, -1, 145),
    Among::new("гонці", 5, -1, 211),
    Among::new("горбань", 7, -1, 173),
    Among::new("гранати", 7, -1, 91),
    Among::new("грудень", 7, -1, 131),
    Among::new("далі", 4, -1, -1),
    Among::new("данила", 6, -1, 9),
    Among::new("данило", 6, -1, 9),
    Among::new("данилом", 7, 70, 9),
    Among::new("данилу", 6, -1, 9),
    Among::new("данилі", 6, -1, 9),
    Among::new("дев'яти", 7, -1, 139),
    Among::new("демократи", 9, -1, 94),
    Among::new("день", 4, -1, 142),
    Among::new("депутати", 8, -1, 66),
    Among::new("держав", 6, -1, -1),
    Among::new("десь", 4, -1, -1),
    Among::new("десяти", 6, -1, 121),
    Among::new("десять", 6, -1, 121),
    Among::new("джованні", 8, -1, 161),
    Among::new("диплом", 6, -1, 42),
    Among::new("дисплей", 7, -1, 119),
    Among::new("дитина", 6, -1, 141),
    Among::new("дитини", 6, -1, 141),
    Among::new("дитиною", 7, -1, 141),
    Among::new("дитину", 6, -1, 141),
    Among::new("дитині", 6, -1, 141),
    Among::new("днем", 4, -1, 142),
    Among::new("дню", 3, -1, 142),
    Among::new("дня", 3, -1, 142),
    Among::new("дням", 4, 92, 142),
    Among::new("днями", 5, 93, 142),
    Among::new("днях", 4, 92, 142),
    Among::new("дні", 3, -1, 142),
    Among::new("днів", 4, 96, 142),
    Among::new("довгань", 7, -1, 174),
    Among::new("доменні", 7, -1, 176),
    Among::new("дорогоцінні", 11, -1, 180),
    Among::new("дорозі", 6, -1, 196),
    Among::new("досить", 6, -1, 32),
    Among::new("досконало", 9, -1, 15),
    Among::new("досі", 4, -1, -1),
    Among::new("дотепер", 7, -1, -1),
    Among::new("дуже", 4, -1, -1),
    Among::new("ділянці", 7, -1, 197),
    Among::new("дісней", 6, -1, 111),
    Among::new("економіці", 9, -1, 219),
    Among::new("експонати", 9, -1, 87),
    Among::new("еліти", 5, -1, 81),
    Among::new("еней", 4, -1, 113),
    Among::new("жовтень", 7, -1, 130),
    Among::new("журнали", 7, -1, 23),
    Among::new("завжди", 6, -1, -1),
    Among::new("замало", 6, -1, 12),
    Among::new("замість", 7, -1, -1),
    Among::new("запити", 6, -1, 93),
    Among::new("затоці", 6, -1, 205),
    Among::new("збірці", 6, -1, 222),
    Among::new("звідки", 6, -1, -1),
    Among::new("звідси", 6, -1, -1),
    Among::new("звідти", 6, -1, -1),
    Among::new("звіти", 5, -1, 82),
    Among::new("згодом", 6, -1, -1),
    Among::new("земель", 6, -1, 143),
    Among::new("знову", 5, -1, -1),
    Among::new("камінь", 6, -1, 136),
    Among::new("канали", 6, -1, 22),
    Among::new("кандидати", 9, -1, 76),
    Among::new("кардинала", 9, -1, 19),
    Among::new("квартали", 8, -1, 28),
    Among::new("квітень", 7, -1, 124),
    Among::new("кирила", 6, -1, 8),
    Among::new("кирило", 6, -1, 8),
    Among::new("кирилом", 7, 135, 8),
    Among::new("кирилу", 6, -1, 8),
    Among::new("київ", 4, -1, 4),
    Among::new("кладці", 6, -1, 218),
    Among::new("клей", 4, -1, 117),
    Among::new("книзі", 5, -1, 190),
    Among::new("кого", 4, -1, -1),
    Among::new("коли", 4, -1, -1),
    Among::new("колись", 6, 143, -1),
    Among::new("кому", 4, -1, -1),
    Among::new("координати", 10, -1, 74),
    Among::new("корінь", 6, -1, 137),
    Among::new("кристала", 8, -1, 26),
    Among::new("кристали", 8, -1, 26),
    Among::new("критиці", 7, -1, 224),
    Among::new("кубань", 6, -1, 167),
    Among::new("куди", 4, -1, -1),
    Among::new("кімнати", 7, -1, 71),
    Among::new("лауреати", 8, -1, 75),
    Among::new("ледь", 4, -1, -1),
    Among::new("липень", 6, -1, 127),
    Among::new("лише", 4, -1, -1),
    Among::new("лозанні", 7, -1, 162),
    Among::new("львів", 5, -1, 148),
    Among::new("людей", 5, -1, 6),
    Among::new("людина", 6, -1, 6),
    Among::new("людини", 6, -1, 6),
    Among::new("людиною", 7, -1, 6),
    Among::new("людину", 6, -1, 6),
    Among::new("людині", 6, -1, 6),
    Among::new("лізі", 4, -1, 187),
    Among::new("ліцей", 5, -1, 100),
    Among::new("мавзолей", 8, -1, 118),
    Among::new("мадам", 5, -1, 53),
    Among::new("майже", 5, -1, -1),
    Among::new("максим", 6, -1, 55),
    Among::new("мало", 4, -1, -1),
    Among::new("маргарити", 9, -1, 90),
    Among::new("маршала", 7, -1, 18),
    Among::new("масив", 5, -1, -1),
    Among::new("матей", 5, -1, 108),
    Among::new("матерію", 7, -1, 31),
    Among::new("матерія", 7, -1, 31),
    Among::new("матерією", 8, -1, 31),
    Among::new("матерії", 7, -1, 31),
    Among::new("мацей", 5, -1, 106),
    Among::new("мексиці", 7, -1, 202),
    Among::new("мельник", 7, -1, 30),
    Among::new("мельника", 8, 183, 30),
    Among::new("мельники", 8, 183, 30),
    Among::new("мельником", 9, 183, 30),
    Among::new("мельнику", 8, 183, 30),
    Among::new("мельників", 9, 183, 30),
    Among::new("метали", 6, -1, 27),
    Among::new("миколаїв", 8, -1, 151),
    Among::new("могила", 6, -1, 7),
    Among::new("могили", 6, -1, 7),
    Among::new("могилою", 7, -1, 7),
    Among::new("могилу", 6, -1, 7),
    Among::new("могилі", 6, -1, 7),
    Among::new("музей", 5, -1, 99),
    Among::new("музиці", 6, -1, 208),
    Among::new("мінерали", 8, -1, 25),
    Among::new("мініальбом", 10, -1, 40),
    Among::new("мініальбому", 11, 199, 40),
    Among::new("мішенню", 7, -1, 175),
    Among::new("мішень", 6, -1, 175),
    Among::new("напрям", 6, -1, 51),
    Among::new("напрями", 7, 203, 51),
    Among::new("науці", 5, -1, 214),
    Among::new("невдало", 7, -1, 14),
    Among::new("немало", 6, -1, 13),
    Among::new("нескінченні", 11, -1, 181),
    Among::new("нечисленні", 10, -1, 179),
    Among::new("низці", 5, -1, 217),
    Among::new("новела", 6, -1, 38),
    Among::new("новели", 6, -1, 38),
    Among::new("нічого", 6, -1, -1),
    Among::new("обкладинці", 10, -1, 226),
    Among::new("окрузі", 6, -1, 186),
    Among::new("окрім", 5, -1, -1),
    Among::new("оплати", 6, -1, 83),
    Among::new("орбіти", 6, -1, 70),
    Among::new("орфей", 5, -1, 104),
    Among::new("освіти", 6, -1, 61),
    Among::new("останню", 7, -1, 157),
    Among::new("остання", 7, -1, 157),
    Among::new("останні", 7, -1, 157),
    Among::new("осіб", 4, -1, 5),
    Among::new("осінь", 5, -1, 147),
    Among::new("п'яти", 5, -1, 138),
    Among::new("палати", 6, -1, 64),
    Among::new("плити", 5, -1, 78),
    Among::new("повноцінні", 10, -1, 184),
    Among::new("повіти", 6, -1, 92),
    Among::new("познань", 7, -1, 169),
    Among::new("поки", 4, -1, -1),
    Among::new("політиці", 8, -1, 207),
    Among::new("померла", 7, -1, 35),
    Among::new("померли", 7, -1, 35),
    Among::new("померло", 7, -1, 35),
    Among::new("померти", 7, -1, 35),
    Among::new("посів", 5, -1, -1),
    Among::new("потім", 5, -1, -1),
    Among::new("празі", 5, -1, 203),
    Among::new("практиці", 8, -1, 198),
    Among::new("препарати", 9, -1, 80),
    Among::new("привілей", 8, -1, 116),
    Among::new("прийом", 6, -1, 43),
    Among::new("прийому", 7, 244, 43),
    Among::new("пристань", 8, -1, 168),
    Among::new("присязі", 7, -1, 195),
    Among::new("притаманні", 10, -1, 178),
    Among::new("прометей", 8, -1, 107),
    Among::new("промінь", 7, -1, 135),
    Among::new("пророк", 6, -1, 140),
    Among::new("пророка", 7, 251, 140),
    Among::new("пророки", 7, 251, 140),
    Among::new("пророком", 8, 251, 140),
    Among::new("пророку", 7, 251, 140),
    Among::new("пророків", 8, 251, 140),
    Among::new("просвіти", 8, -1, 72),
    Among::new("проти", 5, -1, -1),
    Among::new("птолемей", 8, -1, 109),
    Among::new("південні", 8, -1, 158),
    Among::new("півфінали", 9, -1, 21),
    Among::new("підготовці", 10, -1, 210),
    Among::new("підйом", 6, -1, 44),
    Among::new("підйому", 7, 263, 44),
    Among::new("підтримці", 9, -1, 215),
    Among::new("разом", 5, -1, -1),
    Among::new("режим", 5, -1, 50),
    Among::new("режими", 6, 267, 50),
    Among::new("результати", 10, -1, 62),
    Among::new("республіці", 10, -1, 192),
    Among::new("ризі", 4, -1, 227),
    Among::new("розробці", 8, -1, 204),
    Among::new("році", 4, -1, 3),
    Among::new("руці", 4, -1, 221),
    Among::new("рязань", 6, -1, 170),
    Among::new("рівень", 6, -1, 132),
    Among::new("рік", 3, -1, 3),
    Among::new("річці", 5, -1, 189),
    Among::new("саме", 4, -1, -1),
    Among::new("священні", 8, -1, 160),
    Among::new("світи", 5, -1, 84),
    Among::new("себе", 4, -1, -1),
    Among::new("серпень", 7, -1, 128),
    Among::new("сибір", 5, -1, -1),
    Among::new("сигнали", 7, -1, 24),
    Among::new("синдром", 7, -1, 45),
    Among::new("синдрому", 8, 286, 45),
    Among::new("смузі", 5, -1, 193),
    Among::new("совість", 7, -1, 2),
    Among::new("совістю", 7, -1, 2),
    Among::new("совісті", 7, -1, 2),
    Among::new("солдати", 7, -1, 68),
    Among::new("сплати", 6, -1, 85),
    Among::new("справ", 5, -1, -1),
    Among::new("справді", 7, 294, -1),
    Among::new("статей", 6, -1, 97),
    Among::new("сторінці", 8, -1, 213),
    Among::new("страти", 6, -1, 73),
    Among::new("стрічці", 7, -1, 220),
    Among::new("ступінь", 7, -1, 134),
    Among::new("сьогодні", 8, -1, -1),
    Among::new("сідней", 6, -1, 110),
    Among::new("сімей", 5, -1, 98),
    Among::new("січень", 6, -1, 122),
    Among::new("тадей", 5, -1, 105),
    Among::new("тайвань", 7, -1, 164),
    Among::new("тебе", 4, -1, -1),
    Among::new("тернопіль", 9, -1, 152),
    Among::new("техніці", 7, -1, 216),
    Among::new("тоді", 4, -1, -1),
    Among::new("толстой", 7, -1, 10),
    Among::new("тому", 4, -1, -1),
    Among::new("точці", 5, -1, 206),
    Among::new("травень", 7, -1, 125),
    Among::new("треба", 5, -1, -1),
    Among::new("трійці", 6, -1, 212),
    Among::new("туди", 4, -1, -1),
    Among::new("увазі", 5, -1, 209),
    Among::new("увесь", 5, -1, -1),
    Among::new("утекти", 6, -1, 34),
    Among::new("учень", 5, -1, 133),
    Among::new("фабриці", 7, -1, 225),
    Among::new("формати", 7, -1, 95),
    Among::new("фортепіанні", 11, -1, 183),
    Among::new("футболці", 8, -1, 199),
    Among::new("фінали", 6, -1, 20),
    Among::new("хайнань", 7, -1, 172),
    Among::new("харків", 6, -1, 149),
    Among::new("хокей", 5, -1, 101),
    Among::new("цитати", 6, -1, 89),
    Among::new("чемпіонати", 10, -1, 77),
    Among::new("червень", 7, -1, 126),
    Among::new("черзі", 5, -1, 223),
    Among::new("чернігів", 8, -1, 150),
    Among::new("чимало", 6, -1, 11),
    Among::new("чому", 4, -1, -1),
    Among::new("шолом", 5, -1, 47),
    Among::new("штати", 5, -1, 69),
    Among::new("щоденні", 7, -1, 159),
    Among::new("щойно", 5, -1, -1),
    Among::new("ювілей", 6, -1, 115),
    Among::new("юньнань", 7, -1, 171),
    Among::new("євангеліє", 9, -1, 146),
    Among::new("єврей", 5, -1, 102),
    Among::new("єрусалим", 8, -1, 58),
    Among::new("інакше", 6, -1, -1),
    Among::new("інколи", 6, -1, -1),
    Among::new("іноді", 5, -1, -1),
    Among::new("іриней", 6, -1, 114),
    Among::new("іслам", 5, -1, 52),
    Among::new("іспити", 6, -1, 88),
    Among::new("ієрей", 5, -1, 103),
];

const AS_15: &[&str] = &[
    "вартост",
    "совіст",
    "рок",
    "києв",
    "особ",
    "люд",
    "могил",
    "кирил",
    "данил",
    "толст",
    "чимало",
    "замал",
    "немал",
    "невдал",
    "досконал",
    "генерал",
    "адмірал",
    "маршал",
    "кардинал",
    "фінал",
    "півфінал",
    "канал",
    "журнал",
    "сигнал",
    "мінерал",
    "кристал",
    "метал",
    "квартал",
    "верств",
    "мельник",
    "матері",
    "досить",
    "втек",
    "утек",
    "помер",
    "вимер",
    "вдер",
    "новел",
    "альбом",
    "мініальбом",
    "геном",
    "диплом",
    "прийом",
    "підйом",
    "синдром",
    "аеродром",
    "шолом",
    "астроном",
    "агроном",
    "режим",
    "напрям",
    "іслам",
    "мадам",
    "вільям",
    "максим",
    "вадим",
    "артем",
    "єрусалим",
    "в'єтнам",
    "амстердам",
    "освіт",
    "результат",
    "втрат",
    "палат",
    "гармат",
    "депутат",
    "витрат",
    "солдат",
    "штат",
    "орбіт",
    "кімнат",
    "просвіт",
    "страт",
    "координат",
    "лауреат",
    "кандидат",
    "чемпіонат",
    "плит",
    "апарат",
    "препарат",
    "еліт",
    "звіт",
    "оплат",
    "світ",
    "сплат",
    "виплат",
    "експонат",
    "іспит",
    "цитат",
    "маргарит",
    "гранат",
    "повіт",
    "запит",
    "демократ",
    "формат",
    "агрегат",
    "статт",
    "сім'",
    "музе",
    "ліце",
    "хоке",
    "євре",
    "ієре",
    "орфе",
    "таде",
    "маце",
    "промете",
    "мате",
    "птолеме",
    "сідне",
    "дісне",
    "бруне",
    "ене",
    "ірине",
    "ювіле",
    "привіле",
    "кле",
    "мавзоле",
    "диспле",
    "галіле",
    "десят",
    "січн",
    "березн",
    "квітн",
    "травн",
    "червн",
    "липн",
    "серпн",
    "вересн",
    "жовтн",
    "грудн",
    "рівн",
    "учн",
    "ступен",
    "промен",
    "камен",
    "корен",
    "п'ят",
    "дев'ят",
    "пророк",
    "діт",
    "дн",
    "земл",
    "будів",
    "голов",
    "євангел",
    "осен",
    "львов",
    "харков",
    "черніг",
    "миколаєв",
    "тернопол",
    "бориспол",
    "березан",
    "астрахан",
    "ботошан",
    "остан",
    "півден",
    "щоден",
    "священ",
    "джован",
    "лозан",
    "відстан",
    "тайван",
    "гаван",
    "бретан",
    "кубан",
    "пристан",
    "познан",
    "рязан",
    "юньнан",
    "хайнан",
    "горбан",
    "довган",
    "мішен",
    "домен",
    "відан",
    "притаман",
    "нечислен",
    "дорогоцін",
    "нескінчен",
    "барабан",
    "фортепіан",
    "повноцін",
    "вік",
    "округ",
    "ліг",
    "америк",
    "річк",
    "книг",
    "африк",
    "республік",
    "смуг",
    "бібліотек",
    "присяг",
    "дорог",
    "ділянк",
    "практик",
    "футболк",
    "ваг",
    "виставк",
    "мексик",
    "праг",
    "розробк",
    "заток",
    "точк",
    "політик",
    "музик",
    "уваг",
    "підготовк",
    "гонк",
    "трійк",
    "сторінк",
    "наук",
    "підтримк",
    "технік",
    "низк",
    "кладк",
    "економік",
    "стрічк",
    "рук",
    "збірк",
    "черг",
    "критик",
    "фабрик",
    "обкладинк",
    "риг",
];

const A_16: &[Among] = &[
    Among::new("ріг", 3, -1, 15),
    Among::new("плід", 4, -1, 11),
    Among::new("рід", 3, -1, 12),
    Among::new("хід", 3, -1, 1),
    Among::new("бік", 3, -1, 13),
    Among::new("сік", 3, -1, 16),
    Among::new("стіл", 4, -1, 6),
    Among::new("дім", 3, -1, 5),
    Among::new("бір", 3, -1, 2),
    Among::new("ріст", 4, -1, 3),
    Among::new("кіт", 3, -1, 14),
    Among::new("ніч", 3, -1, 4),
    Among::new("піч", 3, -1, 7),
    Among::new("сіль", 4, -1, 8),
    Among::new("кінь", 4, -1, 9),
    Among::new("гість", 5, -1, 10),
];

const A_17: &[Among] = &[
    Among::new("сь", 2, -1, -1),
    Among::new("лась", 4, 0, -1),
    Among::new("всь", 3, 0, -1),
    Among::new("тись", 4, 0, -1),
    Among::new("ся", 2, -1, -1),
    Among::new("вся", 3, 4, -1),
    Among::new("тися", 4, 4, -1),
];

fn r_professional(m: &mut Machine) -> Step<bool> {
    let mut among_var: isize;
    m.ket = m.cursor;
    among_var = m.find_among_b(A_8)?;
    if among_var == 0 {
        return Ok(false);
    }
    m.bra = m.cursor;
    if among_var == 1 {
        m.slice_from("")?;
    } else {
        if m.cursor <= m.limit_backward || m.char_at(m.cursor - 1)? != 'к' {
            return Ok(false);
        }
        m.cursor -= 1;
        m.slice_from("")?;
    }
    return Ok(true);
}

pub fn stem(m: &mut Machine) -> Step<bool> {
    let mut v_1: isize;
    let mut v_2: isize;
    let mut v_3: isize;
    let mut among_var: isize;
    let mut v_4: isize;
    let mut B_found_la_noun: bool;
    let mut B_found_ty_noun: bool;
    let mut v_5: isize;
    let mut v_6: isize;
    let mut v_7: isize;
    let mut v_8: isize;
    let mut v_9: isize;
    let mut B_found_diminutive: bool;
    let mut B_found_professional: bool;
    let mut B_found_ia: bool;
    let mut B_found_verb: bool;
    let mut I_pV: isize;
    let mut I_p2: isize;
    let mut v_10: isize;
    let mut v_11: isize;
    let mut v_13: isize;
    let mut v_14: isize;
    let mut v_15: isize;
    let mut v_16: isize;
    let mut v_17: isize;
    let mut v_18: isize;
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
    let mut v_35: isize;
    let mut v_36: isize;
    let mut v_37: isize;
    let mut v_38: isize;
    v_1 = m.cursor;
    'lab0_1: {
        m.bra = m.cursor;
        if !m.eq_s("най")? {
            break 'lab0_1;
        }
        m.ket = m.cursor;
        if m.cursor >= m.limit {
            break 'lab0_1;
        }
        m.slice_from("")?;
    }
    m.cursor = v_1;
    'repeat2: {
        v_2 = m.cursor;
        'lab0_3: {
            v_3 = m.cursor;
            if !m.eq_s("окремо")? {
                break 'lab0_3;
            }
            if m.cursor < m.limit {
                break 'lab0_3;
            }
            m.cursor = v_3;
            m.limit_backward = m.cursor;
            m.cursor = m.limit;
            m.ket = m.cursor;
            if m.cursor <= m.limit_backward || m.char_at(m.cursor - 1)? != 'о' {
                break 'lab0_3;
            }
            m.cursor -= 1;
            m.bra = m.cursor;
            m.slice_from("")?;
            m.cursor = m.limit_backward;
            break 'repeat2;
        }
        m.cursor = v_2;
        'lab0_4: {
            m.bra = m.cursor;
            among_var = m.find_among(A_15)?;
            if among_var == 0 {
                break 'lab0_4;
            }
            m.ket = m.cursor;
            if m.cursor < m.limit {
                break 'lab0_4;
            }
            if among_var > 0 {
                m.slice_from(pick(AS_15, among_var - 1)?)?;
            }
            break 'repeat2;
        }
        m.cursor = v_2;
        v_4 = m.cursor;
        'lab0_5: {
            m.limit_backward = m.cursor;
            m.cursor = m.limit;
            m.ket = m.cursor;
            among_var = m.find_among_b(A_16)?;
            if among_var == 0 {
                break 'lab0_5;
            }
            m.bra = m.cursor;
            if among_var == 1 {
                m.slice_from("ход")?;
            } else {
                if among_var == 2 {
                    m.slice_from("бор")?;
                } else {
                    if among_var == 3 {
                        m.slice_from("рост")?;
                    } else {
                        if among_var == 4 {
                            m.slice_from("ноч")?;
                        } else {
                            if among_var == 5 {
                                if m.cursor > m.limit_backward {
                                    break 'lab0_5;
                                }
                                m.slice_from("дом")?;
                            } else {
                                if among_var == 6 {
                                    if m.cursor > m.limit_backward {
                                        break 'lab0_5;
                                    }
                                    m.slice_from("стол")?;
                                } else {
                                    if among_var == 7 {
                                        if m.cursor > m.limit_backward {
                                            break 'lab0_5;
                                        }
                                        m.slice_from("печ")?;
                                    } else {
                                        if among_var == 8 {
                                            if m.cursor > m.limit_backward {
                                                break 'lab0_5;
                                            }
                                            m.slice_from("сол")?;
                                        } else {
                                            if among_var == 9 {
                                                if m.cursor > m.limit_backward {
                                                    break 'lab0_5;
                                                }
                                                m.slice_from("кон")?;
                                            } else {
                                                if among_var == 10 {
                                                    if m.cursor > m.limit_backward {
                                                        break 'lab0_5;
                                                    }
                                                    m.slice_from("гост")?;
                                                } else {
                                                    if among_var == 11 {
                                                        if m.cursor > m.limit_backward {
                                                            break 'lab0_5;
                                                        }
                                                        m.slice_from("плод")?;
                                                    } else {
                                                        if among_var == 12 {
                                                            if m.cursor > m.limit_backward {
                                                                break 'lab0_5;
                                                            }
                                                            m.slice_from("род")?;
                                                        } else {
                                                            if among_var == 13 {
                                                                if m.cursor > m.limit_backward {
                                                                    break 'lab0_5;
                                                                }
                                                                m.slice_from("бок")?;
                                                            } else {
                                                                if among_var == 14 {
                                                                    if m.cursor > m.limit_backward {
                                                                        break 'lab0_5;
                                                                    }
                                                                    m.slice_from("кот")?;
                                                                } else {
                                                                    if among_var == 15 {
                                                                        if m.cursor
                                                                            > m.limit_backward
                                                                        {
                                                                            break 'lab0_5;
                                                                        }
                                                                        m.slice_from("рог")?;
                                                                    } else {
                                                                        if m.cursor
                                                                            > m.limit_backward
                                                                        {
                                                                            break 'lab0_5;
                                                                        }
                                                                        m.slice_from("сок")?;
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
            m.cursor = m.limit_backward;
        }
        m.cursor = v_4;
        B_found_la_noun = false;
        B_found_ty_noun = false;
        v_5 = m.cursor;
        'lab0_6: {
            m.limit_backward = m.cursor;
            m.cursor = m.limit;
            v_6 = m.limit - m.cursor;
            'lab1_7: {
                if m.find_among_b(A_17)? == 0 {
                    m.cursor = m.limit - v_6;
                    break 'lab1_7;
                }
            }
            'repeat8: {
                v_7 = m.limit - m.cursor;
                'lab1_9: {
                    'repeat10: {
                        'lab2_11: {
                            if !m.eq_s_b("ла")? {
                                break 'lab2_11;
                            }
                            break 'repeat10;
                        }
                        'lab2_12: {
                            if !m.eq_s_b("ли")? {
                                break 'lab2_12;
                            }
                            break 'repeat10;
                        }
                        if !m.eq_s_b("ло")? {
                            break 'lab1_9;
                        }
                    }
                    'repeat13: {
                        v_8 = m.limit - m.cursor;
                        'lab2_14: {
                            if m.cursor <= m.limit_backward || m.char_at(m.cursor - 1)? != 'о' {
                                break 'lab2_14;
                            }
                            m.cursor -= 1;
                            'lab3_15: {
                                if m.cursor <= m.limit_backward || m.char_at(m.cursor - 1)? != 'р'
                                {
                                    break 'lab3_15;
                                }
                                m.cursor -= 1;
                                break 'lab2_14;
                            }
                            break 'repeat13;
                        }
                        m.cursor = m.limit - v_8;
                        'lab2_16: {
                            if m.cursor <= m.limit_backward || m.char_at(m.cursor - 1)? != 'л' {
                                break 'lab2_16;
                            }
                            m.cursor -= 1;
                            break 'repeat13;
                        }
                        m.cursor = m.limit - v_8;
                        'lab2_17: {
                            if m.cursor <= m.limit_backward || m.char_at(m.cursor - 1)? != 'т' {
                                break 'lab2_17;
                            }
                            m.cursor -= 1;
                            v_9 = m.limit - m.cursor;
                            'lab3_18: {
                                if m.cursor <= m.limit_backward || m.char_at(m.cursor - 1)? != 'с'
                                {
                                    break 'lab3_18;
                                }
                                m.cursor -= 1;
                                if m.cursor > m.limit_backward {
                                    break 'lab3_18;
                                }
                                break 'lab2_17;
                            }
                            m.cursor = m.limit - v_9;
                            break 'repeat13;
                        }
                        m.cursor = m.limit - v_8;
                        'lab2_19: {
                            if m.cursor <= m.limit_backward || m.char_at(m.cursor - 1)? != 'д' {
                                break 'lab2_19;
                            }
                            m.cursor -= 1;
                            break 'repeat13;
                        }
                        m.cursor = m.limit - v_8;
                        'lab2_20: {
                            if m.cursor <= m.limit_backward || m.char_at(m.cursor - 1)? != 'в' {
                                break 'lab2_20;
                            }
                            m.cursor -= 1;
                            break 'repeat13;
                        }
                        m.cursor = m.limit - v_8;
                        'lab2_21: {
                            if m.cursor <= m.limit_backward || m.char_at(m.cursor - 1)? != 'й' {
                                break 'lab2_21;
                            }
                            m.cursor -= 1;
                            break 'repeat13;
                        }
                        m.cursor = m.limit - v_8;
                        'lab2_22: {
                            if m.cursor <= m.limit_backward || m.char_at(m.cursor - 1)? != 'б' {
                                break 'lab2_22;
                            }
                            m.cursor -= 1;
                            break 'repeat13;
                        }
                        m.cursor = m.limit - v_8;
                        'lab2_23: {
                            if m.cursor <= m.limit_backward || m.char_at(m.cursor - 1)? != 'п' {
                                break 'lab2_23;
                            }
                            m.cursor -= 1;
                            break 'repeat13;
                        }
                        m.cursor = m.limit - v_8;
                        'lab2_24: {
                            if m.cursor <= m.limit_backward || m.char_at(m.cursor - 1)? != 'р' {
                                break 'lab2_24;
                            }
                            m.cursor -= 1;
                            break 'repeat13;
                        }
                        m.cursor = m.limit - v_8;
                        if m.cursor <= m.limit_backward || m.char_at(m.cursor - 1)? != 'е' {
                            break 'lab1_9;
                        }
                        m.cursor -= 1;
                        'lab2_25: {
                            if m.cursor <= m.limit_backward || m.char_at(m.cursor - 1)? != 'в' {
                                break 'lab2_25;
                            }
                            m.cursor -= 1;
                            break 'lab1_9;
                        }
                    }
                    B_found_la_noun = true;
                    break 'repeat8;
                }
                m.cursor = m.limit - v_7;
                if !m.eq_s_b("ти")? {
                    break 'lab0_6;
                }
                'repeat26: {
                    'lab1_27: {
                        if m.cursor <= m.limit_backward || m.char_at(m.cursor - 1)? != 'н' {
                            break 'lab1_27;
                        }
                        m.cursor -= 1;
                        break 'repeat26;
                    }
                    'lab1_28: {
                        if m.cursor <= m.limit_backward || m.char_at(m.cursor - 1)? != 'е' {
                            break 'lab1_28;
                        }
                        m.cursor -= 1;
                        break 'repeat26;
                    }
                    'lab1_29: {
                        if m.cursor <= m.limit_backward || m.char_at(m.cursor - 1)? != 'о' {
                            break 'lab1_29;
                        }
                        m.cursor -= 1;
                        break 'repeat26;
                    }
                    'lab1_30: {
                        if !m.eq_s_b("іс")? {
                            break 'lab1_30;
                        }
                        break 'repeat26;
                    }
                    'lab1_31: {
                        if !m.eq_s_b("ис")? {
                            break 'lab1_31;
                        }
                        break 'repeat26;
                    }
                    'lab1_32: {
                        if m.cursor <= m.limit_backward || m.char_at(m.cursor - 1)? != 'к' {
                            break 'lab1_32;
                        }
                        m.cursor -= 1;
                        break 'repeat26;
                    }
                    'lab1_33: {
                        if m.cursor <= m.limit_backward || m.char_at(m.cursor - 1)? != 'р' {
                            break 'lab1_33;
                        }
                        m.cursor -= 1;
                        break 'repeat26;
                    }
                    'lab1_34: {
                        if m.cursor <= m.limit_backward || m.char_at(m.cursor - 1)? != 'ш' {
                            break 'lab1_34;
                        }
                        m.cursor -= 1;
                        break 'repeat26;
                    }
                    'lab1_35: {
                        if m.cursor <= m.limit_backward || m.char_at(m.cursor - 1)? != 'ф' {
                            break 'lab1_35;
                        }
                        m.cursor -= 1;
                        break 'repeat26;
                    }
                    'lab1_36: {
                        if m.cursor <= m.limit_backward || m.char_at(m.cursor - 1)? != 'х' {
                            break 'lab1_36;
                        }
                        m.cursor -= 1;
                        break 'repeat26;
                    }
                    'lab1_37: {
                        if m.cursor <= m.limit_backward || m.char_at(m.cursor - 1)? != 'п' {
                            break 'lab1_37;
                        }
                        m.cursor -= 1;
                        break 'repeat26;
                    }
                    'lab1_38: {
                        if m.cursor <= m.limit_backward || m.char_at(m.cursor - 1)? != 'б' {
                            break 'lab1_38;
                        }
                        m.cursor -= 1;
                        break 'repeat26;
                    }
                    'lab1_39: {
                        if m.cursor <= m.limit_backward || m.char_at(m.cursor - 1)? != 'в' {
                            break 'lab1_39;
                        }
                        m.cursor -= 1;
                        break 'repeat26;
                    }
                    'lab1_40: {
                        if m.cursor <= m.limit_backward || m.char_at(m.cursor - 1)? != 'л' {
                            break 'lab1_40;
                        }
                        m.cursor -= 1;
                        break 'repeat26;
                    }
                    'lab1_41: {
                        if m.cursor <= m.limit_backward || m.char_at(m.cursor - 1)? != 'м' {
                            break 'lab1_41;
                        }
                        m.cursor -= 1;
                        break 'repeat26;
                    }
                    'lab1_42: {
                        if m.cursor <= m.limit_backward || m.char_at(m.cursor - 1)? != 'т' {
                            break 'lab1_42;
                        }
                        m.cursor -= 1;
                        break 'repeat26;
                    }
                    'lab1_43: {
                        if m.cursor <= m.limit_backward || m.char_at(m.cursor - 1)? != 'ь' {
                            break 'lab1_43;
                        }
                        m.cursor -= 1;
                        break 'repeat26;
                    }
                    'lab1_44: {
                        if m.cursor <= m.limit_backward || m.char_at(m.cursor - 1)? != 'ю' {
                            break 'lab1_44;
                        }
                        m.cursor -= 1;
                        break 'repeat26;
                    }
                    if m.cursor <= m.limit_backward || m.char_at(m.cursor - 1)? != 'є' {
                        break 'lab0_6;
                    }
                    m.cursor -= 1;
                }
                B_found_ty_noun = true;
            }
            m.cursor = m.limit_backward;
        }
        m.cursor = v_5;
        B_found_diminutive = false;
        B_found_professional = false;
        B_found_ia = false;
        B_found_verb = false;
        I_pV = m.limit;
        I_p2 = m.limit;
        v_10 = m.cursor;
        'lab0_45: {
            if !m.go_out_grouping(&G_V)? {
                break 'lab0_45;
            }
            m.cursor += 1;
            I_pV = m.cursor;
            if !m.go_in_grouping(&G_V)? {
                break 'lab0_45;
            }
            m.cursor += 1;
            if !m.go_out_grouping(&G_V)? {
                break 'lab0_45;
            }
            m.cursor += 1;
            if !m.go_in_grouping(&G_V)? {
                break 'lab0_45;
            }
            m.cursor += 1;
            I_p2 = m.cursor;
        }
        m.cursor = v_10;
        v_11 = m.cursor;
        if m.cursor + 3 > m.limit {
            return Ok(false);
        }
        m.cursor += 3;
        'lab0_46: {
            if I_pV >= m.cursor {
                break 'lab0_46;
            }
            I_pV = m.cursor;
        }
        m.cursor = v_11;
        m.limit_backward = m.cursor;
        m.cursor = m.limit;
        if m.cursor < I_pV {
            return Ok(false);
        }
        v_13 = m.limit_backward;
        m.limit_backward = I_pV;
        v_14 = m.limit - m.cursor;
        'lab0_47: {
            'repeat48: {
                v_15 = m.limit - m.cursor;
                'lab1_49: {
                    m.ket = m.cursor;
                    among_var = m.find_among_b(A_0)?;
                    if among_var == 0 {
                        break 'lab1_49;
                    }
                    m.bra = m.cursor;
                    if among_var == 1 {
                        'repeat50: {
                            'lab2_51: {
                                if m.cursor <= m.limit_backward || m.char_at(m.cursor - 1)? != 'а'
                                {
                                    break 'lab2_51;
                                }
                                m.cursor -= 1;
                                break 'repeat50;
                            }
                            if m.cursor <= m.limit_backward || m.char_at(m.cursor - 1)? != 'я' {
                                break 'lab1_49;
                            }
                            m.cursor -= 1;
                        }
                        m.slice_from("")?;
                    } else {
                        if among_var == 2 {
                            m.slice_from("")?;
                        } else {
                            if among_var == 3 {
                                B_found_verb = true;
                                m.slice_from("")?;
                            } else {
                                if among_var == 4 {
                                    B_found_verb = true;
                                    m.slice_from("ув")?;
                                } else {
                                    B_found_verb = true;
                                    m.slice_from("юв")?;
                                }
                            }
                        }
                    }
                    break 'repeat48;
                }
                m.cursor = m.limit - v_15;
                'lab1_52: {
                    m.ket = m.cursor;
                    among_var = m.find_among_b(A_1)?;
                    if among_var == 0 {
                        break 'lab1_52;
                    }
                    m.bra = m.cursor;
                    m.slice_from(pick(AS_1, among_var - 1)?)?;
                    B_found_verb = true;
                    break 'repeat48;
                }
                m.cursor = m.limit - v_15;
                v_16 = m.limit - m.cursor;
                'lab1_53: {
                    m.ket = m.cursor;
                    if m.find_among_b(A_2)? == 0 {
                        m.cursor = m.limit - v_16;
                        break 'lab1_53;
                    }
                    m.bra = m.cursor;
                    m.slice_from("")?;
                    B_found_verb = true;
                }
                'repeat54: {
                    v_17 = m.limit - m.cursor;
                    'lab1_55: {
                        'repeat56: {
                            v_18 = m.limit - m.cursor;
                            'lab2_57: {
                                if m.cursor < I_p2 {
                                    break 'lab2_57;
                                }
                                v_20 = m.limit_backward;
                                m.limit_backward = I_p2;
                                m.ket = m.cursor;
                                if m.find_among_b(A_11)? == 0 {
                                    m.limit_backward = v_20;
                                    break 'lab2_57;
                                }
                                m.bra = m.cursor;
                                m.limit_backward = v_20;
                                B_found_ia = true;
                                B_found_verb = true;
                                m.slice_from("")?;
                                break 'repeat56;
                            }
                            m.cursor = m.limit - v_18;
                            m.ket = m.cursor;
                            if m.find_among_b(A_12)? == 0 {
                                break 'lab1_55;
                            }
                            m.bra = m.cursor;
                            B_found_ia = true;
                            B_found_verb = true;
                            m.slice_from("")?;
                        }
                        break 'repeat54;
                    }
                    m.cursor = m.limit - v_17;
                    v_21 = m.limit - m.cursor;
                    'lab1_58: {
                        'repeat59: {
                            v_22 = m.limit - m.cursor;
                            'lab2_60: {
                                if !r_professional(m)? {
                                    break 'lab2_60;
                                }
                                B_found_professional = true;
                                break 'repeat59;
                            }
                            m.cursor = m.limit - v_22;
                            m.ket = m.cursor;
                            among_var = m.find_among_b(A_9)?;
                            if among_var == 0 {
                                break 'lab1_58;
                            }
                            m.bra = m.cursor;
                            m.slice_from(pick(AS_9, among_var - 1)?)?;
                            B_found_diminutive = true;
                        }
                    }
                    m.cursor = m.limit - v_21;
                    if B_found_professional {
                        break 'lab0_47;
                    }
                    'repeat61: {
                        v_23 = m.limit - m.cursor;
                        'lab1_62: {
                            'repeat63: {
                                v_24 = m.limit - m.cursor;
                                'lab2_64: {
                                    m.ket = m.cursor;
                                    if m.find_among_b(A_3)? == 0 {
                                        break 'lab2_64;
                                    }
                                    m.bra = m.cursor;
                                    if I_p2 > m.cursor {
                                        break 'lab2_64;
                                    }
                                    B_found_ia = true;
                                    m.slice_from("")?;
                                    break 'repeat63;
                                }
                                m.cursor = m.limit - v_24;
                                m.ket = m.cursor;
                                among_var = m.find_among_b(A_4)?;
                                if among_var == 0 {
                                    break 'lab1_62;
                                }
                                m.bra = m.cursor;
                                if among_var == 1 {
                                    m.slice_from("")?;
                                } else {
                                    'repeat65: {
                                        'lab2_66: {
                                            if m.cursor <= m.limit_backward
                                                || m.char_at(m.cursor - 1)? != 'ж'
                                            {
                                                break 'lab2_66;
                                            }
                                            m.cursor -= 1;
                                            break 'repeat65;
                                        }
                                        'lab2_67: {
                                            if m.cursor <= m.limit_backward
                                                || m.char_at(m.cursor - 1)? != 'ч'
                                            {
                                                break 'lab2_67;
                                            }
                                            m.cursor -= 1;
                                            break 'repeat65;
                                        }
                                        'lab2_68: {
                                            if m.cursor <= m.limit_backward
                                                || m.char_at(m.cursor - 1)? != 'ш'
                                            {
                                                break 'lab2_68;
                                            }
                                            m.cursor -= 1;
                                            break 'repeat65;
                                        }
                                        if m.cursor <= m.limit_backward
                                            || m.char_at(m.cursor - 1)? != 'щ'
                                        {
                                            break 'lab1_62;
                                        }
                                        m.cursor -= 1;
                                    }
                                    m.slice_from("")?;
                                }
                            }
                            break 'repeat61;
                        }
                        m.cursor = m.limit - v_23;
                        'lab1_69: {
                            'repeat70: {
                                v_25 = m.limit - m.cursor;
                                'lab2_71: {
                                    m.ket = m.cursor;
                                    if !m.eq_s_b("остей")? {
                                        break 'lab2_71;
                                    }
                                    m.bra = m.cursor;
                                    if m.cursor <= m.limit_backward {
                                        break 'lab2_71;
                                    }
                                    m.slice_from("")?;
                                    break 'repeat70;
                                }
                                m.cursor = m.limit - v_25;
                                m.ket = m.cursor;
                                among_var = m.find_among_b(A_5)?;
                                if among_var == 0 {
                                    break 'lab1_69;
                                }
                                m.bra = m.cursor;
                                if among_var == 1 {
                                    B_found_ia = true;
                                    m.slice_from("")?;
                                } else {
                                    if among_var == 2 {
                                        B_found_ia = true;
                                        'repeat72: {
                                            v_26 = m.limit - m.cursor;
                                            'lab2_73: {
                                                'repeat74: {
                                                    'lab3_75: {
                                                        if m.cursor > m.limit_backward {
                                                            break 'lab3_75;
                                                        }
                                                        break 'repeat74;
                                                    }
                                                    'lab3_76: {
                                                        if m.cursor <= m.limit_backward
                                                            || m.char_at(m.cursor - 1)? != 'т'
                                                        {
                                                            break 'lab3_76;
                                                        }
                                                        m.cursor -= 1;
                                                        break 'repeat74;
                                                    }
                                                    'lab3_77: {
                                                        if m.cursor <= m.limit_backward
                                                            || m.char_at(m.cursor - 1)? != 'ч'
                                                        {
                                                            break 'lab3_77;
                                                        }
                                                        m.cursor -= 1;
                                                        break 'repeat74;
                                                    }
                                                    'lab3_78: {
                                                        if m.cursor <= m.limit_backward
                                                            || m.char_at(m.cursor - 1)? != 'ш'
                                                        {
                                                            break 'lab3_78;
                                                        }
                                                        m.cursor -= 1;
                                                        break 'repeat74;
                                                    }
                                                    'lab3_79: {
                                                        if m.cursor <= m.limit_backward
                                                            || m.char_at(m.cursor - 1)? != 'щ'
                                                        {
                                                            break 'lab3_79;
                                                        }
                                                        m.cursor -= 1;
                                                        break 'repeat74;
                                                    }
                                                    'lab3_80: {
                                                        if m.cursor <= m.limit_backward
                                                            || m.char_at(m.cursor - 1)? != 'м'
                                                        {
                                                            break 'lab3_80;
                                                        }
                                                        m.cursor -= 1;
                                                        break 'repeat74;
                                                    }
                                                    'lab3_81: {
                                                        if m.cursor <= m.limit_backward
                                                            || m.char_at(m.cursor - 1)? != 'н'
                                                        {
                                                            break 'lab3_81;
                                                        }
                                                        m.cursor -= 1;
                                                        break 'repeat74;
                                                    }
                                                    if m.cursor <= m.limit_backward
                                                        || m.char_at(m.cursor - 1)? != 'л'
                                                    {
                                                        break 'lab2_73;
                                                    }
                                                    m.cursor -= 1;
                                                }
                                                m.slice_from("")?;
                                                break 'repeat72;
                                            }
                                            m.cursor = m.limit - v_26;
                                            m.slice_from("е")?;
                                        }
                                    } else {
                                        if among_var == 3 {
                                            m.slice_from("")?;
                                        } else {
                                            if among_var == 4 {
                                                'lab2_82: {
                                                    if !m.in_grouping_b(&G_V)? {
                                                        break 'lab2_82;
                                                    }
                                                    break 'lab1_69;
                                                }
                                                B_found_ia = true;
                                                m.slice_from("")?;
                                            } else {
                                                if among_var == 5 {
                                                    v_27 = m.limit - m.cursor;
                                                    'lab2_83: {
                                                        'repeat84: {
                                                            'lab3_85: {
                                                                if m.cursor <= m.limit_backward
                                                                    || m.char_at(m.cursor - 1)?
                                                                        != 'с'
                                                                {
                                                                    break 'lab3_85;
                                                                }
                                                                m.cursor -= 1;
                                                                break 'repeat84;
                                                            }
                                                            'lab3_86: {
                                                                if m.cursor <= m.limit_backward
                                                                    || m.char_at(m.cursor - 1)?
                                                                        != 'ц'
                                                                {
                                                                    break 'lab3_86;
                                                                }
                                                                m.cursor -= 1;
                                                                break 'repeat84;
                                                            }
                                                            if m.cursor <= m.limit_backward
                                                                || m.char_at(m.cursor - 1)? != '\''
                                                            {
                                                                break 'lab2_83;
                                                            }
                                                            m.cursor -= 1;
                                                        }
                                                        break 'lab1_69;
                                                    }
                                                    m.cursor = m.limit - v_27;
                                                    B_found_ia = true;
                                                    m.slice_from("")?;
                                                } else {
                                                    if among_var == 6 {
                                                        m.slice_from("ув")?;
                                                    } else {
                                                        if among_var == 7 {
                                                            m.slice_from("юв")?;
                                                        } else {
                                                            if among_var == 8 {
                                                                'lab2_87: {
                                                                    if m.cursor <= m.limit_backward
                                                                        || m.char_at(m.cursor - 1)?
                                                                            != 'о'
                                                                    {
                                                                        break 'lab2_87;
                                                                    }
                                                                    m.cursor -= 1;
                                                                    break 'lab1_69;
                                                                }
                                                                'repeat88: {
                                                                    'lab2_89: {
                                                                        if m.cursor
                                                                            > m.limit_backward
                                                                        {
                                                                            break 'lab2_89;
                                                                        }
                                                                        break 'repeat88;
                                                                    }
                                                                    if !m.in_grouping_b(&G_V)? {
                                                                        break 'lab1_69;
                                                                    }
                                                                }
                                                                m.slice_from("")?;
                                                            } else {
                                                                if among_var == 9 {
                                                                    v_28 = m.limit - m.cursor;
                                                                    'lab2_90: {
                                                                        'repeat91: {
                                                                            'lab3_92: {
                                                                                if !m
                                                                                    .eq_s_b("ств")?
                                                                                {
                                                                                    break 'lab3_92;
                                                                                }
                                                                                break 'repeat91;
                                                                            }
                                                                            if !m.eq_s_b("цтв")?
                                                                            {
                                                                                break 'lab2_90;
                                                                            }
                                                                        }
                                                                        break 'lab1_69;
                                                                    }
                                                                    m.cursor = m.limit - v_28;
                                                                    m.slice_from("")?;
                                                                } else {
                                                                    if among_var == 10 {
                                                                        if B_found_la_noun {
                                                                            break 'lab1_69;
                                                                        }
                                                                        m.slice_from("")?;
                                                                    } else {
                                                                        if among_var == 11 {
                                                                            'lab2_93: {
                                                                                if !m
                                                                                    .eq_s_b("іст")?
                                                                                {
                                                                                    break 'lab2_93;
                                                                                }
                                                                                break 'lab1_69;
                                                                            }
                                                                            m.slice_from("")?;
                                                                        } else {
                                                                            if B_found_ty_noun {
                                                                                break 'lab1_69;
                                                                            }
                                                                            m.slice_from("")?;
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
                            B_found_verb = true;
                            break 'repeat61;
                        }
                        m.cursor = m.limit - v_23;
                        'repeat94: {
                            v_29 = m.limit - m.cursor;
                            'lab1_95: {
                                m.ket = m.cursor;
                                if m.find_among_b(A_6)? == 0 {
                                    break 'lab1_95;
                                }
                                m.bra = m.cursor;
                                if m.cursor <= m.limit_backward {
                                    break 'lab1_95;
                                }
                                m.slice_from("")?;
                                break 'repeat94;
                            }
                            m.cursor = m.limit - v_29;
                            m.ket = m.cursor;
                            among_var = m.find_among_b(A_7)?;
                            if among_var == 0 {
                                break 'lab0_47;
                            }
                            m.bra = m.cursor;
                            m.slice_from(pick(AS_7, among_var - 1)?)?;
                        }
                    }
                }
            }
        }
        m.cursor = m.limit - v_14;
        v_30 = m.limit - m.cursor;
        'lab0_96: {
            m.ket = m.cursor;
            if m.find_among_b(A_10)? == 0 {
                m.cursor = m.limit - v_30;
                break 'lab0_96;
            }
            m.bra = m.cursor;
            m.slice_from("")?;
            B_found_diminutive = true;
        }
        v_31 = m.limit - m.cursor;
        'lab0_97: {
            if B_found_diminutive {
                break 'lab0_97;
            }
            if B_found_professional {
                break 'lab0_97;
            }
            if B_found_ia {
                break 'lab0_97;
            }
            if !r_professional(m)? {
                break 'lab0_97;
            }
        }
        m.cursor = m.limit - v_31;
        v_32 = m.limit - m.cursor;
        'lab0_98: {
            if B_found_verb {
                break 'lab0_98;
            }
            m.ket = m.cursor;
            if !m.eq_s_b("іш")? {
                break 'lab0_98;
            }
            m.bra = m.cursor;
            m.slice_from("")?;
        }
        m.cursor = m.limit - v_32;
        v_33 = m.limit - m.cursor;
        'lab0_99: {
            if m.cursor < I_p2 {
                break 'lab0_99;
            }
            v_35 = m.limit_backward;
            m.limit_backward = I_p2;
            m.ket = m.cursor;
            among_var = m.find_among_b(A_13)?;
            if among_var == 0 {
                m.limit_backward = v_35;
                break 'lab0_99;
            }
            m.bra = m.cursor;
            m.limit_backward = v_35;
            if among_var == 1 {
                m.slice_from("")?;
            } else {
                if among_var == 2 {
                    'repeat100: {
                        v_36 = m.limit - m.cursor;
                        'lab1_101: {
                            if m.cursor <= m.limit_backward || m.char_at(m.cursor - 1)? != 'в' {
                                break 'lab1_101;
                            }
                            m.cursor -= 1;
                            m.slice_from("")?;
                            break 'repeat100;
                        }
                        m.cursor = m.limit - v_36;
                        m.slice_from("ел")?;
                    }
                } else {
                    if among_var == 3 {
                        'repeat102: {
                            v_37 = m.limit - m.cursor;
                            'lab1_103: {
                                'repeat104: {
                                    'lab2_105: {
                                        if !m.eq_s_b("ув")? {
                                            break 'lab2_105;
                                        }
                                        break 'repeat104;
                                    }
                                    if !m.eq_s_b("юв")? {
                                        break 'lab1_103;
                                    }
                                }
                                m.slice_from("")?;
                                break 'repeat102;
                            }
                            m.cursor = m.limit - v_37;
                            m.slice_from("ал")?;
                        }
                    } else {
                        'repeat106: {
                            'lab1_107: {
                                if !m.eq_s_b("ув")? {
                                    break 'lab1_107;
                                }
                                break 'repeat106;
                            }
                            if !m.eq_s_b("юв")? {
                                break 'lab0_99;
                            }
                        }
                        m.slice_from("")?;
                    }
                }
            }
        }
        m.cursor = m.limit - v_33;
        v_38 = m.limit - m.cursor;
        'lab0_108: {
            m.ket = m.cursor;
            among_var = m.find_among_b(A_14)?;
            if among_var == 0 {
                break 'lab0_108;
            }
            m.bra = m.cursor;
            if among_var == 1 {
                if B_found_verb {
                    break 'lab0_108;
                }
                m.slice_from("")?;
                m.ket = m.cursor;
                if m.cursor <= m.limit_backward || m.char_at(m.cursor - 1)? != 'н' {
                    break 'lab0_108;
                }
                m.cursor -= 1;
                m.bra = m.cursor;
                if m.cursor <= m.limit_backward || m.char_at(m.cursor - 1)? != 'н' {
                    break 'lab0_108;
                }
                m.cursor -= 1;
                m.slice_from("")?;
            } else {
                if among_var == 2 {
                    'repeat109: {
                        'lab1_110: {
                            if m.cursor <= m.limit_backward || m.char_at(m.cursor - 1)? != 'б' {
                                break 'lab1_110;
                            }
                            m.cursor -= 1;
                            break 'repeat109;
                        }
                        'lab1_111: {
                            if m.cursor <= m.limit_backward || m.char_at(m.cursor - 1)? != 'п' {
                                break 'lab1_111;
                            }
                            m.cursor -= 1;
                            break 'repeat109;
                        }
                        'lab1_112: {
                            if m.cursor <= m.limit_backward || m.char_at(m.cursor - 1)? != 'в' {
                                break 'lab1_112;
                            }
                            m.cursor -= 1;
                            break 'repeat109;
                        }
                        if m.cursor <= m.limit_backward || m.char_at(m.cursor - 1)? != 'м' {
                            break 'lab0_108;
                        }
                        m.cursor -= 1;
                    }
                    m.slice_from("")?;
                } else {
                    if among_var == 3 {
                        if m.cursor <= m.limit_backward || m.char_at(m.cursor - 1)? != 'н' {
                            break 'lab0_108;
                        }
                        m.cursor -= 1;
                        m.slice_from("")?;
                    } else {
                        m.slice_from("")?;
                    }
                }
            }
        }
        m.cursor = m.limit - v_38;
        m.limit_backward = v_13;
        m.cursor = m.limit_backward;
    }
    return Ok(true);
}
