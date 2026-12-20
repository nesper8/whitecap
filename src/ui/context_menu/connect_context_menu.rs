//! Connects right-click gestures to archive-entry context menus.

use adw::prelude::*;
use gtk::gdk;
use gtk::gio;

use crate::ui::state::SharedState;

use super::{actions, menu};

/// Connects the archive contents list to per-entry right-click menus.
///
/// The menu follows the selection already present in the list, so an action
/// such as Extract or Delete can still operate on a multi-selection when the
/// user right-clicks one of its selected rows.
pub(in crate::ui) fn connect_context_menu(
    window: &adw::ApplicationWindow,
    overlay: &adw::ToastOverlay,
    state: &SharedState,
    list: &gtk::ListBox,
    archive_label: &gtk::Label,
    up_button: &gtk::Button,
) {
    let gesture = gtk::GestureClick::new();
    gesture.set_button(3);
    gesture.connect_pressed({
        let window = window.clone();
        let overlay = overlay.clone();
        let state = state.clone();
        let list = list.clone();
        let archive_label = archive_label.clone();
        let up_button = up_button.clone();
        move |_, _, x, y| {
            let Some(row) = list.row_at_y(y as i32) else {
                return;
            };
            if !row.is_selected() {
                list.unselect_all();
                list.select_row(Some(&row));
            }
            let Some(index) = row
                .widget_name()
                .strip_prefix("archive-entry-")
                .and_then(|index| index.parse::<usize>().ok())
            else {
                return;
            };
            let Some(entry) = state.borrow().visible_entries.get(index).cloned() else {
                return;
            };

            let menu = menu::entry_menu_widget(entry.is_dir);
            let popover = gtk::Popover::new();
            popover.set_has_arrow(false);
            popover.set_child(Some(&menu));
            popover.set_parent(&list);
            popover.set_pointing_to(Some(&gdk::Rectangle::new(x as i32, y as i32, 1, 1)));

            let action_group = gio::SimpleActionGroup::new();
            actions::add_menu_actions(
                &action_group,
                &window,
                &overlay,
                &state,
                &list,
                &entry,
                &archive_label,
                &up_button,
                entry.is_dir,
            );
            popover.insert_action_group("row", Some(&action_group));
            popover.popup();
        }
    });
    list.add_controller(gesture);
}
