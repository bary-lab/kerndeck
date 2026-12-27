"""
KernDeck Python SDK — 3-line drop-in replacement for python-pptx, ReportLab & Playwright.

Usage:
    import kerndeck
    res = kerndeck.build(source, out_dir="out", formats=("pptx", "pdf"), autofix=True, native_charts=True)
    qa  = kerndeck.eval_layout(source)
"""

from __future__ import annotations

import json
import os
import shutil
import subprocess
import tempfile
from pathlib import Path
from typing import Any, Iterable, Optional

__version__ = "6.4.0"


def find_binary(explicit: Optional[str] = None) -> str:
    """Locate the native `kerndeck` binary (env override, local repo build, or PATH)."""
    if explicit:
        return explicit
    env = os.environ.get("KERNDECK_BIN")
    if env and Path(env).exists():
        return env
    here = Path(__file__).resolve()
    repo_root = here.parents[3]
    exe = ".exe" if os.name == "nt" else ""
    for rel in (
        f"target/release-lite/kerndeck{exe}",
        f"target/release/kerndeck{exe}",
        f"target/debug/kerndeck{exe}",
    ):
        cand = repo_root / rel
        if cand.exists():
            return str(cand)
    found = shutil.which("kerndeck")
    if found:
        return found
    raise FileNotFoundError(
        "KernDeck binary not found. Set KERNDECK_BIN or build via `cargo build --profile release-lite -p kerndeck-cli`."
    )


def _write_temp_source(source: str, suffix: str = ".kd") -> Path:
    fd, path = tempfile.mkstemp(prefix="kerndeck_py_", suffix=suffix)
    with os.fdopen(fd, "w", encoding="utf-8") as fh:
        fh.write(source)
    return Path(path)


def _detect_suffix(source: str) -> str:
    s = source.lstrip()
    if s.startswith("---\n") or s.startswith("# ") or s.startswith("## "):
        return ".md"
    return ".kd"


def eval_layout(
    source: str,
    *,
    brand: Optional[str] = None,
    binary: Optional[str] = None,
) -> dict[str, Any]:
    """Audit `.kd` or Markdown source for overflow, overlap, margins, font floor, WCAG contrast & whitespace."""
    bin_path = find_binary(binary)
    is_path = "\n" not in source and Path(source).exists()
    tmp = None if is_path else _write_temp_source(source, _detect_suffix(source))
    target = source if is_path else str(tmp)
    try:
        cmd = [bin_path, "eval", target, "--json"]
        if brand:
            cmd += ["--brand", brand]
        proc = subprocess.run(cmd, capture_output=True, text=True)
        if not proc.stdout.strip():
            raise RuntimeError(proc.stderr.strip() or "kerndeck eval failed")
        return json.loads(proc.stdout)
    finally:
        if tmp and tmp.exists():
            tmp.unlink()


def autofix(
    source: str,
    *,
    brand: Optional[str] = None,
    binary: Optional[str] = None,
) -> dict[str, Any]:
    """Iteratively repair layout, font floor, and WCAG defects until 0 defects remain."""
    bin_path = find_binary(binary)
    tmp_in = _write_temp_source(source, _detect_suffix(source))
    tmp_out = tmp_in.with_suffix(".fixed.kd")
    try:
        cmd = [bin_path, "eval", str(tmp_in), "--autofix", "--write", str(tmp_out), "--json"]
        if brand:
            cmd += ["--brand", brand]
        proc = subprocess.run(cmd, capture_output=True, text=True)
        if not proc.stdout.strip():
            raise RuntimeError(proc.stderr.strip() or "kerndeck autofix failed")
        payload = json.loads(proc.stdout)
        payload["fixed_source"] = tmp_out.read_text(encoding="utf-8") if tmp_out.exists() else source
        return payload
    finally:
        for p in (tmp_in, tmp_out):
            if p.exists():
                p.unlink()


