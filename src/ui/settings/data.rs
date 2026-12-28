//! The Data tab, as the web app's: export everything as one JSON file, and
//! read an export file back in (api.md §5.9–5.10). Importing from other apps
//! is the `dingen-import` command-line tool, not a part of the app (§5.11).

use super::super::*;
use super::{error_text, group, hint};
use serde_json::{json, Value};
use std::path::PathBuf;

const TYPES: [(&str, &str); 6] = [
    ("area", "Areas"),
    ("project", "Projects"),
    ("heading", "Headings"),
    ("task", "Tasks"),
    ("checklistItem", "Checklist items"),
    ("tag", "Tags"),
];

/// Why an import failed, in words.
fn import_error(error: &dingen_core::api::ApiError) -> String {
    let reason = match error {
        dingen_core::api::ApiError::Refused {
            error: code, body, ..
        } if code == "invalid_export" => {
            let issue = body["issues"]
                .as_array()
                .and_then(|i| i.first())
                .and_then(Value::as_str)
                .unwrap_or("?");
            tr("the file is not a valid Dingen export ({issue})").replace("{issue}", issue)
        }
        dingen_core::api::ApiError::Refused { error: code, .. } if code == "too_large" => {
            tr("the file is too large").to_string()
        }
        _ => error_text(error),
    };
    tr("Import failed: {reason}").replace("{reason}", &reason)
}

/// The lines after an import: the totals, the skipped note, and per kind
/// "new / updated / unchanged" (and " / skipped" when any were).
pub(super) fn summary_lines(result: &Value) -> Vec<String> {
    let total = &result["total"];
    let n = |v: &Value, key: &str| v[key].as_u64().unwrap_or(0).to_string();
    let mut lines = vec![
        tr("Import finished: {created} new, {updated} updated, {unchanged} unchanged.")
            .replace("{created}", &n(total, "created"))
            .replace("{updated}", &n(total, "updated"))
            .replace("{unchanged}", &n(total, "unchanged")),
    ];
    let skipped = total["skipped"].as_u64().unwrap_or(0) > 0;
    if skipped {
        lines.push(
            tr("{skipped} skipped: they are already here in a space where you cannot edit. The last number per kind counts them.")
                .replace("{skipped}", &n(total, "skipped")),
        );
    }
    for (kind, name) in TYPES {
        let c = &result["counts"][kind];
        let mut line = format!(
            "{}: {} / {} / {}",
            tr(name),
            n(c, "created"),
            n(c, "updated"),
            n(c, "unchanged")
        );
        if skipped {
            line.push_str(&format!(" / {}", n(c, "skipped")));
        }
        lines.push(line);
    }
    lines
}

pub(super) fn tab(ui: &Rc<Ui>) -> gtk::Widget {
    let root = column(28);
    root.set_widget_name("data-tab");

    let export = group(tr("Export"));
    export.append(&hint(tr(if ui.is_local() {
        "Save everything on this device as one JSON file: areas, projects, tasks, tags and checklists. Use it as a back-up or to move to another Dingen."
    } else {
        "Download everything in your account as one JSON file: areas, projects, tasks, tags and checklists. Tokens and sessions are not included. Use it as a backup or to move to another Dingen."
    })));
    let button = gtk::Button::with_label(tr("Export all data"));
    button.add_css_class("button-primary");
    button.set_halign(gtk::Align::Start);
    button.set_widget_name("data:export");
    export.append(&button);
    let export_message = hint("");
    export_message.set_visible(false);
    export.append(&export_message);
    let ui2 = ui.clone();
    button.connect_clicked(move |_| export_to_file(&ui2, &export_message));
    root.append(&export);

    let import = group(tr("Import"));
    import.append(&hint(tr(
        "Read an export file from Dingen. Items are matched by id: new ones are added and existing ones are merged, the most recent change wins. Importing the same file twice changes nothing.",
    )));
    let choose = gtk::Button::with_label(tr("Choose file…"));
    choose.add_css_class("button-secondary");
    choose.set_halign(gtk::Align::Start);
    choose.set_widget_name("data:choose");
    import.append(&choose);
    let slot = column(8);
    import.append(&slot);
    let (ui2, slot2) = (ui.clone(), slot.clone());
    choose.connect_clicked(move |_| pick_file(&ui2, &slot2));
    root.append(&import);
    root.upcast()
}

/// In debug builds a test run names the file the dialog would answer with
/// (`DINGEN_EXPORT_FILE`, `DINGEN_IMPORT_FILE`): portal dialogs cannot be
/// driven by a script.
fn dialog_answer(variable: &str) -> Option<PathBuf> {
    if cfg!(debug_assertions) {
        std::env::var_os(variable).map(PathBuf::from)
    } else {
        None
    }
}

