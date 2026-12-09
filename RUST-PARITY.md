# Rust migration status — alpha.4

Original project by 0AwsD0. Updated by LuC!f3r.

Alpha.1 and alpha.2 Windows CI builds passed. Alpha.3 adds native Windows icon, a Rust-only semantic-version update checker and verified ZIP installation with rollback attempt, command-line arguments, atomic settings, no-overwrite atomic card saving, staging exclusion and PNG end-marker checks. The updater only accepts rust-v tags with matching GitHub asset SHA-256 digest; alpha.4 adds gated prerelease publishing. Python r38 remains on main.

Implemented in source, Windows compilation and seven unit tests passed for alpha.3; pending live browser validation: all r38 GUI download modes, filters, browser options, pre-scan, recursion, pacing, logs, progress, failed IDs, notification, settings, history and header. Automatic driver management uses bundled native Selenium Manager. Visible retained browsers keep their isolated staging directory; closed sessions clean it. CLI is a new argument-based interface, not the exact old interactive menu. Text-field context menu operates on whole fields; selected-text keyboard shortcuts remain available. Update installation requires the portable executable name and Windows PowerShell; rollback is best effort, not a guarantee. PNG checks validate signature and IEND, not every chunk CRC. No Download Queue.

Run cargo test, cargo run --release, or cargo run -- --help. Windows CI package contains the native executable and Selenium Manager. Test Firefox/Chrome/Edge visible and headless, actual BepisDB card/scene/clothing and listing pages, notifications, retained browser, settings, update and rollback before stable replacement. Rust is now the default branch; Python r38 remains on main.
