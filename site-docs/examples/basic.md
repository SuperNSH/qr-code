---
title: Draw and Read Back
summary: Generate a code, draw it into a frame and decode it, with no camera.
---

This turns the module grid into grayscale pixels and decodes them. Use the same `frameOf` step to test a scanner.

```tsx
import { mount, signal, Text, View } from "nsh";
import { asQrError, decodeFrame, type Frame, generate, type QrMatrix } from "nsh-qr-code";

const status = signal("ready");

function frameOf(matrix: QrMatrix): Frame {
  const quiet = 4;
  const scale = 4;
  const side = (matrix.size + quiet * 2) * scale;
  const luma = new Uint8Array(side * side).fill(255);
  for (let y = 0; y < matrix.size * scale; y += 1) {
    for (let x = 0; x < matrix.size * scale; x += 1) {
      if (!matrix.modules[Math.floor(y / scale) * matrix.size + Math.floor(x / scale)]) continue;
      luma[(y + quiet * scale) * side + x + quiet * scale] = 0;
    }
  }
  return { width: side, height: side, luma };
}

async function roundTrip() {
  try {
    const matrix = await generate("https://nsh.dev");
    const found = await decodeFrame(frameOf(matrix));
    status.set(found.length > 0 ? found[0].text : "no code");
  } catch (error) {
    status.set(asQrError(error).code);
  }
}

function App() {
  return (
    <View class="flex-1 gap-3 p-4">
      <Text>{status()}</Text>
      <Text role="button" onPress={roundTrip}>Generate and decode</Text>
    </View>
  );
}

mount(App);
```

```rust
use nsh_qr_code::{Frame, GenerateOptions, QrError, QrMatrix, decode_frame, generate};

fn frame_of(matrix: &QrMatrix) -> Result<Frame, QrError> {
    let quiet = 4;
    let scale = 4;
    let side = (matrix.size + quiet * 2) * scale;
    let mut luma = vec![255u8; side * side];
    for y in 0..matrix.size * scale {
        for x in 0..matrix.size * scale {
            if matrix.modules[y / scale * matrix.size + x / scale] {
                luma[(y + quiet * scale) * side + x + quiet * scale] = 0;
            }
        }
    }
    Frame::new(side, side, luma)
}

pub fn round_trip() -> Result<Option<String>, QrError> {
    let matrix = generate(b"https://nsh.dev", &GenerateOptions::default())?;
    let found = decode_frame(&frame_of(&matrix)?)?;
    Ok(found.into_iter().next().map(|code| code.text))
}
```

The repo's [demo app](https://github.com/SuperNSH/qr-code/blob/master/examples/demo/App.tsx) also draws the code on screen and reads it back through the memory backend.
