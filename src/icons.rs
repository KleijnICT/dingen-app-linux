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
