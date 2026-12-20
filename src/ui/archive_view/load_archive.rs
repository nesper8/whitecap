//! Loads archive entries and handles password retries.

use std::{
    path::PathBuf,
    sync::{
        Arc,
        atomic::{AtomicU64, Ordering},
        mpsc::{self, TryRecvError},
    },
    thread,
    time::Duration,
};

use adw::prelude::*;
use gtk::glib;

use crate::archive;
use crate::ui::{helpers::show_error, password_dialog::request_password, state::SharedState};

enum LoadResult {
    Loaded(Vec<archive::ArchiveEntry>),
    Password(archive::PasswordError),
    Error(String),
}

#[allow(clippy::too_many_arguments)]
/// Loads archive entries and retries through the password dialog when needed.
pub(crate) fn load_archive(
    path: PathBuf,
    password: Option<String>,
    window: adw::ApplicationWindow,
    overlay: adw::ToastOverlay,
    state: SharedState,
    list: gtk::ListBox,
    stack: gtk::Stack,
    title: gtk::Label,
    archive_label: gtk::Label,
    extract_button: gtk::Button,
    up_button: gtk::Button,
    progress: gtk::ProgressBar,
) {
    let load_generation = begin_loading(
        &path,
        &state,
        &list,
        &stack,
        &title,
        &archive_label,
        &extract_button,
        &up_button,
        &progress,
    );
    let (sender, receiver) = mpsc::channel();
    let current_bytes = Arc::new(AtomicU64::new(0));
    let total_bytes = Arc::new(AtomicU64::new(0));
    let worker_current_bytes = current_bytes.clone();
    let worker_total_bytes = total_bytes.clone();
    let worker_password = password.clone();
    let worker_path = path.clone();

    thread::spawn(move || {
        let result = archive::load_with_password_progress(
            &worker_path,
            worker_password.as_deref(),
            |current, total| {
                worker_current_bytes.store(current, Ordering::Relaxed);
                worker_total_bytes.store(total, Ordering::Relaxed);
            },
        );
        let result = match result {
            Ok(entries) => LoadResult::Loaded(entries),
            Err(error) => match error.downcast_ref::<archive::PasswordError>() {
                Some(password_error) => LoadResult::Password(*password_error),
                None => LoadResult::Error(error.to_string()),
            },
        };
        let _ = sender.send(result);
    });

    glib::timeout_add_local(Duration::from_millis(50), move || {
        if state.borrow().load_generation != load_generation {
            return glib::ControlFlow::Break;
        }
        update_progress(
            &progress,
            current_bytes.load(Ordering::Relaxed),
            total_bytes.load(Ordering::Relaxed),
        );

        match receiver.try_recv() {
            Ok(LoadResult::Loaded(entries)) => {
                progress.set_fraction(1.0);
                progress.set_text(Some("100%"));
                super::show_archive::show_archive(
                    &path,
                    entries,
                    password.clone(),
                    &state,
                    &list,
                    &stack,
                    &title,
                    &archive_label,
                    &extract_button,
                    &up_button,
                );
                glib::ControlFlow::Break
            }
            Ok(LoadResult::Password(password_error)) => {
                let prompt = if password_error == archive::PasswordError::Invalid {
                    "The password was incorrect. Try again."
                } else {
                    "Enter the password to open this encrypted archive."
                };
                let retry_window = window.clone();
                let retry_overlay = overlay.clone();
                let retry_state = state.clone();
                let retry_list = list.clone();
                let retry_stack = stack.clone();
                let retry_title = title.clone();
                let retry_archive_label = archive_label.clone();
                let retry_extract_button = extract_button.clone();
                let retry_up_button = up_button.clone();
                let retry_progress = progress.clone();
                let retry_path = path.clone();
                request_password(&window, prompt, move |password| {
                    if retry_state.borrow().load_generation != load_generation {
                        return;
                    }
                    match password {
                        Some(password) => load_archive(
                            retry_path,
                            Some(password),
                            retry_window,
                            retry_overlay,
                            retry_state,
                            retry_list,
                            retry_stack,
                            retry_title,
                            retry_archive_label,
                            retry_extract_button,
                            retry_up_button,
                            retry_progress,
                        ),
                        None => restore_previous_view(
                            &retry_state,
                            &retry_list,
                            &retry_stack,
                            &retry_title,
                            &retry_archive_label,
                            &retry_extract_button,
                            &retry_up_button,
                        ),
                    }
                });
                glib::ControlFlow::Break
            }
            Ok(LoadResult::Error(error)) => {
                restore_previous_view(
                    &state,
                    &list,
                    &stack,
                    &title,
                    &archive_label,
                    &extract_button,
                    &up_button,
                );
                show_error(&overlay, error);
                glib::ControlFlow::Break
            }
            Err(TryRecvError::Empty) => glib::ControlFlow::Continue,
            Err(TryRecvError::Disconnected) => {
                restore_previous_view(
                    &state,
                    &list,
                    &stack,
                    &title,
                    &archive_label,
                    &extract_button,
                    &up_button,
                );
                show_error(&overlay, "Archive loading stopped unexpectedly");
                glib::ControlFlow::Break
            }
        }
    });
}

#[allow(clippy::too_many_arguments)]
fn begin_loading(
    path: &std::path::Path,
    state: &SharedState,
    list: &gtk::ListBox,
    stack: &gtk::Stack,
    title: &gtk::Label,
    archive_label: &gtk::Label,
    extract_button: &gtk::Button,
    up_button: &gtk::Button,
    progress: &gtk::ProgressBar,
) -> u64 {
    let load_generation = {
        let mut state = state.borrow_mut();
        state.load_generation = state.load_generation.wrapping_add(1);
        state.load_generation
    };
    let file_name = super::archive_name::file_name(path);
    title.set_text("Loading archive…");
    archive_label.set_text(&format!("Loading {file_name}…"));
    extract_button.set_sensitive(false);
    up_button.set_sensitive(false);
    list.unselect_all();
    progress.set_fraction(0.0);
    progress.set_text(Some("Loading…"));
    stack.set_visible_child_name("loading");
    load_generation
}

fn update_progress(progress: &gtk::ProgressBar, current: u64, total: u64) {
    if total == 0 {
        progress.set_text(Some("Loading…"));
        return;
    }
    let fraction = (current as f64 / total as f64).clamp(0.0, 1.0);
    progress.set_fraction(fraction);
    progress.set_text(Some(&format!("{:.0}%", fraction * 100.0)));
}

#[allow(clippy::too_many_arguments)]
fn restore_previous_view(
    state: &SharedState,
    list: &gtk::ListBox,
    stack: &gtk::Stack,
    title: &gtk::Label,
    archive_label: &gtk::Label,
    extract_button: &gtk::Button,
    up_button: &gtk::Button,
) {
    let archive_path = state.borrow().archive_path.clone();
    let Some(archive_path) = archive_path else {
        title.set_text("Whitecap");
        archive_label.set_text("Drop an archive here, or open one.");
        extract_button.set_sensitive(false);
        up_button.set_sensitive(false);
        stack.set_visible_child_name("welcome");
        return;
    };

    let file_name = super::archive_name::file_name(&archive_path);
    let location_name = super::archive_name::location_name(&archive_path);
    title.set_text(&file_name);
    extract_button.set_sensitive(true);
    stack.set_visible_child_name("contents");
    super::render_directory::render_directory(
        state,
        list,
        archive_label,
        up_button,
        &location_name,
    );
}
