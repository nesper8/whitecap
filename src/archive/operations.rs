//! Public archive operations implemented through libarchive.

use std::{
    error::Error,
    fs::{self, File},
    io::{self, Read},
    path::{Path, PathBuf},
};

use super::{
    ArchiveEntry,
    libarchive::{
        ArchiveError, ArchiveReader, ArchiveWriter, DiskWriter, EntryPtr, WriterFormat,
        entry_is_directory, entry_is_regular, entry_is_symlink, entry_metadata, entry_path,
        new_entry, set_entry_path,
    },
    password::PasswordError,
    path, rewrite,
    sources::{self, SourceEntry},
};

/// Loads the entries in an archive that does not require a password.
pub fn load(archive_path: &Path) -> Result<Vec<ArchiveEntry>, Box<dyn Error>> {
    load_with_password(archive_path, None)
}

/// Loads archive entries using an optional password.
pub fn load_with_password(
    archive_path: &Path,
    password: Option<&str>,
) -> Result<Vec<ArchiveEntry>, Box<dyn Error>> {
    load_with_password_progress(archive_path, password, |_, _| {})
}

/// Loads archive entries and reports the input bytes consumed while reading.
///
/// The callback receives the bytes consumed by libarchive and the archive's
/// total file size. Reading is still performed incrementally, so callers can
/// update progress without buffering archive contents in memory.
pub fn load_with_password_progress<F>(
    archive_path: &Path,
    password: Option<&str>,
    mut progress: F,
) -> Result<Vec<ArchiveEntry>, Box<dyn Error>>
where
    F: FnMut(u64, u64),
{
    let total_bytes = fs::metadata(archive_path)
        .map(|metadata| metadata.len())
        .unwrap_or_default();
    progress(0, total_bytes);

    let mut reader = ArchiveReader::open(archive_path, password)
        .map_err(|error| map_archive_error_box(error, password))?;
    let mut entries = Vec::new();
    let mut buffer = [0_u8; 64 * 1024];

    while let Some(entry) = reader
        .next_header()
        .map_err(|error| map_archive_error_box(error, password))?
    {
        progress(reader.bytes_read(), total_bytes);
        let raw_path = entry_path(entry);
        let (is_dir, size, modified, encrypted) = entry_metadata(entry);
        entries.push(ArchiveEntry {
            path: path::normalize(&raw_path),
            is_dir,
            size,
            modified,
            encrypted,
        });
        // Directory records can carry metadata but no decompressible payload.
        // Asking libarchive to read their data fails for some archives (for
        // example, ZIPs with explicit folder entries), which makes opening a
        // valid archive by drag-and-drop fail before its file rows are shown.
        if is_dir {
            reader
                .skip_data()
                .map_err(|error| map_archive_error_box(error, password))?;
            continue;
        }
        loop {
            let count = reader
                .read_data(&mut buffer)
                .map_err(|error| map_archive_error_box(error, password))?;
            progress(reader.bytes_read(), total_bytes);
            if count == 0 {
                break;
            }
        }
    }

    progress(total_bytes, total_bytes);
    Ok(entries)
}

/// Extracts all selected entries into `destination`.
///
/// An empty selection means the complete archive; selecting a directory
/// includes its descendants. Paths are validated before libarchive is allowed
/// to write them, and libarchive's secure disk-extraction flags protect the
/// destination from pre-existing symlinks and archive path traversal.
pub fn extract_with_password(
    archive_path: &Path,
    destination: &Path,
    selected: &[(String, bool)],
    password: Option<&str>,
) -> Result<usize, Box<dyn Error>> {
    fs::create_dir_all(destination)?;
    let destination = fs::canonicalize(destination)?;
    let mut reader = ArchiveReader::open(archive_path, password)
        .map_err(|error| map_archive_error_box(error, password))?;
    let mut disk = DiskWriter::new().map_err(|error| map_archive_error_box(error, password))?;
    let mut extracted = 0;

    // The UI can synthesize folder rows even when an archive omits explicit
    // directory entries. Materialize those selected directories before copying
    // descendants so drag-and-drop exports always contain the advertised URI.
    for (selected_path, is_dir) in selected {
        if *is_dir {
            let relative = path::safe_relative_path(selected_path)?;
            fs::create_dir_all(destination.join(relative))?;
        }
    }

    while let Some(entry) = reader
        .next_header()
        .map_err(|error| map_archive_error_box(error, password))?
    {
        let raw_path = entry_path(entry);
        let normalized = path::normalize(&raw_path);
        let relative = path::safe_relative_path(&raw_path)?;

        if !path::is_selected(&normalized, selected) {
            reader
                .skip_data()
                .map_err(|error| map_archive_error_box(error, password))?;
            continue;
        }
        if !entry_is_directory(entry) && !entry_is_regular(entry) {
            if entry_is_symlink(entry) {
                return Err(io::Error::new(
                    io::ErrorKind::Unsupported,
                    format!("Refusing to extract symbolic link '{normalized}'"),
                )
                .into());
            }
            return Err(io::Error::new(
                io::ErrorKind::Unsupported,
                format!("Unsupported archive entry type for '{normalized}'"),
            )
            .into());
        }

        let output = destination.join(relative);
        set_entry_path(entry, &output)?;
        disk.extract(&mut reader, entry)
            .map_err(|error| map_archive_error_box(error, password))?;
        extracted += 1;
    }

    Ok(extracted)
}

