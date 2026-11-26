//! Search over the replica, like the web app's `search.ts`: areas, open
//! projects and open tasks whose title (or a task's notes) holds every word,
//! ignoring case and accents. Title matches come first.

use dingen_core::model::Account;
use gtk::glib;

#[derive(Debug, Clone, PartialEq)]
pub enum Hit {
    Area(String),
    Project(String),
    Task(String),
}

/// Lower case without accents: "Café" reads as "cafe".
pub fn fold(text: &str) -> String {
    let combining = |c: char| matches!(c as u32, 0x0300..=0x036F | 0x1AB0..=0x1AFF | 0x1DC0..=0x1DFF | 0x20D0..=0x20FF | 0xFE20..=0xFE2F);
    glib::normalize(text, glib::NormalizeMode::All)
        .chars()
        .filter(|c| !combining(*c))
        .collect::<String>()
        .to_lowercase()
}

pub fn search(account: &Account, query: &str, limit: usize) -> Vec<Hit> {
    let words: Vec<String> = fold(query).split_whitespace().map(str::to_string).collect();
    if words.is_empty() {
        return vec![];
    }
    let has = |text: &str| {
        let folded = fold(text);
        words.iter().all(|w| folded.contains(w.as_str()))
    };
    let mut ranked: Vec<(u8, Hit)> = vec![];
    for area in account.areas.iter().filter(|a| !a.deleted) {
        if has(&area.title) {
            ranked.push((0, Hit::Area(area.id.clone())));
        }
    }
    for project in account.projects.iter().filter(|p| !p.deleted && p.is_open()) {
        if has(&project.title) {
            ranked.push((0, Hit::Project(project.id.clone())));
        }
    }
    for task in account
        .tasks
        .iter()
        .filter(|t| !t.deleted && !t.is_template() && t.is_open())
    {
        if has(&task.title) {
            ranked.push((1, Hit::Task(task.id.clone())));
        } else if has(&format!("{} {}", task.title, task.notes)) {
            ranked.push((2, Hit::Task(task.id.clone())));
        }
    }
    // A stable sort keeps the order within a rank.
    ranked.sort_by_key(|(rank, _)| *rank);
    ranked.into_iter().take(limit).map(|(_, hit)| hit).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn account() -> Account {
        let mut account = Account::default();
        let add = |a: &mut Account, kind: &str, v: serde_json::Value| a.add(kind, v.as_object().unwrap());
        add(
            &mut account,
            "area",
            json!({ "id": "a", "title": "Café work", "order": "a0" }),
        );
        add(
            &mut account,
            "project",
            json!({ "id": "p", "title": "Work website", "status": "open", "order": "a0" }),
        );
        add(
            &mut account,
            "project",
            json!({ "id": "q", "title": "Old work", "status": "completed", "order": "a1" }),
        );
        add(
            &mut account,
            "task",
            json!({ "id": "t1", "title": "Plan", "notes": "work on the café menu", "status": "open", "order": "a0" }),
        );
        add(
            &mut account,
            "task",
            json!({ "id": "t2", "title": "Cafe WORK shift", "notes": "", "status": "open", "order": "a1" }),
        );
        add(
            &mut account,
            "task",
            json!({ "id": "t3", "title": "café work done", "notes": "", "status": "completed", "order": "a2" }),
        );
        account
    }

    #[test]
    fn every_word_without_case_or_accents_titles_first() {
        let hits = search(&account(), "  cafe   Work ", 30);
        assert_eq!(
            hits,
            vec![
                Hit::Area("a".into()),
                Hit::Task("t2".into()),
                Hit::Task("t1".into())
            ]
        );
        assert_eq!(search(&account(), "work", 2).len(), 2);
        assert!(search(&account(), "   ", 30).is_empty());
        assert_eq!(fold("Ça Été"), "ca ete");
    }
}