def build(
    source: str,
    out_dir: str | Path,
    *,
    stem: str = "deck",
    formats: Iterable[str] = ("pptx", "pdf"),
    scale: float = 2.0,
    autofix: bool = True,
    native_charts: bool = False,
    brand: Optional[str] = None,
    binary: Optional[str] = None,
) -> dict[str, Any]:
    """Compile `.kd` or Markdown (file path or raw string) into `.pptx`, `.pdf`, `.png`, and/or `.svg`."""
    bin_path = find_binary(binary)
    out_path = Path(out_dir)
    out_path.mkdir(parents=True, exist_ok=True)
    is_path = "\n" not in source and Path(source).exists()
    tmp_dir: Optional[Path] = None
    if is_path:
        target = source
    else:
        tmp_dir = Path(tempfile.mkdtemp(prefix="kerndeck_py_build_"))
        in_file = tmp_dir / f"{stem}{_detect_suffix(source)}"
        in_file.write_text(source, encoding="utf-8")
        target = str(in_file)
    try:
        cmd = [
            bin_path,
            "build",
            target,
            "-o",
            str(out_path),
            "-f",
            ",".join(formats),
            "-s",
            str(scale),
            "--json",
        ]
        if autofix:
            cmd.append("--autofix")
        if native_charts:
            cmd.append("--native-charts")
        if brand:
            cmd += ["--brand", brand]
        proc = subprocess.run(cmd, capture_output=True, text=True, check=True)
        return json.loads(proc.stdout)
    finally:
        if tmp_dir and tmp_dir.exists():
            shutil.rmtree(tmp_dir, ignore_errors=True)


def import_brand(
    pptx_path: str | Path,
    *,
    out_path: Optional[str | Path] = None,
    binary: Optional[str] = None,
) -> dict[str, Any]:
    """Extract corporate brand colors, typography, footer & polarity from any existing `.pptx`."""
    bin_path = find_binary(binary)
    cmd = [bin_path, "theme", "import", str(pptx_path), "--json"]
    if out_path:
        cmd += ["-o", str(out_path)]
    proc = subprocess.run(cmd, capture_output=True, text=True, check=True)
    return json.loads(proc.stdout)


def inspect(artifact_path: str | Path, *, binary: Optional[str] = None) -> dict[str, Any]:
    """Validate OOXML `.pptx` (including embedded `.xlsx` charts) or PDF 1.7 compliance."""
    bin_path = find_binary(binary)
    proc = subprocess.run(
        [bin_path, "inspect", str(artifact_path), "--json"],
        capture_output=True,
        text=True,
        check=True,
    )
    return json.loads(proc.stdout)


class Deck:
    """Fluent Pythonic deck builder for teams migrating from python-pptx."""

    def __init__(
        self,
        title: str,
        *,
        theme: str = "executive",
        kind: str = "deck",
        size: str = "16:9",
        author: str = "",
        footer: str = "",
    ) -> None:
        self.title = title
        self.theme = theme
        self.kind = kind
        self.size = size
        self.author = author
        self.footer = footer
        self._blocks: list[str] = []

    def cover(self, title: str, subtitle: str = "", kicker: str = "", meta: str = "") -> "Deck":
        lines = ["slide cover {"]
        if kicker:
            lines.append(f'  kicker: {json.dumps(kicker)}')
        lines.append(f'  title: {json.dumps(title)}')
        if subtitle:
            lines.append(f'  subtitle: {json.dumps(subtitle)}')
        if meta:
            lines.append(f'  meta: {json.dumps(meta)}')
        lines.append("}")
        self._blocks.append("\n".join(lines))
        return self

    def slide(self, title: str, body_dsl: str, *, kicker: str = "", subtitle: str = "") -> "Deck":
        lines = [f'slide {json.dumps(title)} {{']
        if kicker:
            lines.append(f'  kicker: {json.dumps(kicker)}')
        if subtitle:
            lines.append(f'  subtitle: {json.dumps(subtitle)}')
        for b in body_dsl.strip().splitlines():
            lines.append(f"  {b}")
        lines.append("}")
        self._blocks.append("\n".join(lines))
        return self

    def to_dsl(self) -> str:
        hdr = [
            "doc {",
            f"  kind: {self.kind}",
            f"  theme: {self.theme}",
            f"  size: {self.size}",
            f"  title: {json.dumps(self.title)}",
        ]
        if self.author:
            hdr.append(f"  author: {json.dumps(self.author)}")
        if self.footer:
            hdr.append(f"  footer: {json.dumps(self.footer)}")
        hdr.append("}")
        return "\n".join(hdr) + "\n\n" + "\n\n".join(self._blocks) + "\n"

    def build(self, out_dir: str | Path, **kwargs: Any) -> dict[str, Any]:
        return build(self.to_dsl(), out_dir, **kwargs)