/// Adds filesystem files or directories to a writable archive.
pub fn add_files(archive_path: &Path, source_paths: &[PathBuf]) -> Result<usize, Box<dyn Error>> {
    add_files_to_directory(archive_path, "", source_paths)
}

/// Adds filesystem files or directories below a directory inside a writable archive.
pub fn add_files_to_directory(
    archive_path: &Path,
    destination_directory: &str,
    source_paths: &[PathBuf],
) -> Result<usize, Box<dyn Error>> {
    if source_paths.is_empty() {
        return Err(io::Error::new(io::ErrorKind::InvalidInput, "No files were dropped").into());
    }

    let format = WriterFormat::from_path(archive_path)?;
    let existing = load(archive_path)?;
    let mut additions = sources::collect_sources(source_paths)?;
    if !destination_directory.is_empty() {
        let destination = path::safe_relative_path(destination_directory)?;
        let destination = path::normalize(&destination.to_string_lossy());
        if !destination.is_empty() {
            for addition in &mut additions {
                addition.archive_path = if addition.is_dir {
                    format!(
                        "{destination}/{}/",
                        addition.archive_path.trim_end_matches('/')
                    )
                } else {
                    format!("{destination}/{}", addition.archive_path)
                };
            }
        }
    }
    sources::ensure_no_collisions(&existing, &additions)?;
    additions.retain(|entry| {
        !entry.is_dir
            || !existing.iter().any(|existing| {
                existing.is_dir
                    && existing.path.trim_end_matches('/')
                        == entry.archive_path.trim_end_matches('/')
            })
    });
    let count = additions.len();
    if count == 0 {
        return Ok(0);
    }

    let temporary = rewrite::replacement_file(archive_path)?;
    let mut reader = ArchiveReader::open(archive_path, None)
        .map_err(|error| map_archive_error_box(error, None))?;
    let mut writer = ArchiveWriter::open(temporary.path(), format)?;

    while let Some(entry) = reader
        .next_header()
        .map_err(|error| map_archive_error_box(error, None))?
    {
        copy_entry(&mut reader, &mut writer, entry)?;
    }
    for addition in &additions {
        write_source_entry(&mut writer, addition)?;
    }
    writer.finish()?;
    temporary.persist(archive_path)?;
    Ok(count)
}

/// Reports whether Whitecap's add/delete operations can rewrite this path.
pub fn supports_modification(path: &Path) -> Result<bool, io::Error> {
    Ok(WriterFormat::from_path(path).is_ok())
}

