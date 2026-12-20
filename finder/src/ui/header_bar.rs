//! Unified Finder header bar widget hosting navigation, view switching, and search.

use std::cell::RefCell;
use std::rc::Rc;

use crate::grouping::{DirectoryGroupSettings, GroupDimension};
use crate::sorting::comparator::{SortColumn, SortDirection};
use gtk4::prelude::*;
use libadwaita::prelude::AdwApplicationWindowExt;

use super::view_mode::ViewMode;

/// Unified header bar component conforming to the Finder design system.
#[derive(Debug, Clone)]
pub struct FinderHeaderBar {
    /// Top-level horizontal container for the header bar.
    pub container: gtk4::Box,
    /// History navigate back button.
    pub back_btn: gtk4::Button,
    /// History navigate forward button.
    pub forward_btn: gtk4::Button,
    /// Title container housing directory icon and name.
    pub title_box: gtk4::Box,
    /// Title directory/folder icon.
    pub title_icon: gtk4::Image,
    /// Title directory/folder label.
    pub title_label: gtk4::Label,
    /// Segmented container grouping the 3 view switcher buttons.
    pub view_switcher: gtk4::Box,
    /// Switch to icon grid view button.
    pub icons_btn: gtk4::Button,
    /// Switch to list view button.
    pub list_btn: gtk4::Button,
    /// Switch to column view button.
    pub columns_btn: gtk4::Button,
    /// Switch to gallery view.
    pub gallery_btn: gtk4::Button,
    /// Toggle group-by arrangement button.
    pub group_btn: gtk4::Button,
    /// Share selected files.
    pub share_btn: gtk4::Button,
    /// Edit tags for selected files.
    pub tag_btn: gtk4::Button,
    settings: Rc<RefCell<DirectoryGroupSettings>>,
    /// Toggle quick look file preview button.
    pub quick_look_btn: gtk4::Button,
    /// Open file inspector / get info button.
    pub get_info_btn: gtk4::Button,
    /// View background file transfer queue button.
    pub queue_btn: gtk4::Button,
    /// Menu containing actions that move out of the toolbar at narrow widths.
    pub overflow_btn: gtk4::MenuButton,
    /// Search input field with auto-expansion on focus.
    pub search_entry: gtk4::SearchEntry,
}

impl Default for FinderHeaderBar {
    fn default() -> Self {
        Self::new()
    }
}

impl FinderHeaderBar {
    /// Instantiates and wires a new [`FinderHeaderBar`] widget hierarchy.
    #[must_use]
    pub fn new() -> Self {
        let container = gtk4::Box::builder()
            .orientation(gtk4::Orientation::Horizontal)
            .spacing(12)
            .height_request(60)
            .css_classes(["finder-headerbar"])
            .build();

        let (nav_box, back_btn, forward_btn) = Self::build_nav_controls();
        container.append(&nav_box);

        let (title_box, title_icon, title_label) = Self::build_title_box();
        container.append(&title_box);

        let spacer = gtk4::Box::builder()
            .orientation(gtk4::Orientation::Horizontal)
            .hexpand(true)
            .build();
        container.append(&spacer);

        let (view_switcher, icons_btn, list_btn, columns_btn, gallery_btn) =
            Self::build_view_switcher();
        view_switcher.set_valign(gtk4::Align::Center);
        container.append(&view_switcher);

        let (group_btn, quick_look_btn, get_info_btn, queue_btn) = Self::build_action_buttons();
        let group_icon = gtk4::Box::new(gtk4::Orientation::Horizontal, 4);
        group_icon.append(&gtk4::Image::from_icon_name("findx-view-sort-symbolic"));
        group_icon.append(&gtk4::Image::from_icon_name("pan-down-symbolic"));
        group_btn.set_child(Some(&group_icon));
        let share_btn = gtk4::Button::builder()
            .icon_name("findx-document-share-symbolic")
            .tooltip_text("Share")
            .css_classes(["action-btn"])
            .build();
        let tag_btn = gtk4::Button::builder()
            .icon_name("findx-tag-symbolic")
            .tooltip_text("Tags")
            .css_classes(["action-btn"])
            .build();
        let overflow_btn = Self::build_overflow(
            &[
                (&quick_look_btn, "Quick Look", "findx-eye-symbolic"),
                (
                    &get_info_btn,
                    "Get Info",
                    "findx-document-properties-symbolic",
                ),
            ],
            &queue_btn,
        );
        let actions = gtk4::Box::builder()
            .orientation(gtk4::Orientation::Horizontal)
            .valign(gtk4::Align::Center)
            .css_classes(["toolbar-actions"])
            .build();
        actions.append(&group_btn);
        actions.append(&share_btn);
        actions.append(&tag_btn);
        actions.append(&overflow_btn);
        container.append(&actions);

        let search_entry = Self::build_search_entry();
        container.append(&search_entry);

        let bar = Self {
            container,
            back_btn,
            forward_btn,
            title_box,
            title_icon,
            title_label,
            view_switcher,
            icons_btn,
            list_btn,
            columns_btn,
            gallery_btn,
            group_btn,
            share_btn,
            tag_btn,
            settings: Rc::new(RefCell::new(DirectoryGroupSettings::default())),
            quick_look_btn,
            get_info_btn,
            queue_btn,
            overflow_btn,
            search_entry,
        };

        bar.set_accessible_labels();
        bar
    }

