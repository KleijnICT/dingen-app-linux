//! Icons: the drawings of the web app, in the colour asked for.

use gtk::prelude::*;
use gtk::{gdk, glib};

#[path = "icons_data.rs"]
mod data;

/// An icon of `size` pixels in a colour (`#rrggbb`). Drawn at twice the size,
/// so it stays sharp on dense screens.
pub fn icon(name: &str, color: &str, size: i32) -> gtk::Image {
    let image = gtk::Image::new();
    image.set_pixel_size(size);
    image.set_valign(gtk::Align::Center);
    let Some(drawing) = data::drawing(name) else {
        return image;
    };
    let px = size * 2;
    let svg = format!(
        "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"{px}\" height=\"{px}\" viewBox=\"0 0 24 24\" \
         fill=\"none\" stroke=\"{color}\" stroke-width=\"1.8\" stroke-linecap=\"round\" \
         stroke-linejoin=\"round\">{drawing}</svg>"
    );
    if let Ok(texture) = gdk::Texture::from_bytes(&glib::Bytes::from_owned(svg.into_bytes())) {
        image.set_paintable(Some(&texture));
    }
    image
}

/// The app icon, `data/app.dingen.client.svg` (the one the launcher shows).
const APP_ICON: &str = include_str!("../data/app.dingen.client.svg");

/// The app icon at `size` pixels, next to the name "Dingen" in the
/// sidebar's head and on the sign-in screen, as the web app shows it. Drawn
/// at twice the size, so it stays sharp on dense screens; decorative, so it
/// has no name of its own: the name beside it says it.
pub fn app_mark(size: i32) -> gtk::Image {
    let image = gtk::Image::builder()
        .accessible_role(gtk::AccessibleRole::Presentation)
        .pixel_size(size)
        .valign(gtk::Align::Center)
        .build();
    image.add_css_class("app-mark");
    if let Ok(texture) =
        gdk::Texture::from_bytes(&glib::Bytes::from_owned(sized(APP_ICON, size * 2).into_bytes()))
    {
        image.set_paintable(Some(&texture));
    }
    image
}

/// The SVG with its own width and height set to `px`, so it is rendered at
/// that size rather than at 512 and scaled down.
fn sized(svg: &str, px: i32) -> String {
    svg.replacen(
        "width=\"512\" height=\"512\"",
        &format!("width=\"{px}\" height=\"{px}\""),
        1,
    )
}

/// The icon of an area: its own, or the default drawing.
pub fn area_icon(id: Option<&str>, color: &str, size: i32) -> gtk::Image {
    match id
        .map(|id| format!("area/{id}"))
        .filter(|name| data::drawing(name).is_some())
    {
        Some(name) => icon(&name, color, size),
        None => icon("area", color, size),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_app_mark_is_the_launcher_icon_drawn_at_its_size() {
        let svg = sized(APP_ICON, 40);
        assert!(svg.starts_with(
            "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"40\" height=\"40\" viewBox=\"0 0 128 128\""
        ));
        assert_eq!(svg.matches("width=\"512\"").count(), 0);
        // Nothing but the size changes: the same drawing and colours.
        assert_eq!(
            svg.replacen("width=\"40\" height=\"40\"", "width=\"512\" height=\"512\"", 1),
            APP_ICON
        );
    }
}
