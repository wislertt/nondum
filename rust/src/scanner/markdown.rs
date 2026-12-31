//! Markdown: HTML comments, except where the text shows code.

use super::Cursor;

const OPEN: &str = "<!--";
const CLOSE: &str = "-->";

struct Fence {
    mark: char,
    length: usize,
    quotes: usize,
}

pub(super) fn scan(cursor: &mut Cursor) {
    let mut fence: Option<Fence> = None;
    while !cursor.rest().is_empty() {
        if cursor.pos == cursor.line_start {
            let rest = cursor.rest();
            let line = rest.split('\n').next().unwrap_or(rest);
            let next = (cursor.pos + line.len() + 1).min(cursor.source.len());
            let (quotes, text) = unquoted(line);
            if let Some(open) = &fence {
                if quotes >= open.quotes {
                    if closes(text, open.mark, open.length) {
                        fence = None;
                    }
                    cursor.advance(next);
                    continue;
                }
                fence = None;
            }
            if let Some(mut open) = opening(line, unlisted(text), &cursor.source[next..]) {
                open.quotes = quotes;
                fence = Some(open);
                cursor.advance(next);
                continue;
            }
        }
        inline(cursor);
    }
}

fn inline(cursor: &mut Cursor) {
    let rest = cursor.rest();
    if rest.starts_with(OPEN) {
        let line_start = &cursor.source[cursor.line_start..cursor.pos];
        let starts_line = unlisted(unquoted(line_start).1).is_empty();
        let within = if starts_line {
            rest
        } else {
            &rest[..paragraph_length(rest)]
        };
        let after = &within[OPEN.len()..];
        match after.find(CLOSE) {
            Some(at) => cursor.block_comment(OPEN, CLOSE, OPEN.len() + at + CLOSE.len()),
            None if starts_line => cursor.block_comment(OPEN, CLOSE, rest.len()),
            None => cursor.take_code(cursor.pos + OPEN.len()),
        }
    } else if rest.starts_with('`') {
        let run = rest.len() - rest.trim_start_matches('`').len();
        let span = code_span_length(&rest[..paragraph_length(rest)], run);
        cursor.take_code(cursor.pos + span.unwrap_or(run));
    } else if let Some(escaped) = rest.strip_prefix('\\') {
        let width = escaped.chars().next().filter(char::is_ascii_punctuation);
        cursor.take_code(cursor.pos + 1 + width.map_or(0, char::len_utf8));
    } else {
        cursor.take_char_as_code();
    }
}

fn unquoted(line: &str) -> (usize, &str) {
    let mut text = line.trim_start();
    let mut quotes = 0;
    while let Some(inside) = text.strip_prefix('>') {
        quotes += 1;
        text = inside.trim_start();
    }
    (quotes, text)
}

fn unlisted(mut text: &str) -> &str {
    loop {
        let after_number = text.trim_start_matches(|c: char| c.is_ascii_digit());
        let item = if after_number.len() < text.len() {
            after_number.strip_prefix(['.', ')'])
        } else {
            text.strip_prefix(['-', '*', '+'])
        };
        match item.filter(|item| item.starts_with([' ', '\t'])) {
            Some(item) => text = item.trim_start(),
            None => return text,
        }
    }
}

fn run_of(text: &str, mark: char) -> usize {
    text.len() - text.trim_start_matches(mark).len()
}

fn closes(text: &str, mark: char, length: usize) -> bool {
    let run = run_of(text, mark);
    run >= length && text[run..].trim().is_empty()
}

fn opening(line: &str, text: &str, below: &str) -> Option<Fence> {
    let mark = text.chars().next().filter(|&c| c == '`' || c == '~')?;
    let length = run_of(text, mark);
    if length < 3 || (mark == '`' && text[length..].contains('`')) {
        return None;
    }
    // A deep fence with no end is more likely an indented example than a fence.
    let deep = |line: &str| line.len() - line.trim_start().len() >= 4;
    if deep(line)
        && !below
            .lines()
            .any(|end| deep(end) && closes(unquoted(end).1, mark, length))
    {
        return None;
    }
    Some(Fence {
        mark,
        length,
        quotes: 0,
    })
}

fn paragraph_length(rest: &str) -> usize {
    let mut at = 0;
    for (index, line) in rest.split_inclusive('\n').enumerate() {
        let text = line.trim_start();
        let new_block = text.is_empty()
            || text.starts_with(['#', '|', '>'])
            || text.starts_with("```")
            || text.starts_with("~~~")
            || text.starts_with(OPEN)
            || unlisted(text).len() < text.len();
        if index > 0 && new_block {
            break;
        }
        at += line.len();
    }
    at
}

fn code_span_length(rest: &str, run: usize) -> Option<usize> {
    let mut at = run;
    while let Some(found) = rest[at..].find('`') {
        at += found;
        let length = run_of(&rest[at..], '`');
        at += length;
        if length == run {
            return Some(at);
        }
    }
    None
}