fn export_to_file(ui: &Rc<Ui>, message: &gtk::Label) {
    if let Some(path) = dialog_answer("DINGEN_EXPORT_FILE") {
        return export_to(ui, message, path);
    }
    let dialog = gtk::FileDialog::new();
    dialog.set_initial_name(Some(&format!("dingen-export-{}.json", today())));
    let (ui2, message2) = (ui.clone(), message.clone());
    dialog.save(Some(&ui.window), None::<&gio::Cancellable>, move |chosen| {
        if let Some(path) = chosen.ok().and_then(|f| f.path()) {
            export_to(&ui2, &message2, path);
        }
    });
}

fn export_to(ui: &Rc<Ui>, message: &gtk::Label, path: PathBuf) {
    let (ui2, message2) = (ui.clone(), message.clone());
    if ui.is_local() {
        // Without a server the app writes the file itself (spec/standalone.md §4.1).
        let shown = path.display().to_string();
        message2.set_text(tr("Loading…"));
        message2.set_visible(true);
        let message3 = message2.clone();
        ui2.local(
            move |replica| {
                let now = dingen_core::dates::instant_from_ms(dingen_core::hlc::wall_now());
                Ok(match replica.export_local(env!("CARGO_PKG_VERSION"), &now) {
                    Ok(file) => match std::fs::write(&path, file.to_text()) {
                        Ok(()) => Value::Null,
                        Err(e) => Value::String(e.to_string()),
                    },
                    Err(e) => Value::String(e.to_string()),
                })
            },
            move |result| {
                message3.set_text(&match result {
                    Ok(Value::String(problem)) => problem,
                    Ok(_) => tr("Saved as {file}.").replace("{file}", &shown),
                    Err(e) => error_text(&e),
                });
            },
        );
        return;
    }
    {
        let shown = path.display().to_string();
        message2.set_text(tr("Loading…"));
        message2.set_visible(true);
        let message3 = message2.clone();
        ui2.rest(
            move |api| {
                let bytes = api.export()?;
                Ok(match std::fs::write(&path, bytes) {
                    Ok(()) => Value::Null,
                    Err(e) => Value::String(e.to_string()),
                })
            },
            move |result| {
                message3.set_text(&match result {
                    Ok(Value::String(problem)) => problem,
                    Ok(_) => tr("Saved as {file}.").replace("{file}", &shown),
                    Err(e) => error_text(&e),
                });
            },
        );
    }
}

fn pick_file(ui: &Rc<Ui>, slot: &gtk::Box) {
    if let Some(path) = dialog_answer("DINGEN_IMPORT_FILE") {
        return check_file(ui, slot, path);
    }
    let filter = gtk::FileFilter::new();
    filter.add_suffix("json");
    filter.set_name(Some("JSON"));
    let filters = gio::ListStore::new::<gtk::FileFilter>();
    filters.append(&filter);
    let dialog = gtk::FileDialog::new();
    dialog.set_filters(Some(&filters));
    let (ui2, slot2) = (ui.clone(), slot.clone());
    dialog.open(Some(&ui.window), None::<&gio::Cancellable>, move |chosen| {
        let Some(path) = chosen.ok().and_then(|f| f.path()) else {
            return;
        };
        check_file(&ui2, &slot2, path);
    });
}

/// Reads the file once to see that it is JSON, then asks.
fn check_file(ui: &Rc<Ui>, slot: &gtk::Box, path: PathBuf) {
    clear(slot);
    let (ui2, slot2, path2) = (ui.clone(), slot.clone(), path.clone());
    let is_json = move || {
        let json = std::fs::read(&path)
            .ok()
            .is_some_and(|bytes| serde_json::from_slice::<Value>(&bytes).is_ok());
        Ok(json!(json))
    };
    let answer = move |result: Result<Value, dingen_core::api::ApiError>| {
        if result.ok() != Some(json!(true)) {
            slot2.append(&error_line(
                &tr("Import failed: {reason}").replace("{reason}", tr("this is not a JSON file")),
            ));
            return;
        }
        confirm(&ui2, &slot2, path2);
    };
    // Read on the worker: without a server there is no call to make.
    if ui.is_local() {
        ui.local(move |_| is_json(), answer);
    } else {
        ui.rest(move |_| is_json(), answer);
    }
}

fn error_line(text: &str) -> gtk::Label {
    let error = label(text, &["signin-error"]);
    error.set_wrap(true);
    error.set_widget_name("data:error");
    error
}

