---
title: Rust & TSX API
summary: Public exports of the nsh-qr-code crate and TSX modules.
---

## Functions

| TSX | Rust |
| --- | --- |
| `generate(data, options?): Promise<QrMatrix>` | `generate(&[u8], &GenerateOptions) -> Result<QrMatrix, QrError>` |
| `decodeFrame(frame): Promise<DecodedQr[]>` | `decode_frame(&Frame) -> Result<Vec<DecodedQr>, QrError>` |

## Scanner

| TSX (`QrScanner`) | Rust (`QrScanner`) |
| --- | --- |
| `new QrScanner({ backend? })` | `QrScanner::new()`, `QrScanner::with_backend(backend)` |
| `cameraPermission()` | `camera_permission()` |
| `requestCameraPermission()` | `request_camera_permission()` |
| `scan({ timeoutMs? })` | `scan(&ScanOptions)` |
| `stop()` | `stop()` |

Rust methods are `async` and return `Result<_, QrError>`.

## Types

| Type | TSX | Rust |
| --- | --- | --- |
| Matrix | `size`, `modules`, `ecLevel`, `version`, `toSvg()` | `size`, `modules`, `ec_level`, `version`, `to_svg()` |
| Decoded code | `text`, `bytes`, `ecLevel`, `version`, `corners` as `{ x, y }` | `text`, `bytes`, `ec_level`, `version`, `corners` as `(x, y)` |
| Frame | `width`, `height`, `luma` | `width`, `height`, `luma`, `Frame::new` |
| Generate options | `ecLevel?`, `quietZone?` | `ec_level`, `quiet_zone` |
| Scan options | `timeoutMs?` | `timeout` |
| Level | `"low"`, `"medium"`, `"quartile"`, `"high"` | `Low`, `Medium`, `Quartile`, `High` |
| Permission | `"undetermined"`, `"granted"`, `"denied"` | `Undetermined`, `Granted`, `Denied` |

`GenerateOptions` and `ScanOptions` are `#[non_exhaustive]` in Rust. Start from `default()` and set fields.

## TSX exports

`nsh-qr-code`:

- `generate`, `QrMatrix`, `decodeFrame`, `DecodedQr`, `QrPoint`
- `QrScanner`, `QrBackend`, `Frame`, `FrameSource`
- `useQrScanner`, `UseQrScannerOptions`, `QrScannerHandle`, `ScanState`
- `QrError` (has `code`), `QrErrorCode`, `qrError(code)`, `asQrError(unknown)`
- `EccLevel`, `GenerateOptions`, `ScanOptions`, `PermissionState`
- `memoryBackend`, `MemoryQrBackend`, `MemoryQrConfig`, `fakeFrameSource`, `FakeFrameSource`
- `rustBackend`, `RustQrBackend` (adds native `scan` and `stop`)

`nsh-qr-code/memory`: `memoryBackend(config?)` and `fakeFrameSource(frames)`. The config takes `cameraPermission`, `frameSource` and `onPermissionRead`.

`nsh-qr-code/rust`: `rustBackend()`. It also exports `rustDecodeImage`, `rustGenerate` and `NativeQrMatrix`, which `decodeFrame` and `generate` use.

## Rust exports

- `generate`, `decode_frame`, `GenerateOptions`, `QrMatrix`, `DecodedQr`, `EccLevel`
- `QrScanner`, `ScanOptions`, `PermissionState`
- `Frame`, `FrameSource`, `FrameFuture`, `Backend`, `BackendFuture`
- `QrError` (`new`, `with_status`, `kind`, `status`, `code`, `message`), `ErrorKind` (`code`, `message`)
- `FakeBackend`, `FakeFrameSource`
- `NativeQrCode`, the class behind the TSX binding

`FakeBackend` has `set_camera_permission`, `set_frame_source`, `permission_reads` and `requests`. `FakeFrameSource::new(frames)` counts calls with `next_frame_calls`.

Source: [src/lib.rs](https://github.com/SuperNSH/qr-code/blob/master/src/lib.rs) and [tsx/index.ts](https://github.com/SuperNSH/qr-code/blob/master/tsx/index.ts).
