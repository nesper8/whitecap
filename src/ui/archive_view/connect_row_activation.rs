//! Connects directory-row activation to navigation.

use adw::prelude::*;

use crate::archive::ArchiveEntry;
use crate::ui::state::SharedState;

use super::archive_name;

/// Opens directory rows when the user activates them.
pub(crate) fn connect_row_activation(
    list: &gtk::ListBox,
    state: &SharedState,
    archive_list: &gtk::ListBox,
    location_label: &gtk::Label,
    up_button: &gtk::Button,
) {
    let state = state.clone();
    let archive_list = archive_list.clone();
    let location_label = location_label.clone();
    let up_button = up_button.clone();
    list.connect_row_activated(move |_, row| {
        let Some(index) = row
            .widget_name()
            .strip_prefix("archive-entry-")
            .and_then(|index| index.parse::<usize>().ok())
        else {
            return;
        };
        let Some(entry) = state.borrow().visible_entries.get(index).cloned() else {
            return;
        };
        open_directory(&entry, &state, &archive_list, &location_label, &up_button);
    });
}

/// Navigates to an archive directory and redraws the visible contents.
pub(crate) fn open_directory(
    entry: &ArchiveEntry,
    state: &SharedState,
    list: &gtk::ListBox,
    location_label: &gtk::Label,
    up_button: &gtk::Button,
) {
    if !entry.is_dir {
        return;
    }
    let archive_name = {
        let mut state_ref = state.borrow_mut();
        state_ref.current_directory = entry.path.clone();
        state_ref
            .archive_path
            .as_deref()
            .map(archive_name::location_name)
            .unwrap_or_else(|| "Archive".to_owned())
    };
    super::render_directory::render_directory(
        state,
        list,
        location_label,
        up_button,
        &archive_name,
    );
}
