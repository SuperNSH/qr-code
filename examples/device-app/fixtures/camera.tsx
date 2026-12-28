import { mount, signal, Text, View } from "nsh";
import { Camera, type CameraBackend, type CameraDeviceBackend } from "nsh-camera";
import { rustBackend } from "nsh-camera/rust";
import { asQrError, QrScanner } from "nsh-qr-code";
import { registerCamera } from "nsh-qr-code/camera";

const scanTime = 8000;
const lines = signal<string[]>([]);
const finished = signal(false);
const scanner = new QrScanner();
const system = rustBackend();
let frames = 0;
let size = "none";

function counted(device: CameraDeviceBackend): CameraDeviceBackend {
  return {
    capturePhoto: (options) => device.capturePhoto(options),
    startRecording: (options) => device.startRecording(options),
    close: () => device.close(),
    startPreview: async () => {
      const preview = await device.startPreview();
      return {
        close: () => preview.close(),
        nextFrame: async () => {
          const frame = await preview.nextFrame();
          frames += 1;
          size = `${frame.resolution.width}x${frame.resolution.height}`;
          return frame;
        },
      };
    },
  };
}

const backend: CameraBackend = {
  permission: () => system.permission(),
  requestPermission: () => system.requestPermission(),
  devices: () => system.devices(),
  openDevice: async (id) => counted(await system.openDevice(id)),
};

function report(line: string) {
  console.log(line);
  lines.set([...lines(), line]);
}

function failureOf(error: unknown): string {
  return (error as { code?: string }).code ?? String(error);
}

async function scan() {
  frames = 0;
  const started = Date.now();
  let answer: string;
  try {
    answer = (await scanner.scan({ timeoutMs: scanTime })).text;
  } catch (error) {
    answer = asQrError(error).code;
  }
  const took = Date.now() - started;
  report(`scan ${answer}`);
  report(`seen ${frames} frames of ${size} in ${took} ms`);
  report(frames > 1 ? "frames yes" : "frames no");
  report(took < scanTime + 5000 ? "in time yes" : "in time no");
}

async function reopen() {
  await new Promise<void>((resolve) => setTimeout(resolve, 2000));
  try {
    const camera = new Camera({ backend: system });
    const found = await camera.devices();
    const back = found.find((info) => info.position === "back") ?? found[0];
    const device = await camera.open(back.id);
    await device.close();
    report("released yes");
  } catch (error) {
    report(`released no: ${failureOf(error)}`);
  }
}

async function run() {
  try {
    report(`permission ${await scanner.cameraPermission()}`);
    registerCamera(new Camera({ backend }));
    for (let round = 0; round < 2; round += 1) {
      await scan();
      await reopen();
    }
  } catch (error) {
    report(`failed ${failureOf(error)}`);
  }
  finished.set(true);
}

function App() {
  run();
  return (
    <View class="flex-1 gap-1 p-4">
      {lines().map((line) => (
        <Text class="text-foreground">{line}</Text>
      ))}
      {finished() ? (
        <Text testID="finished" class="text-foreground">
          finished
        </Text>
      ) : null}
    </View>
  );
}

mount(App);
