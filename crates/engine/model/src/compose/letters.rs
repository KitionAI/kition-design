//! How large words can be in a place. The kit sets them later; here it is only guessed how wide they come out, to
//! choose a size and where a title breaks before anything is drawn.

use std::sync::LazyLock;

use icu_provider::prelude::*;
use icu_segmenter::WordSegmenter;
use icu_segmenter::provider::{Baked, SegmenterDictionaryAutoV1, SegmenterDictionaryExtendedV1};

/// The dictionary of Chinese and Japanese words. That of Thai and its neighbors is as large and stays out.
struct Dictionary;

impl DataProvider<SegmenterDictionaryAutoV1> for Dictionary {
    fn load(&self, request: DataRequest<'_>) -> Result<DataResponse<SegmenterDictionaryAutoV1>, DataError> {
        Baked.load(request)
    }
}

impl DataProvider<SegmenterDictionaryExtendedV1> for Dictionary {
    fn load(&self, request: DataRequest<'_>) -> Result<DataResponse<SegmenterDictionaryExtendedV1>, DataError> {
        Err(DataErrorKind::IdentifierNotFound.with_req(SegmenterDictionaryExtendedV1::INFO, request))
    }
}

static WORDS: LazyLock<WordSegmenter> = LazyLock::new(|| {
    let mut words = WordSegmenter::new_for_non_complex_scripts(Default::default()).static_to_owned();
    // Without its dictionary it still ends words where the script changes.
    let _ = words.load_dictionary_unstable(&Dictionary);
    words
});

/// Rounded as in the editor: a half goes up.
pub fn round(value: f64) -> f64 {
    (value + 0.5).floor()
}

fn is_wide_letter(letter: char) -> bool {
    matches!(letter, '\u{2e80}'..='\u{9fff}' | '\u{ac00}'..='\u{d7af}' | '\u{f900}'..='\u{faff}' | '\u{ff00}'..='\u{ff60}')
}

/// Whether there are Chinese, Japanese or Korean letters in it.
pub fn is_wide(text: &str) -> bool {
    text.chars().any(is_wide_letter)
}

/// How wide the letters of a font are, against a font of usual width.
fn width_in(font: &str) -> f64 {
    match font {
        "Smiley Sans" => 0.82,
        "Bricolage Grotesque" => 0.97,
        "Source Serif 4" => 0.95,
        "Inter" => 1.03,
        "JetBrains Mono" => 1.1,
        _ => 1.0,
    }
}

/// How wide a line is, in parts of its font size, with `spacing` after each letter.
pub fn width_of(line: &str, font: &str, spacing: f64) -> f64 {
    let letter = |letter: char| match letter {
        ' ' | '.' | ',' | ':' | ';' | '\'' | '|' | '!' | 'i' | 'I' | 'j' | 'l' | '(' | ')' | '[' | ']' | '·' => 0.31,
        'm' | 'w' | 'M' | 'W' | '@' | '%' => 0.9,
        'A'..='Z' | '&' | '¥' | '$' | '€' | '£' => 0.68,
        '0'..='9' => 0.6,
        'f' | 't' | 'r' | '-' | '–' | '"' => 0.42,
        _ => 0.56,
    };
    // Its Latin letters are wide beside its Chinese ones.
    let latin = if font == "Screen Sans SC" { 1.07 } else { 1.0 };
    let its = |one: char| if is_wide_letter(one) { 1.0 } else { letter(one) * latin };
    line.chars().fold(0.0, |width, one| width + its(one) + spacing) * width_in(font)
}

/// A mark that opens something: the word after it goes with it.
fn opens(letter: char) -> bool {
    matches!(letter, '(' | '[' | '{' | '“' | '‘' | '«' | '（' | '［' | '｛' | '「' | '『' | '《' | '〈' | '【' | '〔')
}

/// A mark that is not read, and goes with the word before it.
fn is_mark(letter: char) -> bool {
    match letter {
        '$' | '+' | '<' | '=' | '>' | '^' | '`' | '|' | '~' | '＄' | '＋' => false,
        '\u{a1}' | '\u{a7}' | '\u{b6}' | '\u{b7}' | '\u{bb}' | '\u{bf}' | '\u{30fb}' => true,
        '\u{2010}'..='\u{2027}' | '\u{2030}'..='\u{205e}' | '\u{3001}'..='\u{3003}' | '\u{3008}'..='\u{3011}' | '\u{3014}'..='\u{301f}' => true,
        '\u{ff01}'..='\u{ff0f}' | '\u{ff1a}'..='\u{ff1b}' | '\u{ff1f}'..='\u{ff20}' | '\u{ff3b}'..='\u{ff3d}' | '\u{ff5b}'..='\u{ff65}' => true,
        letter => letter.is_ascii_punctuation() || letter.is_whitespace(),
    }
}

