//! Builds the archive-entry context menu.

use gtk::prelude::*;

/// Builds a content-sized context-menu widget without a scrolling viewport.
pub(super) fn entry_menu_widget(is_directory: bool) -> gtk::Box {
    let menu = gtk::Box::new(gtk::Orientation::Vertical, 0);

    append_button(&menu, "Open", "row.open", None);
    if !is_directory {
        append_button(&menu, "Open With…", "row.open-with", None);
    }

    append_separator(&menu);
    append_button(&menu, "Extract…", "row.extract", Some("Ctrl+E"));

    append_separator(&menu);
    append_button(&menu, "Cut", "row.cut", Some("Ctrl+X"));
    append_button(&menu, "Copy", "row.copy", Some("Ctrl+C"));
    let paste = append_button(&menu, "Paste", "row.paste", Some("Ctrl+V"));
    paste.set_sensitive(false);

    append_separator(&menu);
    append_button(&menu, "Rename…", "row.rename", Some("F2"));
    append_button(&menu, "Delete", "row.delete", None);

    menu
}

fn append_separator(menu: &gtk::Box) {
    menu.append(&gtk::Separator::new(gtk::Orientation::Horizontal));
}

fn append_button(
    menu: &gtk::Box,
    label: &str,
    action_name: &str,
    accelerator: Option<&str>,
) -> gtk::Button {
    let row = gtk::Box::new(gtk::Orientation::Horizontal, 12);
    row.set_hexpand(true);

    let name = gtk::Label::new(Some(label));
    name.set_halign(gtk::Align::Start);
    name.set_hexpand(true);
    row.append(&name);

    if let Some(accelerator) = accelerator {
        let shortcut = gtk::Label::new(Some(accelerator));
        shortcut.add_css_class("dim-label");
        shortcut.set_halign(gtk::Align::End);
        row.append(&shortcut);
    }

    let button = gtk::Button::builder()
        .child(&row)
        .hexpand(true)
        .has_frame(false)
        .build();
    button.add_css_class("flat");
    button.set_action_name(Some(action_name));
    menu.append(&button);
    button
}
