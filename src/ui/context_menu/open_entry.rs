//! Extracts an archive entry to a temporary file and opens it.

use adw::prelude::*;
use gtk::gio;

use crate::{
    archive,
    ui::{helpers::show_error, state::SharedState},
};

pub(super) fn open_archive_entry(
    window: &adw::ApplicationWindow,
    overlay: &adw::ToastOverlay,
    state: &SharedState,
    entry: archive::ArchiveEntry,
    always_ask: bool,
) {
    let password = state.borrow().archive_password.clone();
    open_archive_entry_with_password(window, overlay, state, entry, always_ask, password);
}

fn open_archive_entry_with_password(
    window: &adw::ApplicationWindow,
    overlay: &adw::ToastOverlay,
    state: &SharedState,
    entry: archive::ArchiveEntry,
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
