//! Appointments from the user's calendars (ICS feeds the server reads,
//! api.md §2.2): today and the next 14 days, asked every 15 minutes (70
//! seconds after a feed failed), on a new day and when the window comes
//! back; the last answer is kept next to the replica to show offline. They
//! show together on top of Today and of each day in Upcoming;
//! where an event goes is the core's (`today`).

use super::*;
use dingen_core::today::{self, Event, Span};
use serde_json::Value;
use std::time::{Duration, Instant};

const EVERY: Duration = Duration::from_secs(15 * 60);
const AFTER_FAILURE: Duration = Duration::from_secs(70);
/// Today and the next 14 days.
const DAYS: i64 = 14;

/// The last answer of `GET /api/calendars/events`.
#[derive(Debug, Clone, Default)]
pub(crate) struct CalendarData {
    /// `(id, name, color, area)` of every calendar.
    pub calendars: Vec<(String, String, Option<String>, Option<String>)>,
    pub events: Vec<Event>,
    pub failed: bool,
}

impl CalendarData {
    pub(crate) fn read(answer: &Value) -> CalendarData {
        let text = |v: &Value, k: &str| v.get(k).and_then(Value::as_str).map(str::to_string);
        CalendarData {
            calendars: answer["calendars"]
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(|c| {
                    Some((
                        text(c, "id")?,
                        text(c, "name").unwrap_or_default(),
                        text(c, "color"),
                        text(c, "areaId"),
                    ))
                })
                .collect(),
            events: answer["events"]
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(Event::read)
                .collect(),
            failed: answer["failed"].as_array().is_some_and(|f| !f.is_empty()),
        }
    }

    /// The events that go with Today's area filter: only another area's
    /// calendars hide.
    pub(super) fn for_area(&self, account: &Account, area: Option<&str>) -> Vec<Event> {
        let Some(area) = area else {
            return self.events.clone();
        };
        let other: Vec<&str> = self
            .calendars
            .iter()
            .filter(|(_, _, _, a)| {
                a.as_deref()
                    .is_some_and(|a| a != area && account.area(a).is_some())
            })
            .map(|(id, ..)| id.as_str())
            .collect();
        self.events
            .iter()
            .filter(|e| !other.contains(&e.calendar_id.as_str()))
            .cloned()
            .collect()
    }
}

/// The kept answer for a session, for `dingen today --json` without a window.
pub(crate) fn kept(session: &crate::session::Session) -> CalendarData {
    std::fs::read_to_string(cache_file(session))
        .ok()
        .and_then(|t| serde_json::from_str::<Value>(&t).ok())
        .as_ref()
        .map(CalendarData::read)
        .unwrap_or_default()
}

/// Where the last answer is kept: next to the replica.
fn cache_file(session: &crate::session::Session) -> std::path::PathBuf {
    let mut file = session.replica_file();
    file.set_extension("calendar.json");
    file
}

impl Ui {
    /// Shows the kept answer at once, then asks the server.
    pub(super) fn start_calendar(self: &Rc<Self>) {
        if let Some(session) = self.session.borrow().as_ref() {
            let kept = std::fs::read_to_string(cache_file(session))
                .ok()
                .and_then(|t| serde_json::from_str::<Value>(&t).ok());
            *self.calendar.borrow_mut() = kept.as_ref().map(CalendarData::read).unwrap_or_default();
        }
        self.calendar_due.set(Some(Instant::now()));
    }

