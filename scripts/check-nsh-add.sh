#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."

version=$(cargo metadata --no-deps --format-version 1 | jq -er '.packages[] | select(.name == "nsh-qr-code") | .version')
package=$PWD/target/package/nsh-qr-code-$version
if [ ! -d "$package" ]; then
  [ -f "$package.crate" ] || { echo "missing $package.crate; run scripts/publish-crates.sh verify first" >&2; exit 1; }
  tar xzf "$package.crate" -C target/package
fi

app=$(mktemp -d)
trap 'rm -rf "$app"' EXIT
cd "$app"
echo '{ "name": "consumer", "id": "dev.supernsh.consumer", "entry": "App.tsx" }' > nsh.json
cat > App.tsx <<'TSX'
import { mount, Text } from "nsh";
import { decodeFrame, generate, QrScanner } from "nsh-qr-code";
import { memoryBackend } from "nsh-qr-code/memory";
import { rustBackend } from "nsh-qr-code/rust";

const scanner = new QrScanner({ backend: memoryBackend() });
const label = `${typeof generate}:${typeof decodeFrame}:${typeof scanner.scan}:${typeof rustBackend}`;

mount(() => <Text>{label}</Text>);
TSX
nsh init .
nsh add --path "$package"
nsh check
grep -q 'decodeImage(width: number, height: number, luma: Uint8Array)' .nsh/types/nsh-qr-code/native.d.ts
grep -q 'generate(data: Uint8Array, options?: NativeGenerateOptions' .nsh/types/nsh-qr-code/native.d.ts
nsh build
sed -i.bak 's/rustBackend/rustBackendd/g' App.tsx
if nsh check > check.log 2>&1; then echo "nsh check accepted a misspelled import" >&2; exit 1; fi
grep -q "rustBackendd" check.log