/// Removes selected entries from a writable archive.
pub fn delete_entries(
    archive_path: &Path,
    selected: &[(String, bool)],
) -> Result<usize, Box<dyn Error>> {
    if selected.is_empty() {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "Select one or more archive entries to delete",
        )
        .into());
    }

    let format = WriterFormat::from_path(archive_path)?;
    let temporary = rewrite::replacement_file(archive_path)?;
    let mut reader = ArchiveReader::open(archive_path, None)
        .map_err(|error| map_archive_error_box(error, None))?;
    let mut writer = ArchiveWriter::open(temporary.path(), format)?;
    let mut deleted = 0;

    while let Some(entry) = reader
        .next_header()
        .map_err(|error| map_archive_error_box(error, None))?
    {
        let entry_path = path::normalize(&entry_path(entry));
        if path::is_selected(&entry_path, selected) {
            reader
                .skip_data()
                .map_err(|error| map_archive_error_box(error, None))?;
            deleted += 1;
        } else {
            copy_entry(&mut reader, &mut writer, entry)?;
        }
    }

    if deleted == 0 {
        return Err(io::Error::new(
            io::ErrorKind::NotFound,
            "None of the selected entries were found in the archive",
        )
        .into());
    }
    writer.finish()?;
    temporary.persist(archive_path)?;
    Ok(deleted)
}

fn copy_entry(
    reader: &mut ArchiveReader,
    writer: &mut ArchiveWriter,
    entry: EntryPtr,
) -> Result<(), Box<dyn Error>> {
    writer.write_header(entry)?;
    if entry_is_regular(entry) {
        let mut buffer = [0_u8; 64 * 1024];
        loop {
            let count = reader.read_data(&mut buffer)?;
            if count == 0 {
                break;
            }
            writer.write_data(&buffer[..count])?;
        }
    } else {
        reader.skip_data()?;
    }
    writer.finish_entry()?;
    Ok(())
}

fn write_source_entry(
    writer: &mut ArchiveWriter,
    source: &SourceEntry,
) -> Result<(), Box<dyn Error>> {
    let metadata = fs::metadata(&source.source)?;
    let size = if source.is_dir { 0 } else { metadata.len() };
    let entry = new_entry(&source.archive_path, source.is_dir, size)?;
    let result: Result<(), Box<dyn Error>> = (|| {
        writer.write_header(entry)?;
        if !source.is_dir {
            let mut file = File::open(&source.source)?;
            let mut buffer = [0_u8; 64 * 1024];
            loop {
                let count = file.read(&mut buffer)?;
                if count == 0 {
                    break;
                }
                writer.write_data(&buffer[..count])?;
            }
        }
        writer.finish_entry()?;
        Ok(())
    })();
    super::libarchive::free_entry(entry);
    result
}

fn map_archive_error_box(error: ArchiveError, password: Option<&str>) -> Box<dyn Error> {
    if error.is_password_related() {
        if password.is_some() {
            PasswordError::Invalid.into()
        } else {
            PasswordError::Required.into()
        }
    } else {
        error.into()
    }
}

#[cfg(test)]
mod tests {
    use std::{fs, io::Write};

    use super::*;
    use crate::archive::temporary_directory;

    fn create_archive(path: &Path) {
        let mut writer = ArchiveWriter::open(path, WriterFormat::from_path(path).unwrap()).unwrap();
        let entry = new_entry("folder/hello.txt", false, 5).unwrap();
        writer.write_header(entry).unwrap();
        writer.write_data(b"hello").unwrap();
        writer.finish_entry().unwrap();
        writer.finish().unwrap();
        super::super::libarchive::free_entry(entry);
    }

    fn create_archive_with_directory_entry(path: &Path) {
        let mut writer = ArchiveWriter::open(path, WriterFormat::from_path(path).unwrap()).unwrap();
        let directory = new_entry("folder/", true, 0).unwrap();
        writer.write_header(directory).unwrap();
        writer.finish_entry().unwrap();
        super::super::libarchive::free_entry(directory);

        let file = new_entry("folder/hello.txt", false, 5).unwrap();
        writer.write_header(file).unwrap();
        writer.write_data(b"hello").unwrap();
        writer.finish_entry().unwrap();
        writer.finish().unwrap();
        super::super::libarchive::free_entry(file);
    }