    /// Asks for the events when it is time (or `now`).
    pub(super) fn fetch_calendar(self: &Rc<Self>, now: bool) {
        let due = self.calendar_due.get().is_some_and(|due| Instant::now() >= due);
        if self.session.borrow().is_none() || self.is_local() || !(now || due) {
            return;
        }
        self.calendar_due.set(None);
        let from = today();
        let to = dingen_core::dates::add_days(&from, DAYS).unwrap_or_else(|| from.clone());
        let ui = self.clone();
        self.rest(
            move |api| api.events(&from, &to),
            move |result| {
                match result {
                    Ok(answer) => {
                        let data = CalendarData::read(&answer);
                        ui.calendar_due.set(Some(
                            Instant::now() + if data.failed { AFTER_FAILURE } else { EVERY },
                        ));
                        if let Some(session) = ui.session.borrow().as_ref() {
                            let _ = std::fs::write(cache_file(session), answer.to_string());
                        }
                        *ui.calendar.borrow_mut() = data;
                        ui.render();
                    }
                    // Offline: the kept answer stays; try again in a while.
                    Err(_) => ui.calendar_due.set(Some(Instant::now() + AFTER_FAILURE)),
                }
            },
        );
    }

    /// The appointments of a day, compact above its tasks (in Today and in
    /// Upcoming alike, entities.md §6.2): all-day ones first, then by time.
    /// Nothing when there are none.
    pub(super) fn day_events(&self, account: &Account, date: &str, area: Option<&str>) -> Option<gtk::Box> {
        let data = self.calendar.borrow();
        let events = data.for_area(account, area);
        let ids: Vec<String> = today::events_on_day(&events, date)
            .iter()
            .map(|e| e.id.clone())
            .collect();
        if ids.is_empty() {
            return None;
        }
        let palette = self.palette();
        let list = column(2);
        list.add_css_class("calendar-events");
        for id in ids {
            let Some(event) = events.iter().find(|e| e.id == id) else {
                continue;
            };
            let calendar = data.calendars.iter().find(|c| c.0 == event.calendar_id);
            let row = row_box(10);
            row.add_css_class("calendar-event");
            row.set_tooltip_text(calendar.map(|c| c.1.as_str()));
            let dot = gtk::Box::new(gtk::Orientation::Horizontal, 0);
            dot.add_css_class("calendar-dot");
            dot.add_css_class(&format!(
                "swatch-{}",
                calendar.and_then(|c| c.2.as_deref()).unwrap_or("gray")
            ));
            dot.set_valign(gtk::Align::Center);
            row.append(&dot);
            let time = match today::event_span(event, date) {
                Span::AllDay | Span::Middle => tr("all day").to_string(),
                Span::First => format!("{} →", event.start_time.as_deref().unwrap_or("")),
                Span::Last => format!("→ {}", event.end_time.as_deref().unwrap_or("")),
                Span::Single => match (&event.start_time, &event.end_time) {
                    (Some(s), Some(e)) if s != e => format!("{s}–{e}"),
                    (Some(s), _) => s.clone(),
                    _ => String::new(),
                },
            };
            row.append(&label(&time, &["calendar-time"]));
            let title = if event.title.is_empty() {
                tr("(no title)").to_string()
            } else {
                event.title.clone()
            };
            let name = label(&title, &["calendar-title"]);
            name.set_ellipsize(pango::EllipsizeMode::End);
            row.append(&name);
            if let Some(location) = &event.location {
                let place = label(location, &["calendar-location"]);
                place.set_ellipsize(pango::EllipsizeMode::End);
                place.set_hexpand(true);
                place.set_xalign(1.0);
                row.append(&place);
            }
            list.append(&row);
        }
        let _ = palette;
        Some(list)
    }

    /// The days from tomorrow on that have appointments.
    pub(super) fn event_days(&self) -> Vec<String> {
        let data = self.calendar.borrow();
        let start = dingen_core::dates::add_days(&today(), 1).unwrap_or_default();
        let end = dingen_core::dates::add_days(&today(), DAYS).unwrap_or_default();
        let mut days = vec![];
        let mut day = start;
        while day <= end {
            if !today::events_on_day(&data.events, &day).is_empty() {
                days.push(day.clone());
            }
            day = dingen_core::dates::add_days(&day, 1).unwrap_or_else(|| end.clone() + "x");
        }
        days
    }
}
