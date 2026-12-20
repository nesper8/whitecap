//! Creates actions exposed by the archive-entry context menu.

use adw::prelude::*;
use gtk::gio;

use crate::{
    archive,
    ui::{actions, helpers::show_warning, state::SharedState},
};

use super::open_entry;

#[allow(clippy::too_many_arguments)]
pub(super) fn add_menu_actions(
    group: &gio::SimpleActionGroup,
    window: &adw::ApplicationWindow,
    overlay: &adw::ToastOverlay,
    state: &SharedState,
    list: &gtk::ListBox,
    entry: &archive::ArchiveEntry,
    archive_label: &gtk::Label,
    up_button: &gtk::Button,
    is_directory: bool,
) {
    let open = gio::SimpleAction::new("open", None);
    open.connect_activate({
        let window = window.clone();
        let overlay = overlay.clone();
        let list = list.clone();
        let state = state.clone();
        let entry = entry.clone();
        let archive_label = archive_label.clone();
        let up_button = up_button.clone();
        move |_, _| {
            if is_directory {
                crate::ui::archive_view::open_directory(
                    &entry,
                    &state,
                    &list,
                    &archive_label,
                    &up_button,
                );
            } else {
                open_entry::open_archive_entry(&window, &overlay, &state, entry.clone(), false);
            }
        }
    });
    group.add_action(&open);

    if !is_directory {
        let open_with = gio::SimpleAction::new("open-with", None);
        open_with.connect_activate({
            let window = window.clone();
            let overlay = overlay.clone();
            let state = state.clone();
            let entry = entry.clone();
            move |_, _| {
                open_entry::open_archive_entry(&window, &overlay, &state, entry.clone(), true)
            }
        });
        group.add_action(&open_with);
    }

    let extract = gio::SimpleAction::new("extract", None);
    extract.connect_activate({
        let window = window.clone();
        let overlay = overlay.clone();
        let state = state.clone();
        let list = list.clone();
        move |_, _| actions::request_extract(&window, &overlay, &state, &list)
    });
    group.add_action(&extract);

    for (name, message) in [
        ("cut", "Cutting archive entries is not supported yet."),
        ("copy", "Copying archive entries is not supported yet."),
        ("rename", "Renaming archive entries is not supported yet."),
    ] {
        let action = gio::SimpleAction::new(name, None);
        let overlay = overlay.clone();
        action.connect_activate(move |_, _| show_warning(&overlay, message));
        group.add_action(&action);
    }

    let paste = gio::SimpleAction::new("paste", None);
    paste.set_enabled(false);
    group.add_action(&paste);

    let delete = gio::SimpleAction::new("delete", None);
    delete.connect_activate({
        let window = window.clone();
        let overlay = overlay.clone();
        let state = state.clone();
        let list = list.clone();
        let archive_label = archive_label.clone();
        let up_button = up_button.clone();
        move |_, _| {
            actions::request_delete(&window, &overlay, &state, &list, &archive_label, &up_button)
        }
    });
    group.add_action(&delete);
}
