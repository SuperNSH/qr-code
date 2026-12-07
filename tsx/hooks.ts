import { cleanup, effect, signal } from "nsh";
import type { DecodedQr } from "./decode";
import { asQrError, type QrError } from "./errors";
import type { ScanOptions } from "./options";
import { QrScanner } from "./scanner";

export type ScanState =
  | { status: "idle" }
  | { status: "scanning" }
  | { status: "failed"; error: QrError };

export interface UseQrScannerOptions {
  onCodeScanned: (code: DecodedQr) => void;
  scanner?: QrScanner;
}

export interface QrScannerHandle {
  state(): ScanState;
  start(options?: ScanOptions): void;
  stop(): void;
}

export function useQrScanner(options: UseQrScannerOptions): QrScannerHandle {
  const scanner = options.scanner ?? new QrScanner();
  const state = signal<ScanState>({ status: "idle" });
  const wanted = signal(false);
  let scanOptions: ScanOptions = {};
  let gone = false;
  let attempt = 0;

  let shown = "idle";
  const show = (next: ScanState) => {
    const key = next.status === "failed" ? `failed ${next.error.code}` : next.status;
    if (key === shown) return;
    shown = key;
    state.set(next);
  };

  const run = () => {
    const current = ++attempt;
    show({ status: "scanning" });
    scanner.scan(scanOptions).then(
      (code) => {
        if (gone || current !== attempt) return;
        options.onCodeScanned(code);
        if (wanted()) run();
      },
      (error: unknown) => {
        if (gone || current !== attempt) return;
        wanted.set(false);
        const coded = asQrError(error);
        show(coded.code === "ERR_QR_CANCELLED" ? { status: "idle" } : { status: "failed", error: coded });
      },
    );
  };

  effect(() => {
    if (wanted()) run();
  });
  cleanup(() => {
    gone = true;
    attempt += 1;
    wanted.set(false);
    void scanner.stop();
  });
  return {
    state: () => state(),
    start: (next?: ScanOptions) => {
      scanOptions = next ?? {};
      wanted.set(true);
    },
    stop: () => {
      wanted.set(false);
      void scanner.stop();
    },
  };
}
