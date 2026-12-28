# Changelog

## [0.6.0] - 2026-12-28

- **Breaking:** the camera usage description, entitlement and Android permission are declared only with the new `camera` feature. An app that asks for the camera must set `"features": ["camera"]` for `nsh-qr-code` in `nsh.json`, or the `camera` feature in Cargo. Without it the request fails with the new `ERR_QR_NOT_DECLARED`.
- **Breaking:** the scan result has the new fields `eci`, `gs1`, `application_indicator` and `structured_append`.
- New: `register_frame_source` and `unregister_frame_source` (TSX `registerFrameSource` and `unregisterFrameSource`) feed the default scanner. Live scanning from a camera still needs a frame source; one for `nsh-camera` follows in a later release.
- Decoding reads GS1, FNC1, ECI, structured append and white-on-black codes. `text` follows the code's charset.
- Generation never stores UTF-8 as Kanji, and TSX accepts every payload Rust accepts.
- Android asks through NSH's permission prompt, and a camera never asked for reads as undetermined.
- Linux reads access to the camera devices, or asks the camera portal in a Flatpak or Snap. Windows reads the camera privacy settings. Both used to answer granted.
- Web: a refused request answers `denied` instead of failing, and no camera is `ERR_QR_UNSUPPORTED`.
- macOS: a request without a usage description fails instead of ending the app.
- Scans honor `stop` and timeouts on every platform, a malformed frame ends the scan, and decoding runs off the engine thread. A permission request that gets no answer fails with `ERR_QR_TIMEOUT` after five minutes.
- The macOS and iOS simulator jobs' commands passed locally on 2026-12-28 while GitHub's macOS runners were busy.

## [0.5.0] - 2026-12-27

- Require NSH 0.11.1.

## [0.4.1] - 2026-12-24

- Pin `wasm-bindgen = "=0.2.129"`, `wasm-bindgen-futures = "=0.4.79"`, `js-sys = "=0.3.106"`, and `web-sys = "=0.3.106"` to match the NSH 0.11.0 web CLI.

## [0.4.0] - 2026-12-24

- Require NSH 0.11.0.

## [0.3.0] - 2026-12-18

- Require NSH 0.10.1.

## [0.2.0] - 2026-12-09

- Require NSH 0.9.
- CI run [48341552153](https://github.com/SuperNSH/qr-code/actions/runs/48341552153) passed every Linux, Windows, Android and web job; with GitHub's macOS runners unavailable, the macOS and iOS jobs' commands passed locally on 2026-12-09.

## [0.1.0] - 2026-11-24

- First release on crates.io.
