import { execFileSync } from "node:child_process";
import { existsSync, mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { dirname, join, resolve } from "node:path";
import { fileURLToPath } from "node:url";

const __dirname = dirname(fileURLToPath(import.meta.url));

export function findBinary(explicit) {
  if (explicit) return explicit;
  if (process.env.KERNDECK_BIN && existsSync(process.env.KERNDECK_BIN)) {
    return process.env.KERNDECK_BIN;
  }
  const repoRoot = resolve(__dirname, "..", "..");
  const exe = process.platform === "win32" ? ".exe" : "";
  for (const rel of [
    `target/release-lite/kerndeck${exe}`,
    `target/release/kerndeck${exe}`,
    `target/debug/kerndeck${exe}`,
  ]) {
    const cand = join(repoRoot, rel);
    if (existsSync(cand)) return cand;
  }
  return process.platform === "win32" ? "kerndeck.exe" : "kerndeck";
}

function detectSuffix(source) {
  const s = source.trimStart();
  return s.startsWith("---\n") || s.startsWith("# ") || s.startsWith("## ") ? ".md" : ".kd";
}

export function evalLayout(source, opts = {}) {
  const bin = findBinary(opts.binary);
  const isPath = !source.includes("\n") && existsSync(source);
  const tmpDir = isPath ? null : mkdtempSync(join(tmpdir(), "kerndeck-js-"));
  const target = isPath ? source : join(tmpDir, `input${detectSuffix(source)}`);
  if (!isPath) writeFileSync(target, source, "utf8");
  try {
    const args = ["eval", target, "--json"];
    if (opts.brand) args.push("--brand", opts.brand);
    try {
      const out = execFileSync(bin, args, { encoding: "utf8" });
      return JSON.parse(out);
    } catch (err) {
      if (err.stdout) return JSON.parse(err.stdout.toString("utf8"));
      throw err;
    }
  } finally {
    if (tmpDir) rmSync(tmpDir, { recursive: true, force: true });
  }
}

export function autofix(source, opts = {}) {
  const bin = findBinary(opts.binary);
  const tmpDir = mkdtempSync(join(tmpdir(), "kerndeck-js-fix-"));
  const inPath = join(tmpDir, `input${detectSuffix(source)}`);
  const outPath = join(tmpDir, "fixed.kd");
  writeFileSync(inPath, source, "utf8");
  try {
    const args = ["eval", inPath, "--autofix", "--write", outPath, "--json"];
    if (opts.brand) args.push("--brand", opts.brand);
    const out = execFileSync(bin, args, { encoding: "utf8" });
    const parsed = JSON.parse(out);
    parsed.fixed_source = existsSync(outPath) ? readFileSync(outPath, "utf8") : source;
    return parsed;
  } finally {
    rmSync(tmpDir, { recursive: true, force: true });
  }
}

export function build(source, opts) {
  const bin = findBinary(opts.binary);
  mkdirSync(opts.outDir, { recursive: true });
  const isPath = !source.includes("\n") && existsSync(source);
  const stem = opts.stem ?? "deck";
  const tmpDir = isPath ? null : mkdtempSync(join(tmpdir(), "kerndeck-js-build-"));
  const target = isPath ? source : join(tmpDir, `${stem}${detectSuffix(source)}`);
  if (!isPath) writeFileSync(target, source, "utf8");
  try {
    const fmts = (opts.formats ?? ["pptx", "pdf"]).join(",");
    const args = ["build", target, "-o", opts.outDir, "-f", fmts, "-s", String(opts.scale ?? 2.0), "--json"];
    if (opts.autofix !== false) args.push("--autofix");
    if (opts.nativeCharts) args.push("--native-charts");
    if (opts.brand) args.push("--brand", opts.brand);
    const out = execFileSync(bin, args, { encoding: "utf8" });
    return JSON.parse(out);
  } finally {
    if (tmpDir) rmSync(tmpDir, { recursive: true, force: true });
  }
}

export function importBrand(pptxPath, opts = {}) {
  const bin = findBinary(opts.binary);
  const args = ["theme", "import", pptxPath, "--json"];
  if (opts.outPath) args.push("-o", opts.outPath);
  const out = execFileSync(bin, args, { encoding: "utf8" });
  return JSON.parse(out);
}

export function inspect(artifactPath, opts = {}) {
  const bin = findBinary(opts.binary);
  const out = execFileSync(bin, ["inspect", artifactPath, "--json"], { encoding: "utf8" });
  return JSON.parse(out);
}
