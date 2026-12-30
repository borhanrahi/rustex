//! The filter query language for the list box and folder filters.
//!
//! A query is a list of terms; all of them must match. Terms can be joined
//! with `|` (or `OR`) to mean either, negated with `-` (or `NOT`), and grouped
//! with parentheses. A term is one of:
//!
//! * plain text - a case-insensitive piece of the name (`report`)
//! * `"quoted text"` - the same, spaces included
//! * a glob with `*` or `?` - `*.rs`, `IMG_*`
//! * `ext:jpg,png` - the extension is one of these
//! * `kind:image` (or `type:`) - image, video, audio, document, archive,
//!   program, folder or other
//! * `size>10M`, `size<=1.5G`, `size=0` - compare the size
//! * `modified<7d`, `created<2025-01-02`, `accessed>30m` - compare the time
//!
//! Units are `b`, `k`/`kb`, `m`/`mb`, `g`/`gb` and `t`/`tb` for sizes, and
//! `min`, `h`, `d`, `w` for relative times. A date is `YYYY-MM-DD`. Anything
//! the parser cannot read is kept as plain text, so typing never drops a
//! character on the floor.

use crate::entry::{EntryInfo, EntryKind};

/// A parsed filter. `Filter::parse("")` matches everything.
#[derive(Debug, Clone)]
pub struct Filter {
    expr: Expr,
}

#[derive(Debug, Clone)]
enum Expr {
    And(Vec<Expr>),
    Or(Vec<Expr>),
    Not(Box<Expr>),
    Term(Term),
}

#[derive(Debug, Clone)]
enum Term {
    /// Substring of the name, case-insensitive.
    Contains(String),
    /// Glob over the name (`*` and `?`).
    Glob(String),
    Extensions(Vec<String>),
    Kind(KindBucket),
    Size(Compare, u64),
    /// Time comparisons are against a threshold stamp in ms; a `modified<7d`
    /// means "modified within the last 7 days", which is `stamp > now - 7d`.
    Time(TimeField, Compare, u64),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Compare {
    Less,
    LessOrEqual,
    Equal,
    GreaterOrEqual,
    Greater,
}

impl Compare {
    fn holds(self, left: u64, right: u64) -> bool {
        match self {
            Compare::Less => left < right,
            Compare::LessOrEqual => left <= right,
            Compare::Equal => left == right,
            Compare::GreaterOrEqual => left >= right,
            Compare::Greater => left > right,
        }
    }

