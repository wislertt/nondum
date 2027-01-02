use clap::{ArgAction, Args, ValueEnum};
use jiff::civil::Date;
use serde::Deserialize;

use crate::output::GroupBy;
use crate::parser::is_owner_name;
use crate::report::{Found, Group};

#[derive(Args, Clone, Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct View {
    /// Only markers with this status; may be given more than once.
    #[arg(long, value_enum)]
    pub status: Vec<Group>,
    /// Only this marker word; may be given more than once.
    #[arg(long)]
    pub marker: Vec<String>,
    /// Only this owner; may be given more than once.
    #[arg(long)]
    pub owner: Vec<String>,
    /// Only markers with no owner; with --owner, those too.
    #[arg(long)]
    pub no_owner: bool,
    /// Show the body of each marker; only in the text format.
    #[arg(long)]
    pub body: bool,
    /// Put the markers under headings, as in `owner,marker`; only in the text format.
    #[arg(long, value_enum, value_delimiter = ',', action = ArgAction::Set)]
    pub group_by: Vec<GroupBy>,
}

impl View {
    pub fn mistake(&self, words: &[String]) -> Option<String> {
        if let Some(name) = self.repeated_grouping() {
            return Some(format!("group_by names `{name}` twice"));
        }
        if let Some(word) = self.marker.iter().find(|word| !words.contains(word)) {
            return Some(format!(
                "`{word}` is not one of the marker words: {}",
                names(words)
            ));
        }
        let owner = self.owner.iter().find(|owner| !is_owner_name(owner))?;
        Some(format!("`{owner}` is not an owner name"))
    }

    pub fn without(mut self, typed: &Self) -> Self {
        if !typed.status.is_empty() {
            self.status.clear();
        }
        if !typed.marker.is_empty() {
            self.marker.clear();
        }
        if !typed.owner.is_empty() || typed.no_owner {
            self.owner.clear();
            self.no_owner = false;
        }
        if !typed.group_by.is_empty() {
            self.group_by.clear();
        }
        self
    }

    pub fn keeps(&self, one: &Found, today: Date) -> bool {
        let marker = &one.marker;
        // A syntax error must not hide a date that came.
        let hidden = Some(Group::by_date(marker, today))
            .filter(|group| matches!(group, Group::Overdue | Group::Ready));
        let mut statuses = hidden.into_iter().chain([Group::of(one, today)]);
        let status = self.status.is_empty() || statuses.any(|one| self.status.contains(&one));
        let word = self.marker.is_empty() || self.marker.contains(&marker.word);
        let owner = match &marker.owner {
            Some(owner) => self.owner.contains(owner),
            None => self.no_owner,
        };
        let any_owner = self.owner.is_empty() && !self.no_owner;
        status && word && (any_owner || owner)
    }

    pub fn repeated_grouping(&self) -> Option<String> {
        let by = &self.group_by;
        let at = (1..by.len()).find(|at| by[..*at].contains(&by[*at]))?;
        let value = by[at].to_possible_value()?;
        Some(value.get_name().to_string())
    }
}

pub fn names(names: &[String]) -> String {
    let quoted: Vec<String> = names.iter().map(|name| format!("`{name}`")).collect();
    quoted.join(", ")
}
