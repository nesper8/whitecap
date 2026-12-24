//! State fields owned by the active application window.

use std::path::PathBuf;

use crate::archive::ArchiveEntry;

/// Mutable state shared by the window's archive callbacks.
#[derive(Default)]
pub(in crate::ui) struct AppState {
    /// Path of the currently open archive, if any.
    pub(in crate::ui) archive_path: Option<PathBuf>,
    /// Password most recently accepted for the current archive.
    pub(in crate::ui) archive_password: Option<String>,
    /// All entries loaded from the current archive.
    pub(in crate::ui) entries: Vec<ArchiveEntry>,
    /// Entries currently visible in the selected directory.
    pub(in crate::ui) visible_entries: Vec<ArchiveEntry>,
    /// Normalized path of the directory currently displayed.
    pub(in crate::ui) current_directory: String,
    /// Monotonically changing identifier for the latest archive load request.
    pub(in crate::ui) load_generation: u64,
    /// Whether an extraction operation is currently running for this window.
    pub(in crate::ui) extraction_active: bool,
    /// Overlay used for recoverable operation messages.
    pub(in crate::ui) toast_overlay: Option<adw::ToastOverlay>,
    /// Temporary directories kept alive while an extracted file is opened.
    pub(in crate::ui) open_temp_dirs: Vec<tempfile::TempDir>,
}
