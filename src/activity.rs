//! The Logbook as activity (api.md §4.3): which kinds a filter asks for, and
//! the words of a line, as the web app writes them (`activity.ts`). Free of
//! GTK; names and dates come from the caller.

use crate::i18n::tr;
use serde_json::Value;

/// The kind chips; `completed` shows the list of completed items instead.
pub const KIND_FILTERS: [(&str, &str); 5] = [
    ("all", "All"),
    ("added", "Added"),
    ("completed", "Completed"),
    ("updated", "Changed"),
    ("deleted", "Deleted"),
];

/// The kinds to ask for: `updated` includes reopening and moving.
pub fn kinds_for(filter: &str) -> Vec<String> {
    match filter {
        "all" => vec![],
        "updated" => vec!["updated".into(), "reopened".into(), "moved".into()],
        other => vec![other.into()],
    }
}

pub const PERIODS: [(&str, &str); 4] = [
    ("all", "All time"),
    ("today", "Today"),
    ("week", "Last 7 days"),
    ("month", "Last 30 days"),
];

/// How many days before today a period starts; `None` for all time.
pub fn period_days(period: &str) -> Option<i64> {
    match period {
        "today" => Some(0),
        "week" => Some(6),
        "month" => Some(29),
        _ => None,
    }
}

/// What a line needs to know about the account.
pub trait Names {
    fn project(&self, id: &str) -> Option<String>;
    fn area(&self, id: &str) -> Option<String>;
    fn heading(&self, id: &str) -> Option<String>;
    fn tag(&self, id: &str) -> Option<String>;
    fn member(&self, id: &str) -> Option<String>;
    /// A date or When in words.
    fn when(&self, value: &Value) -> String;
    fn date(&self, date: &str) -> String;
    fn duration(&self, minutes: i64) -> String;
}

/// Fields described with their old and new value; others are only named.
const DESCRIBED: [&str; 12] = [
    "title",
    "when",
    "deadline",
    "evening",
    "time",
    "daypart",
    "tagIds",
    "projectId",
    "areaId",
    "headingId",
    "assigneeId",
    "duration",
];

fn field_label(field: &str) -> &'static str {
    tr(match field {
        "title" => "the title",
        "notes" => "the notes",
        "when" => "When",
        "daypart" => "the daypart",
        "evening" => "This Evening",
        "time" => "the time",
        "reminder" => "the reminder",
        "deadline" => "the deadline",
        "tagIds" => "the tags",
        "projectId" => "the project",
        "areaId" => "the area",
        "headingId" => "the heading",
        "assigneeId" => "the assignee",
        "duration" => "the duration",
        "repeat" => "the repeat",
        "icon" => "the icon",
        "color" => "the colour",
        "reviewedAt" => "the review date",
        "order" => "the position",
        "todayOrder" => "the position in Today",
        "checklist" => "the checklist",
        _ => "a detail",
    })
}

fn value_text(field: &str, value: &Value, names: &dyn Names) -> String {
    if value.is_null() || value == &Value::String(String::new()) {
        return tr("none").to_string();
    }
    let untitled = || tr("Untitled").to_string();
    let text = value.as_str().unwrap_or_default();
    match field {
        "title" => format!("“{text}”"),
        "when" => names.when(value),
        "deadline" => names.date(text),
        "evening" => tr(if value.as_bool() == Some(true) {
            "on"
        } else {
            "off"
        })
        .to_string(),
        "daypart" => match text {
            "morning" => tr("Morning").to_lowercase(),
            "afternoon" => tr("Afternoon").to_lowercase(),
            "evening" => tr("Evening").to_lowercase(),
            other => other.to_string(),
        },
        "projectId" => names
            .project(text)
            .filter(|t| !t.is_empty())
            .unwrap_or_else(untitled),
        "areaId" => names
            .area(text)
            .filter(|t| !t.is_empty())
            .unwrap_or_else(untitled),
        "headingId" => names
            .heading(text)
            .filter(|t| !t.is_empty())
            .unwrap_or_else(untitled),
        "tagIds" => {
            let ids: Vec<&str> = value
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(Value::as_str)
                .collect();
            if ids.is_empty() {
                tr("none").to_string()
            } else {
                ids.iter()
                    .map(|id| names.tag(id).unwrap_or_else(|| "?".into()))
                    .collect::<Vec<_>>()
                    .join(", ")
            }
        }
        "assigneeId" => names.member(text).unwrap_or_else(|| tr("none").to_string()),
        "duration" => value
            .as_i64()
            .map(|m| names.duration(m))
            .unwrap_or_else(|| tr("none").to_string()),
        _ => value
            .as_str()
            .map(str::to_string)
            .unwrap_or_else(|| value.to_string()),
    }
}

fn join_list(parts: &[String]) -> String {
    match parts {
        [] => String::new(),
        [one] => one.clone(),
        [head @ .., last] => tr("{a} and {b}")
            .replace("{a}", &head.join(", "))
            .replace("{b}", last),
    }
}

