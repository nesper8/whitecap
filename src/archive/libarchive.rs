//! Minimal safe facade over the libarchive C API generated at build time.

use std::{
    error::Error,
    ffi::{CStr, CString, NulError},
    fmt, io,
    path::Path,
    ptr::{self, NonNull},
};

#[allow(
    dead_code,
    non_camel_case_types,
    non_snake_case,
    non_upper_case_globals,
    unnecessary_transmutes
)]
mod ffi {
    include!(concat!(env!("OUT_DIR"), "/libarchive_bindings.rs"));
}

const ARCHIVE_OK: i32 = 0;
const ARCHIVE_EOF: i32 = 1;
const AE_IFMT: u32 = 0o170000;
const AE_IFREG: u32 = 0o100000;
const AE_IFDIR: u32 = 0o040000;
const AE_IFLNK: u32 = 0o120000;
const ARCHIVE_EXTRACT_PERM: i32 = 0x0002;
const ARCHIVE_EXTRACT_TIME: i32 = 0x0004;
const ARCHIVE_EXTRACT_SECURE_SYMLINKS: i32 = 0x0100;
const ARCHIVE_EXTRACT_SECURE_NODOTDOT: i32 = 0x0200;
const ARCHIVE_EXTRACT_SAFE_WRITES: i32 = 0x40000;

pub(crate) type EntryPtr = *mut ffi::archive_entry;

#[derive(Debug)]
pub(crate) struct ArchiveError {
    operation: &'static str,
    message: String,
}

impl ArchiveError {
    fn from_archive(archive: *mut ffi::archive, operation: &'static str) -> Self {
        let message = unsafe {
            let message = ffi::archive_error_string(archive);
            if message.is_null() {
                "libarchive reported an unspecified error".to_owned()
            } else {
                CStr::from_ptr(message).to_string_lossy().into_owned()
            }
        };
        Self { operation, message }
    }

    pub(crate) fn is_password_related(&self) -> bool {
        let message = self.message.to_ascii_lowercase();
        [
            "password",
            "passphrase",
            "encrypted",
            "encryption",
            "decrypt",
        ]
        .iter()
        .any(|term| message.contains(term))
    }
}

impl fmt::Display for ArchiveError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "{}: {}", self.operation, self.message)
    }
}

impl Error for ArchiveError {}

fn check_status(
    archive: *mut ffi::archive,
    status: i32,
    operation: &'static str,
) -> Result<(), ArchiveError> {
    if status < ARCHIVE_OK {
        Err(ArchiveError::from_archive(archive, operation))
    } else {
        Ok(())
    }
}

fn archive_path(path: &Path) -> Result<CString, io::Error> {
    CString::new(path.to_string_lossy().as_bytes()).map_err(|error: NulError| {
        io::Error::new(
            io::ErrorKind::InvalidInput,
            format!("Archive path contains a NUL byte: {error}"),
        )
    })
}

pub(crate) struct ArchiveReader {
    archive: NonNull<ffi::archive>,
}

impl ArchiveReader {
    pub(crate) fn open(path: &Path, password: Option<&str>) -> Result<Self, ArchiveError> {
        let archive =
            NonNull::new(unsafe { ffi::archive_read_new() }).ok_or_else(|| ArchiveError {
                operation: "Creating archive reader",
                message: "libarchive could not allocate a reader".to_owned(),
            })?;
        let reader = Self { archive };
        reader.configure(path, password)?;
        Ok(reader)
    }

    fn configure(&self, path: &Path, password: Option<&str>) -> Result<(), ArchiveError> {
        unsafe {
            check_status(
                self.as_ptr(),
                ffi::archive_read_support_filter_all(self.as_ptr()),
                "Enabling archive filters",
            )?;
            check_status(
                self.as_ptr(),
                ffi::archive_read_support_format_all(self.as_ptr()),
                "Enabling archive formats",
            )?;
            if let Some(password) = password {
                let password = CString::new(password).map_err(|_| ArchiveError {
                    operation: "Setting archive password",
                    message: "Archive password contains a NUL byte".to_owned(),
                })?;
                check_status(
                    self.as_ptr(),
                    ffi::archive_read_add_passphrase(self.as_ptr(), password.as_ptr()),
                    "Setting archive password",
                )?;
            }
            let path = archive_path(path).map_err(|error| ArchiveError {
                operation: "Opening archive",
                message: error.to_string(),
            })?;
            check_status(
                self.as_ptr(),
                ffi::archive_read_open_filename(self.as_ptr(), path.as_ptr(), 10240),
                "Opening archive",
            )
        }
    }

