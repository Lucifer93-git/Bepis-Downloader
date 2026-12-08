# BepisDB Downloader V2 (Rust)

Original project: [BepisDB-downloader by 0AwsD0](https://github.com/0AwsD0/BepisDB-downloader). Updated by **LuC!f3r**.

Native Rust/egui development branch. Stable Python r38 remains on [main](https://github.com/Lucifer93-git/Bepis-Downloader/tree/main). See [migration status](RUST-PARITY.md). Windows development ZIP is available from the Rust Windows validation workflow's artifacts once the build passes. Extract the complete package together. Install Firefox, Chrome or Edge; Selenium Manager resolves drivers automatically.

Source: cargo test; cargo run --release. CLI: cargo run -- --help. Example: cargo run -- --ids 123,125-130 --route koikatsu --destination ./cards --headless.

No stable Rust release yet. Existing AppData settings imported without modifying the Python INI. Legacy source retained for comparison.
