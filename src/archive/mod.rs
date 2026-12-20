//! Archive services backed by the pinned libarchive release.
//!
//! The UI depends only on the small API re-exported from this module. Reading,
//! extraction, and archive rewrites all go through libarchive's C API, while
//! this layer retains Whitecap's path normalization, selection semantics, and
//! password error distinctions.
//!
//! In addition to writable ZIP, 7z, and TAR archives, libarchive provides
//! read-only support for RAR, AR, CAB, CPIO, ISO9660, LHA, mtree, WARC, XAR,
//! RPM packages, and other formats enabled by the pinned release.

mod entry;
mod libarchive;
mod operations;
mod password;
mod path;
mod rewrite;
mod sources;

pub use entry::ArchiveEntry;
pub use operations::{
    add_files, add_files_to_directory, delete_entries, extract_with_password, load,
    load_with_password, load_with_password_progress, supports_modification,
};
pub use password::PasswordError;

#[cfg(test)]
pub(super) use test_support::temporary_directory;

#[cfg(test)]
mod test_support;
