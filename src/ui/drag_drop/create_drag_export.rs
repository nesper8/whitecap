//! Creates deferred URI-list data for an outgoing GTK drag.

use std::{error::Error, io, path::PathBuf, time::Duration};

use adw::prelude::*;
use gtk::{gdk, gio, glib};

use crate::archive;
use crate::ui::{
    drag_drop::delayed_content_provider::{self, PendingDragExport},
    state::SharedState,
};

type DragSelection = (PathBuf, Vec<(String, bool)>, Option<String>);

/// Creates drag data without extracting archive contents on the GTK main thread.
///
/// The provider waits for background extraction before returning the URI list.
/// Export files remain available briefly after the drag ends so a file manager
/// can finish copying them after it receives the URI list.
pub(crate) fn create_drag_export(
    state: &SharedState,
    list: &gtk::ListBox,
    dragged_index: usize,
) -> Result<gdk::ContentProvider, Box<dyn Error>> {
    let (archive_path, selected, password) = drag_selection(state, list, dragged_index)?;
    let overlay = state.borrow().toast_overlay.clone();
    let export_directory = tempfile::Builder::new()
        .prefix("whitecap-drag-")
        .tempdir()?;
    let uri_list = selected
        .iter()
        .map(|(path, _)| gio::File::for_path(export_directory.path().join(path)).uri())
        .map(|uri| uri.to_string())
        .collect::<Vec<_>>()
        .join("\r\n")
        + "\r\n";
    let export = PendingDragExport::new(export_directory, uri_list.into_bytes());
    PendingDragExport::start(&export, archive_path, selected, password);

    let keep_alive = export.clone();
    glib::timeout_add_local_once(Duration::from_secs(10 * 60), move || drop(keep_alive));

    Ok(delayed_content_provider::content_provider(export, overlay))
}

fn drag_selection(
    state: &SharedState,
    list: &gtk::ListBox,
    dragged_index: usize,
) -> Result<DragSelection, Box<dyn Error>> {
    let state = state.borrow();
    let archive_path = state
        .archive_path
        .clone()
        .ok_or_else(|| io::Error::other("No archive is open"))?;
    let selected_rows = list.selected_rows();
    let selected_indices = if selected_rows.iter().any(|row| {
        row.widget_name()
            .strip_prefix("archive-entry-")
            .and_then(|index| index.parse::<usize>().ok())
            == Some(dragged_index)
    }) {
        selected_rows
            .iter()
            .filter_map(|row| {
                row.widget_name()
                    .strip_prefix("archive-entry-")?
                    .parse::<usize>()
                    .ok()
            })
            .collect::<Vec<_>>()
    } else {
        vec![dragged_index]
    };
    let selected = selected_indices
        .into_iter()
        .filter_map(|index| state.visible_entries.get(index))
        .map(|entry| (entry.path.clone(), entry.is_dir))
        .collect::<Vec<_>>();
    if selected.is_empty() {
        return Err(io::Error::other("No archive entries are selected for dragging").into());
    }
    let password = state.archive_password.clone();
    let password_required = password.is_none()
        && selected.iter().any(|(path, is_dir)| {
            state.entries.iter().any(|entry| {
                entry.encrypted
                    && (entry.path == *path
                        || (*is_dir && entry.path.starts_with(&format!("{path}/"))))
            })
        });
    if password_required {
        return Err(archive::PasswordError::Required.into());
    }
    Ok((archive_path, selected, password))
}
