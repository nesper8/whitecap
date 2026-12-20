//! Metadata shared by the libarchive reader and the GTK interface.

/// A single item reported by libarchive.
#[derive(Clone, Debug)]
pub struct ArchiveEntry {
    /// Normalized path of the entry inside the archive.
    pub path: String,
    /// Whether this entry represents a directory.
    pub is_dir: bool,
    /// Uncompressed size in bytes, when provided by the archive format.
    pub size: u64,
    /// Modification time as Unix seconds, when provided by the archive format.
    pub modified: Option<i64>,
    /// Whether this entry is encrypted or belongs to an encrypted archive.
    pub encrypted: bool,
}
