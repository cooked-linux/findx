//! macOS Finder-style Icon Grid View widget.
//!
//! Provides a responsive, multi-column grid of filesystem items with large icons/thumbnails,
//! two-line centered filename labels, tag badges, asynchronous directory loading,
//! multi-selection, and double-click navigation.

use std::cell::{Cell, RefCell};
use std::fmt;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::OnceLock;

use gtk4::prelude::*;
use shared::models::{FileItem, TagColor};

use crate::coordinator::NavigationCoordinator;
use crate::grouping::{DirectoryGroupSettings, GroupDimension, group_and_sort};
use crate::sorting::comparator::SortCriteria;
use crate::views::columns::loader::read_directory;
use crate::views::columns::models::ColumnEntry;
use std::collections::HashSet;

/// Returns the folder artwork matching the first applied color tag.
pub(crate) fn folder_icon_for_path(path: &Path) -> &'static str {
    let tags = crate::ui::tagging::badges::TagBadgeCache::global().get_or_load(path);
    match tags.iter().find_map(|tag| tag.color) {
        Some(TagColor::Red) => "findx-folder-red-color",
        Some(TagColor::Orange) => "findx-folder-orange-color",
        Some(TagColor::Yellow) => "findx-folder-yellow-color",
        Some(TagColor::Green) => "findx-folder-green-color",
        Some(TagColor::Blue) => "findx-folder-blue-color",
        Some(TagColor::Purple) => "findx-folder-purple-color",
        Some(TagColor::Gray) => "findx-folder-gray-color",
        None => "findx-folder-color",
    }
}

/// Default icon size in pixels.
pub const DEFAULT_ICON_SIZE: i32 = 80;

// Bound image decoding independently of the number of files in a directory.
static THUMBNAIL_POOL: OnceLock<Option<rayon::ThreadPool>> = OnceLock::new();

/// Minimum allowed icon size in pixels.
pub const MIN_ICON_SIZE: i32 = 32;

/// Maximum allowed icon size in pixels.
pub const MAX_ICON_SIZE: i32 = 192;

/// Callback invoked when selected path or directory changes.
pub type PathChangedCallback = Box<dyn Fn(&Path)>;

struct IconGridInner {
    entries: RefCell<Vec<ColumnEntry>>,
    settings: RefCell<DirectoryGroupSettings>,
    sections: gtk4::Box,
    section_flows: RefCell<Vec<(gtk4::FlowBox, Vec<PathBuf>)>>,
    current_path: RefCell<PathBuf>,
    icon_size: Cell<i32>,
    coordinator: RefCell<Option<Rc<NavigationCoordinator>>>,
    on_path_changed: RefCell<Option<PathChangedCallback>>,
    load_generation: Cell<u64>,
}

impl fmt::Debug for IconGridInner {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("IconGridInner")
            .field("current_path", &self.current_path)
            .field("icon_size", &self.icon_size.get())
            .field("entries_count", &self.entries.borrow().len())
            .finish_non_exhaustive()
    }
}

/// Primary widget displaying directory contents as a wrapped, multi-selection icon grid.
#[derive(Debug, Clone)]
pub struct IconGridViewWidget {
    /// Top-level vertical box container.
    pub container: gtk4::Box,
    /// Scrolled window enclosing the responsive flow box.
    pub scrolled_window: gtk4::ScrolledWindow,
    /// Wrapped grid container hosting icon cards.
    pub flow_box: gtk4::FlowBox,
    inner: Rc<IconGridInner>,
}

