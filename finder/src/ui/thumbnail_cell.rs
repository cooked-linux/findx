//! Fixed-size allocation for grid thumbnails, independent of their intrinsic dimensions.

use gtk4::prelude::*;
use gtk4::subclass::prelude::*;

mod imp {
    use super::*;
    use std::cell::{Cell, RefCell};

    #[derive(Default)]
    pub struct ThumbnailCell {
        pub size: Cell<i32>,
        pub child: RefCell<Option<gtk4::Widget>>,
    }

    #[glib::object_subclass]
    impl ObjectSubclass for ThumbnailCell {
        const NAME: &'static str = "FindxThumbnailCell";
        type Type = super::ThumbnailCell;
        type ParentType = gtk4::Widget;
    }

    impl ObjectImpl for ThumbnailCell {
        fn dispose(&self) {
            if let Some(child) = self.child.borrow_mut().take() {
                child.unparent();
            }
        }
    }

    impl WidgetImpl for ThumbnailCell {
        fn measure(&self, _orientation: gtk4::Orientation, _for_size: i32) -> (i32, i32, i32, i32) {
            let size = self.size.get();
            (size, size, -1, -1)
        }

        fn size_allocate(&self, width: i32, height: i32, baseline: i32) {
            if let Some(child) = self.child.borrow().as_ref() {
                child.allocate(width, height, baseline, None);
            }
        }

        fn snapshot(&self, snapshot: &gtk4::Snapshot) {
            if let Some(child) = self.child.borrow().as_ref() {
                self.obj().snapshot_child(child, snapshot);
            }
        }
    }
}

glib::wrapper! {
    pub struct ThumbnailCell(ObjectSubclass<imp::ThumbnailCell>)
        @extends gtk4::Widget,
        @implements gtk4::Accessible, gtk4::Buildable, gtk4::ConstraintTarget;
}

impl ThumbnailCell {
    /// Allocates a square of the requested logical size for the child.
    pub fn new(child: &impl IsA<gtk4::Widget>, size: i32) -> Self {
        let cell: Self = glib::Object::new();
        let imp = cell.imp();
        imp.size.set(size.max(1));
        child.set_parent(&cell);
        *imp.child.borrow_mut() = Some(child.clone().upcast());
        cell.set_halign(gtk4::Align::Center);
        cell.set_valign(gtk4::Align::Center);
        cell
    }
}
