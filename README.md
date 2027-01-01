# Whitecap

A GTK 4 and libadwaita archiver for GNOME. It provides a
File Roller-inspired window for opening, browsing archive contents by folder,
searching the current folder, selecting, and extracting. Drop an archive onto
the archive location bar to open it. The window is presented before archive
contents are read; large archives load in the background with a progress bar
showing the input bytes consumed.

Double-click a folder to browse into it; use the up button to return to its
parent. Press Ctrl+A while the contents list is focused to select all visible
entries. Drag selected entries from the list to a file manager for quick
extraction. Delete selected entries with the toolbar's trash button or the
Delete key, then confirm the action. Selecting a folder removes its contents
recursively. The archive contents use a GNOME Files-style details view with
aligned Name, Size, and Modified columns. Right-click an entry for its context
menu: folders can be opened directly, while files can be opened or opened with
another application after Whitecap extracts them to a temporary location. The
Extract and Delete menu actions use the same selection-aware operations as the
toolbar and keyboard shortcuts. Entry icons are chosen from the desktop's GIO
content-type icons.

## Archive support

All archive reading, extraction, and rewriting is provided by the vendored
libarchive **v3.8.11** release. The source is pinned to the upstream
`v3.8.11` tag in `vendor/libarchive`; no rolling upstream branch is used.

Formats that support editing and extraction:

- ZIP
- 7z
- TAR, including gzip, bzip2, xz, and zstd compressed TAR archives

Libarchive also provides read-only support for RAR4/RAR5, AR, CAB, CPIO,
ISO9660, LHA, mtree, WARC, XAR, and RPM packages, as well as other formats
enabled by the pinned release. ACE and FreeArc are not supported by libarchive
and are not handled by Whitecap.

The location bar prefixes read-only archives with a 🔒 padlock. When extracting
from the Extract button, select one or more entries to extract only those
items. Leave the selection empty to extract the full archive.

Archive paths are normalized for display and selection. Extraction rejects
absolute paths, drive-prefixed paths, `..` components, symbolic links, and
unsupported filesystem entries. Existing archive entries are never overwritten
when adding files. Archive rewrites use a sibling temporary file and replace
the original only after the new archive has been completely written.

Whitecap prompts for passwords when libarchive reports an encrypted archive or
entry, including while a background load is in progress. A supplied password
is kept in memory only while that archive is open; encrypted archive creation
is not supported.

## Build and run

Install Rust, Git, CMake, Clang/libclang, the GTK 4/libadwaita development
packages, and the compression/crypto development packages used by libarchive.
Clone the repository with submodules so the pinned libarchive source is
available:

```sh
git clone --recurse-submodules https://github.com/nesper8/whitecap.git
cd whitecap
cargo run
```

Normal development and CI use the locked dependency graph:

```sh
cargo test --locked
cargo build --release --locked
```

## Linux packages

The GitHub Actions workflow builds `.deb` and `.rpm` packages on pushes, pull
requests, and manual runs. Successful builds on the default branch publish
prereleases with the `.deb` and `.rpm` attached as separate release assets;
pushing a `v*` tag publishes a versioned release. Pull requests and manual runs
build the packages without publishing a release.

The packages install Whitecap and its desktop launcher, and register the
libarchive-supported ZIP, 7z, RAR, AR, CAB, CPIO, ISO9660, LHA, mtree, WARC,
XAR, RPM, and TAR MIME types in the file manager.

When an archive is open, drop files or folders onto its contents to add them to
ZIP, 7z, or TAR archives (including compressed TAR variants). Dropped folders
keep their folder names and internal paths. Deletion is also supported for
those writable formats; other formats remain read-only. Deleting or adding to
an archive rebuilds it, so large archive updates can take time and require
additional temporary disk space.

## Project layout

- `src/main.rs` starts the application.
- `src/ui/` contains the GTK/libadwaita window, archive listing and row
  rendering, action handling, and drag-and-drop integration.
- `src/archive/` exposes the stable archive API and the libarchive facade,
  including shared path, source-collection, collision, and rewrite helpers.
- `vendor/libarchive/` is the upstream libarchive source pinned to `v3.8.11`.
- `build.rs` builds the pinned C library and generates the small FFI surface
  used by Whitecap.

The archive facade keeps archive operations independent of GTK so they remain
testable. The existing UI layout and interaction flow remain intact while the
implementation beneath them uses libarchive for archive management, viewing,
extraction, and mutation.

## TO-DO

### Functionality
- [ ] Nested Archive support (archive inside another archive)
- [ ] Proper ISO9660 support
- [ ] Support for archives which contain symbollic links
- [ ] Probable memory leak when trying to extract large archive

### UI
- [ ] Extraction progress
