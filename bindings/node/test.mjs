import assert from "node:assert/strict";
import { mkdtempSync, rmSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { autofix, build, evalLayout, importBrand, inspect } from "./index.mjs";

const tmp = mkdtempSync(join(tmpdir(), "kerndeck-node-test-"));
try {
  const md = `---
kind: deck
theme: financial
title: "Node SDK Pitch"
---
# Node.js / TypeScript SDK
Zero Playwright. Native PPTX + PDF + SVG.

---
# Revenue Bridge
\`\`\`chart:bar title="Quarterly ARR" unit="M"
Q,ARR
Q1,12
Q2,24
Q3,39
\`\`\`
`;

  const res = build(md, {
    outDir: join(tmp, "out"),
    formats: ["pptx", "pdf", "svg"],
    nativeCharts: true,
    autofix: true,
  });
  assert.equal(res.pages, 2);
  assert.equal(res.eval.score, 100);

  const pptxOut = res.outputs.find((o) => o.format === "pptx");
  const audit = inspect(pptxOut.path);
  assert.equal(audit.valid, true);
  assert.equal(audit.native_charts, 1);
  assert.equal(audit.embedded_xlsx, 1);

  const brand = importBrand(pptxOut.path);
  assert.equal(brand.heading_family, "serif");

  const chaos = 'doc { kind: deck theme: executive size: 16:9 title: "Fix" }\nslide "Bad" { text "Low contrast" color="#CBD5E1" size=6 }\n';
  const before = evalLayout(chaos);
  assert.ok(before.defects.length > 0);
  const fixed = autofix(chaos);
  assert.equal(fixed.final_report.defects.length, 0);

  console.log("Node.js/TypeScript SDK E2E PASS (Markdown, native XLSX charts, brand import, autofix)");
} finally {
  rmSync(tmp, { recursive: true, force: true });
}