    pub(crate) fn next_header(&mut self) -> Result<Option<EntryPtr>, ArchiveError> {
        let mut entry = ptr::null_mut();
        let status = unsafe { ffi::archive_read_next_header(self.as_ptr(), &mut entry) };
        if status == ARCHIVE_EOF {
            Ok(None)
        } else {
            check_status(self.as_ptr(), status, "Reading archive entry header")?;
            Ok(Some(entry))
        }
    }

    pub(crate) fn skip_data(&mut self) -> Result<(), ArchiveError> {
        let status = unsafe { ffi::archive_read_data_skip(self.as_ptr()) };
        check_status(self.as_ptr(), status, "Skipping archive entry data")
    }

    pub(crate) fn read_data(&mut self, buffer: &mut [u8]) -> Result<usize, ArchiveError> {
        let count = unsafe {
            ffi::archive_read_data(self.as_ptr(), buffer.as_mut_ptr().cast(), buffer.len())
        };
        if count < 0 {
            return Err(ArchiveError::from_archive(
                self.as_ptr(),
                "Reading archive entry data",
            ));
        }
        Ok(count as usize)
    }

    pub(crate) fn bytes_read(&self) -> u64 {
        let bytes = unsafe { ffi::archive_filter_bytes(self.as_ptr(), -1) };
        u64::try_from(bytes).unwrap_or_default()
    }

    fn as_ptr(&self) -> *mut ffi::archive {
        self.archive.as_ptr()
    }

    pub(crate) fn extract(
        &mut self,
        entry: EntryPtr,
        disk: *mut ffi::archive,
    ) -> Result<(), ArchiveError> {
        let status = unsafe { ffi::archive_read_extract2(self.as_ptr(), entry, disk) };
        check_status(disk, status, "Extracting archive entry")
    }
}

impl Drop for ArchiveReader {
    fn drop(&mut self) {
        unsafe {
            ffi::archive_read_free(self.as_ptr());
        }
    }
}

pub(crate) struct DiskWriter {
    archive: NonNull<ffi::archive>,
}

impl DiskWriter {
    pub(crate) fn new() -> Result<Self, ArchiveError> {
        let archive =
            NonNull::new(unsafe { ffi::archive_write_disk_new() }).ok_or_else(|| ArchiveError {
                operation: "Creating extraction writer",
                message: "libarchive could not allocate a disk writer".to_owned(),
            })?;
        let writer = Self { archive };
        let options = ARCHIVE_EXTRACT_PERM
            | ARCHIVE_EXTRACT_TIME
            | ARCHIVE_EXTRACT_SECURE_SYMLINKS
            | ARCHIVE_EXTRACT_SECURE_NODOTDOT
            | ARCHIVE_EXTRACT_SAFE_WRITES;
        unsafe {
            check_status(
                writer.as_ptr(),
                ffi::archive_write_disk_set_options(writer.as_ptr(), options),
                "Configuring extraction writer",
            )?;
        }
        Ok(writer)
    }

    pub(crate) fn extract(
        &mut self,
        reader: &mut ArchiveReader,
        entry: EntryPtr,
    ) -> Result<(), ArchiveError> {
        reader.extract(entry, self.as_ptr())
    }

    fn as_ptr(&self) -> *mut ffi::archive {
        self.archive.as_ptr()
    }
}

