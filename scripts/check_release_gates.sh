#!/usr/bin/env bash
set -euo pipefail

ROOT="$(cd "$(dirname "$0")/.." && pwd)"
cd "$ROOT"

echo "=== 1. Workspace Tests (-D warnings, incl. kerndeck-wasm) ==="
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

echo "=== 4. Build release-lite (FULL tier: pptx+xlsx+pdf+png+svg+studio+eval+diff+inspect+mcp) ==="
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

echo "=== 6. Zero-Defect Eval Gate Across All 11 Showcases (.kd + .md, 55 Pages) ==="
for src in examples/*.kd examples/*.md; do
  target/release-lite/kerndeck eval "$src"
done

echo "=== 7. Mainstream DX Gate: init + fmt + diff + convert + import-pptx + handout PDF + theme import + XLSX native charts + SVG + installer ==="
TMP_GATE="$(mktemp -d)"
trap 'rm -rf "$TMP_GATE"' EXIT
sh -n install.sh
for tpl in deck report keynote strategy; do
  target/release-lite/kerndeck init "$tpl" "$TMP_GATE/${tpl}.kd" >/dev/null
  target/release-lite/kerndeck eval "$TMP_GATE/${tpl}.kd"
  target/release-lite/kerndeck fmt "$TMP_GATE/${tpl}.kd" --check >/dev/null
done
target/release-lite/kerndeck diff examples/01_ai_infra_pitch_deck.kd examples/01_ai_infra_pitch_deck.kd --strict
target/release-lite/kerndeck convert examples/08_markdown_pitch.md -o "$TMP_GATE/converted.kd" >/dev/null
target/release-lite/kerndeck eval "$TMP_GATE/converted.kd"
target/release-lite/kerndeck build examples/01_ai_infra_pitch_deck.kd -o "$TMP_GATE/nc" -f pptx,svg --native-charts >/dev/null
target/release-lite/kerndeck inspect "$TMP_GATE/nc/01_ai_infra_pitch_deck.pptx"
target/release-lite/kerndeck inspect-pptx "$TMP_GATE/nc/01_ai_infra_pitch_deck.pptx" --json >/dev/null
target/release-lite/kerndeck import-pptx "$TMP_GATE/nc/01_ai_infra_pitch_deck.pptx" -o "$TMP_GATE/reimported.kd" --theme keynote-dark >/dev/null
target/release-lite/kerndeck eval "$TMP_GATE/reimported.kd" --autofix --write "$TMP_GATE/reimported_fixed.kd" >/dev/null
target/release-lite/kerndeck import-pptx "$TMP_GATE/nc/01_ai_infra_pitch_deck.pptx" -o "$TMP_GATE/reimported.md" >/dev/null
target/release-lite/kerndeck eval "$TMP_GATE/reimported.md" --autofix >/dev/null
target/release-lite/kerndeck build examples/01_ai_infra_pitch_deck.kd -o "$TMP_GATE/handout" -f pdf --handout >/dev/null
target/release-lite/kerndeck inspect "$TMP_GATE/handout/01_ai_infra_pitch_deck_handout.pdf"
target/release-lite/kerndeck build examples/10_dev_keynote_code.md -o "$TMP_GATE/html5" -f html >/dev/null
test -s "$TMP_GATE/html5/10_dev_keynote_code.html"
target/release-lite/kerndeck mailmerge examples/11_qbr_mailmerge_template.kd --data examples/data/enterprise_qbr_accounts.csv -o "$TMP_GATE/qbr" -f pptx,pdf,html --name-col account_name
target/release-lite/kerndeck inspect "$TMP_GATE/qbr/apex_cloud_systems.pptx"
target/release-lite/kerndeck inspect "$TMP_GATE/qbr/nova_semiconductor.pdf"
test -s "$TMP_GATE/qbr/pacific_fintech.html"
target/release-lite/kerndeck theme import "$TMP_GATE/nc/01_ai_infra_pitch_deck.pptx" -o "$TMP_GATE/corp.kdtheme" >/dev/null
target/release-lite/kerndeck eval examples/08_markdown_pitch.md --brand "$TMP_GATE/corp.kdtheme"

echo "=== 8. Python SDK E2E Gate ==="
python3 bindings/python/tests/test_sdk.py

echo "=== 9. Node.js / TypeScript SDK E2E Gate ==="
node bindings/node/test.mjs

echo "=== ALL 9 RELEASE GATES PASSED ==="
