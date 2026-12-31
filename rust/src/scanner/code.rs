use super::Cursor;
use super::languages::{Dialect, Language, Quote};

// Deeper code inside strings is read as string text, so odd input cannot overflow the stack.
const MAX_DEPTH: usize = 32;

pub(super) fn scan(language: &Language, cursor: &mut Cursor) {
    Code {
        language,
        cursor,
        heredocs: Vec::new(),
        block_scalar: None,
    }
    .run(None, 0);
}

struct Code<'c, 'a> {
    language: &'c Language,
    cursor: &'c mut Cursor<'a>,
    /// Terminators of the heredocs that start on the next line, and whether they may be indented.
    heredocs: Vec<(String, bool)>,
    /// The line that opened the YAML block scalar we are in, and its indent.
    block_scalar: Option<(usize, usize)>,
}

impl Code<'_, '_> {
    fn run(&mut self, pair: Option<(char, char)>, depth: usize) {
        let mut open_brackets = 0usize;
        while let Some(c) = self.cursor.peek() {
            if self.cursor.pos == self.cursor.line_start {
                self.start_line();
            }
            if c == '\n' {
                self.cursor.step();
                self.skip_heredocs();
                continue;
            }
            if self.special(c) || self.comment() || self.string(c, depth) {
                continue;
            }
            if let Some((open, close)) = pair {
                if c == open {
                    open_brackets += 1;
                } else if c == close {
                    if open_brackets == 0 {
                        return;
                    }
                    open_brackets -= 1;
                }
            }
            self.cursor.take_char_as_code();
        }
    }

    fn dialect(&self) -> Dialect {
        self.language.dialect
    }

    fn comment(&mut self) -> bool {
        let rest = self.cursor.rest();
        let block = self
            .language
            .block
            .iter()
            .find(|(open, _)| rest.starts_with(open.as_str()));
        if let Some((open, close)) = block {
            let nested = self.dialect() == Dialect::Rust;
            let length = block_length(rest, open, close, nested);
            self.cursor.block_comment(open, close, length);
            return true;
        }
        let line = self
            .language
            .line
            .iter()
            .find(|mark| rest.starts_with(mark.as_str()));
        match line {
            Some(mark) if self.may_start_comment() => {
                self.cursor.line_comment(mark);
                true
            }
            _ => false,
        }
    }

    fn may_start_comment(&self) -> bool {
        let previous = self.cursor.previous();
        let spaced = previous.is_none_or(char::is_whitespace);
        match self.dialect() {
            Dialect::Shell => spaced || previous.is_some_and(|c| ";&|()<>`".contains(c)),
            Dialect::Yaml | Dialect::Dockerfile => spaced,
            _ => true,
        }
    }

    fn string(&mut self, c: char, depth: usize) -> bool {
        let rest = self.cursor.rest();
        let found = self
            .language
            .quotes
            .iter()
            .find(|quote| rest.starts_with(quote.mark.as_str()));
        let Some(quote) = found else {
            return false;
        };
        let mut quote = quote.clone();
        if !self.may_open_string(c, &mut quote) {
            return false;
        }
        // An unclosed quote is an ordinary character, such as an apostrophe.
        let Some(length) = string_length(rest, &quote) else {
            return false;
        };
        match quote.code {
            Some(code) if depth < MAX_DEPTH => self.string_with_code(&quote, code, depth),
            _ => self.cursor.take_code(self.cursor.pos + length),
        }
        true
    }

    fn may_open_string(&self, c: char, quote: &mut Quote) -> bool {
        let after_word = self.cursor.previous().is_some_and(char::is_alphanumeric);
        match self.dialect() {
            Dialect::JavaScript => c == '`' || !after_word,
            Dialect::Dockerfile | Dialect::Makefile => !after_word,
            Dialect::Yaml if self.block_scalar.is_some() => {
                quote.multiline = false;
                !after_word
            }
            Dialect::Yaml => {
                starts_yaml_scalar(&self.cursor.source[self.cursor.line_start..self.cursor.pos])
            }
            _ => true,
        }
    }

    fn string_with_code(&mut self, quote: &Quote, code: (&str, char, char), depth: usize) {
        let (opener, open, close) = code;
        self.cursor.take_code(self.cursor.pos + quote.mark.len());
        while let Some(c) = self.cursor.peek() {
            let rest = self.cursor.rest();
            if rest.starts_with(quote.mark.as_str()) {
                self.cursor.take_code(self.cursor.pos + quote.mark.len());
                return;
            }
            if c == '\\' && quote.escape {
                self.cursor.step();
                self.cursor.step();
            } else if rest.starts_with(opener) {
                self.cursor.take_code(self.cursor.pos + opener.len());
                self.run(Some((open, close)), depth + 1);
                self.cursor.take_char_as_code();
            } else {
                self.cursor.step();
            }
        }
    }

