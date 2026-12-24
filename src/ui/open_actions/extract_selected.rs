//! Performs extraction off the GTK thread and routes password failures back to the dialog.

use std::{
    path::PathBuf,
    sync::mpsc::{self, TryRecvError},
    thread,
    time::Duration,
};

use gtk::glib;

use crate::archive;
use crate::ui::{
    helpers::{show_error, show_warning},
    state::SharedState,
};

enum ExtractResult {
    Complete(usize),
    Password(archive::PasswordError),
    Error(String),
}

/// Extracts the current selection or asks for a missing archive password.
#[allow(clippy::too_many_arguments)]
pub(crate) fn extract_selected(
    window: adw::ApplicationWindow,
    overlay: adw::ToastOverlay,
    state: SharedState,
    archive_path: PathBuf,
    destination: PathBuf,
    selected: Vec<(String, bool)>,
    encrypted_selection: bool,
    password: Option<String>,
) {
    if encrypted_selection && password.is_none() {
        super::request_extract_password::request_extract_password(
            window,
            overlay,
            state,
            archive_path,
            destination,
            selected,
            encrypted_selection,
            "Enter the password to extract the selected encrypted entries.",
        );
        return;
    }

    if state.borrow().extraction_active {
        show_warning(&overlay, "An extraction is already in progress.");
        return;
    }
    state.borrow_mut().extraction_active = true;

    let (sender, receiver) = mpsc::channel();
    let worker_archive_path = archive_path.clone();
    let worker_destination = destination.clone();
    let worker_selected = selected.clone();
    let worker_password = password.clone();
    thread::spawn(move || {
        let result = match archive::extract_with_password(
            &worker_archive_path,
            &worker_destination,
            &worker_selected,
            worker_password.as_deref(),
        ) {
            Ok(count) => ExtractResult::Complete(count),
            Err(error) => match error.downcast_ref::<archive::PasswordError>() {
                Some(password_error) => ExtractResult::Password(*password_error),
                None => ExtractResult::Error(error.to_string()),
            },
        };
        let _ = sender.send(result);
    });

    glib::timeout_add_local(Duration::from_millis(50), move || {
        match receiver.try_recv() {
            Ok(ExtractResult::Complete(count)) => {
                let mut state = state.borrow_mut();
                state.extraction_active = false;
                if state.archive_path.as_deref() == Some(archive_path.as_path()) {
                    state.archive_password = password.clone();
                }
                drop(state);
                overlay.add_toast(adw::Toast::new(&format!(
                    "Extracted {count} {}",
                    if count == 1 { "item" } else { "items" }
                )));
                glib::ControlFlow::Break
            }
            Ok(ExtractResult::Password(password_error)) => {
                state.borrow_mut().extraction_active = false;
                if state.borrow().archive_path.as_deref() != Some(archive_path.as_path()) {
                    show_warning(
                        &overlay,
                        "The archive changed before extraction could finish. No files were extracted.",
                    );
                    return glib::ControlFlow::Break;
                }
                let message = match password_error {
                    archive::PasswordError::Required => {
                        "Enter the password to extract the selected encrypted entries."
                    }
                    archive::PasswordError::Invalid => "The password was incorrect. Try again.",
                };
                super::request_extract_password::request_extract_password(
                    window.clone(),
                    overlay.clone(),
                    state.clone(),
                    archive_path.clone(),
                    destination.clone(),
                    selected.clone(),
                    encrypted_selection,
                    message,
                );
                glib::ControlFlow::Break
            }
            Ok(ExtractResult::Error(error)) => {
                state.borrow_mut().extraction_active = false;
                show_error(&overlay, error);
                glib::ControlFlow::Break
            }
            Err(TryRecvError::Empty) => glib::ControlFlow::Continue,
            Err(TryRecvError::Disconnected) => {
                state.borrow_mut().extraction_active = false;
                show_error(&overlay, "Extraction stopped unexpectedly");
                glib::ControlFlow::Break
            }
        }
    });
}
