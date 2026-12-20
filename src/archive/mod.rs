//! Archive services backed by the pinned libarchive release.
//!
//! The UI depends only on the small API re-exported from this module. Reading,
//! extraction, and archive rewrites all go through libarchive's C API, while
//! this layer retains Whitecap's path normalization, selection semantics, and
//! password error distinctions.

mod entry;
mod libarchive;
mod operations;
mod path;
mod password;
mod rewrite;
mod sources;

pub use entry::ArchiveEntry;
pub use operations::{
    add_files, delete_entries, extract_with_password, load, load_with_password,
    supports_modification,
};
pub use password::PasswordError;

#[cfg(test)]
pub(super) use test_support::temporary_directory;

#[cfg(test)]
mod test_support;
