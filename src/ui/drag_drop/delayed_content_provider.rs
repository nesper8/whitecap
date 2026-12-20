//! Provides extracted archive files to the receiving file manager.

use std::{
    future::Future,
    pin::Pin,
    sync::{Arc, Mutex},
};

use gdk::subclass::prelude::*;
use gio::prelude::*;
use gtk::{gdk, gio, glib};

/// Holds the destination files for one outgoing drag.
pub(super) struct PendingDragExport {
    directory: tempfile::TempDir,
    uri_list: Vec<u8>,
}

impl PendingDragExport {
    /// Creates an export whose temporary directory is kept alive by the drag.
    pub(super) fn new(directory: tempfile::TempDir, uri_list: Vec<u8>) -> Arc<Self> {
        Arc::new(Self {
            directory,
            uri_list,
        })
    }
}

mod imp {
    use super::*;

    #[derive(Default)]
    pub struct DelayedContentProvider {
        pub(super) export: Mutex<Option<Arc<PendingDragExport>>>,
    }

    #[glib::object_subclass]
    impl ObjectSubclass for DelayedContentProvider {
        const NAME: &'static str = "WhitecapDelayedContentProvider";
        type Type = super::DelayedContentProvider;
        type ParentType = gdk::ContentProvider;
    }

    impl ObjectImpl for DelayedContentProvider {}

    impl ContentProviderImpl for DelayedContentProvider {
        fn formats(&self) -> gdk::ContentFormats {
            gdk::ContentFormats::new(&["text/uri-list"])
        }

        fn storable_formats(&self) -> gdk::ContentFormats {
            self.formats()
        }

        fn write_mime_type_future(
            &self,
            mime_type: &str,
            stream: &gio::OutputStream,
            io_priority: glib::Priority,
        ) -> Pin<Box<dyn Future<Output = Result<(), glib::Error>> + 'static>> {
            let export = self.export.lock().ok().and_then(|export| export.clone());
            let mime_type = mime_type.to_owned();
            let stream = stream.clone();
            Box::pin(async move {
                if mime_type != "text/uri-list" {
                    return Err(glib::Error::new(
                        gio::IOErrorEnum::NotSupported,
                        "Whitecap only provides text/uri-list drag data",
                    ));
                }
                let Some(export) = export else {
                    return Err(glib::Error::new(
                        gio::IOErrorEnum::Failed,
                        "The archive drag export is no longer available",
                    ));
                };
                let _directory = export.directory.path();
                stream
                    .write_all_future(export.uri_list.clone(), io_priority)
                    .await
                    .map(|_| ())
                    .map_err(|(_, error)| error)
            })
        }
    }
}

glib::wrapper! {
    pub struct DelayedContentProvider(ObjectSubclass<imp::DelayedContentProvider>)
        @extends gdk::ContentProvider;
}

/// Builds a content provider for an already materialized drag export.
pub(super) fn content_provider(export: Arc<PendingDragExport>) -> gdk::ContentProvider {
    let provider: DelayedContentProvider = glib::Object::new();
    provider
        .imp()
        .export
        .lock()
        .expect("drag provider lock was poisoned")
        .replace(export);
    provider.upcast()
}
