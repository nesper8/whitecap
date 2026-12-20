//! Builds the archive-entry context menu.

use gtk::gio;
use gtk::glib::variant::ToVariant;

pub(super) fn entry_menu(is_directory: bool) -> gio::Menu {
    let menu = gio::Menu::new();

    let open = gio::Menu::new();
    append_item(&open, "Open", "row.open", None);
    if !is_directory {
        append_item(&open, "Open With…", "row.open-with", None);
    }
    menu.append_section(None, &open);

    let archive = gio::Menu::new();
    append_item(&archive, "Extract…", "row.extract", Some("<Primary>e"));
    menu.append_section(None, &archive);

    let edit = gio::Menu::new();
    append_item(&edit, "Cut", "row.cut", Some("<Primary>x"));
    append_item(&edit, "Copy", "row.copy", Some("<Primary>c"));
    append_item(&edit, "Paste", "row.paste", Some("<Primary>v"));
    menu.append_section(None, &edit);

    let mutation = gio::Menu::new();
    append_item(&mutation, "Rename…", "row.rename", Some("F2"));
    append_item(&mutation, "Delete", "row.delete", None);
    menu.append_section(None, &mutation);

    menu
}

fn append_item(menu: &gio::Menu, label: &str, action: &str, accelerator: Option<&str>) {
    let item = gio::MenuItem::new(Some(label), Some(action));
    if let Some(accelerator) = accelerator {
        item.set_attribute_value("accel", Some(&accelerator.to_variant()));
    }
    menu.append_item(&item);
}
