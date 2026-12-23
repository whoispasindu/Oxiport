//! Marker words in `class` and `id` values, looked up once per value.

use std::borrow::Cow;
use std::sync::LazyLock;

use crate::text;

/// Groups of marker words, one bit each.
#[derive(Clone, Copy, PartialEq, Eq)]
pub struct Flags(u64);

macro_rules! groups {
    ($($id:ident),* $(,)?) => {
        #[allow(non_camel_case_types, clippy::upper_case_acronyms)]
        #[repr(u32)]
        enum Bit { $($id),* }

        impl Flags {
            $(#[doc = stringify!($id)] pub const $id: Flags = Flags(1 << Bit::$id as u32);)*
        }
    };
}

groups! {
    ARTICLE_ID, ARTICLE_CLASS, STORY_ID, STORY_CLASS, MAIN_ID, MAIN_CLASS, MAIN_START, COMMENT_LIST, COMMENT_PAGE,
    COMMENT_PART, COMMENT_ARTICLE, THREAD, SOCIAL, COMMENT, COMMENT_START, COMMENTARY, COMOL, COMMENT_END, MVP,
    SCROLL, ELEMENTOR, COOKIE, DISCARD_ID, DISCARD_CLASS, HIDDEN, HIDING_ID, HIDING_CLASS, REPLY, TEASER, CAPTION,
    RESPOND, COMMENT_NOISE, AKISMET, FOOTER, CONSENT, POSITIVE, NEGATIVE, UNLIKELY, MAYBE,
}

impl Flags {
    /// No marker words.
    pub const NONE: Flags = Flags(0);

    /// Whether any of the groups is there.
    pub fn any(self, groups: Flags) -> bool {
        self.0 & groups.0 != 0
    }

    /// Both together.
    pub const fn or(self, other: Flags) -> Flags {
        Flags(self.0 | other.0)
    }

    /// Whether the value starts like a comment section, but not like "commentary".
    pub fn starts_comments(self) -> bool {
        self.any(Flags::COMMENT_START) && !self.any(Flags::COMMENTARY)
    }
}

const EXACT: &[(Flags, &str)] = &[
    (
        Flags::ARTICLE_ID,
        "^articleContent$ (entry|article|art)-content article__content article(|-|__)body articleBody",
    ),
    (Flags::ARTICLE_ID, "body-text"),
    (
        Flags::ARTICLE_CLASS,
        "^post$ ^entry$ post(-|_)text post-body post(|-)entry post(|-|_)content postContent",
    ),
    (
        Flags::ARTICLE_CLASS,
        "post_inner_wrapper article(|-)text articleText (entry|page|text|article|art)-content",
    ),
    (
        Flags::ARTICLE_CLASS,
        "article__content article(|-|__)body articleBody ArticleContent body-text article__container",
    ),
    (Flags::STORY_ID, "^article$ ^story$ ^primary story-body"),
    (
        Flags::STORY_CLASS,
        "^postarea$ ^art-postcontent$ ^text$ ^cell$ ^story$ ^article~ post-bodycopy story(|-)content",
    ),
    (
        Flags::STORY_CLASS,
        "(theme|blog|section|single)-content single-post main-column wpb_text_column story-body",
    ),
    (Flags::STORY_CLASS, "field-body"),
    (
        Flags::MAIN_ID,
        "^content$ content-main content-body contentBody (m|M)ain-(c|C)ontent",
    ),
    (
        Flags::MAIN_CLASS,
        "^content$ content(-|_)main content(|-|__)body (m|M)ain-(c|C)ontent (p|P)age-(c|C)ontent",
    ),
    (Flags::MAIN_START, "^main"),
    (Flags::COMMENT_LIST, "comment(|-)list"),
    (
        Flags::COMMENT_PAGE,
        "comment-page comments-content post-comments",
    ),
    (Flags::COMMENT_PART, "^comment(s|-)"),
    (Flags::COMMENT_ARTICLE, "^Comments article-comments"),
    (Flags::THREAD, "^comol ^disqus_thread ^dsq-comments"),
    (Flags::SOCIAL, "^social"),
    (Flags::COMMENT, "comment"),
    (Flags::COMMENT_START, "^(c|C)omment"),
    (Flags::COMMENTARY, "^(c|C)ommentary"),
    (Flags::COMOL, "^comol"),
    (Flags::COMMENT_END, "(article|post)-comments"),
    (Flags::MVP, "mvp-post-add-(box|wrap)"),
    (Flags::SCROLL, "infinite(|-)scroll"),
    (Flags::ELEMENTOR, "elementor-share-buttons"),
    (Flags::COOKIE, "cookie"),
    (
        Flags::DISCARD_ID.or(Flags::DISCARD_CLASS),
        "^shar social viral newsletter syndication tags sidebar banner bread(|-)crumb button author footer Footer \
         message-container",
    ),
    (
        Flags::DISCARD_ID,
        "^jp- ^dpsp-content bmdh share Share nav Nav menu related premium ^ad-",
    ),
    (
        Flags::DISCARD_CLASS,
        "^nav ^post-nav ^ZendeskForm subnav avigation navbar navbox menu bar ~ad~ -ad- (^|~)ad-",
    ),
    (
        Flags::DISCARD_CLASS,
        "dfp(A|a)d outbrain taboola criteo paid(|-)content widget byline Byline share- sociable embed",
    ),
    (
        Flags::DISCARD_CLASS,
        "tag-list consent modal-content permission elated next- -stories most-popular more-on meta",
    ),
    (
        Flags::DISCARD_CLASS,
        "rating attachment timestamp user-info user-profile -icon article-infos slide viewport overlay",
    ),
    (
        Flags::DISCARD_CLASS,
        "options expand obfuscated blurred mol-factbox yin zlylin nfoline",
    ),
    (Flags::HIDDEN, "hidden"),
    (Flags::HIDING_ID, "reader-comments akismet"),
    (
        Flags::HIDING_CLASS,
        "^hide- comments-title nocomments -reply- message akismet suggest-links -hide- hide-print",
    ),
    (Flags::HIDING_CLASS, "~hidden ~hide noprint notloaded"),
    (Flags::REPLY, "^reply-"),
    (Flags::TEASER, "(t|T)easer"),
    (Flags::CAPTION, "caption"),
    (Flags::RESPOND, "^respond"),
    (
        Flags::COMMENT_NOISE,
        "comments-title nocomments -reply- message signin",
    ),
    (Flags::AKISMET, "akismet"),
    (Flags::FOOTER, "footer"),
];

const FOLDED: &[(Flags, &str)] = &[
    (Flags::STORY_CLASS, "fulltext"),
    (
        Flags::CONSENT,
        "cookie(|-|_)(banner|bar|consent|law|notice|policy|description) notice(|-|_)(|-|_)cookie",
    ),
    (
        Flags::CONSENT,
        "consent(|-|_)(banner|manager|sdk) borlabs cookiebot cmplz onetrust moove(|-|_)gdpr",
    ),
    (
        Flags::POSITIVE,
        "article body content entry hentry main page pagination post text blog story",
    ),
    (
        Flags::NEGATIVE,
        "button combx comment com- contact figure foot form input masthead media meta outbrain promo",
    ),
    (
        Flags::NEGATIVE,
        "related scroll shoutbox sidebar sponsor shopping tags tool widget",
    ),
];

const LOWER: &[(Flags, &str)] = &[
    (
        Flags::UNLIKELY,
        "combx comment community disqus extra foot header menu remark rss shoutbox sidebar sponsor",
    ),
    (
        Flags::UNLIKELY,
        "ad-break agegate pagination pager popup tweet twitter",
    ),
    (Flags::MAYBE, "and article body column content main shadow"),
];

struct Word {
    text: Vec<u8>,
    at_start: bool,
    at_end: bool,
    flags: u64,
}

/// Words sorted by their first two bytes, with the place of each pair.
struct Words {
    list: Vec<Word>,
    starts: Vec<u16>,
}

const PAIRS: usize = 1 << 12;

fn pair(bytes: &[u8]) -> usize {
    match bytes {
        [a, b, ..] => (*a as usize & 63) << 6 | (*b as usize & 63),
        _ => 0,
    }
}

fn expand(pattern: &str) -> Vec<String> {
    let Some((before, rest)) = pattern.split_once('(') else {
        return vec![pattern.to_owned()];
    };
    let (choices, after) = rest.split_once(')').unwrap_or((rest, ""));
    let ends = expand(after);
    choices
        .split('|')
        .flat_map(|choice| ends.iter().map(move |end| [before, choice, end].concat()))
        .collect()
}

impl Words {
    fn new(groups: &[&[(Flags, &str)]]) -> Self {
        let mut list = Vec::new();
        for (flags, patterns) in groups.iter().copied().flatten() {
            for word in patterns.split_whitespace().flat_map(expand) {
                let text = word
                    .trim_start_matches('^')
                    .trim_end_matches('$')
                    .replace('~', " ")
                    .into_bytes();
                list.push(Word {
                    text,
                    at_start: word.starts_with('^'),
                    at_end: word.ends_with('$'),
                    flags: flags.0,
                });
            }
        }
        list.sort_by_key(|word| pair(&word.text));
        let mut starts = vec![0; PAIRS + 1];
        for word in &list {
            starts[pair(&word.text) + 1] += 1;
        }
        for i in 1..starts.len() {
            starts[i] += starts[i - 1];
        }
        Words { list, starts }
    }

    fn scan(&self, text: &[u8]) -> u64 {
        let mut found = 0;
        for start in 0..text.len().saturating_sub(1) {
            let rest = &text[start..];
            let pair = pair(rest);
            for word in &self.list[self.starts[pair] as usize..self.starts[pair + 1] as usize] {
                let fits = !(word.at_start && start > 0)
                    && !(word.at_end && rest.len() != word.text.len());
                if fits && rest.starts_with(&word.text) {
                    found |= word.flags;
                }
            }
        }
        found
    }
}

static EXACT_WORDS: LazyLock<Words> = LazyLock::new(|| Words::new(&[EXACT]));
static LOOSE_WORDS: LazyLock<Words> = LazyLock::new(|| Words::new(&[FOLDED, LOWER]));
static FOLDED_WORDS: LazyLock<Words> = LazyLock::new(|| Words::new(&[FOLDED]));
static LOWER_WORDS: LazyLock<Words> = LazyLock::new(|| Words::new(&[LOWER]));

/// The groups of marker words in a `class` or `id` value.
pub fn flags(value: &str) -> Flags {
    let exact = EXACT_WORDS.scan(value.as_bytes());
    let loose = if value.is_ascii() {
        let lower = match value.bytes().any(|byte| byte.is_ascii_uppercase()) {
            true => Cow::Owned(value.to_ascii_lowercase()),
            false => Cow::Borrowed(value),
        };
        LOOSE_WORDS.scan(lower.as_bytes())
    } else {
        FOLDED_WORDS.scan(text::fold_all(value).as_bytes())
            | LOWER_WORDS.scan(value.to_lowercase().as_bytes())
    };
    Flags(exact | loose)
}
