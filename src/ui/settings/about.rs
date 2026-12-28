//! The About tab: this app's version, the server's, and the source code.

use super::super::*;
use super::{group, hint};

pub(super) fn tab(ui: &Rc<Ui>) -> gtk::Widget {
    let root = column(24);
    let app = group("Dingen for Linux");
    app.append(&hint(&format!("{} {}", tr("Version"), env!("CARGO_PKG_VERSION"))));
    let source = gtk::Button::with_label(tr("Source code"));
    source.add_css_class("link");
    source.set_halign(gtk::Align::Start);
    source.set_widget_name("settings:source");
    source.connect_clicked(|button| open_uri(button, env!("CARGO_PKG_REPOSITORY")));
    app.append(&source);
    root.append(&app);

    let server = group(tr("Server"));
    if ui.is_local() {
        server.append(&hint(tr("No server")));
        root.append(&server);
        return root.upcast();
    }
    if let Some(session) = ui.session.borrow().as_ref() {
        server.append(&hint(&session.server));
    }
    let version = hint("…");
    version.set_widget_name("settings:server-version");
    server.append(&version);
    root.append(&server);
    let shown = version.clone();
    ui.rest(
        |api| api.call("GET", "/api/health", None),
        move |result| match result {
            Ok(health) => {
                let mut text = format!("{} {}", tr("Version"), health["version"].as_str().unwrap_or("?"));
                if let Some(build) = health["build"].as_str() {
                    text.push_str(&format!(" · {} {build}", tr("Build")));
                }
                shown.set_text(&text);
            }
            Err(error) => shown.set_text(&super::error_text(&error)),
        },
    );
    root.upcast()
}
