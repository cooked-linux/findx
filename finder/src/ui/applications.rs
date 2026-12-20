//! Applications view for installed XDG desktop entries.

use std::cell::{Cell, RefCell};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::rc::Rc;

use gtk4::prelude::*;
use libadwaita::prelude::MessageDialogExt;
use shared::desktop::DesktopApp;

/// Virtual location for the Applications favorite.
#[must_use]
pub fn applications_path() -> PathBuf {
    PathBuf::from("applications://")
}

/// Returns whether a path represents the Applications view.
#[must_use]
pub fn is_applications_path(path: &Path) -> bool {
    path.as_os_str() == "applications://"
}

#[derive(Clone)]
enum Removal {
    Flatpak { id: String, user: bool },
    Launcher(PathBuf),
    Software,
}

// Only read the Flatpak ID from the main desktop entry group.
fn flatpak_id(content: &str) -> Option<String> {
    let mut in_entry = false;
    for line in content.lines().map(str::trim) {
        if line.starts_with('[') {
            in_entry = line == "[Desktop Entry]";
        } else if in_entry && let Some(id) = line.strip_prefix("X-Flatpak=") {
            let id = id.trim();
            if !id.is_empty()
                && !id.starts_with('-')
                && id
                    .bytes()
                    .all(|c| c.is_ascii_alphanumeric() || b"._-".contains(&c))
            {
                return Some(id.to_string());
            }
        }
    }
    None
}

fn removal_method(app: &DesktopApp) -> Removal {
    let path = &app.path;
    let flatpak_export = path
        .to_string_lossy()
        .contains("/flatpak/exports/share/applications/");
    if flatpak_export
        && let Ok(content) = std::fs::read_to_string(path)
        && let Some(id) = flatpak_id(&content)
    {
        let user = !path.starts_with("/var/lib/flatpak");
        return Removal::Flatpak { id, user };
    }
    if let Some(data_home) = std::env::var_os("XDG_DATA_HOME")
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|home| PathBuf::from(home).join(".local/share")))
        && path.starts_with(data_home.join("applications"))
    {
        return Removal::Launcher(path.clone());
    }
    Removal::Software
}

fn open_application(path: &Path) -> Result<(), String> {
    let info = gio::DesktopAppInfo::from_filename(path)
        .ok_or_else(|| "The desktop entry is no longer available".to_string())?;
    info.launch(&[], gio::AppLaunchContext::NONE)
        .map_err(|error| error.to_string())
}

/// An icon grid of installed desktop applications.
#[derive(Debug, Clone)]
pub struct ApplicationsView {
    /// Widget displayed in the Finder stack.
    pub container: gtk4::ScrolledWindow,
    grid: gtk4::FlowBox,
    paths: Rc<RefCell<Vec<PathBuf>>>,
    status: gtk4::Label,
    generation: Rc<Cell<u64>>,
}

impl Default for ApplicationsView {
    fn default() -> Self {
        Self::new()
    }
}

impl ApplicationsView {
    /// Builds the view without scanning until it is opened.
    #[must_use]
    pub fn new() -> Self {
        let body = gtk4::Box::new(gtk4::Orientation::Vertical, 12);
        body.set_margin_top(20);
        body.set_margin_bottom(20);
        body.set_margin_start(24);
        body.set_margin_end(24);
        let status = gtk4::Label::new(Some("Loading applications…"));
        status.set_halign(gtk4::Align::Start);
        status.add_css_class("dim-label");
        body.append(&status);
        let grid = gtk4::FlowBox::new();
        grid.set_selection_mode(gtk4::SelectionMode::Single);
        grid.set_activate_on_single_click(false);
        grid.set_homogeneous(true);
        grid.set_min_children_per_line(1);
        grid.set_max_children_per_line(24);
        grid.set_column_spacing(8);
        grid.set_row_spacing(12);
        grid.set_valign(gtk4::Align::Start);
        body.append(&grid);
        let container = gtk4::ScrolledWindow::builder()
            .hexpand(true)
            .vexpand(true)
            .hscrollbar_policy(gtk4::PolicyType::Never)
            .child(&body)
            .build();
        let paths: Rc<RefCell<Vec<PathBuf>>> = Rc::new(RefCell::new(Vec::new()));
        let activation_paths = Rc::clone(&paths);
        let activation_status = status.clone();
        grid.connect_child_activated(move |_, child| {
            if let Ok(index) = usize::try_from(child.index())
                && let Some(path) = activation_paths.borrow().get(index)
            {
                if let Err(error) = open_application(path) {
                    activation_status.set_text(&error);
                    activation_status.set_visible(true);
                }
            }
        });
        Self {
            container,
            grid,
            paths,
            status,
            generation: Rc::new(Cell::new(0)),
        }
    }

