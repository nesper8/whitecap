//! Assembles the main Whitecap window from focused UI components.

use std::path::PathBuf;

use adw::prelude::*;
use gtk::glib;

use super::{
    build_archive_controls::build_archive_controls, build_content_stack::build_content_stack,
    build_header::build_header, connect_archive_actions::connect_archive_actions,
    connect_search_and_shortcuts::connect_search_and_shortcuts,
};
use crate::ui::{drag_drop, state::SharedState};

/// Assembles and presents the main application window.
///
/// `initial_archive` is used when the desktop environment opens a file
/// directly with Whitecap; `None` creates the empty welcome state.
pub(crate) fn build_window(app: &adw::Application, initial_archive: Option<PathBuf>) {
    let state: SharedState = Default::default();
    let window = adw::ApplicationWindow::builder()
        .application(app)
        .title("Whitecap")
        .default_width(980)
        .default_height(680)
        .build();

    let overlay = adw::ToastOverlay::new();
    state.borrow_mut().toast_overlay = Some(overlay.clone());
    let content = gtk::Box::new(gtk::Orientation::Vertical, 0);
    let header = build_header();
    content.append(&header.header);

    let controls = build_archive_controls();
    content.append(&controls.toolbar);
    content.append(&gtk::Separator::new(gtk::Orientation::Horizontal));

    let (stack, list, progress) = build_content_stack(&controls.search);
    content.append(&stack);
    overlay.set_child(Some(&content));
    window.set_content(Some(&overlay));

    connect_search_and_shortcuts(&window, &controls.search, &stack, &list);
    connect_archive_actions(
        &window, &overlay, &state, &header, &controls, &stack, &list, &progress,
    );
    window.present();

    if let Some(path) = initial_archive {
        glib::idle_add_local_once({
            let window = window.clone();
            let overlay = overlay.clone();
            let state = state.clone();
            let list = list.clone();
            let stack = stack.clone();
            let title = header.title.clone();
            let archive_label = controls.archive_label.clone();
            let extract_button = header.extract_button.clone();
            let up_button = controls.up_button.clone();
            let progress = progress.clone();
            move || {
                drag_drop::load_dropped_archive(
                    &path,
                    &window,
                    &overlay,
                    &state,
                    &list,
                    &stack,
                    &title,
                    &archive_label,
                    &extract_button,
                    &up_button,
                    &progress,
                );
            }
        });
    }
}
