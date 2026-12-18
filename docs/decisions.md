# Decisions

Each entry says what was chosen and why. `docs/goals.md` lists the acceptance criteria and the tests behind them.

## Open

None.

## Decided

### Library choice: rqrr 0.11 to decode, qrcode 0.14 to generate

rqrr 0.11 is pure Rust and takes luma through `PreparedImage::prepare_from_greyscale`, so the `img` feature (and the `image` crate) stays off. qrcode 0.14 generates with default features off and only `svg` enabled; its defaults pull `image`, which this library does not need.

### NSH version: 0.10.0

`nsh-core = "0.10.0"`, and CI installs the matching CLI (`NSH_VERSION: v0.10.0`). The pin moved from 0.4.0 to 0.5.0 on 2026-11-12, to 0.5.1 on 2026-11-16, to 0.6.0 on 2026-11-18, to 0.8.1 on 2026-12-08, to 0.9.0 on 2026-12-09, and to 0.10.0 on 2026-12-18, all with no source change.

### Platforms in scope: Apple, Android, Windows, Linux, web

Every platform answers the permission API now: Apple and Android bridge the OS prompt, web asks the Permissions API, and Windows and Linux report `granted`. Live frame sources arrive with the camera repo, through the `FrameSource` trait this repo defines.

## Reference: where vision-camera's code scanner lives

react-native-vision-camera's code scanner moved into its `react-native-vision-camera-barcode-scanner` package inside the same monorepo, cloned read-only at `.refs/react-native-vision-camera/packages/react-native-vision-camera-barcode-scanner`; `mrousavy/react-native-data-scanner` is the one-shot Apple alternative. That package path is the canonical location.