    fn build_overflow(
        actions: &[(&gtk4::Button, &str, &str)],
        queue_btn: &gtk4::Button,
    ) -> gtk4::MenuButton {
        let popover = gtk4::Popover::new();
        let items = gtk4::Box::builder()
            .orientation(gtk4::Orientation::Vertical)
            .spacing(2)
            .css_classes(["toolbar-menu"])
            .build();
        for (target, label, icon) in actions {
            let item = gtk4::Button::builder()
                .css_classes(["toolbar-menu-item"])
                .build();
            let content = gtk4::Box::new(gtk4::Orientation::Horizontal, 10);
            content.append(&gtk4::Image::from_icon_name(icon));
            content.append(&gtk4::Label::new(Some(label)));
            item.set_child(Some(&content));
            let target = target.downgrade();
            let popover_weak = popover.downgrade();
            item.connect_clicked(move |_| {
                if let Some(popover) = popover_weak.upgrade() {
                    popover.popdown();
                }
                if let Some(button) = target.upgrade() {
                    button.emit_clicked();
                }
            });
            items.append(&item);
        }
        queue_btn.set_has_frame(false);
        queue_btn.add_css_class("toolbar-menu-item");
        queue_btn.set_label("File transfers");
        items.append(queue_btn);
        popover.set_child(Some(&items));
        let icon = gtk4::Box::new(gtk4::Orientation::Horizontal, 4);
        icon.append(&gtk4::Image::from_icon_name("findx-toolbar-more-symbolic"));
        icon.append(&gtk4::Image::from_icon_name("pan-down-symbolic"));
        gtk4::MenuButton::builder()
            .child(&icon)
            .tooltip_text("More actions")
            .popover(&popover)
            .css_classes(["toolbar-overflow"])
            .build()
    }

    fn set_accessible_labels(&self) {
        use gtk4::accessible::Property;
        for (button, label) in [
            (&self.back_btn, "Back"),
            (&self.forward_btn, "Forward"),
            (&self.icons_btn, "Icon view"),
            (&self.list_btn, "List view"),
            (&self.columns_btn, "Column view"),
            (&self.gallery_btn, "Gallery view"),
            (&self.group_btn, "Group By"),
            (&self.share_btn, "Share"),
            (&self.tag_btn, "Tags"),
            (&self.quick_look_btn, "Quick Look"),
            (&self.get_info_btn, "Get Info"),
            (&self.queue_btn, "File transfers"),
        ] {
            button.update_property(&[Property::Label(label)]);
        }
        self.overflow_btn
            .update_property(&[Property::Label("More actions")]);
    }