    /// Refreshes the application index off the GTK thread.
    pub fn refresh(&self) {
        let generation = self.generation.get().wrapping_add(1);
        self.generation.set(generation);
        self.status.set_text("Loading applications…");
        self.status.set_visible(true);
        let (sender, receiver) = async_channel::bounded(1);
        std::thread::spawn(move || {
            shared::desktop::clear_app_cache();
            let result = shared::desktop::scan_installed_apps()
                .map(|apps| {
                    apps.into_iter()
                        .map(|app| {
                            let removal = removal_method(&app);
                            (app, removal)
                        })
                        .collect::<Vec<_>>()
                })
                .map_err(|e| e.to_string());
            let _ = sender.send_blocking(result);
        });
        let view = self.clone();
        glib::MainContext::default().spawn_local(async move {
            let Ok(result) = receiver.recv().await else {
                return;
            };
            if view.generation.get() != generation {
                return;
            }
            while let Some(child) = view.grid.first_child() {
                view.grid.remove(&child);
            }
            view.paths.borrow_mut().clear();
            match result {
                Ok(mut apps) => {
                    apps.sort_by_key(|(app, _)| app.name.to_lowercase());
                    view.status.set_text("No applications found.");
                    view.status.set_visible(apps.is_empty());
                    for (app, removal) in apps {
                        view.add_app(&app, removal);
                    }
                }
                Err(error) => view
                    .status
                    .set_text(&format!("Could not load applications: {error}")),
            }
        });
    }

    fn add_app(&self, app: &DesktopApp, method: Removal) {
        let child = gtk4::FlowBoxChild::new();
        child.set_size_request(96, 104);
        child.set_tooltip_text(Some(&app.name));
        let tile = gtk4::Box::new(gtk4::Orientation::Vertical, 6);
        tile.set_halign(gtk4::Align::Center);
        tile.set_valign(gtk4::Align::Start);
        tile.set_margin_top(6);
        tile.set_margin_bottom(6);
        tile.set_margin_start(4);
        tile.set_margin_end(4);
        let icon = gtk4::Image::new();
        if let Some(name) = app.icon_name.as_deref() {
            if Path::new(name).is_absolute() {
                icon.set_from_file(Some(name));
            } else {
                icon.set_icon_name(Some(name));
            }
        } else {
            icon.set_icon_name(Some("application-x-executable"));
        }
        icon.set_pixel_size(64);
        tile.append(&icon);
        let name = gtk4::Label::new(Some(&app.name));
        name.set_justify(gtk4::Justification::Center);
        name.set_wrap(true);
        name.set_wrap_mode(gtk4::pango::WrapMode::WordChar);
        name.set_lines(2);
        name.set_ellipsize(gtk4::pango::EllipsizeMode::End);
        name.set_max_width_chars(15);
        tile.append(&name);
        child.set_child(Some(&tile));

        // Keep the grid uncluttered while retaining application actions.
        let click = gtk4::GestureClick::new();
        click.set_button(3);
        let child_weak = child.downgrade();
        let view = self.clone();
        let path = app.path.clone();
        let app = app.clone();
        click.connect_pressed(move |_, _, x, y| {
            let Some(child) = child_weak.upgrade() else {
                return;
            };
            let popover = gtk4::Popover::new();
            popover.set_parent(&child);
            popover.set_pointing_to(Some(&gdk4::Rectangle::new(x as i32, y as i32, 1, 1)));
            let actions = gtk4::Box::new(gtk4::Orientation::Vertical, 2);
            let open = gtk4::Button::with_label("Open");
            open.add_css_class("flat");
            let path = app.path.clone();
            let open_view = view.clone();
            let pop = popover.clone();
            open.connect_clicked(move |_| {
                pop.popdown();
                if let Err(error) = open_application(&path) {
                    open_view.status.set_text(&error);
                    open_view.status.set_visible(true);
                }
            });
            actions.append(&open);
            let remove = gtk4::Button::with_label(match method {
                Removal::Software => "Manage in Software",
                Removal::Launcher(_) => "Remove launcher…",
                Removal::Flatpak { .. } => "Uninstall…",
            });
            remove.add_css_class("flat");
            let remove_view = view.clone();
            let remove_app = app.clone();
            let remove_method = method.clone();
            let pop = popover.clone();
            remove.connect_clicked(move |_| {
                pop.popdown();
                remove_view.confirm_removal(&remove_app, remove_method.clone());
            });
            actions.append(&remove);
            popover.set_child(Some(&actions));
            popover.connect_closed(|pop| pop.unparent());
            popover.popup();
        });
        child.add_controller(click);
        self.paths.borrow_mut().push(path);
        self.grid.insert(&child, -1);
    }

