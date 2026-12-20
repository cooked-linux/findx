//! Preview and horizontal file strip for Gallery view.

use std::cell::{Cell, RefCell};
use std::path::{Path, PathBuf};
use std::rc::Rc;

use gtk4::prelude::*;
use shared::models::FileItem;

use crate::coordinator::NavigationCoordinator;
use crate::views::columns::loader::read_directory;
use crate::views::columns::models::ColumnEntry;

type OpenCallback = Box<dyn Fn(&Path)>;

#[derive(Default)]
struct GalleryState {
    entries: RefCell<Vec<ColumnEntry>>,
    selected: Cell<Option<usize>>,
    generation: Cell<u64>,
    coordinator: RefCell<Option<Rc<NavigationCoordinator>>>,
    on_open: RefCell<Option<OpenCallback>>,
}

/// Gallery with a large preview, file information and a selectable filmstrip.
#[derive(Clone)]
pub struct GalleryView {
    /// Root widget for the view stack.
    pub container: gtk4::Box,
    preview: gtk4::Box,
    info: gtk4::Box,
    strip: gtk4::Box,
    state: Rc<GalleryState>,
}

impl std::fmt::Debug for GalleryView {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("GalleryView")
            .field("selected", &self.state.selected.get())
            .finish_non_exhaustive()
    }
}

impl GalleryView {
    /// Creates a gallery for the initial directory.
    #[must_use]
    pub fn new(path: &Path) -> Self {
        let container = gtk4::Box::builder()
            .orientation(gtk4::Orientation::Vertical)
            .hexpand(true)
            .vexpand(true)
            .css_classes(["gallery-view"])
            .build();
        let body = gtk4::Box::builder()
            .orientation(gtk4::Orientation::Horizontal)
            .hexpand(true)
            .vexpand(true)
            .build();
        let preview = gtk4::Box::builder()
            .orientation(gtk4::Orientation::Vertical)
            .halign(gtk4::Align::Center)
            .valign(gtk4::Align::Center)
            .build();
        let stage = gtk4::Box::builder()
            .hexpand(true)
            .vexpand(true)
            .margin_top(16)
            .margin_bottom(16)
            .margin_start(16)
            .margin_end(16)
            .build();
        stage.set_halign(gtk4::Align::Fill);
        stage.append(&preview);
        preview.set_hexpand(true);
        preview.set_vexpand(true);
        body.append(&stage);
        let info = gtk4::Box::builder()
            .orientation(gtk4::Orientation::Vertical)
            .spacing(10)
            .width_request(190)
            .margin_top(16)
            .margin_bottom(16)
            .margin_start(12)
            .margin_end(12)
            .css_classes(["gallery-info"])
            .build();
        body.append(&info);
        container.append(&body);
        let strip = gtk4::Box::builder()
            .orientation(gtk4::Orientation::Horizontal)
            .spacing(8)
            .margin_start(12)
            .margin_end(12)
            .margin_top(8)
            .margin_bottom(8)
            .build();
        let scroller = gtk4::ScrolledWindow::builder()
            .hscrollbar_policy(gtk4::PolicyType::Automatic)
            .vscrollbar_policy(gtk4::PolicyType::Never)
            .child(&strip)
            .css_classes(["gallery-strip"])
            .build();
        container.append(&scroller);
        let view = Self {
            container,
            preview,
            info,
            strip,
            state: Rc::default(),
        };
        view.navigate_root(path);
        view
    }

    /// Connects selection to the shared window coordinator.
    pub fn set_coordinator(&self, coordinator: &Rc<NavigationCoordinator>) {
        *self.state.coordinator.borrow_mut() = Some(Rc::clone(coordinator));
    }

