//! The monitor's text as ink: the glass is a few dozen scene units wide, so
//! the lines are drawn as words (bars), each toned by what the word is. The
//! lines are the session's real output; only the font is left out.

use super::{SCREEN_COLS, Screen};

/// What a word is, to colour its bar.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tone {
    Plain,
    /// `ok`, `passed`, `done`, `✓`: green.
    Good,
    /// `error`, `failed`, `panicked`: red.
    Bad,
    /// A path or a flag.
    Path,
    /// A number.
    Number,
    /// A quoted string.
    Text,
}

/// One word: where it starts, how long it is (in columns) and its tone.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Word {
    pub col: usize,
    pub len: usize,
    pub tone: Tone,
}

fn tone_of(word: &str) -> Tone {
    let lower = word.to_lowercase();
    let lower = lower.trim_matches(|c: char| !c.is_alphanumeric());
    if matches!(
        lower,
        "ok" | "pass" | "passed" | "done" | "success" | "succeeded" | "finished"
    ) || word.contains('✓')
    {
        Tone::Good
    } else if matches!(
        lower,
        "error" | "failed" | "fail" | "panicked" | "fatal" | "denied"
    ) || word.contains('✗')
    {
        Tone::Bad
    } else if word.contains('/')
        || word.contains('\\')
        || word.starts_with('-')
        || word.contains('.') && word.chars().any(char::is_alphabetic)
    {
        Tone::Path
    } else if word.chars().any(|c| c.is_ascii_digit()) && !word.chars().any(char::is_alphabetic) {
        Tone::Number
    } else if word.starts_with(['"', '\'', '`']) {
        Tone::Text
    } else {
        Tone::Plain
    }
}

/// The words of `line`, in columns of the glass. Leading spaces are kept as
/// the line's indent.
pub fn words(line: &str) -> Vec<Word> {
    let mut out = Vec::new();
    let mut col = 0;
    let mut chars = line.chars().peekable();
    while chars.peek().is_some() && col < SCREEN_COLS {
        if chars.peek().is_some_and(|c| c.is_whitespace()) {
            chars.next();
            col += 1;
            continue;
        }
        let mut word = String::new();
        while let Some(c) = chars.peek().copied().filter(|c| !c.is_whitespace()) {
            word.push(c);
            chars.next();
        }
        let len = word.chars().count().min(SCREEN_COLS - col);
        out.push(Word {
            col,
            len,
            tone: tone_of(&word),
        });
        col += word.chars().count();
    }
    out
}

/// The rows to draw for `screen`: its real lines as words.
pub fn rows(screen: &Screen) -> Vec<Vec<Word>> {
    screen.lines.iter().map(|l| words(l)).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn words_keep_their_columns_and_lengths() {
        let w = words("  cargo test -p core");
        assert_eq!(
            w.iter().map(|w| (w.col, w.len)).collect::<Vec<_>>(),
            [(2, 5), (8, 4), (13, 2), (16, 4)]
        );
        assert!(words("").is_empty() && words("   ").is_empty());
    }

    #[test]
    fn words_are_toned_by_what_they_are() {
        let tone = |s: &str| words(s)[0].tone;
        assert_eq!(tone("ok"), Tone::Good);
        assert_eq!(tone("PASSED"), Tone::Good);
        assert_eq!(tone("error:"), Tone::Bad);
        assert_eq!(tone("src/main.rs"), Tone::Path);
        assert_eq!(tone("--locked"), Tone::Path);
        assert_eq!(tone("1234"), Tone::Number);
        assert_eq!(tone("\"quoted\""), Tone::Text);
        assert_eq!(tone("hello"), Tone::Plain);
    }

    #[test]
    fn a_line_never_runs_past_the_glass() {
        let long = "x".repeat(200);
        let w = words(&long);
        assert_eq!(w.len(), 1);
        assert!(w[0].col + w[0].len <= SCREEN_COLS);
        let many = "a ".repeat(100);
        assert!(words(&many).iter().all(|w| w.col < SCREEN_COLS));
    }

    #[test]
    fn rows_follow_the_screens_real_lines() {
        let screen = Screen {
            lines: vec!["test result: ok".into(), String::new()],
            ..Screen::default()
        };
        let r = rows(&screen);
        assert_eq!(r.len(), 2);
        assert_eq!(r[0].last().map(|w| w.tone), Some(Tone::Good));
        assert!(r[1].is_empty());
    }
}
