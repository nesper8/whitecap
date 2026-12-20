//! Context menus for archive entries.

use adw::prelude::*;
use glib::variant::ToVariant;
use gtk::{gdk, gio, glib};

use crate::{
    archive,
    ui::{
        actions,
        helpers::{show_error, show_warning},
        state::SharedState,
    },
};

/// Connects the archive contents list to per-entry right-click menus.
///
/// The menu follows the selection already present in the list, so an action
/// such as Extract or Delete can still operate on a multi-selection when the
/// user right-clicks one of its selected rows.
pub(super) fn connect_context_menu(
    window: &adw::ApplicationWindow,
    overlay: &adw::ToastOverlay,
    state: &SharedState,
    list: &gtk::ListBox,
    archive_label: &gtk::Label,
    up_button: &gtk::Button,
) {
    let gesture = gtk::GestureClick::new();
    gesture.set_button(3);
    gesture.connect_pressed({
        let window = window.clone();
        let overlay = overlay.clone();
        let state = state.clone();
        let list = list.clone();
        let archive_label = archive_label.clone();
        let up_button = up_button.clone();
        move |_, _, x, y| {
            let Some(row) = list.row_at_y(y as i32) else {
                return;
            };
            if !row.is_selected() {
                list.unselect_all();
                list.select_row(Some(&row));
            }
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

            let menu = entry_menu(entry.is_dir);
            let popover = gtk::PopoverMenu::from_model(Some(&menu));
            popover.set_has_arrow(false);
            popover.set_parent(&list);
            popover.set_pointing_to(Some(&gdk::Rectangle::new(x as i32, y as i32, 1, 1)));

            let action_group = gio::SimpleActionGroup::new();
            add_menu_actions(
                &action_group,
                &window,
                &overlay,
                &state,
                &list,
                &entry,
                &archive_label,
                &up_button,
                entry.is_dir,
            );
            popover.insert_action_group("row", Some(&action_group));
            popover.popup();
        }
    });
    list.add_controller(gesture);
}

fn entry_menu(is_directory: bool) -> gio::Menu {
    let menu = gio::Menu::new();

    let open = gio::Menu::new();
    append_item(&open, "Open", "row.open", None);
    if !is_directory {
        append_item(&open, "Open With…", "row.open-with", None);
    }
    menu.append_section(None, &open);

    let archive = gio::Menu::new();
    append_item(&archive, "Extract…", "row.extract", Some("<Primary>e"));
    menu.append_section(None, &archive);

    let edit = gio::Menu::new();
    append_item(&edit, "Cut", "row.cut", Some("<Primary>x"));
    append_item(&edit, "Copy", "row.copy", Some("<Primary>c"));
    append_item(&edit, "Paste", "row.paste", Some("<Primary>v"));
    menu.append_section(None, &edit);

    let mutation = gio::Menu::new();
    append_item(&mutation, "Rename…", "row.rename", Some("F2"));
    append_item(&mutation, "Delete", "row.delete", None);
    menu.append_section(None, &mutation);

    menu
}

fn append_item(menu: &gio::Menu, label: &str, action: &str, accelerator: Option<&str>) {
    let item = gio::MenuItem::new(Some(label), Some(action));
    if let Some(accelerator) = accelerator {
        item.set_attribute_value("accel", Some(&accelerator.to_variant()));
    }
    menu.append_item(&item);
}

#[allow(clippy::too_many_arguments)]
fn add_menu_actions(
    group: &gio::SimpleActionGroup,
    window: &adw::ApplicationWindow,
    overlay: &adw::ToastOverlay,
    state: &SharedState,
    list: &gtk::ListBox,
    entry: &crate::archive::ArchiveEntry,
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
                open_archive_entry(&window, &overlay, &state, entry.clone(), false);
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
            move |_, _| open_archive_entry(&window, &overlay, &state, entry.clone(), true)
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

/// Extracts one file to a temporary directory and opens it with a desktop app.
fn open_archive_entry(
    window: &adw::ApplicationWindow,
    overlay: &adw::ToastOverlay,
    state: &SharedState,
    entry: crate::archive::ArchiveEntry,
    always_ask: bool,
) {
    let password = state.borrow().archive_password.clone();
    open_archive_entry_with_password(window, overlay, state, entry, always_ask, password);
}

fn open_archive_entry_with_password(
    window: &adw::ApplicationWindow,
    overlay: &adw::ToastOverlay,
    state: &SharedState,
    entry: crate::archive::ArchiveEntry,
    always_ask: bool,
    password: Option<String>,
) {
    let Some(archive_path) = state.borrow().archive_path.clone() else {
        return;
    };
    let temporary = match tempfile::tempdir() {
        Ok(temporary) => temporary,
        Err(error) => {
            show_error(overlay, error);
            return;
        }
    };
    let selected = [(entry.path.clone(), false)];
    match archive::extract_with_password(
        &archive_path,
        temporary.path(),
        &selected,
        password.as_deref(),
    ) {
        Ok(1) => {
            let output = entry.path.split('/').fold(
                temporary.path().to_path_buf(),
                |mut path, component| {
                    path.push(component);
                    path
                },
            );
            if !output.is_file() {
                show_error(overlay, "The archive entry could not be opened as a file.");
                return;
            }
            let file = gio::File::for_path(&output);
            {
                let mut state = state.borrow_mut();
                state.archive_password = password;
                state.open_temp_dirs.push(temporary);
            }
            if always_ask {
                show_app_chooser(window, overlay, file);
            } else {
                let launcher = gtk::FileLauncher::new(Some(&file));
                let overlay = overlay.clone();
                launcher.launch(Some(window), None::<&gio::Cancellable>, move |result| {
                    if let Err(error) = result {
                        show_error(&overlay, error);
                    }
                });
            }
        }
        Ok(_) => show_error(overlay, "The archive entry could not be opened."),
        Err(error) => match error.downcast_ref::<archive::PasswordError>() {
            Some(password_error) => {
                let message = match password_error {
                    archive::PasswordError::Required => {
                        "Enter the password to open this encrypted file."
                    }
                    archive::PasswordError::Invalid => "The password was incorrect. Try again.",
                };
                let window = window.clone();
                let overlay = overlay.clone();
                let state = state.clone();
                let dialog_window = window.clone();
                crate::ui::password_dialog::request_password(
                    &dialog_window,
                    message,
                    move |password| {
                        if let Some(password) = password {
                            open_archive_entry_with_password(
                                &window,
                                &overlay,
                                &state,
                                entry,
                                always_ask,
                                Some(password),
                            );
                        }
                    },
                );
            }
            None => show_error(overlay, error),
        },
    }
}

#[allow(deprecated)]
fn show_app_chooser(window: &adw::ApplicationWindow, overlay: &adw::ToastOverlay, file: gio::File) {
    let chooser = gtk::AppChooserDialog::new(Some(window), gtk::DialogFlags::MODAL, &file);
    chooser.set_heading("Choose an application");
    let overlay = overlay.clone();
    let file_for_launch = file.clone();
    chooser.connect_response(move |dialog, response| {
        if matches!(response, gtk::ResponseType::Ok | gtk::ResponseType::Accept)
            && let Some(app) = dialog.app_info()
            && let Err(error) = app.launch(
                std::slice::from_ref(&file_for_launch),
                None::<&gio::AppLaunchContext>,
            )
        {
            show_error(&overlay, error);
        }
        dialog.close();
    });
    chooser.present();
}