    fn special(&mut self, c: char) -> bool {
        let rest = self.cursor.rest();
        let length = match self.dialect() {
            Dialect::Rust if c == '\'' => char_literal_length(rest),
            Dialect::Rust if matches!(c, 'r' | 'b' | 'c') && !self.after_identifier() => {
                raw_string_length(rest)
            }
            Dialect::JavaScript if c == '/' && self.may_start_regex() => regex_length(rest),
            Dialect::Shell | Dialect::Dockerfile | Dialect::Makefile if c == '\\' => {
                escape_length(rest)
            }
            Dialect::Shell if rest.starts_with("$'") => string_length(
                &rest[1..],
                &Quote {
                    mark: "'".to_string(),
                    escape: true,
                    multiline: true,
                    code: None,
                },
            )
            .map(|length| length + 1),
            Dialect::Shell | Dialect::Terraform if rest.starts_with("<<") => self.heredoc_start(),
            Dialect::Html if c == '<' => return self.tag(),
            _ => None,
        };
        match length {
            Some(length) => {
                self.cursor.take_code(self.cursor.pos + length);
                true
            }
            None => false,
        }
    }

    fn after_identifier(&self) -> bool {
        self.cursor
            .previous()
            .is_some_and(|c| c.is_alphanumeric() || c == '_')
    }

    fn may_start_regex(&self) -> bool {
        let rest = self.cursor.rest();
        // `/>` closes a JSX tag.
        if rest.starts_with("//") || rest.starts_with("/*") || rest.starts_with("/>") {
            return false;
        }
        let before = &self.cursor.source[..self.cursor.code_end];
        let Some(last) = before.chars().next_back() else {
            return true;
        };
        if before.ends_with("++") || before.ends_with("--") {
            return false;
        }
        if "(,=:[!&|?{};+-*%^~>}".contains(last) {
            return true;
        }
        let word = before
            .rsplit(|c: char| !(c.is_alphanumeric() || c == '_' || c == '$' || c == '.'))
            .next()
            .unwrap_or_default();
        [
            "return",
            "typeof",
            "case",
            "do",
            "else",
            "in",
            "of",
            "new",
            "delete",
            "void",
            "throw",
            "instanceof",
            "yield",
            "await",
        ]
        .contains(&word)
    }

    fn heredoc_start(&mut self) -> Option<usize> {
        let rest = self.cursor.rest();
        if rest.starts_with("<<<") {
            return Some(3);
        }
        let mut tail = &rest[2..];
        let indented = tail.starts_with('-');
        if indented {
            tail = &tail[1..];
        }
        tail = tail.trim_start_matches([' ', '\t']);
        tail = tail.strip_prefix(['\'', '"', '\\']).unwrap_or(tail);
        if !tail.starts_with(|c: char| c.is_ascii_alphabetic() || c == '_') {
            return None;
        }
        let end = tail
            .find(|c: char| !(c.is_ascii_alphanumeric() || "_-.".contains(c)))
            .unwrap_or(tail.len());
        let word = &tail[..end];
        let mut length = rest.len() - tail.len() + end;
        if rest[length..].starts_with(['\'', '"']) {
            length += 1;
        }
        let indented = indented || self.dialect() == Dialect::Terraform;
        // Without its terminator this is a shift, not a heredoc.
        rest.lines()
            .skip(1)
            .any(|line| ends_heredoc(line, word, indented))
            .then(|| {
                self.heredocs.push((word.to_string(), indented));
                length
            })
    }

    fn skip_heredocs(&mut self) {
        for (word, indented) in std::mem::take(&mut self.heredocs) {
            while !self.cursor.rest().is_empty() {
                let rest = self.cursor.rest();
                let line = rest.split('\n').next().unwrap_or(rest);
                let next = (self.cursor.pos + line.len() + 1).min(self.cursor.source.len());
                let done = ends_heredoc(line, &word, indented);
                self.cursor.advance(next);
                if done {
                    break;
                }
            }
        }
    }

    // A comment mark in a quoted attribute is only text.
    fn tag(&mut self) -> bool {
        let name = self.cursor.rest()[1..].trim_start_matches('/');
        if !name.starts_with(|c: char| c.is_ascii_alphabetic()) {
            return false;
        }
        self.cursor.take_char_as_code();
        let mut after_equals = false;
        while let Some(c) = self.cursor.peek() {
            match c {
                '<' => break,
                '>' => {
                    self.cursor.take_char_as_code();
                    break;
                }
                '"' | '\'' if after_equals => {
                    let close = self.cursor.rest()[1..].find(c);
                    let length = close.map_or(1, |close| close + 2);
                    self.cursor.take_code(self.cursor.pos + length);
                    after_equals = false;
                }
                _ => {
                    if !c.is_whitespace() {
                        after_equals = c == '=';
                    }
                    self.cursor.take_char_as_code();
                }
            }
        }
        true
    }

