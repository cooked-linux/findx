//! GTK presentation and viewport lifecycle for PDF thumbnails.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use gtk4::prelude::*;
use tokio::sync::oneshot;

use crate::pdf_thumbnail::{self, PdfThumbnailError};

type Reply = oneshot::Receiver<Result<Arc<Vec<u8>>, PdfThumbnailError>>;
type Request = fn(PathBuf, u32) -> Option<Reply>;

#[derive(Default)]
struct State {
    pending: Option<Reply>,
    displayed: Option<Arc<Vec<u8>>>,
    last_check: i64,
    active: bool,
}

/// Whether an entry should be offered a PDF thumbnail, including misleading extensions.
pub fn is_pdf(path: &Path, mime: &str) -> bool {
    mime == "application/pdf"
        || path
            .extension()
            .is_some_and(|ext| ext.eq_ignore_ascii_case("pdf"))
}

/// Fixed-size placeholder and paper preview, rendered only while inside the viewport.
pub fn widget(path: PathBuf, size: i32) -> gtk4::Stack {
    preview_widget(path, size, "findx-pdf-color", pdf_thumbnail::request)
}

pub fn office_widget(path: PathBuf, size: i32) -> gtk4::Stack {
    preview_widget(
        path,
        size,
        "findx-document-color",
        crate::office_thumbnail::request,
    )
}

fn preview_widget(path: PathBuf, size: i32, icon_name: &str, request: Request) -> gtk4::Stack {
    let stack = gtk4::Stack::builder()
        .width_request(size)
        .height_request(size)
        .transition_type(gtk4::StackTransitionType::Crossfade)
        .transition_duration(160)
        .build();
    let icon = gtk4::Image::builder()
        .icon_name(icon_name)
        .pixel_size(size)
        .build();
    let locked = gtk4::Overlay::new();
    locked.set_child(Some(&gtk4::Image::from_icon_name(icon_name)));
    let emblem = gtk4::Image::builder()
        .icon_name("changes-prevent-symbolic")
        .pixel_size((size / 3).max(12))
        .halign(gtk4::Align::End)
        .valign(gtk4::Align::End)
        .build();
    locked.add_overlay(&emblem);
    locked.set_tooltip_text(Some("PDF protegido con contraseña"));
    let picture = gtk4::Picture::builder()
        .can_shrink(true)
        .content_fit(gtk4::ContentFit::Contain)
        .css_classes(["pdf-thumbnail-paper"])
        .build();
    stack.add_named(&icon, Some("icon"));
    stack.add_named(&locked, Some("locked"));
    // Keep the texture's physical pixel size out of the row's size negotiation.
    let paper_area = gtk4::ScrolledWindow::builder()
        .hscrollbar_policy(gtk4::PolicyType::Never)
        .vscrollbar_policy(gtk4::PolicyType::Never)
        .width_request(size)
        .height_request(size)
        .child(&picture)
        .build();
    stack.add_named(&paper_area, Some("picture"));
    stack.set_visible_child_name("icon");

    let state = std::rc::Rc::new(std::cell::RefCell::new(State::default()));
    let unmap_state = state.clone();
    let unmap_picture = picture.clone();
    stack.connect_unmap(move |stack| {
        *unmap_state.borrow_mut() = State::default();
        unmap_picture.set_paintable(None::<&gdk4::Paintable>);
        stack.set_visible_child_name("icon");
    });
    register(&stack, picture, state, path, size, request);

    stack
}

struct Entry {
    stack: glib::WeakRef<gtk4::Stack>,
    picture: glib::WeakRef<gtk4::Picture>,
    state: std::rc::Rc<std::cell::RefCell<State>>,
    path: PathBuf,
    size: i32,
    request: Request,
}

thread_local! {
    static ENTRIES: std::cell::RefCell<Vec<Entry>> = const { std::cell::RefCell::new(Vec::new()) };
    static TIMER_RUNNING: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

fn register(
    stack: &gtk4::Stack,
    picture: gtk4::Picture,
    state: std::rc::Rc<std::cell::RefCell<State>>,
    path: PathBuf,
    size: i32,
    request: Request,
) {
    ENTRIES.with_borrow_mut(|entries| {
        entries.push(Entry {
            stack: stack.downgrade(),
            picture: picture.downgrade(),
            state,
            path,
            size,
            request,
        })
    });
    if TIMER_RUNNING.with(|running| running.replace(true)) {
        return;
    }
    glib::timeout_add_local(std::time::Duration::from_millis(150), || {
        ENTRIES.with_borrow_mut(|entries| {
            entries.retain(|entry| {
                let (Some(stack), Some(picture)) = (entry.stack.upgrade(), entry.picture.upgrade())
                else {
                    return false;
                };
                update(entry, &stack, &picture);
                true
            });
            if entries.is_empty() {
                TIMER_RUNNING.with(|running| running.set(false));
                glib::ControlFlow::Break
            } else {
                glib::ControlFlow::Continue
            }
        })
    });
}

fn update(entry: &Entry, stack: &gtk4::Stack, picture: &gtk4::Picture) {
    let now = glib::monotonic_time();
    let mut state = entry.state.borrow_mut();
    if !in_viewport(stack) {
        if state.active {
            *state = State::default();
            picture.set_paintable(None::<&gdk4::Paintable>);
            stack.set_visible_child_name("icon");
        }
        return;
    }
    state.active = true;
    if let Some(pending) = state.pending.as_mut() {
        match pending.try_recv() {
            Ok(result) => {
                state.pending = None;
                match result {
                    Ok(bytes) => {
                        let same = state
                            .displayed
                            .as_ref()
                            .is_some_and(|old| Arc::ptr_eq(old, &bytes));
                        if !same {
                            let data = glib::Bytes::from_owned(bytes.as_ref().clone());
                            if let Ok(texture) = gdk4::Texture::from_bytes(&data) {
                                picture.set_paintable(Some(&texture));
                                stack.set_visible_child_name("picture");
                                state.displayed = Some(bytes);
                            } else {
                                picture.set_paintable(None::<&gdk4::Paintable>);
                                state.displayed = None;
                                stack.set_visible_child_name("icon");
                            }
                        }
                    }
                    Err(error) => {
                        picture.set_paintable(None::<&gdk4::Paintable>);
                        state.displayed = None;
                        stack.set_visible_child_name(
                            if error == PdfThumbnailError::PasswordProtected {
                                "locked"
                            } else {
                                "icon"
                            },
                        );
                    }
                }
            }
            Err(oneshot::error::TryRecvError::Empty) => {}
            Err(oneshot::error::TryRecvError::Closed) => {
                state.pending = None;
            }
        }
    }
    if state.pending.is_none() && (state.last_check == 0 || now - state.last_check >= 2_000_000) {
        let edge = (entry.size.max(1) as u32).saturating_mul(stack.scale_factor().max(1) as u32);
        state.pending = (entry.request)(entry.path.clone(), edge);
        state.last_check = now;
    }
}

fn in_viewport(widget: &gtk4::Stack) -> bool {
    let mut parent = widget.parent();
    while let Some(current) = parent {
        if current.is::<gtk4::ScrolledWindow>() {
            let Some(bounds) = widget.compute_bounds(&current) else {
                return false;
            };
            if bounds.x() + bounds.width() <= 0.0
                || bounds.y() + bounds.height() <= 0.0
                || bounds.x() >= current.width() as f32
                || bounds.y() >= current.height() as f32
            {
                return false;
            }
        }
        parent = current.parent();
    }
    widget.is_mapped()
}
