//! Renders the current directory and updates navigation state.

use adw::prelude::*;

use crate::ui::{
    archive_contents::entries_in_directory, archive_row::archive_entry_row, state::SharedState,
};

/// Builds the markup for the location breadcrumb.
///
/// Folder names are Pango links, while separators remain plain text.
pub(crate) fn location_markup(archive_name: &str, current_directory: &str) -> String {
    let archive_name = gtk::glib::markup_escape_text(archive_name);
    let mut markup = archive_name.to_string();

    if current_directory.is_empty() {
        markup.push_str(" /");
        return markup;
    }

    let folders: Vec<&str> = current_directory
        .split('/')
        .filter(|folder| !folder.is_empty())
        .collect();

    markup.push_str(" / ");
    for (index, folder) in folders.iter().enumerate() {
        if index > 0 {
            markup.push_str(" / ");
        }
        let folder = gtk::glib::markup_escape_text(folder);
        markup.push_str(&format!(
            "<a href=\"whitecap-breadcrumb:{index}\">{folder}</a>"
        ));
    }
    markup
}

/// Connects folder links in the location breadcrumb to directory navigation.
pub(crate) fn connect_location_breadcrumb(
    label: &gtk::Label,
    state: &SharedState,
    list: &gtk::ListBox,
    up_button: &gtk::Button,
) {
    let state = state.clone();
    let list = list.clone();
    let up_button = up_button.clone();

    label.connect_activate_link(move |label, uri| {
        let Some(index) = uri
            .strip_prefix("whitecap-breadcrumb:")
            .and_then(|index| index.parse::<usize>().ok())
        else {
            return gtk::glib::Propagation::Proceed;
        };

        let archive_name = {
            let mut state = state.borrow_mut();
            let folders: Vec<&str> = state
                .current_directory
                .split('/')
                .filter(|folder| !folder.is_empty())
                .collect();
            let Some(target) = folders.get(..=index) else {
                return gtk::glib::Propagation::Proceed;
            };
            state.current_directory = target.join("/");
            state
                .archive_path
                .as_deref()
                .map(super::archive_name::location_name)
                .unwrap_or_else(|| "Archive".to_owned())
        };
        render_directory(&state, &list, &label, &up_button, &archive_name);
        gtk::glib::Propagation::Stop
    });
}

/// Rebuilds list rows and updates the location and parent-folder controls.
pub(crate) fn render_directory(
    state: &SharedState,
    list: &gtk::ListBox,
    location_label: &gtk::Label,
    up_button: &gtk::Button,
    archive_name: &str,
) {
    let (current_directory, visible_entries) = {
        let state = state.borrow();
        let current_directory = state.current_directory.clone();
        let visible_entries = entries_in_directory(&state.entries, &current_directory);
        (current_directory, visible_entries)
    };

    while let Some(child) = list.first_child() {
        list.remove(&child);
    }
    for (index, entry) in visible_entries.iter().enumerate() {
        list.append(&archive_entry_row(index, entry, state, list));
    }

    location_label.set_markup(&location_markup(archive_name, &current_directory));
    up_button.set_sensitive(!current_directory.is_empty());
    state.borrow_mut().visible_entries = visible_entries;
}

#[cfg(test)]
mod tests {
    use super::location_markup;

    #[test]
    fn breadcrumb_links_only_folder_names() {
        let markup = location_markup("archive.zip", "bin/tools");

        assert_eq!(
            markup,
            "archive.zip / <a href=\"whitecap-breadcrumb:0\">bin</a> / \
             <a href=\"whitecap-breadcrumb:1\">tools</a>"
        );
        assert!(!markup.contains(" / </"));
    }

    #[test]
    fn breadcrumb_escapes_archive_and_folder_names() {
        let markup = location_markup("a<&>.zip", "bin<&>");

        assert!(markup.contains("a&lt;&amp;&gt;.zip"));
        assert!(markup.contains("bin&lt;&amp;&gt;"));
    }
}