    fn start_line(&mut self) {
        if self.dialect() != Dialect::Yaml {
            return;
        }
        let rest = self.cursor.rest();
        let line = rest.split('\n').next().unwrap_or(rest);
        let text = line.trim_start();
        if text.is_empty() {
            return;
        }
        let indent = line.len() - text.len();
        if let Some((opened_on, outer)) = self.block_scalar {
            if self.cursor.line == opened_on || indent > outer {
                return;
            }
            self.block_scalar = None;
        }
        if let Some(column) = block_scalar_column(line) {
            self.block_scalar = Some((self.cursor.line, column));
        }
    }
}

fn block_scalar_column(line: &str) -> Option<usize> {
    let code = line.split(" #").next().unwrap_or(line).trim_end();
    let (head, header) = code.rsplit_once(' ').unwrap_or(("", code));
    let header = header.strip_prefix(['|', '>'])?;
    if !header
        .chars()
        .all(|c| c.is_ascii_digit() || c == '+' || c == '-')
    {
        return None;
    }
    let head = head.trim_end();
    if !(head.is_empty() || head.ends_with([':', '-'])) {
        return None;
    }
    let indent = line.len() - line.trim_start().len();
    let key = line.trim_start_matches([' ', '-']);
    Some(if key.starts_with(['|', '>']) {
        indent
    } else {
        line.len() - key.len()
    })
}

fn starts_yaml_scalar(before: &str) -> bool {
    let text = before.trim_end();
    let spaced = text.len() < before.len();
    match text.chars().next_back() {
        None | Some(':' | '[' | '{' | ',') => true,
        Some('-' | '?') => spaced,
        Some(_) => {
            let token = text.rsplit(' ').next().unwrap_or(text);
            spaced && token.starts_with(['!', '&'])
        }
    }
}

fn ends_heredoc(line: &str, word: &str, indented: bool) -> bool {
    let line = if indented { line.trim_start() } else { line };
    line.trim_end() == word
}

fn block_length(rest: &str, open: &str, close: &str, nested: bool) -> usize {
    let mut at = open.len();
    let mut depth = 1;
    while at < rest.len() {
        let tail = &rest[at..];
        if tail.starts_with(close) {
            at += close.len();
            depth -= 1;
            if depth == 0 {
                return at;
            }
        } else if nested && tail.starts_with(open) {
            at += open.len();
            depth += 1;
        } else {
            at += tail.chars().next().map_or(1, char::len_utf8);
        }
    }
    rest.len()
}

fn string_length(rest: &str, quote: &Quote) -> Option<usize> {
    let mut chars = rest.char_indices().skip(quote.mark.chars().count());
    while let Some((at, c)) = chars.next() {
        if quote.escape && c == '\\' {
            chars.next();
        } else if rest[at..].starts_with(quote.mark.as_str()) {
            return Some(at + quote.mark.len());
        } else if c == '\n' && !quote.multiline {
            return None;
        }
    }
    None
}

fn escape_length(rest: &str) -> Option<usize> {
    let escaped = rest[1..].chars().next().filter(|&c| c != '\n');
    Some(1 + escaped.map_or(0, char::len_utf8))
}

// A lifetime such as `'a` has no closing quote, so it is no literal.
fn char_literal_length(rest: &str) -> Option<usize> {
    let mut chars = rest.char_indices().skip(1);
    let (_, first) = chars.next()?;
    if first == '\\' {
        chars.next()?;
        return chars
            .take_while(|&(_, c)| c != '\n')
            .find(|&(_, c)| c == '\'')
            .map(|(at, _)| at + 1);
    }
    match chars.next()? {
        (at, '\'') => Some(at + 1),
        _ => None,
    }
}

fn raw_string_length(rest: &str) -> Option<usize> {
    let tail = rest.strip_prefix(['b', 'c']).unwrap_or(rest);
    let tail = tail.strip_prefix('r')?;
    let inside = tail.trim_start_matches('#');
    let hashes = tail.len() - inside.len();
    let inside = inside.strip_prefix('"')?;
    let close = format!("\"{}", "#".repeat(hashes));
    let end = inside.find(&close)?;
    Some(rest.len() - inside.len() + end + close.len())
}

fn regex_length(rest: &str) -> Option<usize> {
    let mut chars = rest.char_indices().skip(1);
    let mut in_class = false;
    while let Some((at, c)) = chars.next() {
        match c {
            '\\' => {
                chars.next();
            }
            '[' => in_class = true,
            ']' => in_class = false,
            '\n' => return None,
            '/' if !in_class => {
                // A slash that starts a comment does not close a regex.
                let next = rest[at + 1..].chars().next();
                return (!matches!(next, Some('/' | '*'))).then_some(at + 1);
            }
            _ => {}
        }
    }
    None
}