    #[test]
    fn lists_extracts_adds_and_deletes_with_libarchive() {
        let root = temporary_directory();
        let archive_path = root.join("sample.zip");
        create_archive(&archive_path);

        let entries = load(&archive_path).unwrap();
        assert_eq!(entries.len(), 1);
        assert_eq!(entries[0].path, "folder/hello.txt");

        let destination = root.join("out");
        assert_eq!(
            extract_with_password(
                &archive_path,
                &destination,
                &[("folder".to_owned(), true)],
                None,
            )
            .unwrap(),
            1
        );
        assert_eq!(
            fs::read(destination.join("folder/hello.txt")).unwrap(),
            b"hello"
        );

        let source = root.join("added.txt");
        let mut file = fs::File::create(&source).unwrap();
        file.write_all(b"added").unwrap();
        assert_eq!(
            add_files(&archive_path, std::slice::from_ref(&source)).unwrap(),
            1
        );
        assert!(
            load(&archive_path)
                .unwrap()
                .iter()
                .any(|entry| entry.path == "added.txt")
        );

        assert_eq!(
            delete_entries(&archive_path, &[("folder".to_owned(), true)]).unwrap(),
            1
        );
        assert!(
            !load(&archive_path)
                .unwrap()
                .iter()
                .any(|entry| entry.path == "folder/hello.txt")
        );
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn adds_files_below_the_selected_archive_directory() {
        let root = temporary_directory();
        let archive_path = root.join("sample.zip");
        create_archive(&archive_path);

        let source = root.join("added.txt");
        fs::write(&source, b"added").unwrap();
        assert_eq!(
            add_files_to_directory(&archive_path, "folder", std::slice::from_ref(&source),)
                .unwrap(),
            1
        );

        let entries = load(&archive_path).unwrap();
        assert!(entries.iter().any(|entry| entry.path == "folder/added.txt"));
        assert!(!entries.iter().any(|entry| entry.path == "added.txt"));
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn extracts_synthetic_selected_directory() {
        let root = temporary_directory();
        let archive_path = root.join("sample.zip");
        create_archive(&archive_path);

        let destination = root.join("out");
        extract_with_password(
            &archive_path,
            &destination,
            &[("folder/missing".to_owned(), true)],
            None,
        )
        .unwrap();

        assert!(destination.join("folder/missing").is_dir());
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn extracts_the_full_archive_when_selection_is_empty() {
        let root = temporary_directory();
        let archive_path = root.join("sample.zip");
        create_archive(&archive_path);

        let destination = root.join("out");
        assert_eq!(
            extract_with_password(&archive_path, &destination, &[], None).unwrap(),
            1
        );
        assert_eq!(
            fs::read(destination.join("folder/hello.txt")).unwrap(),
            b"hello"
        );
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn reports_archive_input_progress() {
        let root = temporary_directory();
        let archive_path = root.join("sample.zip");
        create_archive(&archive_path);
        let total_bytes = fs::metadata(&archive_path).unwrap().len();
        let mut updates = Vec::new();

        load_with_password_progress(&archive_path, None, |current, total| {
            updates.push((current, total));
        })
        .unwrap();

        assert_eq!(updates.first().copied(), Some((0, total_bytes)));
        assert_eq!(updates.last().copied(), Some((total_bytes, total_bytes)));
        assert!(updates.iter().any(|(current, _)| *current > 0));
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn loads_archives_with_explicit_directory_entries() {
        let root = temporary_directory();
        let archive_path = root.join("folder-entry.zip");
        create_archive_with_directory_entry(&archive_path);

        let entries = load(&archive_path).unwrap();
        assert_eq!(entries.len(), 2);
        assert!(entries[0].is_dir);
        assert_eq!(entries[0].path, "folder");
        assert_eq!(entries[1].path, "folder/hello.txt");

        let destination = root.join("out");
        assert_eq!(
            extract_with_password(&archive_path, &destination, &[], None).unwrap(),
            2
        );
        assert_eq!(
            fs::read(destination.join("folder/hello.txt")).unwrap(),
            b"hello"
        );

        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn writes_each_supported_archive_format() {
        for extension in ["zip", "7z", "tar", "tar.gz", "tar.bz2", "tar.xz", "tar.zst"] {
            let root = temporary_directory();
            let archive_path = root.join(format!("sample.{extension}"));
            create_archive(&archive_path);
            let entries = load(&archive_path).unwrap();
            assert_eq!(entries.len(), 1, "{extension}");
            assert_eq!(entries[0].path, "folder/hello.txt", "{extension}");
            fs::remove_dir_all(root).unwrap();
        }
    }

    #[test]
    fn rejects_unsafe_extraction_paths() {
        assert!(super::super::path::safe_relative_path("../outside").is_err());
        assert!(super::super::path::safe_relative_path("/outside").is_err());
        assert!(super::super::path::safe_relative_path("C:/outside").is_err());
    }
}