fn confirm(ui: &Rc<Ui>, slot: &gtk::Box, path: PathBuf) {
    let name = path
        .file_name()
        .map(|n| n.to_string_lossy().to_string())
        .unwrap_or_default();
    let form = column(8);
    form.add_css_class("token-reveal");
    form.append(&hint(
        &tr("Import “{name}” and merge it with your current data?").replace("{name}", &name),
    ));
    let buttons = row_box(8);
    let go = gtk::Button::with_label(tr("Import"));
    go.add_css_class("button-primary");
    go.set_widget_name("data:import");
    let cancel = gtk::Button::with_label(tr("Cancel"));
    cancel.add_css_class("button-secondary");
    buttons.append(&go);
    buttons.append(&cancel);
    form.append(&buttons);
    slot.append(&form);
    let s = slot.clone();
    cancel.connect_clicked(move |_| clear(&s));
    let (ui2, slot2) = (ui.clone(), slot.clone());
    go.connect_clicked(move |button| {
        button.set_sensitive(false);
        button.set_label(tr("Importing…"));
        let (ui3, slot3, path2) = (ui2.clone(), slot2.clone(), path.clone());
        if ui2.is_local() {
            return import_local(&ui2, &slot2, path2);
        }
        ui2.rest(
            move |api| {
                let bytes = std::fs::read(&path2)
                    .map_err(|e| dingen_core::api::ApiError::Unreachable(e.to_string()))?;
                api.import(&bytes, "merge")
            },
            move |result| {
                clear(&slot3);
                match result {
                    Ok(answer) => {
                        let lines = column(4);
                        lines.set_widget_name("data:result");
                        for line in summary_lines(&answer) {
                            lines.append(&hint(&line));
                        }
                        slot3.append(&lines);
                        // The imported changes come in through the normal pull.
                        ui3.send(Command::Sync);
                    }
                    Err(e) => slot3.append(&error_line(&import_error(&e))),
                }
            },
        );
    });
}

/// Without a server the app reads the file into its replica itself
/// (spec/standalone.md §4.2): the counts, or why the file was refused.
fn import_local(ui: &Rc<Ui>, slot: &gtk::Box, path: PathBuf) {
    let slot2 = slot.clone();
    ui.local(
        move |replica| {
            let file: Value = std::fs::read(&path)
                .ok()
                .and_then(|bytes| serde_json::from_slice(&bytes).ok())
                .unwrap_or(Value::Null);
            let reason = match replica.import_local(&file) {
                Ok(Ok(imported)) => {
                    return Ok(json!({ "counts": imported.counts_json(), "total": imported.total }));
                }
                Ok(Err(dingen_core::backup::ImportError::OldFormat(_))) => {
                    tr("this file is from an older Dingen; import it on a server").to_string()
                }
                Ok(Err(refused)) => {
                    tr("the file is not a valid Dingen export ({issue})").replace("{issue}", &refused.issue())
                }
                Err(e) => e.to_string(),
            };
            Ok(json!({ "refused": reason }))
        },
        move |result| {
            clear(&slot2);
            match result {
                Ok(answer) if answer.get("refused").is_none() => {
                    let lines = column(4);
                    lines.set_widget_name("data:result");
                    for line in summary_lines(&answer) {
                        lines.append(&hint(&line));
                    }
                    slot2.append(&lines);
                }
                Ok(answer) => slot2.append(&error_line(
                    &tr("Import failed: {reason}")
                        .replace("{reason}", answer["refused"].as_str().unwrap_or("?")),
                )),
                Err(e) => slot2.append(&error_line(&import_error(&e))),
            }
        },
    );
}

#[cfg(test)]
mod tests {
    use super::summary_lines;
    use serde_json::json;

    #[test]
    fn import_summary() {
        if crate::i18n::language() != "en" {
            return;
        }
        let zero = json!({ "created": 0, "updated": 0, "unchanged": 0, "skipped": 0 });
        let result = json!({
            "counts": {
                "area": zero, "project": zero, "heading": zero, "checklistItem": zero, "tag": zero,
                "task": { "created": 2, "updated": 1, "unchanged": 0, "skipped": 0 },
            },
            "total": { "created": 2, "updated": 1, "unchanged": 0, "skipped": 0 },
        });
        let lines = summary_lines(&result);
        assert_eq!(lines[0], "Import finished: 2 new, 1 updated, 0 unchanged.");
        assert_eq!(lines.len(), 7);
        assert_eq!(lines[4], "Tasks: 2 / 1 / 0");
    }
}
