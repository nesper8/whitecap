//! A GTK 4 and libadwaita archiver for GNOME
//!
//! The application is split into two major subsystems:
//!
//! - [`archive`] provides libarchive-backed listing, extraction, and the
//!   supported archive mutations.
//! - [`ui`] owns the application lifecycle and the GTK presentation layer.

mod archive;
mod ui;

/// Starts the GTK application and dispatches desktop file-open events.
fn main() -> gtk::glib::ExitCode {
    ui::run()
}