    /// Moves secondary actions into the menu as the window narrows.
    pub fn install_breakpoints(&self, window: &libadwaita::ApplicationWindow) {
        use glib::value::ToValue;
        let condition = libadwaita::BreakpointCondition::new_and(
            libadwaita::BreakpointCondition::new_length(
                libadwaita::BreakpointConditionLengthType::MinWidth,
                701.0,
                libadwaita::LengthUnit::Px,
            ),
            libadwaita::BreakpointCondition::new_length(
                libadwaita::BreakpointConditionLengthType::MaxWidth,
                900.0,
                libadwaita::LengthUnit::Px,
            ),
        );
        let breakpoint = libadwaita::Breakpoint::new(condition);

        breakpoint.add_setter(&self.overflow_btn, "visible", Some(&true.to_value()));
        breakpoint.add_setter(
            &self.title_label,
            "max-width-chars",
            Some(&14_i32.to_value()),
        );
        window.add_breakpoint(breakpoint);

        let condition = libadwaita::BreakpointCondition::new_length(
            libadwaita::BreakpointConditionLengthType::MaxWidth,
            700.0,
            libadwaita::LengthUnit::Px,
        );
        let breakpoint = libadwaita::Breakpoint::new(condition);

        breakpoint.add_setter(&self.overflow_btn, "visible", Some(&true.to_value()));
        breakpoint.add_setter(&self.container, "spacing", Some(&6_i32.to_value()));
        breakpoint.add_setter(
            &self.title_label,
            "max-width-chars",
            Some(&8_i32.to_value()),
        );
        breakpoint.add_setter(&self.search_entry, "width-chars", Some(&8_i32.to_value()));
        window.add_breakpoint(breakpoint);
    }

    fn build_nav_controls() -> (gtk4::Box, gtk4::Button, gtk4::Button) {
        let nav_box = gtk4::Box::builder()
            .orientation(gtk4::Orientation::Horizontal)
            .spacing(0)
            .valign(gtk4::Align::Center)
            .css_classes(["nav-group"])
            .build();

        let back_btn = gtk4::Button::builder()
            .icon_name("findx-go-previous-symbolic")
            .tooltip_text("Back (Alt+Left)")
            .sensitive(false)
            .css_classes(["nav-btn"])
            .build();

        let forward_btn = gtk4::Button::builder()
            .icon_name("findx-go-next-symbolic")
            .tooltip_text("Forward (Alt+Right)")
            .sensitive(false)
            .css_classes(["nav-btn"])
            .build();

        nav_box.append(&back_btn);
        nav_box.append(&forward_btn);
        (nav_box, back_btn, forward_btn)
    }

    fn build_title_box() -> (gtk4::Box, gtk4::Image, gtk4::Label) {
        let title_box = gtk4::Box::builder()
            .orientation(gtk4::Orientation::Horizontal)
            .spacing(8)
            .valign(gtk4::Align::Center)
            .build();

        let title_icon = gtk4::Image::builder()
            .icon_name("findx-folder-symbolic")
            .pixel_size(16)
            .visible(false)
            .build();

        let title_label = gtk4::Label::builder()
            .label("Home")
            .ellipsize(gtk4::pango::EllipsizeMode::End)
            .max_width_chars(24)
            .css_classes(["title-label"])
            .build();

        title_box.append(&title_icon);
        title_box.append(&title_label);
        (title_box, title_icon, title_label)
    }

    fn build_view_switcher() -> (
        gtk4::Box,
        gtk4::Button,
        gtk4::Button,
        gtk4::Button,
        gtk4::Button,
    ) {
        let view_switcher = gtk4::Box::builder()
            .orientation(gtk4::Orientation::Horizontal)
            .spacing(0)
            .css_classes(["segmented-control"])
            .build();

        let icons_btn = gtk4::Button::builder()
            .icon_name("findx-view-grid-symbolic")
            .tooltip_text("Icon View (Ctrl+1)")
            .css_classes(["segmented-btn"])
            .build();

        let list_btn = gtk4::Button::builder()
            .icon_name("findx-view-list-symbolic")
            .tooltip_text("List View (Ctrl+2)")
            .css_classes(["segmented-btn"])
            .build();

        let columns_btn = gtk4::Button::builder()
            .icon_name("findx-view-column-symbolic")
            .tooltip_text("Column View (Ctrl+3)")
            .css_classes(["segmented-btn"])
            .build();

        let gallery_btn = gtk4::Button::builder()
            .icon_name("findx-finder-gallery-symbolic")
            .tooltip_text("Gallery View (Ctrl+4)")
            .css_classes(["segmented-btn"])
            .build();
        view_switcher.append(&icons_btn);
        view_switcher.append(&list_btn);
        view_switcher.append(&columns_btn);
        view_switcher.append(&gallery_btn);
        (view_switcher, icons_btn, list_btn, columns_btn, gallery_btn)
    }

