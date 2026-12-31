use super::Cursor;

const OPEN: &str = "<!--";
const CLOSE: &str = "-->";

struct Fence {
    mark: char,
    length: usize,
    quotes: usize,
    /// The column where the text of its list item starts, 0 outside a list.
    item: usize,
    close_before: usize,
}

pub(super) fn scan(cursor: &mut Cursor) {
    let mut fence: Option<Fence> = None;
    let mut quotes = 0;
    let mut items = Vec::new();
    while !cursor.rest().is_empty() {
        if cursor.pos == cursor.line_start {
            let (line, next) = cursor.line_and_next();
            if let Some(open) = &fence {
                let (depth, text) = unquoted(line, open.quotes);
                let inside = text.trim().is_empty() || indent(text) >= open.item;
                if depth == open.quotes && inside {
                    if indent(text) < open.close_before && closes(text, open.mark, open.length) {
                        fence = None;
                    }
                    cursor.advance(next);
                    continue;
                }
            }
            let (depth, text) = unquoted(line, usize::MAX);
            if depth != quotes {
                quotes = depth;
                items.clear();
            }
            let text_at = enter_items(text, &mut items);
            let item = items.last().copied().unwrap_or(0);
            fence = opening(text, text_at, item, quotes, &cursor.source[next..]);
            if fence.is_some() {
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
        let (quotes, text) = unquoted(line_start, usize::MAX);
        let starts_line = unlisted(text).is_empty();
        let within = if starts_line {
            rest
        } else {
            &rest[..paragraph_length(cursor)]
        };
        let after = &within[OPEN.len()..];
        match after.find(CLOSE) {
            Some(at) => block_comment(cursor, OPEN.len() + at + CLOSE.len(), quotes),
            None if starts_line => block_comment(cursor, rest.len(), quotes),
            None => cursor.take_code(cursor.pos + OPEN.len()),
        }
    } else if rest.starts_with('`') {
        let run = run_of(rest, '`');
        let span = code_span_length(&rest[..paragraph_length(cursor)], run);
        cursor.take_code(cursor.pos + span.unwrap_or(run));
    } else if let Some(escaped) = rest.strip_prefix('\\') {
        let width = escaped.chars().next().filter(char::is_ascii_punctuation);
        cursor.take_code(cursor.pos + 1 + width.map_or(0, char::len_utf8));
    } else {
        cursor.take_char_as_code();
    }
}

fn block_comment(cursor: &mut Cursor, length: usize, quotes: usize) {
    cursor.block_comment(OPEN, CLOSE, length);
    if let Some(comment) = cursor.comments.last_mut() {
        for line in comment.lines.iter_mut().skip(1) {
            *line = unquoted(line, quotes).1.trim().to_string();
        }
    }
}

fn unquoted(line: &str, most: usize) -> (usize, &str) {
    let mut text = line;
    let mut quotes = 0;
    while quotes < most
        && let Some(inside) = text.trim_start().strip_prefix('>')
    {
        quotes += 1;
        text = inside.strip_prefix(' ').unwrap_or(inside);
    }
    (quotes, text)
}

fn after_item_mark(text: &str) -> Option<&str> {
    let after_number = text.trim_start_matches(|c: char| c.is_ascii_digit());
    let item = if after_number.len() < text.len() {
        after_number.strip_prefix(['.', ')'])
    } else {
        text.strip_prefix(['-', '*', '+'])
    };
    item.filter(|item| item.starts_with([' ', '\t']))
        .map(str::trim_start)
}

fn unlisted(text: &str) -> &str {
    let mut text = text.trim_start();
    while let Some(inside) = after_item_mark(text) {
        text = inside;
    }
    text
}

fn enter_items(line: &str, items: &mut Vec<usize>) -> usize {
    let mut text = line.trim_start();
    if !text.is_empty() {
        items.retain(|&item| item <= indent(line));
    }
    while let Some(inside) = after_item_mark(text) {
        text = inside;
        items.push(columns(&line[..line.len() - text.len()]));
    }
    line.len() - text.len()
}

fn columns(text: &str) -> usize {
    text.chars().fold(0, |column, c| match c {
        '\t' => (column / 4 + 1) * 4,
        _ => column + 1,
    })
}

fn indent(line: &str) -> usize {
    columns(&line[..line.len() - line.trim_start().len()])
}

fn run_of(text: &str, mark: char) -> usize {
    text.len() - text.trim_start_matches(mark).len()
}

fn closes(line: &str, mark: char, length: usize) -> bool {
    let text = line.trim_start();
    let run = run_of(text, mark);
    run >= length && text[run..].trim().is_empty()
}

fn opening(line: &str, text_at: usize, item: usize, quotes: usize, below: &str) -> Option<Fence> {
    let text = &line[text_at..];
    let mark = text.chars().next().filter(|&c| c == '`' || c == '~')?;
    let length = run_of(text, mark);
    if length < 3 || (mark == '`' && text[length..].contains('`')) {
        return None;
    }
    let column = columns(&line[..text_at]);
    let deep = column >= item + 4;
    // A deep fence with no end is more likely an indented example than a fence.
    if deep
        && !below.lines().any(|end| {
            let end = unquoted(end, quotes).1;
            indent(end) >= item + 4 && closes(end, mark, length)
        })
    {
        return None;
    }
    Some(Fence {
        mark,
        length,
        quotes,
        item,
        close_before: if deep { column } else { item } + 4,
    })
}

fn paragraph_length(cursor: &Cursor) -> usize {
    let rest = cursor.rest();
    let line = &cursor.source[cursor.line_start..];
    if is_heading(unlisted(unquoted(line, usize::MAX).1)) {
        return cursor.line_and_next().0.len();
    }
    let mut at = 0;
    for (index, line) in rest.split_inclusive('\n').enumerate() {
        let text = line.trim_start();
        let new_block = text.is_empty()
            || text.starts_with(['#', '|', '>'])
            || text.starts_with("```")
            || text.starts_with("~~~")
            || text.starts_with(OPEN)
            || after_item_mark(text).is_some();
        if index > 0 && new_block {
            break;
        }
        at += line.len();
    }
    at
}

fn is_heading(text: &str) -> bool {
    let run = run_of(text, '#');
    (1..=6).contains(&run) && text[run..].starts_with([' ', '\t'])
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
