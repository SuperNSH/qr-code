# nsh-qr-code

Decode and generate QR codes for [Native Shell](https://nsh.dev) apps, in Rust and in TSX, with stable error codes an app can match on.

What it does:

- Decodes every QR code in one luma frame: bytes, lossy text, error-correction level, version and corners. A still image decodes the same way once it is a luma frame.
- Generates QR codes as a module matrix or an SVG with a quiet zone, picking the error-correction level by payload length when the caller does not: High up to 255 bytes, Medium up to 1071, Low above.
- Scans one code at a time over a `FrameSource`: `stop` resolves the scan with `ERR_QR_CANCELLED`, a timeout ends it with `ERR_QR_TIMEOUT`, and a second concurrent scan gets `ERR_QR_ALREADY_RUNNING`. Each call resolves exactly once.
- Bridges camera permission on Apple and Android, asks the web's Permissions API, and reports `granted` where the platform has no prompt (Windows, Linux).

No code in this repo captures frames. The `FrameSource` trait is the seam, and the camera repo ([SuperNSH/nsh-camera](https://github.com/SuperNSH/nsh-camera)) implements it for live capture. Until a backend registers a frame source, a scan answers `ERR_QR_UNSUPPORTED`. The tests scan fake frame sources.

`docs/parity.md` lists every reference API and what it does here. `docs/decisions.md` says why each choice was made.

## Install

In the app's directory:

```sh
nsh add nsh-qr-code
```

Needs NSH 0.11.0 or later.

The TSX imports are `nsh-qr-code`, `nsh-qr-code/rust` and `nsh-qr-code/memory`.

## Try the demo

The demo in `examples/demo` generates a QR code, rasterizes it to a grayscale frame, and decodes it again through the memory backend, so it needs no camera. Open it on the web at https://supernsh.github.io/qr-code/, or download a build of the latest `master`:

| Platform | Download |
|---|---|
| macOS (Apple silicon) | [qr-code-demo-macos-arm64.zip](https://github.com/SuperNSH/qr-code/releases/latest/download/qr-code-demo-macos-arm64.zip) |
| macOS (Intel) | [qr-code-demo-macos-x86_64.zip](https://github.com/SuperNSH/qr-code/releases/latest/download/qr-code-demo-macos-x86_64.zip) |
| Linux x86_64 | [qr-code-demo-linux-x86_64.tar.gz](https://github.com/SuperNSH/qr-code/releases/latest/download/qr-code-demo-linux-x86_64.tar.gz) |
| Linux arm64 | [qr-code-demo-linux-arm64.tar.gz](https://github.com/SuperNSH/qr-code/releases/latest/download/qr-code-demo-linux-arm64.tar.gz) |
| Windows x86_64 | [qr-code-demo-windows-x86_64.zip](https://github.com/SuperNSH/qr-code/releases/latest/download/qr-code-demo-windows-x86_64.zip) |
| Windows arm64 | [qr-code-demo-windows-arm64.zip](https://github.com/SuperNSH/qr-code/releases/latest/download/qr-code-demo-windows-arm64.zip) |
| iOS simulator | [qr-code-demo-ios-simulator.zip](https://github.com/SuperNSH/qr-code/releases/latest/download/qr-code-demo-ios-simulator.zip) |
| Android (arm64) | [qr-code-demo-android.apk](https://github.com/SuperNSH/qr-code/releases/latest/download/qr-code-demo-android.apk) |
| Web (static site) | [qr-code-demo-web.tar.gz](https://github.com/SuperNSH/qr-code/releases/latest/download/qr-code-demo-web.tar.gz) |

- **macOS:** the app is signed ad hoc, not notarized, and needs macOS 14 or later. Clear the browser quarantine before opening it: `xattr -dr com.apple.quarantine <the unzipped .app>`.
- **iOS simulator:** an arm64 simulator build, so it needs Xcode with an iOS simulator runtime on an Apple silicon Mac. Unzip and install it on a booted simulator with `xcrun simctl install booted <the unzipped .app>`, or drag the `.app` onto the simulator window.

## Install and use it in Rust

Add the crate to `Cargo.toml`:

```toml
[dependencies]
nsh-qr-code = "0.4"
```

```rust
use nsh_qr_code::{decode_frame, generate, GenerateOptions, QrScanner, ScanOptions};

fn draw(payload: &[u8]) -> String {
    let matrix = generate(payload, &GenerateOptions::default()).expect("the payload fits");
    matrix.to_svg()
}

async fn scan(scanner: &QrScanner) -> Result<String, nsh_qr_code::QrError> {
    let code = scanner.scan(&ScanOptions::default()).await?;
    Ok(code.text)
}
```

Match on `error.code()` for the cases an app handles, such as `ERR_QR_PERMISSION_DENIED`, `ERR_QR_TIMEOUT` or `ERR_QR_UNSUPPORTED`. `decode_frame` returns every code in a frame; `scan` returns the first one.

## Install and use it in TSX

After `nsh add nsh-qr-code`, import as below. From a local checkout instead, add a path dependency in the app's `nsh.json`:

```json
{
  "name": "My app",
  "id": "com.example.app",
  "version": "0.1.0",
  "build": 1,
  "entry": "App.tsx",
  "dependencies": {
    "nsh-qr-code": { "path": "path/to/qr-code" }
  }
}
```

```tsx
import { asQrError, decodeFrame, generate } from "nsh-qr-code";
import { rustBackend } from "nsh-qr-code/rust";

const matrix = await generate("https://nsh.dev");
console.log(matrix.toSvg(), matrix.version, matrix.ecLevel);

// `frame` is a luma frame from a camera source.
const codes = await decodeFrame(frame);

// The native scanner answers ERR_QR_UNSUPPORTED until a camera source is registered.
rustBackend().scan({ timeoutMs: 10000 }).then(
  (code) => console.log(code.text),
  (error: unknown) => console.log(asQrError(error).code),
);
```

`rustBackend()` is the native scanner and permission bridge; it answers `ERR_QR_UNSUPPORTED` until a camera source is registered. `memoryBackend()` is the scriptable one for tests and demos, with `fakeFrameSource()` to feed frames. `new QrScanner({ backend })` runs the same scan loop over any `QrBackend` that supplies a `FrameSource`. `examples/demo` uses the memory backend and a fake frame source to draw and read back a code without a camera. `examples/tsx-app` holds the TSX example and `nsh test` suite, and `examples/rust-app` holds the Rust example and headless test.

## Platforms

| Platform | Permission bridge | Frames | Status |
|---|---|---|---|
| iOS, macOS | `AVCaptureDevice` through `objc2-av-foundation` | `FrameSource` from the camera repo | Builds in CI |
| Android | `Context.checkSelfPermission` over JNI | `FrameSource` from the camera repo | Builds in CI |
| Windows | no prompt: reports `granted`; the app manifest owns camera access | `FrameSource` from the camera repo | Builds in CI |
| Linux | no camera permission API: reports `granted` | `FrameSource` from the camera repo | Builds in CI |
| Web | the Permissions API through `web-sys` | `FrameSource` from the camera repo | Builds in CI |

The crate declares `NSCameraUsageDescription` for iOS and macOS and `android.permission.CAMERA` for Android, so `nsh add` writes them into the app. Set `ios.infoPlist.NSCameraUsageDescription` in the app's `nsh.json` to change the iOS wording.

Decoding and generation are platform-independent Rust: they compile for every target CI checks, including wasm. No scan has run on a real device or camera in CI; the tests use `FakeBackend`, `FakeFrameSource`, the memory backend and fake frame sources.

Limits:

- **A timeout frees the gate but does not dismiss anything on screen.** `ScanOptions.timeout` (`timeoutMs` in TSX) ends the call with `ERR_QR_TIMEOUT` and the next scan may start. The frame source is cancelled; the camera itself is the camera repo's.
- **`stop` reports whether a scan was running.** It returns `true` after cancelling one and `false` when none was running.
- **A frame with no code is not an error.** `decode_frame` returns an empty vector, and `scan` keeps pulling frames until one carries a code or the source ends.
- **A code that is found but cannot be read is `ERR_QR_DECODE_FAILED`.** A scan keeps going past that frame.
- **Non-UTF-8 payloads keep their bytes.** `DecodedQr.text` is lossy; `DecodedQr.bytes` is verbatim.

## Layout

- `src/`: the Rust crate and native module — API in `lib.rs`, `options.rs`, `error.rs`, `backend.rs`, `frame.rs`, `generate.rs`, `decode.rs`, `scanner.rs`, `fake.rs`, `native.rs`, and platform bridges under `src/platform/`.
- `tsx/`: the TypeScript module (`index.ts`, `scanner.ts`, `generate.ts`, `decode.ts`, `frames.ts`, `errors.ts`, `options.ts`, `backend.ts`, `hooks.ts`, `rust.ts`, `memory.ts`).
- `tests/`: Rust integration tests (`scanner.rs`, `generate.rs`, `decode.rs`, `frames.rs`, `errors.rs`).
- `examples/demo/`: NSH demo app packaged for all nine targets.
- `examples/tsx-app/`: TSX example and pure `nsh test` suite.
- `examples/rust-app/`: Rust example and `nsh_testing::Headless` test.
- `docs/`: `brief.md`, `goals.md`, `decisions.md`, `parity.md`.

## What CI does, and what it does not

CI runs on every push to `master` and on pull requests:

- **Format**: `cargo fmt --all -- --check` for the root crate and `examples/rust-app`.
- **Rust** on Linux, macOS and Windows: Clippy with `-D warnings` over all targets and the test suite for `nsh-qr-code` and `examples/rust-app`.
- **Package**: `scripts/publish-crates.sh verify` and `scripts/check-nsh-add.sh`, which installs the packaged `.crate` into a fresh TSX app with `nsh add --path`, checks all three exports, and checks that a misspelled import fails.
- **Cross-check** for iOS, the iOS simulator, Android and wasm: Clippy for each target, which compiles each platform's code. The two iOS targets run in the macOS leg of the Rust job.
- **TypeScript**: `nsh check`, `nsh build` with no warnings, and `nsh test` in `examples/tsx-app`, plus `nsh check` in `examples/demo`.
- **Demo**, on `master` only (or manual dispatch with `demo: true`): NSH 0.11.0 is installed with its official installer, `examples/demo` is packaged for macOS, Linux and Windows (x86_64 and arm64), the iOS simulator, Android and web, and the `latest` release is replaced with those nine builds.
- **Pages**, on `master` only: the demo's web build is deployed to GitHub Pages at https://supernsh.github.io/qr-code/.

CI does **not** capture a camera frame, run on a device or simulator, or show a real camera permission prompt. The decoders, generators and scanner are tested headlessly; the platform permission bridges compile for their targets.

## Development

Nothing builds on a developer's machine. Compile, test and package in CI, and read the results with `gh run`. `cargo fmt` is the only local command the repo expects.

## License

MIT, as in [LICENSE](LICENSE).