/// A word of one letter that goes with any other, and makes none with the next.
fn is_particle(letter: char) -> bool {
    "的了着过和与及或在是也都就又还不没很最更太把被让给到从向对为你我他她它这那来去上下".contains(letter)
}

/// A word of one letter that says what kind of thing the word before it names: 绘画班, 设计周.
fn is_kind(word: &str) -> bool {
    let mut letters = word.chars();
    letters.next().is_some_and(|letter| "班会展节店馆日课周季赛营社街城园院厅吧屋坊堂所站团队奖".contains(letter)) && letters.next().is_none()
}

/// What happens to the thing the words before it name: 冬季新品上市, 儿童绘画班招生.
fn is_news(word: &str) -> bool {
    [
        "上市", "上新", "上线", "回归", "活动", "招生", "招聘", "招募", "报名", "开业", "开张", "开放", "开幕", "开课", "开售", "开抢", "启动",
        "来袭", "登场", "体验", "课堂", "通知", "预告", "现场",
    ]
    .contains(&word)
}

/// Two letters beside each other that the dictionary takes for a word each are one it does not know (夜跑): they
/// stay together. Of three, the last two do.
fn joined(pieces: Vec<&str>) -> Vec<String> {
    let is_single = |piece: &&&str| {
        let mut letters = piece.chars();
        letters.next().is_some_and(|letter| is_wide_letter(letter) && !is_mark(letter) && !is_particle(letter)) && letters.next().is_none()
    };
    let mut words = Vec::new();
    let mut rest = pieces.as_slice();
    while let Some((first, after)) = rest.split_first() {
        let singles = rest.iter().take_while(is_single).count();
        match after.split_first().filter(|_| singles >= 2 && singles % 2 == 0) {
            Some((second, after)) => {
                words.push(format!("{first}{second}"));
                rest = after;
            }
            None => {
                words.push((*first).to_owned());
                rest = after;
            }
        }
    }
    words
}

/// The words of a line that has no spaces between them, each with the marks that go with it.
fn words_in(line: &str) -> Vec<String> {
    let ends: Vec<usize> = WORDS.as_borrowed().segment_str(line).collect();
    let pieces = ends.iter().zip(ends.iter().skip(1)).filter_map(|(from, to)| line.get(*from..*to)).collect();
    let mut words: Vec<String> = Vec::new();
    for word in joined(pieces) {
        match words.last_mut() {
            Some(before)
                if before.chars().next_back().is_some_and(opens)
                    || word.chars().all(|letter| is_mark(letter) && !opens(letter))
                    || is_kind(&word) && before.chars().next_back().is_some_and(|letter| is_wide_letter(letter) && !is_mark(letter)) =>
            {
                before.push_str(&word);
            }
            _ => words.push(word),
        }
    }
    words
}

/// A title on one line.
pub fn unbroken(text: &str) -> String {
    let lines: Vec<&str> = text.lines().map(str::trim).filter(|line| !line.is_empty()).collect();
    lines.join(if is_wide(text) { "" } else { " " })
}

/// The ways to set a title in up to `most` lines, broken between words. One with breaks of its own keeps them.
pub fn ways(text: &str, most: usize) -> Vec<Vec<String>> {
    let own: Vec<String> = text.lines().map(|line| line.trim().to_owned()).filter(|line| !line.is_empty()).collect();
    let wide = is_wide(text);
    let glue = if wide { "" } else { " " };
    if own.len() > 1 {
        let joined = vec![own.join(glue)];
        return if own.len() <= most { vec![own] } else { vec![own, joined] };
    }
    let line = own.into_iter().next().unwrap_or_default();
    let pieces: Vec<String> = if wide { words_in(&line) } else { line.split_whitespace().map(str::to_owned).collect() };
    let width = |line: &str| width_of(line, "", 0.0);
    let whole = width(&line);
    let mut all = vec![vec![line]];
    for count in 2..=most.min(pieces.len()) {
        let each = whole / count as f64;
        let mut lines: Vec<String> = Vec::new();
        let mut now = String::new();
        for (at, piece) in pieces.iter().enumerate() {
            let longer = if now.is_empty() { piece.clone() } else { format!("{now}{glue}{piece}") };
            let further = (width(&longer) - each).abs() - (width(&now) - each).abs();
            // Of two ways as even, the shorter line comes first (新品/芋泥波波), unless the last word is told of all before it.
            let is_told = matches!(pieces.get(at + 1..), Some([last]) if is_news(last));
            let enough = if further.abs() < 1e-6 { !is_told } else { further > 0.0 };
            let left = count - 1 - lines.len();
            if !now.is_empty() && left > 0 && (enough || pieces.len() - at <= left) {
                lines.push(now.trim().to_owned());
                now = piece.clone();
            } else {
                now = longer;
            }
        }
        lines.push(now.trim().to_owned());
        // A line of one Chinese letter looks like a mistake.
        if !wide || lines.iter().all(|line| width(line) >= 1.9) {
            all.push(lines);
        }
    }
    all
}

