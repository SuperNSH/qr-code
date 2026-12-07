import { mount, signal, Text, View } from "nsh";
import { generate, type Frame, type QrMatrix, QrScanner } from "nsh-qr-code";
import { fakeFrameSource, memoryBackend } from "nsh-qr-code/memory";

const backend = memoryBackend();
const scanner = new QrScanner({ backend });
const status = signal("idle");

function frameOf(matrix: QrMatrix): Frame {
  const quiet = 4;
  const scale = 4;
  const side = (matrix.size + quiet * 2) * scale;
  const luma = new Uint8Array(side * side).fill(255);
  for (let y = 0; y < matrix.size; y += 1) {
    for (let x = 0; x < matrix.size; x += 1) {
      if (!matrix.modules[y * matrix.size + x]) continue;
      for (let dy = 0; dy < scale; dy += 1) {
        for (let dx = 0; dx < scale; dx += 1) {
          luma[((quiet + y) * scale + dy) * side + (quiet + x) * scale + dx] = 0;
        }
      }
    }
  }
  return { width: side, height: side, luma };
}

async function roundTrip() {
  status.set("generating");
  try {
    const matrix = await generate("nsh-qr-code");
    backend.setFrameSource(fakeFrameSource([frameOf(matrix)]));
    const code = await scanner.scan();
    status.set(`decoded ${code.text}`);
  } catch (error) {
    const code = (error as { code?: string }).code ?? "ERR_QR_BACKEND";
    status.set(`failed ${code}`);
  }
}

function App() {
  return (
    <View class="flex-1 gap-3 p-4">
      <Text testID="title" class="text-foreground">nsh-qr-code</Text>
      <Text testID="status" class="text-foreground">{status()}</Text>
      <Text testID="round-trip" role="button" onPress={roundTrip} class="rounded-(--radius) bg-muted px-3 py-2">
        Generate and decode
      </Text>
    </View>
  );
}

mount(App);
