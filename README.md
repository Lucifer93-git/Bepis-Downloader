# BepisDB Downloader V2 (Rust)

Original project: [BepisDB-downloader by 0AwsD0](https://github.com/0AwsD0/BepisDB-downloader). Updated by **LuC!f3r**.

The native Rust/egui version is now the primary development version and default branch. It is currently **alpha software**. The stable legacy Python r38 remains on [main](https://github.com/Lucifer93-git/Bepis-Downloader/tree/main).

## Windows

Get the Rust prerelease ZIP from [Releases](https://github.com/Lucifer93-git/Bepis-Downloader/releases), or development builds from [Actions](https://github.com/Lucifer93-git/Bepis-Downloader/actions). Extract the entire ZIP into one folder and launch `bepis-downloader.exe`. Firefox, Chrome or Edge must already be installed. The bundled Selenium Manager resolves drivers.

The Rust updater accepts newer matching Rust release ZIPs with GitHub SHA-256 digests. Keep the original executable name and bundled Selenium Manager together. Existing AppData settings are imported without modifying the Python INI.

## Source

```sh
cargo test
cargo run --release
cargo run -- --help
```

CLI example: `cargo run -- --ids 123,125-130 --route koikatsu --destination ./cards --headless`.

See [migration status](RUST-PARITY.md) for limitations. Windows CI compilation and unit tests are not a substitute for live browser and updater testing. Legacy source is retained for comparison.
