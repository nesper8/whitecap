# Whitecap extraction bugfix report

Prepared 2026-12-24 from the repository source and local regression checks.

## Findings

### Extract button and context-menu action

The button was connected to its folder chooser, and the context-menu action used the same request flow. The button was not missing a click handler. Before the fix, the completion callback called `extract_with_password` synchronously on GTK's main thread. While a large or slow archive was being extracted, GTK could not repaint the window or process input, making the action look stuck. The success toast also appeared only after extraction finished.

An empty row selection is intentionally treated as “extract the whole archive.” The code already supported that behavior; it is now covered by a regression test.

Extraction now runs on a worker thread. The GTK thread checks for completion and displays the result, and a guard prevents a second extraction from starting while one is active.

### Dropping an archive onto Whitecap

This failure is confirmed by the exact error in the screenshot. While loading an archive, the listing code called libarchive's data-reading function for every entry. Some ZIPs contain explicit folder records. Those records have no decompressed file payload, and libarchive returns `Can't decompress an entry marked as a directory` when asked to read one. The archive therefore failed to load before Whitecap could show its contents.

The loader now skips data for directory records. A regression test creates a ZIP with an explicit folder record and a file inside it, then checks both listing and full extraction.

### Application crash

The exact cause of the reported process crash is **not confirmed**. No relevant crash dump or journal entry was available, and the crash was not reproduced in a running GUI. Synchronous extraction explains a frozen or apparently unresponsive window, but does not by itself prove why a process exited. The directory-record error above is a recoverable archive-loading error, not evidence of a crash.

The extraction worker-thread change reduces UI blocking and is a fix for the confirmed responsiveness problem. It should not be described as a proven fix for a native crash without a reproducible crash or diagnostic log.

## Verification

- `cargo test --locked`: 15 passed, 0 failed.
- `cargo fmt --all -- --check`: passed.
- `cargo build --release --locked`: passed.
- The exact file-manager drag was not replayed in the live GUI. The directory-record case was reproduced in the archive regression test.