/// The words of a line after the name: "You added", "Claude changed When
/// from Today to Friday".
pub fn describe_line(item: &Value, name: &str, names: &dyn Names) -> String {
    let fields: Vec<&Value> = item["fields"].as_array().into_iter().flatten().collect();
    let has = |field: &str, to: Value| fields.iter().any(|f| f["field"] == field && f["to"] == to);
    let line = |key: &'static str| tr(key).replace("{name}", name);
    match item["kind"].as_str().unwrap_or_default() {
        "added" => line("{name} added"),
        "deleted" => line("{name} deleted"),
        "reopened" => line("{name} reopened"),
        "moved" => line(if has("space", Value::from("personal")) {
            "{name} moved this to the personal space"
        } else {
            "{name} moved this to a shared space"
        }),
        "completed" => line(if has("status", Value::from("canceled")) {
            "{name} canceled"
        } else {
            "{name} completed"
        }),
        _ => {
            if has("deleted", Value::Bool(false)) {
                return line("{name} restored");
            }
            let parts: Vec<String> = fields
                .iter()
                .map(|f| {
                    let field = f["field"].as_str().unwrap_or_default();
                    let label = field_label(field);
                    if !DESCRIBED.contains(&field) {
                        return label.to_string();
                    }
                    tr("{field} from {from} to {to}")
                        .replace("{field}", label)
                        .replace("{from}", &value_text(field, &f["from"], names))
                        .replace("{to}", &value_text(field, &f["to"], names))
                })
                .collect();
            line("{name} changed {changes}").replace("{changes}", &join_list(&parts))
        }
    }
}

/// The name in a line: "You", "Dingen" for the system, else the member's name.
pub fn actor_name(actor: &str, me: &str, member: Option<String>) -> String {
    if actor == me {
        tr("You").to_string()
    } else if actor == "system" {
        tr("Dingen").to_string()
    } else {
        member.unwrap_or_else(|| {
            actor
                .trim_start_matches("user:")
                .trim_start_matches("agent:")
                .to_string()
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    struct Fake;
    impl Names for Fake {
        fn project(&self, _: &str) -> Option<String> {
            Some("Site".into())
        }
        fn area(&self, _: &str) -> Option<String> {
            None
        }
        fn heading(&self, _: &str) -> Option<String> {
            None
        }
        fn tag(&self, id: &str) -> Option<String> {
            Some(format!("tag-{id}"))
        }
        fn member(&self, _: &str) -> Option<String> {
            Some("Claude".into())
        }
        fn when(&self, _: &Value) -> String {
            "Today".into()
        }
        fn date(&self, d: &str) -> String {
            d.into()
        }
        fn duration(&self, m: i64) -> String {
            format!("{m}m")
        }
    }

    #[test]
    fn lines_read_like_the_web_app() {
        if crate::i18n::language() != "en" {
            return;
        }
        let added = json!({ "kind": "added", "fields": [] });
        assert_eq!(describe_line(&added, "You", &Fake), "You added");
        let changed = json!({ "kind": "updated", "fields": [
            { "field": "title", "from": "a", "to": "b" },
            { "field": "notes", "from": null, "to": null },
            { "field": "duration", "from": null, "to": 30 },
        ] });
        assert_eq!(
            describe_line(&changed, "Claude", &Fake),
            "Claude changed the title from “a” to “b”, the notes and the duration from none to 30m"
        );
        let canceled =
            json!({ "kind": "completed", "fields": [{ "field": "status", "from": null, "to": "canceled" }] });
        assert_eq!(describe_line(&canceled, "You", &Fake), "You canceled");
        assert_eq!(kinds_for("updated"), ["updated", "reopened", "moved"]);
        assert!(kinds_for("all").is_empty());
        assert_eq!(actor_name("agent:X", "user:me", None), "X");
    }

    /// Lines as the server (1.0.0-beta.2) sends them for an agent's MCP calls.
    #[test]
    fn server_lines() {
        if crate::i18n::language() != "en" {
            return;
        }
        let updated = json!({ "seq": 5, "actor": "agent:A", "kind": "updated", "entityType": "task",
            "title": "Buy compost", "container": null, "fields": [
            { "field": "deadline", "from": null, "to": "2026-12-01" },
            { "field": "when", "from": { "kind": "inbox" }, "to": { "kind": "anytime" } },
        ] });
        assert_eq!(
            describe_line(&updated, "Claude", &Fake),
            "Claude changed the deadline from none to 2026-12-01 and When from Today to Today"
        );
        let completed = json!({ "kind": "completed", "fields": [{ "field": "status", "from": null, "to": "completed" }] });
        assert_eq!(describe_line(&completed, "Claude", &Fake), "Claude completed");
        assert_eq!(actor_name("agent:A", "user:me", Some("Claude".into())), "Claude");
    }
}
