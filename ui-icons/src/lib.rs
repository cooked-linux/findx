//! Embedded interface icons shared by Finder and Spotlight.

use gtk4::{gdk, gio, glib};

/// Registers the bundled icons with the display's GTK icon theme.
/// Call from the application startup handler on the GTK main thread.
pub fn install() {
    let Some(display) = gdk::Display::default() else {
        return;
    };
    let bytes =
        glib::Bytes::from_static(include_bytes!(concat!(env!("OUT_DIR"), "/icons.gresource")));
    match gio::Resource::from_data(&bytes) {
        Ok(resource) => {
            gio::resources_register(&resource);
            gtk4::IconTheme::for_display(&display).add_resource_path("/org/findx/ui/icons");
        }
        Err(error) => eprintln!("Could not register Findx icons: {error}"),
    }
}
