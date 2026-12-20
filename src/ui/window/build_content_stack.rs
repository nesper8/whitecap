//! Builds the welcome page and archive contents list stack.

use adw::prelude::*;

use crate::ui::archive_row::archive_column_header;

const CONTENT_MARGIN: i32 = 8;

/// Builds the welcome page, loading indicator, and archive contents list.
pub(super) fn build_content_stack(
    search: &gtk::SearchEntry,
) -> (gtk::Stack, gtk::ListBox, gtk::ProgressBar) {
    let stack = gtk::Stack::new();
    stack.set_transition_type(gtk::StackTransitionType::Crossfade);
    stack.set_vexpand(true);
    stack.set_hexpand(true);

    let welcome = adw::StatusPage::builder()
        .icon_name("package-x-generic-symbolic")
        .title("Open an archive")
        .description(concat!(
            "Drop an archive onto the location bar to open it.\n\n",
            "Editing and extraction: ZIP, 7z, and TAR.\n",
            "Viewing and extraction only: RAR, AR, CAB, CPIO, ISO9660, LHA,\n",
            "mtree, WARC, XAR, RPM, and other libarchive formats."
        ))
        .build();
    stack.add_named(&welcome, Some("welcome"));

    let loading_box = gtk::Box::new(gtk::Orientation::Vertical, 12);
    loading_box.set_hexpand(true);
    loading_box.set_vexpand(true);
    loading_box.set_halign(gtk::Align::Center);
    loading_box.set_valign(gtk::Align::Center);
    let loading_label = gtk::Label::new(Some("Loading archive…"));
    loading_label.add_css_class("title-2");
    let progress = gtk::ProgressBar::new();
    progress.set_show_text(true);
    progress.set_width_request(320);
    progress.set_text(Some("Loading…"));
    loading_box.append(&loading_label);
    loading_box.append(&progress);
    stack.add_named(&loading_box, Some("loading"));

    let list = gtk::ListBox::new();
    list.set_selection_mode(gtk::SelectionMode::Multiple);
    list.set_activate_on_single_click(false);
    list.set_show_separators(true);
    list.set_vexpand(true);
    list.set_filter_func({
        let search = search.clone();
        move |row| {
            let query = search.text().to_string().to_lowercase();
            if query.is_empty() {
                return true;
            }
            row.child()
                .and_then(|child| child.downcast::<gtk::Box>().ok())
                .and_then(|line| line.first_child())
                .and_then(|icon| icon.next_sibling())
                .and_then(|child| child.downcast::<gtk::Label>().ok())
                .is_some_and(|label| label.text().to_lowercase().contains(&query))
        }
    });
    let scrolled = gtk::ScrolledWindow::builder()
        .child(&list)
        .hscrollbar_policy(gtk::PolicyType::Never)
        .vexpand(true)
        .build();
    let contents = gtk::Box::new(gtk::Orientation::Vertical, 0);
    contents.set_margin_start(CONTENT_MARGIN);
    contents.set_margin_end(CONTENT_MARGIN);
    contents.append(&archive_column_header());
    contents.append(&gtk::Separator::new(gtk::Orientation::Horizontal));
    contents.append(&scrolled);
    stack.add_named(&contents, Some("contents"));

    (stack, list, progress)
}
