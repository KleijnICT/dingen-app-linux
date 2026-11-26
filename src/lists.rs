//! What a list shows beyond the views of the core: the filters of a page
//! (tag, duration, Today's area) and grouping by project and area, as the
//! web app does it (`areaFilter.ts`, `duration.ts`, `lists.ts`). Free of GTK.

use dingen_core::misc;
use dingen_core::model::{Account, Area, Task};
use dingen_core::order::compare;
use std::collections::HashSet;

/// The steps of the duration filter: at most 5 minutes up to an hour.
pub const DURATION_FILTERS: [i64; 4] = [5, 15, 30, 60];

/// The lists with a duration filter.
pub fn has_duration_filter(list: &str) -> bool {
    list == "today" || list == "anytime"
}

/// The area a task belongs to, directly or through its project.
pub fn area_of_task<'a>(account: &'a Account, task: &'a Task) -> Option<&'a str> {
    match task.project_id.as_deref() {
        Some(project) => account.project(project).and_then(|p| p.area_id.as_deref()),
        None => task.area_id.as_deref(),
    }
}

/// The tasks a page shows with its filters: of one area (Today), with one
/// tag, and at most a duration.
pub fn filtered<'a>(
    account: &Account,
    tasks: Vec<&'a Task>,
    area: Option<&str>,
    tag: Option<&str>,
    max_duration: Option<i64>,
) -> Vec<&'a Task> {
    tasks
        .into_iter()
        .filter(|t| area.is_none() || area_of_task(account, t) == area)
        .filter(|t| tag.is_none_or(|tag| t.tag_ids.iter().any(|x| x == tag)))
        .filter(|t| max_duration.is_none_or(|max| misc::duration_fits(t.duration, Some(max))))
        .collect()
}

/// The areas to filter Today on: those with a task or project in it, plus
/// the active one, in sidebar order.
pub fn filter_areas(
    account: &Account,
    tasks: &[&Task],
    projects: &[String],
    active: Option<&str>,
) -> Vec<Area> {
    let mut ids: HashSet<&str> = tasks.iter().filter_map(|t| area_of_task(account, t)).collect();
    ids.extend(
        projects
            .iter()
            .filter_map(|p| account.project(p).and_then(|p| p.area_id.as_deref())),
    );
    ids.extend(active);
    let mut areas: Vec<Area> = account
        .areas
        .iter()
        .filter(|a| !a.deleted && ids.contains(a.id.as_str()))
        .cloned()
        .collect();
    areas.sort_by(|a, b| compare((&a.order, &a.id), (&b.order, &b.id)));
    areas
}

/// The tags on these tasks that still exist, in tag order.
pub fn present_tags(account: &Account, tasks: &[&Task]) -> Vec<(String, String)> {
    let ids: HashSet<&str> = tasks
        .iter()
        .flat_map(|t| t.tag_ids.iter().map(String::as_str))
        .collect();
    let mut tags: Vec<_> = account
        .tags
        .iter()
        .filter(|t| !t.deleted && ids.contains(t.id.as_str()))
        .collect();
    tags.sort_by(|a, b| compare((&a.order, &a.id), (&b.order, &b.id)));
    tags.iter().map(|t| (t.id.clone(), t.title.clone())).collect()
}

/// The duration filter of a list, from the stored `today:15,anytime:30`.
pub fn read_duration_filter(raw: &str, list: &str) -> Option<i64> {
    raw.split(',').find_map(|entry| {
        let (name, value) = entry.split_once(':')?;
        (name == list)
            .then(|| value.parse::<i64>().ok().filter(|v| *v > 0))
            .flatten()
    })
}

/// The stored filters with one list's maximum set, or taken out for `None`.
pub fn write_duration_filter(raw: &str, list: &str, max: Option<i64>) -> String {
    let mut entries: Vec<String> = raw
        .split(',')
        .filter(|e| !e.is_empty() && !e.starts_with(&format!("{list}:")))
        .map(str::to_string)
        .collect();
    if let Some(max) = max {
        entries.push(format!("{list}:{max}"));
    }
    entries.join(",")
}

/// A group of tasks by where they live.
#[derive(Debug, Clone, PartialEq)]
pub enum Container {
    /// No project or area.
    None,
    Project(String),
    Area(String),
}

pub fn container_of(task: &Task) -> Container {
    match (&task.project_id, &task.area_id) {
        (Some(project), _) => Container::Project(project.clone()),
        (None, Some(area)) => Container::Area(area.clone()),
        _ => Container::None,
    }
}

