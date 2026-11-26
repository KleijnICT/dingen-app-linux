//! Agents' grants (api.md §4.1): what an agent may reach and at which
//! level, as the web app edits them (`agents.ts`). Free of GTK.

use serde_json::{json, Value};

pub const LEVELS: [&str; 3] = ["read", "edit", "manage"];

/// A scope with its level: `all`, `inbox`, or an `area` or `project` by id.
#[derive(Debug, Clone, PartialEq)]
pub struct Grant {
    pub scope: String,
    pub id: Option<String>,
    pub level: String,
}

impl Grant {
    pub fn read(v: &Value) -> Option<Grant> {
        Some(Grant {
            scope: v["scope"].as_str()?.to_string(),
            id: v["id"].as_str().map(str::to_string),
            level: v["level"].as_str().unwrap_or("read").to_string(),
        })
    }

    pub fn to_json(&self) -> Value {
        match &self.id {
            Some(id) => json!({ "scope": self.scope, "id": id, "level": self.level }),
            None => json!({ "scope": self.scope, "level": self.level }),
        }
    }

    /// `all`, `inbox`, `area:<id>`, `project:<id>`.
    pub fn key(&self) -> String {
        scope_key(&self.scope, self.id.as_deref())
    }
}

pub fn scope_key(scope: &str, id: Option<&str>) -> String {
    match id {
        Some(id) => format!("{scope}:{id}"),
        None => scope.to_string(),
    }
}

/// The grants of an agent from the server's answer.
pub fn grants_of(agent: &Value) -> Vec<Grant> {
    agent["grants"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(Grant::read)
        .collect()
}

/// The grants with the one for this scope set to `level`, or removed for
/// `None`; the others and their order stay.
pub fn with_grant(grants: &[Grant], scope: &str, id: Option<&str>, level: Option<&str>) -> Vec<Grant> {
    let key = scope_key(scope, id);
    let at = grants.iter().position(|g| g.key() == key);
    let mut out = grants.to_vec();
    match (at, level) {
        (Some(i), None) => {
            out.remove(i);
        }
        (Some(i), Some(level)) => out[i].level = level.to_string(),
        (None, Some(level)) => out.push(Grant {
            scope: scope.to_string(),
            id: id.map(str::to_string),
            level: level.to_string(),
        }),
        (None, None) => {}
    }
    out
}

/// Everything first, then the Inbox, areas and projects.
pub fn sorted(grants: &[Grant]) -> Vec<Grant> {
    let rank = |s: &str| match s {
        "all" => 0,
        "inbox" => 1,
        "area" => 2,
        _ => 3,
    };
    let mut out = grants.to_vec();
    out.sort_by_key(|g| rank(&g.scope));
    out
}

/// Can an agent reach a task without a project or area (in the Inbox)?
pub fn reaches_loose_tasks(grants: &[Grant]) -> bool {
    grants.iter().any(|g| g.scope == "all" || g.scope == "inbox")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn grants_are_set_changed_and_removed() {
        let g = with_grant(&[], "area", Some("A"), Some("read"));
        let g = with_grant(&g, "all", None, Some("edit"));
        assert_eq!(g.iter().map(Grant::key).collect::<Vec<_>>(), ["area:A", "all"]);
        let g = with_grant(&g, "area", Some("A"), Some("manage"));
        assert_eq!(g[0].level, "manage");
        assert_eq!(sorted(&g)[0].scope, "all");
        let g = with_grant(&g, "all", None, None);
        assert_eq!(g.len(), 1);
        assert!(!reaches_loose_tasks(&g));
        assert_eq!(
            g[0].to_json(),
            json!({ "scope": "area", "id": "A", "level": "manage" })
        );
    }
}
