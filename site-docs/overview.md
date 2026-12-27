---
title: Overview & Installation
summary: Decode and generate QR codes in Native Shell apps with Rust and TSX. Camera frames come from you.
---

## What it is

`nsh-qr-code` does three things:

- Generates a QR code as a module grid or an SVG.
- Decodes every QR code in one grayscale frame.
- Runs a scan loop over a frame source, one scan at a time, with stop, timeout and stable `ERR_QR_*` codes.

**It does not capture camera frames.** No platform backend in this library has a frame source, so a scan with the default backend fails with `ERR_QR_UNSUPPORTED` everywhere. To scan live, you supply the frames. See [Scanning](/qr-code/latest/docs/guides/scanning/).

## Installation

```bash
# TSX
nsh add nsh-qr-code

# Rust
cargo add nsh-qr-code
```

TSX imports come from `nsh-qr-code`, `nsh-qr-code/rust` and `nsh-qr-code/memory`. The required NSH version is in [nsh.json](https://github.com/SuperNSH/qr-code/blob/master/nsh.json).

To use a local checkout in a TSX app, add a path dependency to the app's `nsh.json`:

```json
{
  "dependencies": {
    "nsh-qr-code": { "path": "path/to/qr-code" }
  }
}
```

## Quick start

```tsx
import { generate } from "nsh-qr-code";

export async function qrSvg(payload: string): Promise<string> {
  const matrix = await generate(payload);
  return matrix.toSvg();
}
```

```rust
use nsh_qr_code::{GenerateOptions, QrError, generate};

pub fn qr_svg(payload: &str) -> Result<String, QrError> {
    let matrix = generate(payload.as_bytes(), &GenerateOptions::default())?;
    Ok(matrix.to_svg())
}
```

## Platform support

Generating and decoding are plain Rust and work the same on every platform. Camera permission differs.

| Platform | Camera permission | Live frames |
| --- | --- | --- |
| iOS, macOS | Real system prompt through `AVCaptureDevice` | You supply them |
| Android | Real runtime permission request | You supply them |
| Web | Permissions API, and a prompt through `getUserMedia` | You supply them |
| Windows, Linux | No prompt. Always answers `granted` | You supply them |

The crate declares `NSCameraUsageDescription` for iOS and macOS and `android.permission.CAMERA` for Android. To change the wording, set `NSCameraUsageDescription` under `ios.infoPlist` in the app's `nsh.json`.

## Limits

- No camera scan or permission prompt has run on a real device in CI. Tests use fake frame sources.
- On Android, a permission request with no answer fails with `ERR_QR_TIMEOUT` after 30 seconds.
- On Web, the Rust `ScanOptions::timeout` is ignored. The TSX `timeoutMs` still applies.
- There is no still-image file decoder. Turn the image into a grayscale frame first.