    /// The same comparison read from the other side (`a < b` == `b > a`).
    fn flipped(self) -> Compare {
        match self {
            Compare::Less => Compare::Greater,
            Compare::LessOrEqual => Compare::GreaterOrEqual,
            Compare::Equal => Compare::Equal,
            Compare::GreaterOrEqual => Compare::LessOrEqual,
            Compare::Greater => Compare::Less,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum TimeField {
    Modified,
    Created,
    Accessed,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum KindBucket {
    Image,
    Video,
    Audio,
    Document,
    Archive,
    Program,
    Folder,
    Other,
}

impl KindBucket {
    fn parse(word: &str) -> Option<Self> {
        Some(match word {
            "image" | "images" | "picture" | "pictures" | "photo" | "photos" => KindBucket::Image,
            "video" | "videos" | "movie" | "movies" | "film" | "films" => KindBucket::Video,
            "audio" | "music" | "sound" | "sounds" => KindBucket::Audio,
            "document" | "documents" | "doc" | "docs" | "text" => KindBucket::Document,
            "archive" | "archives" | "zip" | "zips" => KindBucket::Archive,
            "program" | "programs" | "app" | "apps" | "executable" | "executables" => {
                KindBucket::Program
            }
            "folder" | "folders" | "dir" | "directory" | "directories" => KindBucket::Folder,
            "other" | "others" | "file" | "files" => KindBucket::Other,
            _ => return None,
        })
    }

    fn matches(self, entry: &EntryInfo) -> bool {
        if self == KindBucket::Folder {
            return entry.kind == EntryKind::Directory;
        }
        if entry.kind == EntryKind::Directory {
            return false;
        }
        let kind = bucket_of(entry.extension.as_deref());
        if self == KindBucket::Other {
            return kind.is_none();
        }
        kind == Some(self)
    }
}

fn bucket_of(extension: Option<&str>) -> Option<KindBucket> {
    const IMAGES: [&str; 12] = [
        "png", "jpg", "jpeg", "gif", "webp", "avif", "svg", "bmp", "ico", "tif", "tiff", "heic",
    ];
    const VIDEOS: [&str; 12] = [
        "mp4", "mkv", "mov", "webm", "avi", "wmv", "flv", "m4v", "mpg", "mpeg", "ts", "3gp",
    ];
    const AUDIO: [&str; 9] = [
        "mp3", "flac", "wav", "ogg", "opus", "m4a", "aac", "wma", "aiff",
    ];
    const DOCUMENTS: [&str; 12] = [
        "txt", "md", "pdf", "doc", "docx", "odt", "rtf", "xls", "xlsx", "csv", "ppt", "pptx",
    ];
    const ARCHIVES: [&str; 8] = ["zip", "rar", "7z", "tar", "gz", "xz", "zst", "iso"];
    const PROGRAMS: [&str; 6] = ["exe", "msi", "bat", "cmd", "com", "ps1"];
    let extension = extension?.to_lowercase();
    if IMAGES.contains(&extension.as_str()) {
        Some(KindBucket::Image)
    } else if VIDEOS.contains(&extension.as_str()) {
        Some(KindBucket::Video)
    } else if AUDIO.contains(&extension.as_str()) {
        Some(KindBucket::Audio)
    } else if DOCUMENTS.contains(&extension.as_str()) {
        Some(KindBucket::Document)
    } else if ARCHIVES.contains(&extension.as_str()) {
        Some(KindBucket::Archive)
    } else if PROGRAMS.contains(&extension.as_str()) {
        Some(KindBucket::Program)
    } else {
        None
    }
}

impl Filter {
    /// Parse a query. Never fails: unreadable parts stay plain text.
    pub fn parse(text: &str) -> Self {
        let now_ms = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|duration| duration.as_millis() as u64)
            .unwrap_or(0);
        let tokens = lex(text);
        let mut parser = Parser {
            tokens: &tokens,
            index: 0,
            now_ms,
        };
        let expr = parser.or_expr();
        Filter { expr }
    }

    /// True when the query has no terms at all.
    pub fn is_empty(&self) -> bool {
        matches!(self.expr, Expr::And(ref items) if items.is_empty())
    }

    pub fn matches(&self, entry: &EntryInfo) -> bool {
        matches(&self.expr, entry)
    }
}

fn matches(expr: &Expr, entry: &EntryInfo) -> bool {
    match expr {
        Expr::And(items) => items.iter().all(|item| matches(item, entry)),
        Expr::Or(items) => items.iter().any(|item| matches(item, entry)),
        Expr::Not(item) => !matches(item, entry),
        Expr::Term(term) => matches_term(term, entry),
    }
}

fn matches_term(term: &Term, entry: &EntryInfo) -> bool {
    match term {
        Term::Contains(needle) => entry.name.to_lowercase().contains(needle),
        Term::Glob(pattern) => glob_match(pattern, &entry.name),
        Term::Extensions(list) => entry
            .extension
            .as_deref()
            .is_some_and(|extension| list.iter().any(|item| item.eq_ignore_ascii_case(extension))),
        Term::Kind(bucket) => bucket.matches(entry),
        Term::Size(compare, value) => compare.holds(entry.size, *value),
        Term::Time(field, compare, stamp) => {
            let value = match field {
                TimeField::Modified => entry.modified_ms,
                TimeField::Created => entry.created_ms,
                TimeField::Accessed => entry.accessed_ms,
            };
            value.is_some_and(|value| compare.holds(value, *stamp))
        }
    }
}

// --- lexer ----------------------------------------------------------------

#[derive(Debug, Clone, PartialEq, Eq)]
enum Token {
    Open,
    Close,
    Or,
    Not,
    Word(String),
}

fn lex(text: &str) -> Vec<Token> {
    let mut tokens = Vec::new();
    let mut chars = text.chars().peekable();
    while let Some(&character) = chars.peek() {
        if character.is_whitespace() {
            chars.next();
            continue;
        }
        match character {
            '(' => {
                chars.next();
                tokens.push(Token::Open);
            }
            ')' => {
                chars.next();
                tokens.push(Token::Close);
            }
            '|' => {
                chars.next();
                tokens.push(Token::Or);
            }
            '-' => {
                let mut look = chars.clone();
                look.next();
                let negates = look
                    .peek()
                    .is_some_and(|next| next.is_alphanumeric() || *next == '(');
                chars.next();
                if negates {
                    tokens.push(Token::Not);
                } else {
                    collect_word(&mut chars, &mut tokens, true);
                }
            }
            '"' | '\'' => {
                let quote = character;
                chars.next();
                let mut word = String::new();
                for next in chars.by_ref() {
                    if next == quote {
                        break;
                    }
                    word.push(next);
                }
                tokens.push(Token::Word(word));
            }
            _ => collect_word(&mut chars, &mut tokens, false),
        }
    }
    tokens
}


fn collect_word(
    chars: &mut std::iter::Peekable<std::str::Chars<'_>>,
    tokens: &mut Vec<Token>,
    started_with_dash: bool,
) {
    let mut word = String::new();
    if started_with_dash {
        word.push('-');
    }
    while let Some(&character) = chars.peek() {
        if character.is_whitespace() || character == ')' || character == '(' {
            break;
        }
        chars.next();
        word.push(character);
    }
    if word.is_empty() {
        return;
    }
    if word.eq_ignore_ascii_case("or") {
        tokens.push(Token::Or);
    } else if word.eq_ignore_ascii_case("not") {
        tokens.push(Token::Not);
    } else {
        tokens.push(Token::Word(word));
    }
}

// --- parser ---------------------------------------------------------------

struct Parser<'a> {
    tokens: &'a [Token],
    index: usize,
    now_ms: u64,
}

impl Parser<'_> {
    fn peek(&self) -> Option<&Token> {
        self.tokens.get(self.index)
    }

    fn or_expr(&mut self) -> Expr {
        let mut items = vec![self.and_expr()];
        while matches!(self.peek(), Some(Token::Or)) {
            self.index += 1;
            // Allow an empty side: `a |` simply keeps `a`.
            if self.index >= self.tokens.len() {
                break;
            }
            items.push(self.and_expr());
        }
        if items.len() == 1 {
            items.remove(0)
        } else {
            Expr::Or(items)
        }
    }

    fn and_expr(&mut self) -> Expr {
        let mut items = Vec::new();
        while let Some(token) = self.peek() {
            match token {
                Token::Or | Token::Close => break,
                _ => {
                    let item = self.not_expr();
                    items.push(item);
                }
            }
        }
        if items.len() == 1 {
            items.remove(0)
        } else {
            Expr::And(items)
        }
    }

    fn not_expr(&mut self) -> Expr {
        if matches!(self.peek(), Some(Token::Not)) {
            self.index += 1;
            if self.index >= self.tokens.len() {
                return Expr::And(Vec::new());
            }
            return Expr::Not(Box::new(self.not_expr()));
        }
        self.atom()
    }

    fn atom(&mut self) -> Expr {
        match self.tokens.get(self.index).cloned() {
            Some(Token::Open) => {
                self.index += 1;
                let inner = self.or_expr();
                if matches!(self.peek(), Some(Token::Close)) {
                    self.index += 1;
                }
                inner
            }
            Some(Token::Word(word)) => {
                self.index += 1;
                self.word_to_expr(&word)
            }
            Some(Token::Close) => {
                self.index += 1;
                Expr::And(Vec::new())
            }
            _ => {
                self.index += 1;
                Expr::And(Vec::new())
            }
        }
    }

    fn word_to_expr(&mut self, word: &str) -> Expr {
        let lower = word.to_lowercase();
        if let Some(rest) = lower.strip_prefix("ext:") {
            let list: Vec<String> = rest
                .split(',')
                .map(|item| item.trim().trim_start_matches('.').to_string())
                .filter(|item| !item.is_empty())
                .collect();
            if !list.is_empty() {
                return Expr::Term(Term::Extensions(list));
            }
        }
        if let Some(rest) = lower.strip_prefix("kind:").or_else(|| lower.strip_prefix("type:")) {
            if let Some(bucket) = KindBucket::parse(rest) {
                return Expr::Term(Term::Kind(bucket));
            }
        }
        if let Some(expr) = self.size_or_time(&lower) {
            return expr;
        }
        if word.contains('*') || word.contains('?') {
            return Expr::Term(Term::Glob(lower));
        }
        Expr::Term(Term::Contains(lower))
    }

    fn size_or_time(&self, word: &str) -> Option<Expr> {
        // Split off the comparison operator first.
        let (field, op, value) = split_comparison(word)?;
        let field = field.to_lowercase();
        if field == "size" || field == "bytes" {
            let bytes = parse_size(value)?;
            return Some(Expr::Term(Term::Size(op, bytes)));
        }
        let time_field = match field.as_str() {
            "modified" | "mod" | "mtime" | "date" => TimeField::Modified,
            "created" | "birth" | "ctime" => TimeField::Created,
            "accessed" | "atime" => TimeField::Accessed,
            _ => return None,
        };
        let stamp = parse_date_or_age(value, self.now_ms)?;
        // `modified<7d` reads "within the last 7 days": the entry's stamp is
        // greater than the threshold, not less.
        let compare = if matches!(value_kind(value), ValueKind::Age) {
            op.flipped()
        } else {
            op
        };
        Some(Expr::Term(Term::Time(time_field, compare, stamp)))
    }
}

fn split_comparison(word: &str) -> Option<(&str, Compare, &str)> {
    for (needle, op) in [
        (">=", Compare::GreaterOrEqual),
        ("<=", Compare::LessOrEqual),
        ("=", Compare::Equal),
        (">", Compare::Greater),
        ("<", Compare::Less),
    ] {
        if let Some((field, value)) = word.split_once(needle) {
            if !field.is_empty() && !value.is_empty() {
                return Some((field, op, value));
            }
        }
    }
    None
}

fn parse_size(text: &str) -> Option<u64> {
    let text = text.trim().to_lowercase();
    let split = text
        .find(|character: char| !character.is_ascii_digit() && character != '.')
        .unwrap_or(text.len());
    let (number, unit) = text.split_at(split);
    let number: f64 = number.parse().ok()?;
    if !number.is_finite() || number < 0.0 {
        return None;
    }
    let multiplier = match unit.trim() {
        "" | "b" | "byte" | "bytes" => 1.0,
        "k" | "kb" | "kib" => 1024.0,
        "m" | "mb" | "mib" => 1024.0 * 1024.0,
        "g" | "gb" | "gib" => 1024.0 * 1024.0 * 1024.0,
        "t" | "tb" | "tib" => 1024.0 * 1024.0 * 1024.0 * 1024.0,
        _ => return None,
    };
    Some((number * multiplier) as u64)
}

#[derive(PartialEq, Eq)]
enum ValueKind {
    Age,
    Date,
}

fn value_kind(text: &str) -> ValueKind {
    if text.contains('-') {
        ValueKind::Date
    } else {
        ValueKind::Age
    }
}

fn parse_date_or_age(text: &str, now_ms: u64) -> Option<u64> {
    let text = text.trim().to_lowercase();
    if let Some(age_ms) = parse_age(&text) {
        return Some(now_ms.saturating_sub(age_ms));
    }
    parse_date(&text)
}

fn parse_age(text: &str) -> Option<u64> {
    let split = text
        .find(|character: char| !character.is_ascii_digit())
        .unwrap_or(text.len());
    let (number, unit) = text.split_at(split);
    let number: u64 = number.parse().ok()?;
    let unit = unit.trim();
    let unit_ms = match unit {
        "min" | "minute" | "minutes" => 60_000,
        "h" | "hour" | "hours" => 3_600_000,
        "d" | "day" | "days" => 86_400_000,
        "w" | "week" | "weeks" => 7 * 86_400_000,
        "mo" | "month" | "months" => 30 * 86_400_000,
        "y" | "year" | "years" => 365 * 86_400_000,
        _ => return None,
    };
    Some(number.saturating_mul(unit_ms))
}

/// A `YYYY-MM-DD` (or full ISO timestamp) date, read as local midnight in UTC
/// so the same query filters the same way everywhere.
fn parse_date(text: &str) -> Option<u64> {
    let date = text.split('t').next().unwrap_or(text);
    let mut parts = date.split('-');
    let year: i64 = parts.next()?.parse().ok()?;
    let month: i64 = parts.next()?.parse().ok()?;
    let day: i64 = parts.next()?.parse().ok()?;
    if !(1..=12).contains(&month) || !(1..=31).contains(&day) || !(1970..=3000).contains(&year) {
        return None;
    }
    let days = days_from_civil(year, month, day);
    Some((days.max(0) as u64) * 86_400_000)
}

/// Days since 1970-01-01 for a civil date (proleptic Gregorian).
fn days_from_civil(year: i64, month: i64, day: i64) -> i64 {
    let year = if month <= 2 { year - 1 } else { year };
    let era = if year >= 0 { year } else { year - 399 } / 400;
    let yoe = year - era * 400;
    let month_index = if month > 2 { month - 3 } else { month + 9 };
    let doy = (153 * month_index + 2) / 5 + day - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146_097 + doe - 719_468
}

// --- glob -----------------------------------------------------------------

/// Case-insensitive glob over whole text: `*` any run, `?` one character.
pub fn glob_match(pattern: &str, text: &str) -> bool {
    let pattern: Vec<char> = pattern.chars().flat_map(char::to_lowercase).collect();
    let text: Vec<char> = text.chars().flat_map(char::to_lowercase).collect();
    let mut p = 0usize;
    let mut t = 0usize;
    let mut star: Option<usize> = None;
    let mut star_text = 0usize;
    while t < text.len() {
        match pattern.get(p) {
            Some('*') => {
                star = Some(p);
                star_text = t;
                p += 1;
            }
            Some('?') => {
                p += 1;
                t += 1;
            }
            Some(character) if *character == text[t] => {
                p += 1;
                t += 1;
            }
            _ => {
                let Some(star_index) = star else {
                    return false;
                };
                p = star_index + 1;
                star_text += 1;
                t = star_text;
            }
        }
    }
    while matches!(pattern.get(p), Some('*')) {
        p += 1;
    }
    p == pattern.len()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn entry(name: &str, extension: Option<&str>, size: u64, modified_ms: Option<u64>) -> EntryInfo {
        EntryInfo {
            name: name.to_string(),
            path: format!("C:\\work\\{name}"),
            kind: if extension.is_none() && name.starts_with('d') {
                EntryKind::Directory
            } else {
                EntryKind::File
            },
            size,
            modified_ms,
            created_ms: modified_ms,
            accessed_ms: modified_ms,
            extension: extension.map(str::to_string),
            hidden: false,
            readonly: false,
            symlink: false,
        }
    }

    #[test]
    fn empty_query_matches_everything() {
        let filter = Filter::parse("   ");
        assert!(filter.is_empty());
        assert!(filter.matches(&entry("a.txt", Some("txt"), 10, None)));
    }

    #[test]
    fn plain_text_is_a_case_insensitive_substring() {
        let filter = Filter::parse("report");
        assert!(filter.matches(&entry("Annual REPORT.pdf", Some("pdf"), 0, None)));
        assert!(!filter.matches(&entry("notes.txt", Some("txt"), 0, None)));
    }

    #[test]
    fn quotes_keep_spaces() {
        let filter = Filter::parse("\"annual report\"");
        assert!(filter.matches(&entry("annual report.pdf", Some("pdf"), 0, None)));
        assert!(!filter.matches(&entry("annual.pdf", Some("pdf"), 0, None)));
    }

    #[test]
    fn extensions_can_be_listed() {
        let filter = Filter::parse("ext:jpg,png");
        assert!(filter.matches(&entry("a.PNG", Some("PNG"), 0, None)));
        assert!(filter.matches(&entry("b.jpg", Some("jpg"), 0, None)));
        assert!(!filter.matches(&entry("c.gif", Some("gif"), 0, None)));
    }

    #[test]
    fn kinds_map_extensions_to_buckets() {
        let filter = Filter::parse("kind:image");
        assert!(filter.matches(&entry("a.webp", Some("webp"), 0, None)));
        assert!(!filter.matches(&entry("a.mp4", Some("mp4"), 0, None)));
        let folders = Filter::parse("type:folders");
        assert!(folders.matches(&entry("downloads", None, 0, None)));
        assert!(!folders.matches(&entry("a.txt", Some("txt"), 0, None)));
    }

    #[test]
    fn globs_match_the_whole_name() {
        let filter = Filter::parse("*.rs");
        assert!(filter.matches(&entry("main.rs", Some("rs"), 0, None)));
        assert!(!filter.matches(&entry("main.rs.bak", Some("bak"), 0, None)));
        let named = Filter::parse("IMG_*");
        assert!(named.matches(&entry("img_0001.jpg", Some("jpg"), 0, None)));
        assert!(!named.matches(&entry("photo.jpg", Some("jpg"), 0, None)));
    }

    #[test]
    fn sizes_compare_with_units() {
        let big = Filter::parse("size>1M");
        assert!(big.matches(&entry("big.bin", Some("bin"), 2_000_000, None)));
        assert!(!big.matches(&entry("small.bin", Some("bin"), 500_000, None)));
        let exact = Filter::parse("size=0");
        assert!(exact.matches(&entry("empty.txt", Some("txt"), 0, None)));
        assert!(!exact.matches(&entry("one.txt", Some("txt"), 1, None)));
    }

    #[test]
    fn a_relative_age_means_within_the_last_n_days() {
        let now = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_millis() as u64;
        let day = 86_400_000u64;
        let fresh = entry("new.txt", Some("txt"), 0, Some(now - day));
        let stale = entry("old.txt", Some("txt"), 0, Some(now - 10 * day));
        let filter = Filter::parse("modified<3d");
        assert!(filter.matches(&fresh));
        assert!(!filter.matches(&stale));
        let older = Filter::parse("modified>3d");
        assert!(!older.matches(&fresh));
        assert!(older.matches(&stale));
    }

    #[test]
    fn a_date_is_an_absolute_cut() {
        let filter = Filter::parse("modified>2020-01-01");
        let ms = 1_600_000_000_000u64; // Sep 2020
        assert!(filter.matches(&entry("a.txt", Some("txt"), 0, Some(ms))));
        let older = 1_500_000_000_000u64; // Jul 2017
        assert!(!filter.matches(&entry("a.txt", Some("txt"), 0, Some(older))));
    }

    #[test]
    fn terms_are_anded_negations_and_groups_work() {
        let filter = Filter::parse("ext:jpg -draft");
        assert!(filter.matches(&entry("photo.jpg", Some("jpg"), 0, None)));
        assert!(!filter.matches(&entry("photo-draft.jpg", Some("jpg"), 0, None)));
        let either = Filter::parse("ext:jpg | ext:png");
        assert!(either.matches(&entry("a.png", Some("png"), 0, None)));
        assert!(!either.matches(&entry("a.gif", Some("gif"), 0, None)));
        let grouped = Filter::parse("(ext:jpg | ext:png) -small");
        assert!(grouped.matches(&entry("big.jpg", Some("jpg"), 0, None)));
        assert!(!grouped.matches(&entry("small.jpg", Some("jpg"), 0, None)));
    }

    #[test]
    fn unreadable_parts_stay_text() {
        let filter = Filter::parse("size>banana");
        assert!(filter.matches(&entry("size>banana.txt", Some("txt"), 0, None)));
    }

    #[test]
    fn glob_engine_handles_wildcards() {
        assert!(glob_match("*.rs", "main.rs"));
        assert!(glob_match("a?c", "abc"));
        assert!(!glob_match("a?c", "ac"));
        assert!(glob_match("*", ""));
        assert!(glob_match("a*b*c", "axxbyyc"));
    }
}