/// Tasks grouped by project and area in sidebar order (loose projects, then
/// each area followed by its projects), the ones without either first. The
/// tasks keep their order within a group.
pub fn group_by_container<'a>(account: &Account, tasks: &[&'a Task]) -> Vec<(Container, Vec<&'a Task>)> {
    let containers = dingen_core::views::containers(account);
    let mut order = vec![Container::None];
    order.extend(
        containers
            .loose_projects
            .iter()
            .map(|p| Container::Project(p.clone())),
    );
    for area in &containers.areas {
        order.push(Container::Area(area.clone()));
        order.extend(
            containers
                .projects_by_area
                .get(area)
                .into_iter()
                .flatten()
                .map(|p| Container::Project(p.clone())),
        );
    }
    let mut groups: Vec<(Container, Vec<&Task>)> = order
        .into_iter()
        .map(|c| {
            let items: Vec<&Task> = tasks.iter().copied().filter(|t| container_of(t) == c).collect();
            (c, items)
        })
        .filter(|(_, items)| !items.is_empty())
        .collect();
    // A task whose project is not in the sidebar (completed, on Someday
    // elsewhere) still shows, after the rest.
    let placed: HashSet<&str> = groups
        .iter()
        .flat_map(|(_, t)| t.iter().map(|t| t.id.as_str()))
        .collect();
    let rest: Vec<&Task> = tasks
        .iter()
        .copied()
        .filter(|t| !placed.contains(t.id.as_str()))
        .collect();
    for task in rest {
        let container = container_of(task);
        match groups.iter_mut().find(|(c, _)| *c == container) {
            Some((_, items)) => items.push(task),
            None => groups.push((container, vec![task])),
        }
    }
    groups
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn account() -> Account {
        let mut a = Account::default();
        let add = |a: &mut Account, kind: &str, v: serde_json::Value| a.add(kind, v.as_object().unwrap());
        add(
            &mut a,
            "area",
            json!({ "id": "A2", "title": "Work", "order": "a2" }),
        );
        add(
            &mut a,
            "area",
            json!({ "id": "A1", "title": "Home", "order": "a1" }),
        );
        add(
            &mut a,
            "project",
            json!({ "id": "P1", "title": "Site", "areaId": "A2", "status": "open", "order": "a1" }),
        );
        add(
            &mut a,
            "project",
            json!({ "id": "P0", "title": "Loose", "status": "open", "order": "a1" }),
        );
        add(
            &mut a,
            "tag",
            json!({ "id": "G1", "title": "calls", "order": "a1" }),
        );
        for (id, project, area, duration, tags) in [
            ("t1", Some("P1"), None, Some(30), vec!["G1"]),
            ("t2", None, Some("A1"), Some(5), vec![]),
            ("t3", None, None, None, vec![]),
            ("t4", Some("P0"), None, Some(120), vec!["G1"]),
        ] {
            add(
                &mut a,
                "task",
                json!({ "id": id, "title": id, "status": "open", "order": "a1",
                "projectId": project, "areaId": area, "duration": duration, "tagIds": tags }),
            );
        }
        a
    }

    #[test]
    fn filters_narrow_down() {
        let a = account();
        let all: Vec<&Task> = a.tasks.iter().collect();
        let ids = |v: Vec<&Task>| v.iter().map(|t| t.id.clone()).collect::<Vec<_>>();
        assert_eq!(ids(filtered(&a, all.clone(), Some("A2"), None, None)), ["t1"]);
        assert_eq!(
            ids(filtered(&a, all.clone(), None, Some("G1"), None)),
            ["t1", "t4"]
        );
        assert_eq!(ids(filtered(&a, all.clone(), None, None, Some(30))), ["t1", "t2"]);
        let areas = filter_areas(&a, &all, &[], None);
        assert_eq!(
            areas.iter().map(|a| a.id.as_str()).collect::<Vec<_>>(),
            ["A1", "A2"]
        );
        assert_eq!(present_tags(&a, &all), vec![("G1".into(), "calls".into())]);
    }

    #[test]
    fn duration_filters_are_kept_per_list() {
        let raw = write_duration_filter("", "today", Some(15));
        let raw = write_duration_filter(&raw, "anytime", Some(30));
        assert_eq!(read_duration_filter(&raw, "today"), Some(15));
        let raw = write_duration_filter(&raw, "today", None);
        assert_eq!(raw, "anytime:30");
        assert_eq!(read_duration_filter(&raw, "today"), None);
    }

    #[test]
    fn groups_follow_the_sidebar() {
        let a = account();
        let all: Vec<&Task> = a.tasks.iter().collect();
        let groups: Vec<Container> = group_by_container(&a, &all).into_iter().map(|(c, _)| c).collect();
        assert_eq!(
            groups,
            [
                Container::None,
                Container::Project("P0".into()),
                Container::Area("A1".into()),
                Container::Project("P1".into())
            ]
        );
    }
}
