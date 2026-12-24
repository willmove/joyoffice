# GPUI components and assets

JoyOffice uses [GPUI Kit 1.1.0](https://github.com/longbridge/gpui-kit/tree/v1.1.0)
with Base, Component, Component Macros and Kit Assets 1.1.0 (Apache-2.0).
The assets include Lucide 1.43.0 icons under the bundled ISC/MIT notices.
The file watcher uses notify 9.0.1 and xxhash-rust 0.8.21 (BSL-1.0).
The exact registry versions and checksums are in Cargo.lock.

The desktop backend is [GPUI 0.3.0](https://github.com/zed-industries/gpui/tree/531fd5df2f7fb9c6f8406f885c5254dfa5755ba9)
(Apache-2.0). Kit also uses gpui-pre-macros 0.3.16, adapted from
[Zed](https://github.com/zed-industries/zed/tree/344bcda06a42124147911e689684d48a8853ef6b/crates/gpui_macros).
The two reviewed macro adaptations are pinned in scripts/gpui_pre_reviewed_deviations.json.

JoyOffice modifies the Apache-2.0 gpui_platform_linux 0.3.0 sources in
`third-party/gpui_platform_linux`. The original registry archive has SHA-256
`661f1ddbc3dd778f083f4bdffc931dfc13ad02c6d4c1b6b434c4b85dbcf12f51`.
In `src/linux/x11/client.rs` and `src/linux/x11/window.rs`, XIM focus, caret
and reset operations wait for input context creation. Windows without a text
input handler receive keys directly so that an IME cannot consume slideshow
shortcuts. The original license is retained. The source check pins both
modified files, compares all other build inputs to the archive, and compares
the registry sources to the release commit.

See [the migration record](../../docs/joyoffice/GPUI-KIT-1.1.0-UPGRADE.md)
for the source checks and validation scope.
