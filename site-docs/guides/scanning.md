---
title: Scanning
summary: Feed your own camera frames to the scanner, ask for permission, stop and time out.
---

## Why you need a backend

The scanner pulls frames from a `FrameSource` until one holds a code. The built-in backends have none. You write a backend that returns yours. A frame source has two methods: get the next frame, and cancel.

```tsx
import { type FrameSource, type QrBackend, QrScanner, rustBackend } from "nsh-qr-code";

export function scannerFor(openSource: () => FrameSource): QrScanner {
  const platform = rustBackend();
  const backend: QrBackend = {
    cameraPermission: () => platform.cameraPermission(),
    requestCameraPermission: () => platform.requestCameraPermission(),
    frameSource: async () => openSource(),
  };
  return new QrScanner({ backend });
}
```

```rust
use std::sync::Arc;

use nsh_qr_code::{Backend, BackendFuture, FrameSource, PermissionState, QrError, QrScanner};

pub struct CameraBackend {
    pub open_source: fn() -> Arc<dyn FrameSource>,
}

impl Backend for CameraBackend {
    fn camera_permission(&self) -> BackendFuture<'_, Result<PermissionState, QrError>> {
        Box::pin(async { QrScanner::new().camera_permission().await })
    }

    fn request_camera_permission(&self) -> BackendFuture<'_, Result<PermissionState, QrError>> {
        Box::pin(async { QrScanner::new().request_camera_permission().await })
    }

    fn frame_source(&self) -> BackendFuture<'_, Result<Option<Arc<dyn FrameSource>>, QrError>> {
        let source = (self.open_source)();
        Box::pin(async move { Ok(Some(source)) })
    }
}

pub fn scanner_for(open_source: fn() -> Arc<dyn FrameSource>) -> QrScanner {
    QrScanner::with_backend(CameraBackend { open_source })
}
```

Return a new source for each scan. A cancelled source may not work again, and the TSX scanner cancels it after every scan.

## Scan once

```tsx
import { asQrError, type QrScanner } from "nsh-qr-code";

export async function scanOnce(scanner: QrScanner): Promise<string> {
  try {
    const permission = await scanner.requestCameraPermission();
    if (permission !== "granted") return permission;
    const code = await scanner.scan({ timeoutMs: 15_000 });
    return code.text;
  } catch (error) {
    return asQrError(error).code;
  }
}
```

```rust
use std::time::Duration;

use nsh_qr_code::{PermissionState, QrError, QrScanner, ScanOptions};

pub async fn scan_once(scanner: &QrScanner) -> Result<Option<String>, QrError> {
    if scanner.request_camera_permission().await? != PermissionState::Granted {
        return Ok(None);
    }
    let mut options = ScanOptions::default();
    options.timeout = Some(Duration::from_secs(15));
    Ok(Some(scanner.scan(&options).await?.text))
}
```

## Rules

- One scan at a time per scanner. A second call fails with `ERR_QR_ALREADY_RUNNING`.
- `stop()` ends the scan with `ERR_QR_CANCELLED` and returns `true`. With nothing running it returns `false`.
- A timeout ends the scan with `ERR_QR_TIMEOUT`. A zero timeout is `ERR_QR_INVALID_ARGUMENT`.
- When the source runs out, it should fail with `ERR_QR_FRAME_SOURCE_CLOSED`. The scan ends with that code.
- A frame with no code, or with an unreadable one, is skipped.
- A scan returns the first code of the first frame that has one.

## Keep scanning in TSX

`useQrScanner` starts a new scan after each code until you call `stop`. The same code can arrive again on the next frame.

```tsx
import { Text, View } from "nsh";
import { type QrScanner, useQrScanner } from "nsh-qr-code";

export function ScannerControls(props: { scanner: QrScanner; onText: (text: string) => void }) {
  const scan = useQrScanner({
    scanner: props.scanner,
    onCodeScanned: (code) => props.onText(code.text),
  });
  const label = (): string => {
    const state = scan.state();
    return state.status === "failed" ? state.error.code : state.status;
  };

  return (
    <View class="gap-3">
      <Text>{label()}</Text>
      <Text role="button" onPress={() => scan.start()}>Start</Text>
      <Text role="button" onPress={() => scan.stop()}>Stop</Text>
    </View>
  );
}
```

Pass your own scanner. The default one has no frame source and fails with `ERR_QR_UNSUPPORTED`.

## Error codes

| Code | Meaning |
| --- | --- |
| `ERR_QR_DECODE_FAILED` | A code was found but not read |
| `ERR_QR_PAYLOAD_TOO_LARGE` | The payload does not fit |
| `ERR_QR_INVALID_ARGUMENT` | Empty data, wrong frame size, zero timeout |
| `ERR_QR_PERMISSION_DENIED` | Camera permission denied |
| `ERR_QR_UNSUPPORTED` | No frame source |
| `ERR_QR_ALREADY_RUNNING` | A scan is already running |
| `ERR_QR_CANCELLED` | The scan was stopped |
| `ERR_QR_TIMEOUT` | The timeout passed |
| `ERR_QR_FRAME_SOURCE_CLOSED` | The frame source ended |
| `ERR_QR_BACKEND` | The platform or frame source failed |

A denied permission is the state `denied`, not an error, except on the web. There a denied prompt fails with `ERR_QR_PERMISSION_DENIED`.
