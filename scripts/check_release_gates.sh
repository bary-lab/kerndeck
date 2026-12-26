#!/usr/bin/env bash
set -euo pipefail

ROOT="$(cd "$(dirname "$0")/.." && pwd)"
cd "$ROOT"

echo "=== 1. Workspace Tests (-D warnings) ==="
RUSTFLAGS="-D warnings" cargo test --workspace

echo "=== 2. Clippy (-D warnings, all targets) ==="
cargo clippy --workspace --all-targets -- -D warnings

echo "=== 3. Build release-lite (LITE tier: --no-default-features) ==="
cargo build --profile release-lite -p kerndeck-cli --no-default-features
LITE_BYTES=$(stat -f%z target/release-lite/kerndeck 2>/dev/null || stat -c%s target/release-lite/kerndeck)
LITE_MB=$(awk -v b="$LITE_BYTES" 'BEGIN { printf "%.2f MB", b/1048576 }')
echo "LITE binary size: ${LITE_BYTES} bytes (${LITE_MB})"
if [ "$LITE_BYTES" -gt 1258291 ]; then
  echo "FAIL: lite binary exceeds 1.2 MB (1258291 bytes)!"
  exit 1
fi

echo "=== 4. Build release-lite (FULL tier: pptx+pdf+png+eval+inspect+mcp) ==="
cargo build --profile release-lite -p kerndeck-cli
FULL_BYTES=$(stat -f%z target/release-lite/kerndeck 2>/dev/null || stat -c%s target/release-lite/kerndeck)
FULL_MB=$(awk -v b="$FULL_BYTES" 'BEGIN { printf "%.2f MB", b/1048576 }')
echo "FULL binary size: ${FULL_BYTES} bytes (${FULL_MB})"
if [ "$FULL_BYTES" -gt 2621440 ]; then
  echo "FAIL: full binary exceeds 2.5 MB (2621440 bytes)!"
  exit 1
fi

echo "=== 5. Cold Start Check (< 20 ms) ==="
python3 - << 'EOF'
import subprocess, time, statistics, sys
times = []
for _ in range(15):
    t0 = time.perf_counter()
    subprocess.run(["target/release-lite/kerndeck", "--version"], check=True, stdout=subprocess.DEVNULL)
    times.append((time.perf_counter() - t0) * 1000.0)
med = statistics.median(times)
print(f"Cold start median: {med:.2f} ms (min={min(times):.2f} ms, p95={sorted(times)[13]:.2f} ms)")
if med >= 20.0:
    print("FAIL: cold start median >= 20 ms!")
    sys.exit(1)
EOF

echo "=== 6. Zero-Defect Eval Gate Across All Examples ==="
for kd in examples/*.kd; do
  target/release-lite/kerndeck eval "$kd"
done

echo "=== ALL RELEASE GATES PASSED ==="
