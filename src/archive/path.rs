//! Archive-path normalization, validation, and directory selection.

use std::{io, path::PathBuf};

/// Normalizes an archive path for display and selection comparisons.
pub(super) fn normalize(path: &str) -> String {
    path.replace('\\', "/")
        .split('/')
        .filter(|component| !component.is_empty() && *component != "." && *component != "..")
        .collect::<Vec<_>>()
        .join("/")
}

/// Converts a raw archive path to a safe relative filesystem path.
pub(super) fn safe_relative_path(raw_path: &str) -> Result<PathBuf, io::Error> {
    let path = raw_path.replace('\\', "/");
    if path.starts_with('/')
        || path.starts_with("//")
        || (path.len() >= 2
            && path.as_bytes()[0].is_ascii_alphabetic()
            && path.as_bytes()[1] == b':')
    {
        return Err(io::Error::new(
            io::ErrorKind::PermissionDenied,
            "Refusing to extract an absolute archive path",
        ));
    }

    let mut relative = PathBuf::new();
    for component in path.split('/') {
        match component {
            "" | "." => {}
            ".." => {
                return Err(io::Error::new(
                    io::ErrorKind::PermissionDenied,
                    "Refusing to extract an archive path containing '..'",
                ));
            }
            component => relative.push(component),
        }
    }
    if relative.as_os_str().is_empty() {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "Archive entry has an empty path",
        ));
    }
    Ok(relative)
}

/// Tests a path against file and recursive directory selections.
pub(super) fn is_selected(path: &str, selected: &[(String, bool)]) -> bool {
    selected.is_empty()
        || selected.iter().any(|(selected_path, is_dir)| {
            path == selected_path || (*is_dir && is_descendant(path, selected_path))
        })
}

fn is_descendant(path: &str, directory: &str) -> bool {
    let directory = directory.trim_end_matches('/');
    path.strip_prefix(directory)
        .is_some_and(|suffix| suffix.starts_with('/'))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn normalizes_archive_paths() {
        assert_eq!(normalize("./docs/readme.txt"), "docs/readme.txt");
        assert_eq!(normalize("../outside.txt"), "outside.txt");
    }

    #[test]
    fn selects_directory_contents() {
        let selected = vec![("docs".to_owned(), true)];
        assert!(is_selected("docs/readme.txt", &selected));
        assert!(!is_selected("other.txt", &selected));
    }
}