    fn build_action_buttons() -> (gtk4::Button, gtk4::Button, gtk4::Button, gtk4::Button) {
        let group_btn = gtk4::Button::builder()
            .icon_name("findx-view-sort-descending-symbolic")
            .tooltip_text("Group & Sort")
            .css_classes(["action-btn"])
            .build();

        let quick_look_btn = gtk4::Button::builder()
            .icon_name("findx-eye-symbolic")
            .tooltip_text("Quick Look Preview (Space)")
            .css_classes(["action-btn"])
            .build();

        let get_info_btn = gtk4::Button::builder()
            .icon_name("findx-document-properties-symbolic")
            .tooltip_text("Get Info (Ctrl+I)")
            .css_classes(["action-btn"])
            .build();

        let queue_btn = gtk4::Button::builder()
            .icon_name("findx-document-multiple-symbolic")
            .tooltip_text("File Operations Queue")
            .css_classes(["action-btn"])
            .build();

        (group_btn, quick_look_btn, get_info_btn, queue_btn)
    }

    fn build_search_entry() -> gtk4::SearchEntry {
        gtk4::SearchEntry::builder()
            .placeholder_text("Search")
            .css_classes(["finder-search"])
            .halign(gtk4::Align::End)
            .valign(gtk4::Align::Center)
            .build()
    }

    /// Synchronizes the toolbar menus with the current folder.
    pub fn set_group_settings(&self, settings: DirectoryGroupSettings) {
        *self.settings.borrow_mut() = settings;
    }