    fn confirm_removal(&self, app: &DesktopApp, method: Removal) {
        if matches!(method, Removal::Software) {
            let id = app.desktop_id.trim_end_matches(".desktop");
            let uri = format!("appstream://{id}");
            if let Err(error) =
                gio::AppInfo::launch_default_for_uri(&uri, gio::AppLaunchContext::NONE)
            {
                self.status.set_text(&format!(
                    "Open your software manager to remove this application. {error}"
                ));
                self.status.set_visible(true);
            }
            return;
        }
        let parent = self
            .container
            .root()
            .and_then(|root| root.downcast::<gtk4::Window>().ok());
        let description = match &method {
            Removal::Flatpak { .. } => "This will uninstall the Flatpak application.",
            Removal::Launcher(_) => {
                "This moves the desktop launcher to Trash. The application itself will remain installed."
            }
            Removal::Software => return,
        };
        let dialog = libadwaita::MessageDialog::builder()
            .modal(true)
            .heading(format!("Remove {}?", app.name))
            .body(description)
            .build();
        if let Some(parent) = parent {
            dialog.set_transient_for(Some(&parent));
        }
        dialog.add_response("cancel", "Cancel");
        dialog.add_response("remove", "Remove");
        dialog.set_response_appearance("remove", libadwaita::ResponseAppearance::Destructive);
        dialog.set_default_response(Some("cancel"));
        dialog.set_close_response("cancel");
        let view = self.clone();
        dialog.connect_response(None, move |_, response| {
            if response != "remove" {
                return;
            }
            let method = method.clone();
            let (sender, receiver) = async_channel::bounded(1);
            std::thread::spawn(move || {
                let result = match method {
                    Removal::Flatpak { id, user } => Command::new("flatpak")
                        .args([
                            "uninstall",
                            if user { "--user" } else { "--system" },
                            "--noninteractive",
                            "--assumeyes",
                            &id,
                        ])
                        .output()
                        .map_err(|e| e.to_string())
                        .and_then(|out| {
                            if out.status.success() {
                                Ok(())
                            } else {
                                Err(String::from_utf8_lossy(&out.stderr).trim().to_string())
                            }
                        }),
                    Removal::Launcher(path) => {
                        shared::fs::trash::move_to_trash(&path).map_err(|e| e.to_string())
                    }
                    Removal::Software => Ok(()),
                };
                let _ = sender.send_blocking(result);
            });
            view.status.set_text("Removing…");
            view.status.set_visible(true);
            let view = view.clone();
            glib::MainContext::default().spawn_local(async move {
                match receiver.recv().await {
                    Ok(Ok(())) => view.refresh(),
                    Ok(Err(error)) => view.status.set_text(&format!("Removal failed: {error}")),
                    Err(_) => view.status.set_text("Removal could not be completed."),
                }
            });
        });
        dialog.present();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn virtual_path_is_distinct() {
        assert!(is_applications_path(&applications_path()));
        assert!(!is_applications_path(Path::new("/Applications")));
    }

    #[test]
    fn flatpak_id_is_restricted_to_main_entry() {
        assert_eq!(
            flatpak_id("[Desktop Entry]\nX-Flatpak=org.example.App\n"),
            Some("org.example.App".into())
        );
        assert_eq!(
            flatpak_id("[Desktop Action Test]\nX-Flatpak=org.example.App"),
            None
        );
        assert_eq!(flatpak_id("[Desktop Entry]\nX-Flatpak=--all"), None);
    }
}