    /// Handles activation of a gallery item.
    pub fn connect_open<F: Fn(&Path) + 'static>(&self, callback: F) {
        *self.state.on_open.borrow_mut() = Some(Box::new(callback));
    }

    /// Loads a directory, ignoring results from superseded requests.
    pub fn navigate_root(&self, path: &Path) {
        let generation = self.state.generation.get().wrapping_add(1);
        self.state.generation.set(generation);
        let path: PathBuf = path.to_path_buf();
        let view = self.clone();
        glib::spawn_future_local(async move {
            let result = read_directory(&path, None).await;
            if view.state.generation.get() != generation {
                return;
            }
            match result {
                Ok(entries) => view.set_entries(entries),
                Err(error) => {
                    view.set_entries(Vec::new());
                    let label = gtk4::Label::new(Some(&error.to_string()));
                    view.preview.append(&label);
                }
            }
        });
    }

    /// Displays results from a virtual folder or search.
    pub fn set_custom_items(&self, items: Vec<FileItem>) {
        self.state
            .generation
            .set(self.state.generation.get().wrapping_add(1));
        self.set_entries(
            items
                .into_iter()
                .map(|item| ColumnEntry::new(item, false))
                .collect(),
        );
    }

    fn set_entries(&self, entries: Vec<ColumnEntry>) {
        while let Some(child) = self.strip.first_child() {
            self.strip.remove(&child);
        }
        *self.state.entries.borrow_mut() = entries;
        self.state.selected.set(None);
        for (index, entry) in self.state.entries.borrow().iter().enumerate() {
            let button = gtk4::Button::builder()
                .css_classes(["gallery-item"])
                .tooltip_text(entry.file_name())
                .build();
            let content = gtk4::Box::builder()
                .orientation(gtk4::Orientation::Vertical)
                .spacing(4)
                .width_request(90)
                .build();
            let (icon_name, _) = super::icons::IconGridViewWidget::resolve_icon_info(entry);
            if !entry.is_dir()
                && crate::ui::pdf_thumbnail::is_pdf(entry.path(), &entry.item.metadata.mime_type)
            {
                let pdf = crate::ui::pdf_thumbnail::widget(entry.path().to_path_buf(), 64);
                content.append(&crate::ui::thumbnail_cell::ThumbnailCell::new(&pdf, 64));
            } else if !entry.is_dir() && crate::office_thumbnail::is_office_document(entry.path()) {
                let preview =
                    crate::ui::pdf_thumbnail::office_widget(entry.path().to_path_buf(), 64);
                content.append(&crate::ui::thumbnail_cell::ThumbnailCell::new(&preview, 64));
            } else if entry.item.metadata.mime_type.starts_with("image/") && !entry.is_dir() {
                let stack = gtk4::Stack::builder()
                    .width_request(76)
                    .height_request(64)
                    .build();
                let icon = gtk4::Image::from_icon_name(icon_name);
                icon.set_pixel_size(48);
                stack.add_named(&icon, Some("icon"));
                let picture = gtk4::Picture::builder()
                    .content_fit(gtk4::ContentFit::Contain)
                    .build();
                stack.add_named(&picture, Some("thumbnail"));
                stack.set_visible_child_name("icon");
                super::icons::IconGridViewWidget::load_image_thumbnail(
                    &stack,
                    picture,
                    entry.path().to_path_buf(),
                    entry.item.metadata.mime_type.clone(),
                    64,
                );
                content.append(&crate::ui::thumbnail_cell::ThumbnailCell::new(&stack, 64));
            } else {
                let icon = gtk4::Image::from_icon_name(icon_name);
                icon.set_pixel_size(52);
                icon.set_size_request(76, 64);
                content.append(&crate::ui::thumbnail_cell::ThumbnailCell::new(&icon, 64));
            }
            let label = gtk4::Label::builder()
                .label(entry.file_name())
                .ellipsize(gtk4::pango::EllipsizeMode::End)
                .max_width_chars(13)
                .build();
            content.append(&label);
            button.set_child(Some(&content));
            let view = self.clone();
            button.connect_clicked(move |_| view.select(index, true));
            let gesture = gtk4::GestureClick::new();
            let view = self.clone();
            gesture.connect_pressed(move |_, count, _, _| {
                if count == 2 {
                    view.activate(index);
                }
            });
            button.add_controller(gesture);
            self.strip.append(&button);
        }
        if self.state.entries.borrow().is_empty() {
            self.clear_preview();
            self.preview
                .append(&gtk4::Label::new(Some("Folder is empty")));
        } else {
            self.select(0, false);
        }
    }

    fn clear_preview(&self) {
        while let Some(child) = self.preview.first_child() {
            self.preview.remove(&child);
        }
        while let Some(child) = self.info.first_child() {
            self.info.remove(&child);
        }
    }

    fn select(&self, index: usize, notify: bool) {
        let Some(entry) = self.state.entries.borrow().get(index).cloned() else {
            return;
        };
        self.state.selected.set(Some(index));
        let mut child = self.strip.first_child();
        let mut i = 0;
        while let Some(widget) = child {
            if i == index {
                widget.add_css_class("selected");
            } else {
                widget.remove_css_class("selected");
            }
            child = widget.next_sibling();
            i += 1;
        }
        self.clear_preview();
        if entry.item.metadata.mime_type.starts_with("image/") && !entry.is_dir() {
            let picture = gtk4::Picture::for_filename(entry.path());
            picture.set_content_fit(gtk4::ContentFit::Contain);
            picture.set_hexpand(true);
            picture.set_vexpand(true);
            self.preview.append(&picture);
        } else {
            let (name, _) = super::icons::IconGridViewWidget::resolve_icon_info(&entry);
            let icon = gtk4::Image::from_icon_name(name);
            icon.set_pixel_size(128);
            self.preview.append(&icon);
        }
        let title = gtk4::Label::builder()
            .label(entry.file_name())
            .halign(gtk4::Align::Start)
            .wrap(true)
            .css_classes(["title-4"])
            .build();
        self.info.append(&title);
        let details = if entry.is_dir() {
            "Folder".to_string()
        } else {
            format!(
                "{}\n{} bytes",
                entry.item.metadata.mime_type, entry.item.metadata.size_bytes
            )
        };
        let label = gtk4::Label::builder()
            .label(details)
            .halign(gtk4::Align::Start)
            .xalign(0.0)
            .wrap(true)
            .css_classes(["dim-label"])
            .build();
        self.info.append(&label);
        if notify && let Some(coord) = self.state.coordinator.borrow().as_ref() {
            coord.set_selection(Some(entry.path()));
        }
    }

    fn activate(&self, index: usize) {
        let path = self
            .state
            .entries
            .borrow()
            .get(index)
            .map(|entry| entry.path().to_path_buf());
        if let Some(path) = path
            && let Some(callback) = self.state.on_open.borrow().as_ref()
        {
            callback(&path);
        }
    }
}