impl IconGridViewWidget {
    /// Instantiates a new [`IconGridViewWidget`] targeting `root_path`.
    #[must_use]
    pub fn new(root_path: &Path) -> Self {
        let container = gtk4::Box::builder()
            .orientation(gtk4::Orientation::Vertical)
            .hexpand(true)
            .vexpand(true)
            .css_classes(["icon-grid-view"])
            .build();

        let flow_box = gtk4::FlowBox::builder()
            .homogeneous(true)
            .activate_on_single_click(false)
            .selection_mode(gtk4::SelectionMode::Multiple)
            .min_children_per_line(2)
            .max_children_per_line(30)
            .column_spacing(16)
            .row_spacing(16)
            .margin_start(16)
            .margin_end(16)
            .margin_top(16)
            .margin_bottom(16)
            .valign(gtk4::Align::Start)
            .css_classes(["icon-grid-flowbox"])
            .build();

        let sections = gtk4::Box::new(gtk4::Orientation::Vertical, 12);
        sections.append(&flow_box);
        let scrolled_window = gtk4::ScrolledWindow::builder()
            .hscrollbar_policy(gtk4::PolicyType::Never)
            .vscrollbar_policy(gtk4::PolicyType::Automatic)
            .hexpand(true)
            .vexpand(true)
            .child(&sections)
            .build();

        container.append(&scrolled_window);

        let inner = Rc::new(IconGridInner {
            entries: RefCell::new(Vec::new()),
            settings: RefCell::new(DirectoryGroupSettings::default()),
            sections,
            section_flows: RefCell::new(Vec::new()),
            current_path: RefCell::new(root_path.to_path_buf()),
            icon_size: Cell::new(DEFAULT_ICON_SIZE),
            coordinator: RefCell::new(None),
            on_path_changed: RefCell::new(None),
            load_generation: Cell::new(0),
        });

        let widget = Self {
            container,
            scrolled_window,
            flow_box,
            inner,
        };

        widget.wire_signals();
        widget.navigate_root(root_path);

        widget
    }

    /// Sets the central [`NavigationCoordinator`] for context menus, drag/drop, and selection.
    pub fn set_coordinator(&self, coordinator: &Rc<NavigationCoordinator>) {
        *self.inner.coordinator.borrow_mut() = Some(Rc::clone(coordinator));
        self.populate_cards();
    }

