use std::collections::BTreeMap;
use std::fmt;

use jiff::Span;
use jiff::civil::Date;

use crate::scanner::Comment;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Rule {
    pub days: u32,
    pub from_defer: bool,
    pub forbidden: bool,
}

pub type Rules = BTreeMap<String, Rule>;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SyntaxError {
    WrongCase(String),
    MissingColon,
    StraySpace,
    UnclosedParen,
    EmptyParens,
    EmptyField,
    MissingTitle,
    BadDate(String),
    UnknownField(String),
    BadOwner(String),
    RepeatedField(&'static str),
    SecondDate,
    OwnerAfterDate,
    PositionAfterKey,
    DueBeforeDefer,
}

impl fmt::Display for SyntaxError {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        match self {
            Self::WrongCase(word) => {
                write!(f, "write `{}`, not `{word}`", word.to_ascii_uppercase())
            }
            Self::MissingColon => write!(f, "no `:` before the title"),
            Self::StraySpace => write!(f, "no space goes before `(` or `:`"),
            Self::UnclosedParen => write!(f, "`(` is not closed"),
            Self::EmptyParens => write!(f, "the parentheses are empty"),
            Self::EmptyField => write!(f, "a field is empty"),
            Self::MissingTitle => write!(f, "the title is missing"),
            Self::BadDate(value) => write!(f, "`{value}` is not a date (YYYY-MM-DD)"),
            Self::UnknownField(key) => write!(f, "unknown field `{key}`"),
            Self::BadOwner(value) => write!(f, "`{value}` is not an owner name"),
            Self::RepeatedField(field) => write!(f, "`{field}` is given twice"),
            Self::SecondDate => write!(f, "a second date is written `due=`"),
            Self::OwnerAfterDate => write!(f, "the owner goes before the date"),
            Self::PositionAfterKey => write!(f, "a field without `key=` follows one with it"),
            Self::DueBeforeDefer => write!(f, "the due date is before the defer date"),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Marker {
    pub line: usize,
    pub end_line: usize,
    pub word: String,
    pub owner: Option<String>,
    pub defer: Option<Date>,
    pub due: Option<Date>,
    /// The first day the marker counts as ready.
    pub remind_on: Option<Date>,
    pub title: String,
    pub body: String,
    pub links: Vec<String>,
    pub errors: Vec<SyntaxError>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum State {
    Unscheduled,
    Deferred,
    Ready,
    Overdue,
}

impl Marker {
    pub fn state(&self, today: Date) -> State {
        if self.due.is_some_and(|due| today > due) {
            State::Overdue
        } else if self.remind_on.is_some_and(|day| today >= day) {
            State::Ready
        } else if self.remind_on.is_some() {
            State::Deferred
        } else {
            State::Unscheduled
        }
    }
}

pub fn parse(comments: &[Comment], rules: &Rules) -> Vec<Marker> {
    let lines: Vec<Line> = comments
        .iter()
        .flat_map(|comment| {
            comment
                .lines
                .iter()
                .enumerate()
                .map(move |(offset, text)| Line {
                    number: comment.line + offset,
                    comment,
                    text: text.trim(),
                })
        })
        .collect();
    let mut markers = Vec::new();
    for (index, line) in lines.iter().enumerate() {
        let Some((written, word, rule)) = marker_word(line.text, rules) else {
            continue;
        };
        let mut marker = marker(word, rule, &line.text[written.len()..], line.number);
        if written != word {
            let error = SyntaxError::WrongCase(written.to_string());
            marker.errors.insert(0, error);
        }
        let body = body(line, &lines[index + 1..], rules);
        marker.end_line += body.len();
        marker.body = body.join("\n");
        for text in [&marker.title, &marker.body] {
            add_links(text, &mut marker.links);
        }
        markers.push(marker);
    }
    markers
}

struct Line<'a> {
    number: usize,
    comment: &'a Comment,
    text: &'a str,
}

fn body<'a>(marker: &Line<'a>, below: &[Line<'a>], rules: &Rules) -> Vec<&'a str> {
    let mut body = Vec::new();
    if marker.comment.code_before {
        return body;
    }
    let mut last = marker;
    for line in below {
        let same_comment = std::ptr::eq(line.comment, last.comment);
        let joined = same_comment
            || (!last.comment.code_after
                && !line.comment.code_before
                && line.comment.indent == marker.comment.indent);
        if !joined
            || line.number != last.number + 1
            || line.text.is_empty()
            || marker_word(line.text, rules).is_some()
        {
            break;
        }
        body.push(line.text);
        last = line;
    }
    body
}

fn add_links(text: &str, links: &mut Vec<String>) {
    let mut rest = text;
    while let Some(start) = rest.find("http") {
        rest = &rest[start..];
        let Some(address) = rest
            .strip_prefix("https://")
            .or_else(|| rest.strip_prefix("http://"))
        else {
            rest = &rest["http".len()..];
            continue;
        };
        let scheme = rest.len() - address.len();
        let end = rest.find(char::is_whitespace).unwrap_or(rest.len());
        let link = trim_link(&rest[..end]);
        if link.len() > scheme && !links.iter().any(|seen| seen == link) {
            links.push(link.to_string());
        }
        rest = &rest[end..];
    }
}

fn trim_link(mut link: &str) -> &str {
    loop {
        let Some(last) = link.chars().next_back() else {
            return link;
        };
        let unmatched = |open| link.matches(open).count() < link.matches(last).count();
        let drop = match last {
            '.' | ',' | ';' | ':' | '!' | '?' | '\'' | '"' | '`' | '>' => true,
            ')' => unmatched('('),
            ']' => unmatched('['),
            '}' => unmatched('{'),
            _ => false,
        };
        if !drop {
            return link;
        }
        link = &link[..link.len() - last.len_utf8()];
    }
}

/// The word as written, then the marker word it stands for.
fn marker_word<'a>(text: &'a str, rules: &'a Rules) -> Option<(&'a str, &'a str, Rule)> {
    let end = text
        .find(|c: char| !(c.is_alphanumeric() || c == '_'))
        .unwrap_or(text.len());
    let written = &text[..end];
    let found = rules.get_key_value(written).or_else(|| {
        // Prose seldom has `:` or `(` right after the word.
        text[end..].starts_with([':', '(']).then_some(())?;
        rules
            .get_key_value(&written.to_ascii_uppercase())
            .filter(|(_, rule)| !rule.forbidden)
    });
    found.map(|(word, rule)| (written, word.as_str(), *rule))
}

fn marker(word: &str, rule: Rule, rest: &str, line: usize) -> Marker {
    let mut fields = Fields::default();
    let mut errors = Vec::new();
    let trimmed = rest.trim_start();
    let mut spaced = trimmed.len() != rest.len() && trimmed.starts_with(['(', ':']);
    let mut after = trimmed;
    if let Some(inside) = trimmed.strip_prefix('(') {
        // Without `)`, the fields end at the colon, so their dates still count.
        let (list, tail) = match inside.split_once(')') {
            Some(parts) => parts,
            None => {
                errors.push(SyntaxError::UnclosedParen);
                let end = inside.find(':').unwrap_or(inside.len());
                inside.split_at(end)
            }
        };
        fields.read(list, &mut errors);
        after = tail.trim_start();
        spaced |= after.len() != tail.len() && after.starts_with(':');
    }
    if spaced {
        errors.push(SyntaxError::StraySpace);
    }
    let title = match after.strip_prefix(':') {
        Some(title) => title,
        None => {
            if !errors.contains(&SyntaxError::UnclosedParen) {
                errors.push(SyntaxError::MissingColon);
            }
            after
        }
    }
    .trim();
    if title.is_empty() {
        errors.push(SyntaxError::MissingTitle);
    }
    if let (Some(defer), Some(due)) = (fields.defer, fields.due)
        && due < defer
    {
        errors.push(SyntaxError::DueBeforeDefer);
    }
    let due = fields.due.or_else(|| {
        let defer = fields.defer.filter(|_| rule.from_defer)?;
        Some(add_days(defer, i64::from(rule.days)))
    });
    // With only a due date, the warning starts the rule's days before it.
    let remind_on = match (fields.defer, fields.due) {
        (Some(defer), Some(written)) => Some(defer.min(written)),
        (Some(defer), None) => Some(defer),
        (None, written) => written.map(|due| add_days(due, -i64::from(rule.days))),
    };
    Marker {
        line,
        end_line: line,
        word: word.to_string(),
        owner: fields.owner,
        defer: fields.defer,
        due,
        remind_on,
        title: title.to_string(),
        body: String::new(),
        links: Vec::new(),
        errors,
    }
}

fn add_days(date: Date, days: i64) -> Date {
    let limit = if days < 0 { Date::MIN } else { Date::MAX };
    Span::new()
        .try_days(days)
        .and_then(|span| date.checked_add(span))
        .unwrap_or(limit)
}

#[derive(Default)]
struct Fields {
    owner: Option<String>,
    defer: Option<Date>,
    due: Option<Date>,
}

impl Fields {
    fn read(&mut self, list: &str, errors: &mut Vec<SyntaxError>) {
        if list.trim().is_empty() {
            errors.push(SyntaxError::EmptyParens);
            return;
        }
        let mut keyed = false;
        for field in list.split(',').map(str::trim) {
            if field.is_empty() {
                errors.push(SyntaxError::EmptyField);
            } else if let Some((key, value)) = field.split_once('=') {
                keyed = true;
                let value = value.trim();
                match key.trim() {
                    "owner" => self.owner(value, errors),
                    "defer" => date_into(&mut self.defer, "defer", value, errors),
                    "due" => date_into(&mut self.due, "due", value, errors),
                    key => errors.push(SyntaxError::UnknownField(key.to_string())),
                }
            } else {
                if keyed {
                    errors.push(SyntaxError::PositionAfterKey);
                }
                if field.starts_with(|c: char| c.is_ascii_digit()) {
                    if self.defer.is_some() && !keyed {
                        errors.push(SyntaxError::SecondDate);
                        keep_earliest(&mut self.defer, field, errors);
                    } else {
                        date_into(&mut self.defer, "defer", field, errors);
                    }
                } else {
                    if self.defer.is_some() && !keyed {
                        errors.push(SyntaxError::OwnerAfterDate);
                    }
                    self.owner(field, errors);
                }
            }
        }
    }

    fn owner(&mut self, value: &str, errors: &mut Vec<SyntaxError>) {
        if !is_owner_name(value) {
            errors.push(SyntaxError::BadOwner(value.to_string()));
        } else if self.owner.is_some() {
            errors.push(SyntaxError::RepeatedField("owner"));
        } else {
            self.owner = Some(value.to_string());
        }
    }
}

pub fn is_owner_name(text: &str) -> bool {
    text.starts_with(|c: char| c.is_ascii_alphabetic())
        && text
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-')
}

fn date_into(
    slot: &mut Option<Date>,
    key: &'static str,
    value: &str,
    errors: &mut Vec<SyntaxError>,
) {
    if slot.is_some() {
        errors.push(SyntaxError::RepeatedField(key));
    }
    keep_earliest(slot, value, errors);
}

fn keep_earliest(slot: &mut Option<Date>, value: &str, errors: &mut Vec<SyntaxError>) {
    match parse_date(value) {
        Some(date) => *slot = Some(slot.map_or(date, |old| old.min(date))),
        None => errors.push(SyntaxError::BadDate(value.to_string())),
    }
}

// jiff also reads other spellings, so the shape is checked first.
pub fn parse_date(text: &str) -> Option<Date> {
    let shaped = text.len() == 10
        && text.bytes().enumerate().all(|(i, byte)| match i {
            4 | 7 => byte == b'-',
            _ => byte.is_ascii_digit(),
        });
    shaped.then(|| text.parse().ok()).flatten()
}

#[cfg(test)]
mod tests;
