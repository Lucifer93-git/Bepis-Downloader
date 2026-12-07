# Rust migration status

Original project by 0AwsD0. Updated by LuC!f3r.

This is a native Rust development port using egui/eframe, not a Python wrapper. The legacy Python files remain for comparison; stable Python r38 remains on main. No release is published by the Rust workflow.

Implemented in source, pending compilation and Windows end-to-end verification:
- Numeric card/scene IDs, ascending/descending ranges, de-duplication.
- Koikatsu/AI-HS2 listings, manual filters, User Page and hidden flags, clothing/scene filters.
- Browser WebDriver protocol, Firefox/Chrome/Edge preferences, headless and visible modes.
- Two-pass pre-scan, pagination and recursive filename skipping.
- Rendered download button selection, hover and click, expected PNG signature verification, idle/absolute timeout, 3/5-second pacing.
- Live status, counts, progress, collapsible raw log and per-job reset.
- Open folder, failed ID clipboard/export, notifications, per-game paths, recent URLs.
- Import r38 INI into separate Rust JSON settings, proportional header and original assets.

Not yet at r38 parity:
- Automated browser driver acquisition (currently install matching geckodriver/chromedriver/msedgedriver or select executable).
- Full Windows self-update installation (currently Rust-only release check).
- Partial-file cleanup/recovery and post-job verification require additional implementation and testing.
- Legacy CLI parity and native application icon packaging not yet implemented.
- Verify browser session retention, download filenames, dynamic pagination, hover controls, context menus, settings migration and notification delivery on real Windows.
- No Download Queue; intentionally separate scope.

Build: cargo test; cargo run --release. On Windows install the selected browser and matching driver. Configure driver path or PATH. Rust workflow builds a development artifact only; do not treat it as a stable replacement until parity tests pass.