impl Drop for DiskWriter {
    fn drop(&mut self) {
        unsafe {
            ffi::archive_write_free(self.as_ptr());
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub(crate) enum TarCompression {
    None,
    Gzip,
    Bzip2,
    Xz,
    Zstd,
}

#[derive(Clone, Copy, Debug)]
pub(crate) enum WriterFormat {
    Zip,
    SevenZip,
    Tar(TarCompression),
}

impl WriterFormat {
    pub(crate) fn from_path(path: &Path) -> Result<Self, io::Error> {
        let name = path
            .file_name()
            .and_then(|name| name.to_str())
            .unwrap_or_default()
            .to_ascii_lowercase();
        if name.ends_with(".zip") {
            Ok(Self::Zip)
        } else if name.ends_with(".7z") {
            Ok(Self::SevenZip)
        } else if name.ends_with(".tar.gz") || name.ends_with(".tgz") {
            Ok(Self::Tar(TarCompression::Gzip))
        } else if name.ends_with(".tar.bz2") || name.ends_with(".tbz2") {
            Ok(Self::Tar(TarCompression::Bzip2))
        } else if name.ends_with(".tar.xz") || name.ends_with(".txz") {
            Ok(Self::Tar(TarCompression::Xz))
        } else if name.ends_with(".tar.zst") || name.ends_with(".tzst") {
            Ok(Self::Tar(TarCompression::Zstd))
        } else if name.ends_with(".tar") {
            Ok(Self::Tar(TarCompression::None))
        } else {
            Err(io::Error::new(
                io::ErrorKind::Unsupported,
                "This archive format cannot be modified by Whitecap",
            ))
        }
    }
}

pub(crate) struct ArchiveWriter {
    archive: NonNull<ffi::archive>,
    closed: bool,
}

impl ArchiveWriter {
    pub(crate) fn open(path: &Path, format: WriterFormat) -> Result<Self, Box<dyn Error>> {
        let archive = NonNull::new(unsafe { ffi::archive_write_new() })
            .ok_or_else(|| io::Error::other("libarchive could not allocate a writer"))?;
        let writer = Self {
            archive,
            closed: false,
        };
        writer.configure(format)?;
        let path = archive_path(path)?;
        unsafe {
            check_status(
                writer.as_ptr(),
                ffi::archive_write_open_filename(writer.as_ptr(), path.as_ptr()),
                "Opening archive writer",
            )?;
        }
        Ok(writer)
    }

    fn configure(&self, format: WriterFormat) -> Result<(), ArchiveError> {
        unsafe {
            let status = match format {
                WriterFormat::Zip => ffi::archive_write_set_format_zip(self.as_ptr()),
                WriterFormat::SevenZip => ffi::archive_write_set_format_7zip(self.as_ptr()),
                WriterFormat::Tar(_) => ffi::archive_write_set_format_pax(self.as_ptr()),
            };
            check_status(self.as_ptr(), status, "Configuring archive format")?;
            let status = match format {
                WriterFormat::Zip | WriterFormat::SevenZip => {
                    ffi::archive_write_add_filter_none(self.as_ptr())
                }
                WriterFormat::Tar(TarCompression::None) => {
                    ffi::archive_write_add_filter_none(self.as_ptr())
                }
                WriterFormat::Tar(TarCompression::Gzip) => {
                    ffi::archive_write_add_filter_gzip(self.as_ptr())
                }
                WriterFormat::Tar(TarCompression::Bzip2) => {
                    ffi::archive_write_add_filter_bzip2(self.as_ptr())
                }
                WriterFormat::Tar(TarCompression::Xz) => {
                    ffi::archive_write_add_filter_xz(self.as_ptr())
                }
                WriterFormat::Tar(TarCompression::Zstd) => {
                    ffi::archive_write_add_filter_zstd(self.as_ptr())
                }
            };
            check_status(self.as_ptr(), status, "Configuring archive compression")
        }
    }

    pub(crate) fn write_header(&mut self, entry: EntryPtr) -> Result<(), ArchiveError> {
        let status = unsafe { ffi::archive_write_header(self.as_ptr(), entry) };
        check_status(self.as_ptr(), status, "Writing archive entry header")
    }

    pub(crate) fn write_data(&mut self, data: &[u8]) -> Result<(), ArchiveError> {
        let count =
            unsafe { ffi::archive_write_data(self.as_ptr(), data.as_ptr().cast(), data.len()) };
        if count < 0 || count as usize != data.len() {
            return Err(ArchiveError::from_archive(
                self.as_ptr(),
                "Writing archive entry data",
            ));
        }
        Ok(())
    }

    pub(crate) fn finish_entry(&mut self) -> Result<(), ArchiveError> {
        let status = unsafe { ffi::archive_write_finish_entry(self.as_ptr()) };
        check_status(self.as_ptr(), status, "Finishing archive entry")
    }

    pub(crate) fn finish(&mut self) -> Result<(), ArchiveError> {
        if !self.closed {
            let status = unsafe { ffi::archive_write_close(self.as_ptr()) };
            check_status(self.as_ptr(), status, "Closing archive writer")?;
            self.closed = true;
        }
        Ok(())
    }

    fn as_ptr(&self) -> *mut ffi::archive {
        self.archive.as_ptr()
    }
}

impl Drop for ArchiveWriter {
    fn drop(&mut self) {
        unsafe {
            ffi::archive_write_free(self.as_ptr());
        }
    }
}

pub(crate) fn entry_path(entry: EntryPtr) -> String {
    unsafe {
        let path = {
            let utf8 = ffi::archive_entry_pathname_utf8(entry);
            if utf8.is_null() {
                ffi::archive_entry_pathname(entry)
            } else {
                utf8
            }
        };
        if path.is_null() {
            String::new()
        } else {
            CStr::from_ptr(path).to_string_lossy().into_owned()
        }
    }
}

pub(crate) fn entry_metadata(entry: EntryPtr) -> (bool, u64, Option<i64>, bool) {
    unsafe {
        let filetype = ffi::archive_entry_filetype(entry) as u32;
        let size = ffi::archive_entry_size(entry);
        let modified = if ffi::archive_entry_mtime_is_set(entry) != 0 {
            Some(ffi::archive_entry_mtime(entry))
        } else {
            None
        };
        (
            filetype & AE_IFMT == AE_IFDIR,
            u64::try_from(size).unwrap_or_default(),
            modified,
            ffi::archive_entry_is_encrypted(entry) != 0,
        )
    }
}

pub(crate) fn entry_is_directory(entry: EntryPtr) -> bool {
    unsafe { (ffi::archive_entry_filetype(entry) as u32 & AE_IFMT) == AE_IFDIR }
}

pub(crate) fn entry_is_regular(entry: EntryPtr) -> bool {
    unsafe { (ffi::archive_entry_filetype(entry) as u32 & AE_IFMT) == AE_IFREG }
}

pub(crate) fn entry_is_symlink(entry: EntryPtr) -> bool {
    unsafe { (ffi::archive_entry_filetype(entry) as u32 & AE_IFMT) == AE_IFLNK }
}

pub(crate) fn set_entry_path(entry: EntryPtr, path: &Path) -> Result<(), io::Error> {
    let path = archive_path(path)?;
    unsafe {
        ffi::archive_entry_set_pathname_utf8(entry, path.as_ptr());
    }
    Ok(())
}

pub(crate) fn new_entry(path: &str, is_directory: bool, size: u64) -> Result<EntryPtr, io::Error> {
    let path = CString::new(path).map_err(|error| {
        io::Error::new(
            io::ErrorKind::InvalidInput,
            format!("Archive entry path contains a NUL byte: {error}"),
        )
    })?;
    let size = i64::try_from(size).map_err(|_| {
        io::Error::new(
            io::ErrorKind::InvalidInput,
            "Archive entry is too large for libarchive",
        )
    })?;
    let entry = NonNull::new(unsafe { ffi::archive_entry_new() })
        .ok_or_else(|| io::Error::other("libarchive could not allocate an archive entry"))?;
    let filetype = if is_directory { AE_IFDIR } else { AE_IFREG };
    unsafe {
        ffi::archive_entry_set_pathname_utf8(entry.as_ptr(), path.as_ptr());
        ffi::archive_entry_set_filetype(entry.as_ptr(), filetype);
        ffi::archive_entry_set_perm(entry.as_ptr(), if is_directory { 0o755 } else { 0o644 });
        ffi::archive_entry_set_size(entry.as_ptr(), size);
    }
    Ok(entry.as_ptr())
}

pub(crate) fn free_entry(entry: EntryPtr) {
    unsafe {
        ffi::archive_entry_free(entry);
    }
}
