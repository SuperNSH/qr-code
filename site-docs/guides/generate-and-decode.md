---
title: Generate & Decode
summary: Make QR codes and read them back from grayscale pixels.
---

## Generate

Input is text or bytes. The result has `size` (modules per side), `modules` (row by row, `true` is dark), the error correction level, the version, and an SVG.

```tsx
import { generate, type QrMatrix } from "nsh-qr-code";

export function invite(url: string): Promise<QrMatrix> {
  return generate(url, { ecLevel: "quartile", quietZone: 2 });
}
```

```rust
use nsh_qr_code::{EccLevel, GenerateOptions, QrError, QrMatrix, generate};

pub fn invite(url: &str) -> Result<QrMatrix, QrError> {
    let mut options = GenerateOptions::default();
    options.ec_level = Some(EccLevel::Quartile);
    options.quiet_zone = 2;
    generate(url.as_bytes(), &options)
}
```

The quiet zone is the white border in modules. It defaults to 4 and shows in the SVG, not in `modules`. Rust refuses a value above 100.

Without a level, the library picks one from the payload length in bytes: `high` up to 255, `medium` up to 1071, `low` above that.

Empty input fails with `ERR_QR_INVALID_ARGUMENT`. Input that does not fit fails with `ERR_QR_PAYLOAD_TOO_LARGE`. TSX checks the byte-mode capacity of the chosen level before encoding: 2953, 2331, 1663 and 1273 bytes from `low` to `high`.

## Decode

A frame is one brightness byte per pixel, row by row, and `luma` must be exactly `width × height` long.

```tsx
import { decodeFrame } from "nsh-qr-code";

export async function readAll(width: number, height: number, luma: Uint8Array): Promise<string[]> {
  const codes = await decodeFrame({ width, height, luma });
  return codes.map((code) => code.text);
}
```

```rust
use nsh_qr_code::{Frame, QrError, decode_frame};

pub fn read_all(width: usize, height: usize, luma: Vec<u8>) -> Result<Vec<String>, QrError> {
    let frame = Frame::new(width, height, luma)?;
    Ok(decode_frame(&frame)?.into_iter().map(|code| code.text).collect())
}
```

- No code in the frame gives an empty list, not an error.
- A code that is found but cannot be read gives `ERR_QR_DECODE_FAILED`, unless another code in the same frame was read.
- `text` replaces invalid UTF-8. `bytes` holds the payload as it was.
- `corners` gives the four corner points in pixels.
