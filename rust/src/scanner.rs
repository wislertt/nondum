mod code;
mod languages;
mod markdown;

pub use languages::{Language, language_for, language_for_script};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Comment {
    pub line: usize,
    /// Characters before the opening mark on its line.
    pub indent: usize,
    pub code_before: bool,
    pub code_after: bool,
    pub lines: Vec<String>,
}

/// Bytes that are not UTF-8 are replaced, so such a file is still read.
pub fn scan(language: &Language, source: &[u8]) -> Vec<Comment> {
    let text = String::from_utf8_lossy(source).replace("\r\n", "\n");
    let text = text.strip_prefix('\u{feff}').unwrap_or(&text);
    let mut cursor = Cursor::new(text);
    if language.dialect == languages::Dialect::Markdown {
        markdown::scan(&mut cursor);
    } else {
        code::scan(language, &mut cursor);
    }
    cursor.comments
}

struct Cursor<'a> {
    source: &'a str,
    pos: usize,
    line: usize,
    line_start: usize,
    line_has_code: bool,
    /// Where the last code ended, comments and blanks left out.
    code_end: usize,
    last_comment_line: usize,
    comments: Vec<Comment>,
}

impl<'a> Cursor<'a> {
    fn new(source: &'a str) -> Self {
        Self {
            source,
            pos: 0,
            line: 1,
            line_start: 0,
            line_has_code: false,
            code_end: 0,
            last_comment_line: 0,
            comments: Vec::new(),
        }
    }

    fn rest(&self) -> &'a str {
        &self.source[self.pos..]
    }

    fn line_and_next(&self) -> (&'a str, usize) {
        let rest = self.rest();
        let line = rest.split('\n').next().unwrap_or(rest);
        (line, (self.pos + line.len() + 1).min(self.source.len()))
    }

    fn peek(&self) -> Option<char> {
        self.rest().chars().next()
    }

    fn previous(&self) -> Option<char> {
        self.source[..self.pos].chars().next_back()
    }

    fn advance(&mut self, to: usize) {
        for (i, byte) in self.source.as_bytes()[self.pos..to].iter().enumerate() {
            if *byte == b'\n' {
                self.line += 1;
                self.line_start = self.pos + i + 1;
                self.line_has_code = false;
            }
        }
        self.pos = to;
    }

    fn step(&mut self) {
        let width = self.peek().map_or(0, char::len_utf8);
        self.advance(self.pos + width);
    }

    fn mark_code(&mut self) {
        self.line_has_code = true;
        if self.last_comment_line == self.line
            && let Some(comment) = self.comments.last_mut()
        {
            comment.code_after = true;
        }
    }

    fn take_code(&mut self, to: usize) {
        self.mark_code();
        self.advance(to);
        self.mark_code();
        self.code_end = to;
    }

    fn take_char_as_code(&mut self) {
        match self.peek() {
            Some(c) if c.is_whitespace() => self.step(),
            Some(c) => self.take_code(self.pos + c.len_utf8()),
            None => {}
        }
    }

    fn take_comment(&mut self, end: usize, lines: Vec<String>) {
        let line = self.line;
        let indent = self.source[self.line_start..self.pos].chars().count();
        let code_before = self.line_has_code;
        self.advance(end);
        self.last_comment_line = self.line;
        self.comments.push(Comment {
            line,
            indent,
            code_before,
            code_after: false,
            lines,
        });
    }

    fn line_comment(&mut self, mark: &str) {
        let rest = self.rest();
        let length = rest.find('\n').unwrap_or(rest.len());
        let text = after_opener(&rest[mark.len()..length], mark);
        self.take_comment(self.pos + length, vec![text.to_string()]);
    }

    /// `length` counts both marks; an unclosed comment runs to the end of the file.
    fn block_comment(&mut self, open: &str, close: &str, length: usize) {
        let whole = &self.rest()[..length];
        let inside = &whole[open.len()..];
        let inside = inside.strip_suffix(close).unwrap_or(inside);
        let c_like = open == "/*";
        let mut lines: Vec<String> = inside
            .split('\n')
            .enumerate()
            .map(|(i, line)| match i {
                0 => after_opener(line, open).to_string(),
                _ if c_like => line.trim().trim_start_matches('*').trim().to_string(),
                _ => line.trim().to_string(),
            })
            .collect();
        if c_like && let Some(last) = lines.last_mut() {
            // `**/` closes too, but the star of `src/*` belongs to the text.
            let kept = last.trim_end_matches('*');
            if kept.is_empty() || kept.ends_with(char::is_whitespace) {
                last.truncate(kept.trim_end().len());
            }
        }
        self.take_comment(self.pos + length, lines);
    }
}

// Doc comments repeat the opener's last character or add `!`.
fn after_opener<'a>(text: &'a str, opener: &str) -> &'a str {
    let repeated = opener.chars().next_back().unwrap_or('!');
    text.trim_start_matches(repeated)
        .trim_start_matches('!')
        .trim()
}

#[cfg(test)]
mod tests;