    /// Connects grouping and sorting menus to the folder view.
    pub fn connect_arrangement_changed<F: Fn(DirectoryGroupSettings) + 'static>(
        &self,
        callback: F,
    ) {
        let callback = Rc::new(callback);
        {
            let button = &self.group_btn;
            let popover = gtk4::Popover::new();
            popover.set_has_arrow(false);
            popover.set_parent(button);
            let settings = Rc::clone(&self.settings);
            let callback = Rc::clone(&callback);
            button.connect_clicked(move |_| {
                let content = gtk4::Box::new(gtk4::Orientation::Vertical, 2);
                content.add_css_class("toolbar-menu");
                let current = settings.borrow().clone();
                let add =
                    |label: &str,
                     checked: bool,
                     change: Box<dyn Fn(&mut DirectoryGroupSettings)>| {
                        let item = gtk4::Button::builder()
                            .css_classes(["toolbar-menu-item"])
                            .build();
                        let row = gtk4::Box::new(gtk4::Orientation::Horizontal, 8);
                        let mark = gtk4::Label::new(Some(if checked { "✓" } else { "  " }));
                        let text = gtk4::Label::new(Some(label));
                        text.set_xalign(0.0);
                        row.append(&mark);
                        row.append(&text);
                        item.set_child(Some(&row));
                        let settings = Rc::clone(&settings);
                        let callback = Rc::clone(&callback);
                        let popover = popover.clone();
                        item.connect_clicked(move |_| {
                            let updated = {
                                let mut state = settings.borrow_mut();
                                change(&mut state);
                                state.clone()
                            };
                            popover.popdown();
                            callback(updated);
                        });
                        content.append(&item);
                    };
                {
                    for dimension in [
                        GroupDimension::None,
                        GroupDimension::Name,
                        GroupDimension::Kind,
                        GroupDimension::DateLastOpened,
                        GroupDimension::DateAdded,
                        GroupDimension::DateModified,
                        GroupDimension::Size,
                        GroupDimension::Tags,
                    ] {
                        add(
                            dimension.label(),
                            current.group_by == dimension,
                            Box::new(move |s| s.group_by = dimension),
                        );
                    }
                }
                {
                    content.append(&gtk4::Separator::new(gtk4::Orientation::Horizontal));
                    let heading = gtk4::Label::new(Some("Sort By"));
                    heading.set_xalign(0.0);
                    content.append(&heading);
                    for column in [
                        SortColumn::Name,
                        SortColumn::Kind,
                        SortColumn::DateLastOpened,
                        SortColumn::DateAdded,
                        SortColumn::DateModified,
                        SortColumn::DateCreated,
                        SortColumn::Size,
                        SortColumn::Tags,
                    ] {
                        add(
                            column.label(),
                            current.sort_by == column,
                            Box::new(move |s| s.sort_by = column),
                        );
                    }
                    content.append(&gtk4::Separator::new(gtk4::Orientation::Horizontal));
                    for (label, direction) in [
                        ("Ascending", SortDirection::Ascending),
                        ("Descending", SortDirection::Descending),
                    ] {
                        add(
                            label,
                            current.sort_direction == direction,
                            Box::new(move |s| s.sort_direction = direction),
                        );
                    }
                }
                let scroller = gtk4::ScrolledWindow::builder()
                    .hscrollbar_policy(gtk4::PolicyType::Never)
                    .vscrollbar_policy(gtk4::PolicyType::Automatic)
                    .max_content_height(440)
                    .propagate_natural_height(true)
                    .child(&content)
                    .build();
                popover.set_child(Some(&scroller));
                popover.popup();
            });
        }
    }

    /// Updates the current title display and optional folder icon.
    pub fn set_title(&self, title: &str, icon_name: Option<&str>) {
        self.title_label.set_text(title);
        if let Some(icon) = icon_name {
            self.title_icon.set_icon_name(Some(icon));
        }
    }

    /// Updates sensitive states for back and forward history buttons.
    pub fn update_history_buttons(&self, can_back: bool, can_forward: bool) {
        self.back_btn.set_sensitive(can_back);
        self.forward_btn.set_sensitive(can_forward);
    }

    /// Synchronizes the active segmented button with the specified [`ViewMode`].
    pub fn set_view_mode(&self, mode: ViewMode) {
        self.icons_btn.remove_css_class("active");
        self.list_btn.remove_css_class("active");
        self.columns_btn.remove_css_class("active");
        self.gallery_btn.remove_css_class("active");

        match mode {
            ViewMode::Icons => self.icons_btn.add_css_class("active"),
            ViewMode::List => self.list_btn.add_css_class("active"),
            ViewMode::Columns => self.columns_btn.add_css_class("active"),
            ViewMode::Gallery => self.gallery_btn.add_css_class("active"),
        }
    }

    /// Connects a handler triggered when the view mode changes via switcher button clicks.
    pub fn connect_view_mode_changed<F: Fn(ViewMode) + 'static>(&self, callback: F) {
        use std::rc::Rc;
        let cb = Rc::new(callback);

        let cb_icons = Rc::clone(&cb);
        self.icons_btn.connect_clicked(move |_| {
            cb_icons(ViewMode::Icons);
        });

        let cb_list = Rc::clone(&cb);
        self.list_btn.connect_clicked(move |_| {
            cb_list(ViewMode::List);
        });

        let cb_columns = Rc::clone(&cb);
        self.columns_btn.connect_clicked(move |_| {
            cb_columns(ViewMode::Columns);
        });
        self.gallery_btn
            .connect_clicked(move |_| cb(ViewMode::Gallery));
    }

    /// Connects a handler invoked on backward navigation request.
    pub fn connect_back<F: Fn() + 'static>(&self, callback: F) {
        self.back_btn.connect_clicked(move |_| {
            callback();
        });
    }

    /// Connects a handler invoked on forward navigation request.
    pub fn connect_forward<F: Fn() + 'static>(&self, callback: F) {
        self.forward_btn.connect_clicked(move |_| {
            callback();
        });
    }

    /// Connects a handler invoked whenever the search text changes.
    pub fn connect_search_changed<F: Fn(&str) + 'static>(&self, callback: F) {
        self.search_entry.connect_search_changed(move |entry| {
            callback(entry.text().as_str());
        });
    }

    /// Connects a handler invoked when the search field is activated (Enter key).
    pub fn connect_search_activate<F: Fn(&str) + 'static>(&self, callback: F) {
        self.search_entry.connect_activate(move |entry| {
            callback(entry.text().as_str());
        });
    }

    /// Connects a handler invoked when the search is stopped (Escape key).
    pub fn connect_stop_search<F: Fn() + 'static>(&self, callback: F) {
        self.search_entry.connect_stop_search(move |_| {
            callback();
        });
    }

    /// Connects a handler invoked when the Quick Look button is clicked.
    pub fn connect_quicklook<F: Fn() + 'static>(&self, callback: F) {
        self.quick_look_btn.connect_clicked(move |_| {
            callback();
        });
    }

    /// Connects a handler invoked when the Get Info button is clicked.
    pub fn connect_get_info<F: Fn() + 'static>(&self, callback: F) {
        self.get_info_btn.connect_clicked(move |_| {
            callback();
        });
    }
}
