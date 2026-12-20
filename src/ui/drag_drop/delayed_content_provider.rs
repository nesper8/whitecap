//! Defers archive extraction until the receiving file manager requests drag data.

use std::{
    future::Future,
    pin::Pin,
    sync::{Arc, Mutex},
    task::{Context, Poll, Waker},
};

use gdk::subclass::prelude::*;
use gio::prelude::*;
use gtk::{gdk, gio, glib};

use crate::archive;

struct Completion {
    result: Option<Result<(), String>>,
    waker: Option<Waker>,
}

/// Holds the destination files for one outgoing drag and its worker result.
pub(super) struct PendingDragExport {
    directory: tempfile::TempDir,
    uri_list: Vec<u8>,
    completion: Mutex<Completion>,
}

impl PendingDragExport {
    /// Creates an export whose temporary directory is kept alive by the drag.
    pub(super) fn new(directory: tempfile::TempDir, uri_list: Vec<u8>) -> Arc<Self> {
        Arc::new(Self {
            directory,
            uri_list,
            completion: Mutex::new(Completion {
                result: None,
                waker: None,
            }),
        })
    }

    /// Extracts the archive selection without blocking the GTK main thread.
    pub(super) fn start(
        export: &Arc<Self>,
        archive_path: std::path::PathBuf,
        selected: Vec<(String, bool)>,
        password: Option<String>,
    ) {
        let export = export.clone();
        let destination = export.directory.path().to_path_buf();
        std::thread::spawn(move || {
            let result = archive::extract_with_password(
                &archive_path,
                &destination,
                &selected,
                password.as_deref(),
            )
            .map(|_| ())
            .map_err(|error| error.to_string());
            let waker = {
                let mut completion = export
                    .completion
                    .lock()
                    .expect("drag export completion lock was poisoned");
                completion.result = Some(result);
                completion.waker.take()
            };
            if let Some(waker) = waker {
                waker.wake();
            }
        });
    }
}

struct ExtractionFuture {
    export: Arc<PendingDragExport>,
}

impl Future for ExtractionFuture {
    type Output = Result<(), String>;

    fn poll(self: Pin<&mut Self>, context: &mut Context<'_>) -> Poll<Self::Output> {
        let mut completion = self
            .export
            .completion
            .lock()
            .expect("drag export completion lock was poisoned");
        if let Some(result) = &completion.result {
            return Poll::Ready(result.clone());
        }
        completion.waker = Some(context.waker().clone());
        Poll::Pending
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
                ExtractionFuture {
                    export: export.clone(),
                }
                .await
                .map_err(|error| glib::Error::new(gio::IOErrorEnum::Failed, &error))?;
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

/// Builds a content provider that waits for background extraction at drop time.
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
