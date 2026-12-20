//! Constructs list rows for archive files and directories.

use std::path::Path;

use adw::prelude::*;

use crate::archive::ArchiveEntry;

use super::{
    drag_drop,
    helpers::{format_modified, format_size, show_error},
    state::SharedState,
};

const ICON_COLUMN_WIDTH: i32 = 32;
const SIZE_COLUMN_WIDTH: i32 = 120;
const MODIFIED_COLUMN_WIDTH: i32 = 180;
const ROW_MARGIN: i32 = 12;

/// Builds the column labels used above the archive contents list.
pub(super) fn archive_column_header() -> gtk::Box {
    let line = gtk::Box::new(gtk::Orientation::Horizontal, 12);
    line.set_margin_start(ROW_MARGIN);
    line.set_margin_end(ROW_MARGIN);
    line.set_margin_top(6);
    line.set_margin_bottom(6);

    let icon_spacer = gtk::Box::new(gtk::Orientation::Horizontal, 0);
    icon_spacer.set_width_request(ICON_COLUMN_WIDTH);
    line.append(&icon_spacer);

    let name = gtk::Label::new(Some("Name"));
    name.set_xalign(0.0);
    name.set_hexpand(true);
    name.add_css_class("dim-label");
    line.append(&name);

    let size = gtk::Label::new(Some("Size"));
    size.set_xalign(1.0);
    size.set_width_request(SIZE_COLUMN_WIDTH);
    size.add_css_class("dim-label");
    line.append(&size);

    let modified = gtk::Label::new(Some("Modified"));
    modified.set_xalign(1.0);
    modified.set_width_request(MODIFIED_COLUMN_WIDTH);
    modified.add_css_class("dim-label");
    line.append(&modified);

    line
}

/// Builds a selectable row for one visible archive entry.
pub(super) fn archive_entry_row(
    index: usize,
    entry: &ArchiveEntry,
    state: &SharedState,
    list: &gtk::ListBox,
) -> gtk::ListBoxRow {
    let row = gtk::ListBoxRow::new();
    row.set_widget_name(&format!("archive-entry-{index}"));
    row.set_activatable(entry.is_dir);
    let line = gtk::Box::new(gtk::Orientation::Horizontal, 12);
    line.set_margin_start(ROW_MARGIN);
    line.set_margin_end(ROW_MARGIN);
    line.set_height_request(48);

    let icon = gtk::Image::from_icon_name(if entry.is_dir {
        "folder-symbolic"
    } else {
        "text-x-generic-symbolic"
    });
    icon.set_pixel_size(24);
    icon.set_width_request(ICON_COLUMN_WIDTH);
    let name = gtk::Label::new(Some(
        Path::new(&entry.path)
            .file_name()
            .and_then(|name| name.to_str())
            .unwrap_or(&entry.path),
    ));
    name.set_xalign(0.0);
    name.set_ellipsize(gtk::pango::EllipsizeMode::Middle);
    name.set_hexpand(true);
    let size_text = if entry.is_dir {
        String::new()
    } else {
        format_size(entry.size)
    };
    let size = gtk::Label::new(Some(&size_text));
    size.set_xalign(1.0);
    size.set_width_request(SIZE_COLUMN_WIDTH);
    size.add_css_class("dim-label");
    let modified = gtk::Label::new(Some(&format_modified(entry.modified)));
    modified.set_xalign(1.0);
    modified.set_width_request(MODIFIED_COLUMN_WIDTH);
    modified.add_css_class("dim-label");
    line.append(&icon);
    line.append(&name);
    line.append(&size);
    line.append(&modified);
    row.set_child(Some(&line));

    let drag_source = gtk::DragSource::new();
    drag_source.set_actions(gtk::gdk::DragAction::COPY);
    drag_source.connect_prepare({
        let state = state.clone();
        let list = list.clone();
        move |_, _, _| {
            let export = match drag_drop::create_drag_export(&state, &list, index) {
                Ok(export) => export,
                Err(error) => {
                    if let Some(overlay) = &state.borrow().toast_overlay {
                        if error.downcast_ref::<crate::archive::PasswordError>().is_some() {
                            super::helpers::show_warning(
                                overlay,
                                "Use Extract to enter the archive password before dragging these entries.",
                            );
                        } else {
                            show_error(overlay, error);
                        }
                    }
                    return None;
                }
            };
            Some(export)
        }
    });
    row.add_controller(drag_source);
    row
}
