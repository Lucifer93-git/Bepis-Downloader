# Rust migration status

Original project by 0AwsD0. Updated by LuC!f3r.

This is a native Rust development port using egui/eframe, not a Python wrapper. The legacy Python files remain for comparison; stable Python r38 remains on main. No release is published by the Rust workflow.

Initial alpha.1 Windows build passed. The following are implemented in source, pending Windows end-to-end verification:
- Numeric card/scene IDs, ascending/descending ranges, de-duplication.
- Koikatsu/AI-HS2 listings, manual filters, User Page and hidden flags, clothing/scene filters.
- Browser WebDriver protocol, Firefox/Chrome/Edge preferences, headless and visible modes.
- Two-pass pre-scan, pagination and recursive filename skipping.
- Rendered download button selection, hover and click, expected PNG signature verification, idle/absolute timeout, 3/5-second pacing.
- Live status, counts, progress, collapsible raw log and per-job reset.
- Open folder, failed ID clipboard/export, notifications, per-game paths, recent URLs.
- Import r38 INI into separate Rust JSON settings, proportional header and original assets.

Not yet at r38 parity:
- Alpha.2 adds bundled standalone Selenium Manager for automatic driver acquisition; manual driver override remains. Real-browser validation pending.
- Full Windows self-update installation (currently Rust-only release check).
- Alpha.2 isolates browser writes in a per-job workspace and verifies copied PNG signatures again at completion. Workspace is cleaned when the browser closes; retained visible sessions keep their workspace to avoid deleting active downloads. Runtime validation pending.
- Legacy CLI parity and native application icon packaging not yet implemented.
- Verify browser session retention, download filenames, dynamic pagination, hover controls, context menus, settings migration and notification delivery on real Windows.
- No Download Queue; intentionally separate scope.

Build: cargo test; cargo run --release. On Windows install the selected browser. The CI package includes native Selenium Manager; source builds can install Selenium Manager on PATH or configure a matching driver. Rust workflow builds a development artifact only; do not treat it as a stable replacement until parity tests pass.