    /// Connects a callback invoked when selection or navigation target path changes.
    pub fn connect_path_changed<F: Fn(&Path) + 'static>(&self, callback: F) {
        *self.inner.on_path_changed.borrow_mut() = Some(Box::new(callback));
    }

    /// Applies the folder's grouping and sorting preferences.
    pub fn set_group_settings(&self, settings: DirectoryGroupSettings) {
        *self.inner.settings.borrow_mut() = settings;
        self.populate_cards();
    }

    /// Sets the icon pixel dimensions, clamped to `[MIN_ICON_SIZE, MAX_ICON_SIZE]`.
    pub fn set_icon_size(&self, size: i32) {
        let clamped = size.clamp(MIN_ICON_SIZE, MAX_ICON_SIZE);
        self.inner.icon_size.set(clamped);
        self.populate_cards();
    }

    /// Returns the active icon size in pixels.
    #[must_use]
    pub fn icon_size(&self) -> i32 {
        self.inner.icon_size.get()
    }

    /// Returns the currently active directory path.
    #[must_use]
    pub fn current_path(&self) -> PathBuf {
        self.inner.current_path.borrow().clone()
    }

    /// Asynchronously reloads and navigates to `new_root`.
    pub fn navigate_root(&self, new_root: &Path) {
        *self.inner.current_path.borrow_mut() = new_root.to_path_buf();
        let generation = self.inner.load_generation.get().wrapping_add(1);
        self.inner.load_generation.set(generation);
        let path_clone = new_root.to_path_buf();
        let this = self.clone();

        glib::MainContext::default().spawn_local(async move {
            let res = read_directory(&path_clone, None).await;
            if this.inner.load_generation.get() != generation {
                return;
            }
            match res {
                Ok(entries) => {
                    *this.inner.entries.borrow_mut() = entries;
                    this.populate_cards();
                }
                Err(err) => {
                    tracing::warn!("Failed to read directory {}: {err}", path_clone.display());
                    this.render_empty_state("findx-dialog-error-symbolic", &err.to_string());
                }
            }
        });
    }

    /// Displays custom virtual items (e.g. tag query or saved search results).
    pub fn set_custom_items(&self, virtual_path: &Path, items: Vec<FileItem>) {
        self.inner
            .load_generation
            .set(self.inner.load_generation.get().wrapping_add(1));
        *self.inner.current_path.borrow_mut() = virtual_path.to_path_buf();
        let entries = items
            .into_iter()
            .map(|item| ColumnEntry::new(item, false))
            .collect();
        *self.inner.entries.borrow_mut() = entries;
        self.populate_cards();
    }

    /// Clears and repopulates all flow box child cards from current entries.
    fn populate_cards(&self) {
        while let Some(child) = self.flow_box.first_child() {
            self.flow_box.remove(&child);
        }

        while let Some(child) = self.inner.sections.first_child() {
            self.inner.sections.remove(&child);
        }
        self.inner.section_flows.borrow_mut().clear();
        let settings = self.inner.settings.borrow().clone();
        let items: Vec<_> = self
            .inner
            .entries
            .borrow()
            .iter()
            .map(|e| e.item.clone())
            .collect();
        self.inner.sections.append(&self.flow_box);
        self.flow_box
            .set_visible(settings.group_by == GroupDimension::None || items.is_empty());
        if items.is_empty() {
            self.render_empty_state("findx-folder-symbolic", "Folder is empty");
            return;
        }
        let criteria = SortCriteria::new(settings.sort_by, settings.sort_direction, true);
        let collapsed: HashSet<_> = settings.collapsed_groups.iter().cloned().collect();
        let groups = group_and_sort(&items, settings.group_by, criteria, &collapsed);
        let coord = self.inner.coordinator.borrow().clone();
        let size = self.inner.icon_size.get();
        if settings.group_by == GroupDimension::None {
            // Keep the flow box indices aligned with the sorted entries.
            let entries: Vec<_> = groups
                .into_iter()
                .flat_map(|g| g.items)
                .map(|item| ColumnEntry::new(item, false))
                .collect();
            *self.inner.entries.borrow_mut() = entries.clone();
            for entry in &entries {
                self.flow_box
                    .append(&Self::create_card(entry, size, coord.as_ref()));
            }
            return;
        }
        for group in groups {
            let header = gtk4::ToggleButton::with_label(&format!(
                "{}  ({})",
                group.key.title,
                group.items.len()
            ));
            header.set_halign(gtk4::Align::Fill);
            header.set_margin_start(16);
            header.add_css_class("group-header");
            header.set_active(!group.is_collapsed);
            let flow = gtk4::FlowBox::builder()
                .homogeneous(true)
                .activate_on_single_click(false)
                .selection_mode(gtk4::SelectionMode::Multiple)
                .min_children_per_line(2)
                .max_children_per_line(30)
                .column_spacing(16)
                .row_spacing(16)
                .margin_start(16)
                .margin_end(16)
                .visible(!group.is_collapsed)
                .build();
            let entries: Vec<_> = group
                .items
                .into_iter()
                .map(|item| ColumnEntry::new(item, false))
                .collect();
            for entry in &entries {
                flow.append(&Self::create_card(entry, size, coord.as_ref()));
            }
            let target = flow.clone();
            header.connect_toggled(move |button| target.set_visible(button.is_active()));
            let paths: Vec<_> = entries.iter().map(|e| e.path().to_path_buf()).collect();
            let activated_paths = paths.clone();
            let this = self.clone();
            flow.connect_child_activated(move |_, child| {
                if let Ok(index) = usize::try_from(child.index()) {
                    if let Some(path) = activated_paths.get(index) {
                        if let Some(callback) = this.inner.on_path_changed.borrow().as_ref() {
                            callback(path);
                        }
                    }
                }
            });
            let this = self.clone();
            flow.connect_selected_children_changed(move |_| {
                let selected: Vec<_> = this
                    .inner
                    .section_flows
                    .borrow()
                    .iter()
                    .flat_map(|(section, paths)| {
                        section
                            .selected_children()
                            .into_iter()
                            .filter_map(|child| {
                                usize::try_from(child.index())
                                    .ok()
                                    .and_then(|index| paths.get(index).cloned())
                            })
                            .collect::<Vec<_>>()
                    })
                    .collect();
                if let Some(coord) = this.inner.coordinator.borrow().as_ref() {
                    coord.set_selected_paths(selected);
                }
            });
            self.inner.sections.append(&header);
            self.inner.sections.append(&flow);
            self.inner.section_flows.borrow_mut().push((flow, paths));
        }
    }

    fn create_card(
        entry: &ColumnEntry,
        icon_size: i32,
        coordinator: Option<&Rc<NavigationCoordinator>>,
    ) -> gtk4::FlowBoxChild {
        let child = gtk4::FlowBoxChild::builder()
            .focusable(true)
            .css_classes(["icon-grid-item"])
            .build();

        let card_box = gtk4::Box::builder()
            .orientation(gtk4::Orientation::Vertical)
            .spacing(4)
            .halign(gtk4::Align::Center)
            .valign(gtk4::Align::Start)
            .width_request(icon_size + 36)
            .css_classes(["icon-card"])
            .build();

        // 1. Icon Container with tag badges
        let icon_container = gtk4::Overlay::new();

        let (icon_name, icon_class) = Self::resolve_icon_info(entry);
        let icon_img = gtk4::Image::builder()
            .icon_name(icon_name)
            .pixel_size(icon_size)
            .css_classes(["icon-card-image", icon_class])
            .build();
        if !entry.is_dir()
            && crate::ui::pdf_thumbnail::is_pdf(entry.path(), &entry.item.metadata.mime_type)
        {
            icon_container.set_child(Some(&crate::ui::pdf_thumbnail::widget(
                entry.path().to_path_buf(),
                icon_size,
            )));
        } else if !entry.is_dir() && crate::office_thumbnail::is_office_document(entry.path()) {
            icon_container.set_child(Some(&crate::ui::pdf_thumbnail::office_widget(
                entry.path().to_path_buf(),
                icon_size,
            )));
        } else if entry.item.metadata.mime_type.starts_with("image/") && !entry.is_dir() {
            let stack = gtk4::Stack::builder()
                .width_request(icon_size)
                .height_request(icon_size)
                .build();
            stack.add_named(&icon_img, Some("icon"));
            let picture = gtk4::Picture::builder()
                .can_shrink(true)
                .content_fit(gtk4::ContentFit::Contain)
                .css_classes(["grid-thumbnail"])
                .build();
            stack.add_named(&picture, Some("thumbnail"));
            stack.set_visible_child_name("icon");
            Self::load_image_thumbnail(
                &stack,
                picture,
                entry.path().to_path_buf(),
                entry.item.metadata.mime_type.clone(),
                icon_size,
            );
            icon_container.set_child(Some(&stack));
        } else {
            icon_container.set_child(Some(&icon_img));
        }

        let tags = crate::ui::tagging::badges::TagBadgeCache::global().get_or_load(entry.path());
        if !tags.is_empty() {
            let badges = crate::ui::tagging::badges::render_column_badge_cluster(&tags);
            badges.set_halign(gtk4::Align::End);
            badges.set_valign(gtk4::Align::End);
            icon_container.add_overlay(&badges);
        }

        card_box.append(&crate::ui::thumbnail_cell::ThumbnailCell::new(
            &icon_container,
            icon_size,
        ));

        // 2. Filename Label (two-line wrapped/ellipsized)
        let label = gtk4::Label::builder()
            .label(entry.file_name())
            .halign(gtk4::Align::Center)
            .justify(gtk4::Justification::Center)
            .wrap(true)
            .wrap_mode(gtk4::pango::WrapMode::WordChar)
            .max_width_chars(14)
            .lines(2)
            .ellipsize(gtk4::pango::EllipsizeMode::End)
            .css_classes(["icon-card-label"])
            .build();
        card_box.append(&label);

        if let Some(coord) = coordinator {
            crate::ui::context_menu::attach_row_context_menu(
                &child,
                entry.path(),
                entry.is_dir(),
                coord,
            );
            if entry.is_dir() {
                crate::ui::context_menu::attach_directory_drop_target(&child, entry.path(), coord);
            }
        }

        child.set_child(Some(&card_box));
        child
    }

    pub(crate) fn load_image_thumbnail(
        stack: &gtk4::Stack,
        picture: gtk4::Picture,
        path: PathBuf,
        mime: String,
        icon_size: i32,
    ) {
        let Some(pool) = THUMBNAIL_POOL
            .get_or_init(|| rayon::ThreadPoolBuilder::new().num_threads(3).build().ok())
        else {
            return;
        };
        let (sender, receiver) = async_channel::bounded(1);
        pool.spawn(move || {
            // Use a fresh cache namespace so older, unnormalized previews cannot be reused.
            let result = xdg::BaseDirectories::with_prefix("findx")
                .map_err(|error| error.to_string())
                .and_then(|dirs| {
                    let cache = shared::thumbnail::ThumbnailCache::with_cache_dir(
                        dirs.get_cache_home().join("oriented-thumbnails-v1"),
                    );
                    cache
                        .get_or_generate(
                            &path,
                            shared::thumbnail::ThumbnailSize::Large,
                            Some(&mime),
                        )
                        .map_err(|error| error.to_string())
                });

            let _ = sender.send_blocking(result);
        });
        let stack = stack.downgrade();
        glib::MainContext::default().spawn_local(async move {
            if let Ok(Ok(path)) = receiver.recv().await
                && let Some(stack) = stack.upgrade()
                && let Ok(pixbuf) =
                    gtk4::gdk_pixbuf::Pixbuf::from_file_at_scale(path, icon_size, icon_size, true)
            {
                picture.set_paintable(Some(&gdk4::Texture::for_pixbuf(&pixbuf)));
                stack.set_visible_child_name("thumbnail");
            }
        });
    }

    pub(crate) fn resolve_icon_info(entry: &ColumnEntry) -> (&'static str, &'static str) {
        if entry.is_dir() {
            (folder_icon_for_path(entry.path()), "fi")
        } else if entry.is_symlink() && entry.item.symlink_target.is_none() {
            ("emblem-unreadable", "fl")
        } else {
            let mime = entry.item.metadata.mime_type.as_str();
            if mime.starts_with("image/") {
                ("findx-image-color", "fl")
            } else if mime.starts_with("video/") {
                ("findx-video-x-generic-symbolic", "fl")
            } else if mime.starts_with("audio/") {
                ("findx-audio-x-generic-symbolic", "fl")
            } else if mime == "application/pdf" {
                ("findx-pdf-color", "fl")
            } else if mime.contains("zip")
                || mime.contains("tar")
                || mime.contains("compressed")
                || mime.contains("archive")
            {
                ("findx-package-x-generic-symbolic", "fl")
            } else {
                ("findx-document-color", "fl")
            }
        }
    }

    fn render_empty_state(&self, icon_name: &str, message: &str) {
        let empty_box = gtk4::Box::builder()
            .orientation(gtk4::Orientation::Vertical)
            .valign(gtk4::Align::Center)
            .halign(gtk4::Align::Center)
            .spacing(12)
            .margin_top(48)
            .margin_bottom(48)
            .build();

        let icon = gtk4::Image::builder()
            .icon_name(icon_name)
            .pixel_size(48)
            .css_classes(["dim-label"])
            .build();

        let label = gtk4::Label::builder()
            .label(message)
            .wrap(true)
            .justify(gtk4::Justification::Center)
            .css_classes(["dim-label"])
            .build();

        empty_box.append(&icon);
        empty_box.append(&label);
        self.flow_box.append(&empty_box);
    }

    fn wire_signals(&self) {
        let this = self.clone();
        self.flow_box.connect_child_activated(move |_fb, child| {
            let idx = child.index();
            if idx < 0 {
                return;
            }
            let Ok(idx_usize) = usize::try_from(idx) else {
                return;
            };

            let entry = {
                let entries = this.inner.entries.borrow();
                entries.get(idx_usize).cloned()
            };

            if let Some(entry) = entry {
                if let Some(ref cb) = *this.inner.on_path_changed.borrow() {
                    cb(entry.path());
                } else if entry.is_dir() {
                    if let Some(ref coord) = *this.inner.coordinator.borrow() {
                        coord.navigate_to(entry.path());
                        this.navigate_root(entry.path());
                    }
                }
            }
        });

        let this = self.clone();
        self.flow_box
            .connect_selected_children_changed(move |flow_box| {
                let selected = flow_box.selected_children();
                let entries = this.inner.entries.borrow();

                let paths: Vec<PathBuf> = selected
                    .iter()
                    .filter_map(|c| {
                        let idx = c.index();
                        if idx >= 0
                            && let Ok(u) = usize::try_from(idx)
                        {
                            entries.get(u).map(|e| e.path().to_path_buf())
                        } else {
                            None
                        }
                    })
                    .collect();

                if let Some(ref coord) = *this.inner.coordinator.borrow() {
                    if paths.len() == 1 {
                        coord.set_selection(paths.first().map(PathBuf::as_path));
                    } else {
                        coord.set_selected_paths(paths.clone());
                    }
                }
            });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn folder_artwork_tracks_color_tags() {
        let folder = tempfile::tempdir().unwrap();
        let path = folder.path();
        assert_eq!(folder_icon_for_path(path), "findx-folder-color");
        let tags = [shared::models::FileTag::new("Red", Some(TagColor::Red))];
        crate::metadata::ExtendedAttributesService::set_tags(path, &tags).unwrap();
        assert_eq!(folder_icon_for_path(path), "findx-folder-red-color");
        crate::metadata::ExtendedAttributesService::set_tags(path, &[]).unwrap();
        assert_eq!(folder_icon_for_path(path), "findx-folder-color");
    }

    #[test]
    fn test_icon_grid_defaults() {
        let dummy_path = PathBuf::from("/tmp");
        assert_eq!(DEFAULT_ICON_SIZE, 80);
        assert_eq!(MIN_ICON_SIZE, 32);
        assert_eq!(MAX_ICON_SIZE, 192);
        assert_eq!(dummy_path.to_str(), Some("/tmp"));
    }
}