/// A place for words, and how they are set in it.
#[derive(Clone, Copy, Debug)]
pub struct Room<'a> {
    pub width: f64,
    pub height: f64,
    pub font: &'a str,
    pub line_spacing: f64,
    pub lines: usize,
    /// The largest they may be.
    pub most: f64,
}

/// The words with their breaks, as large as the room lets them be.
pub fn set_in(text: &str, room: &Room<'_>) -> (String, f64) {
    let mut best = (text.to_owned(), 0.0);
    for way in ways(text, room.lines) {
        let widest = way.iter().map(|line| width_of(line, room.font, 0.0)).fold(0.5, f64::max);
        let size = (room.width * 0.97 / widest).min(room.height / (way.len() as f64 * room.line_spacing)).min(room.most);
        // One line more has to be worth it.
        if size > best.1 * 1.06 {
            best = (way.join("\n"), size);
        }
    }
    (best.0, round(best.1).max(8.0))
}

/// How many lines words take at a size in a width. Chinese breaks anywhere, others between words.
pub fn lines_at(text: &str, size: f64, width: f64, font: &str) -> f64 {
    let lines_of = |line: &str| {
        let room = width / size;
        if is_wide(line) {
            return (width_of(line, font, 0.0) / room).ceil().max(1.0);
        }
        let space = width_of(" ", font, 0.0);
        let (mut lines, mut used) = (1.0, 0.0);
        for word in line.split_whitespace().map(|word| width_of(word, font, 0.0)) {
            if used > 0.0 && used + space + word > room {
                lines += 1.0;
                used = word;
            } else {
                used += if used > 0.0 { space + word } else { word };
            }
        }
        lines
    };
    text.split('\n').map(lines_of).sum()
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    fn broken(text: &str, lines: usize) -> String {
        ways(text, lines).pop().unwrap().join("/")
    }

    #[test]
    fn a_title_breaks_between_words() {
        for (text, lines, set) in [
            ("城市夜跑活动", 2, "城市夜跑/活动"),
            ("冬季新品上市", 2, "冬季新品/上市"),
            ("新品芋泥波波", 2, "新品/芋泥波波"),
            ("桂花拿铁回归", 2, "桂花拿铁/回归"),
            ("社区二手市集", 2, "社区/二手市集"),
            ("图书馆开放日", 2, "图书馆/开放日"),
            ("儿童绘画班招生", 2, "儿童绘画班/招生"),
            ("只要¥199", 2, "只要/¥199"),
            ("读《活着》", 2, "读《活着》"),
            ("一起读《活着》", 2, "一起读/《活着》"),
            ("你好，世界！", 2, "你好，/世界！"),
            ("What useful things look like", 2, "What useful/things look like"),
        ] {
            assert_eq!(broken(text, lines), set);
        }
    }

    #[test]
    fn breaks_a_person_made_stay() {
        assert_eq!(ways("来和我们\n一起做事", 3), [["来和我们", "一起做事"]]);
        assert_eq!(ways("a\nb\nc", 2).len(), 2);
    }

    #[test]
    fn a_title_is_as_large_as_its_room() {
        let room = Room { width: 900.0, height: 600.0, font: "", line_spacing: 1.0, lines: 2, most: f64::INFINITY };
        assert_eq!(set_in("秋日市集", &room), ("秋日\n市集".to_owned(), 300.0));
        assert_eq!(set_in("秋日市集", &Room { most: 90.0, ..room }), ("秋日市集".to_owned(), 90.0));
        assert_eq!(lines_at("秋日市集", 300.0, 900.0, ""), 2.0);
        // Two lines would hold the letters, not the words.
        assert_eq!(lines_at("wonderful wonderful wonderful", 100.0, 800.0, ""), 3.0);
    }
}
