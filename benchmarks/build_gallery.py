#!/usr/bin/env python3
"""Builds assets/themes_gallery.png showcasing all 7 built-in consulting/financial/keynote themes
plus refreshed curated flagship showcase PNGs."""

import shutil
import subprocess
from pathlib import Path
from PIL import Image, ImageDraw, ImageFont

ROOT = Path(__file__).resolve().parent.parent
BIN = ROOT / "target" / "release-lite" / "kerndeck"
TMP = ROOT / "out" / "gallery_tmp"
ASSETS = ROOT / "assets"


def load_font(size: int, bold: bool = False) -> ImageFont.FreeTypeFont:
    candidates = (
        [("/System/Library/Fonts/HelveticaNeue.ttc", 1)]
        if bold
        else [("/System/Library/Fonts/HelveticaNeue.ttc", 0)]
    )
    for path, idx in candidates:
        if Path(path).exists():
            try:
                return ImageFont.truetype(path, size=size, index=idx)
            except OSError:
                pass
    return ImageFont.load_default()


def render_showcases() -> None:
    if TMP.exists():
        shutil.rmtree(TMP)
    TMP.mkdir(parents=True, exist_ok=True)
    jobs = [
        ("pitch", "examples/01_ai_infra_pitch_deck.kd"),
        ("report", "examples/02_tech_financial_research_report.kd"),
        ("keynote", "examples/03_dark_product_launch_keynote.kd"),
        ("venture", "examples/04_theme_venture.kd"),
        ("ivory", "examples/05_theme_ivory.kd"),
        ("strategy", "examples/06_consulting_strategy_bridge.kd"),
        ("swiss", "examples/07_theme_swiss.kd"),
    ]
    for sub, rel in jobs:
        out_dir = TMP / sub
        subprocess.run(
            [str(BIN), "build", str(ROOT / rel), "-o", str(out_dir), "-f", "png", "-s", "2.0"],
            check=True,
            stdout=subprocess.DEVNULL,
        )


def main() -> None:
    ASSETS.mkdir(parents=True, exist_ok=True)
    render_showcases()

    # Copy curated flagship showcase PNGs into assets/
    copies = [
        (TMP / "pitch/01_ai_infra_pitch_deck_p01.png", ASSETS / "showcase_pitch_p01.png"),
        (TMP / "pitch/01_ai_infra_pitch_deck_p04.png", ASSETS / "showcase_pitch_p04.png"),
        (TMP / "pitch/01_ai_infra_pitch_deck_p06.png", ASSETS / "showcase_pitch_p06.png"),
        (TMP / "report/02_tech_financial_research_report_p05.png", ASSETS / "showcase_report_p05.png"),
        (TMP / "keynote/03_dark_product_launch_keynote_p02.png", ASSETS / "showcase_keynote_p02.png"),
        (TMP / "keynote/03_dark_product_launch_keynote_p07.png", ASSETS / "showcase_keynote_p07.png"),
        (TMP / "strategy/06_consulting_strategy_bridge_p03.png", ASSETS / "showcase_strategy_p03.png"),
        (TMP / "strategy/06_consulting_strategy_bridge_p04.png", ASSETS / "showcase_strategy_p04.png"),
    ]
    for src, dst in copies:
        dst.write_bytes(src.read_bytes())

    # Build 4x2 (7 themes + architecture summary card) gallery montage (2480 x 1060)
    W, H = 2480, 1060
    canvas = Image.new("RGBA", (W, H), (248, 250, 252, 255))
    d = ImageDraw.Draw(canvas)

    # Top header banner
    d.rectangle([0, 0, W, 108], fill=(15, 23, 42, 255))
    d.text(
        (52, 20),
        "KernDeck Built-In Theme Gallery  |  7 Consulting, Financial & Keynote Aesthetic Systems",
        font=load_font(32, True),
        fill=(255, 255, 255, 255),
    )
    d.text(
        (52, 64),
        "Every theme is WCAG 2.1 AA contrast-verified across OOXML .pptx (with synced theme1.xml), Vector .pdf (Subset TTF), and Multi-Core Parallel .png",
        font=load_font(18, False),
        fill=(148, 163, 184, 255),
    )

    cards = [
        ("executive", "Executive Navy", "Consulting & Series B Decks", TMP / "pitch/01_ai_infra_pitch_deck_p06.png", ["#0B1E3F", "#1D4ED8", "#0F766E", "#F8FAFC"]),
        ("keynote-dark", "Obsidian Dark", "AI & Hardware Keynotes", TMP / "keynote/03_dark_product_launch_keynote_p02.png", ["#090D18", "#38BDF8", "#818CF8", "#10B981"]),
        ("editorial", "Editorial Serif", "Equity Research & A4 PDF", TMP / "report/02_tech_financial_research_report_p05.png", ["#0F172A", "#1E3A5F", "#0F766E", "#FFFFFF"]),
        ("venture", "Venture Violet", "High-Growth Storytelling", TMP / "venture/04_theme_venture_p01.png", ["#1E1B4B", "#6366F1", "#06B6D4", "#F8FAFC"]),
        ("ivory", "Ivory Boardroom", "Sovereign & Luxury Strategy", TMP / "ivory/05_theme_ivory_p02.png", ["#14332A", "#B45309", "#1D4ED8", "#FAF8F3"]),
        ("swiss", "Swiss Bauhaus", "Sharp Editorial Grid & Red", TMP / "swiss/07_theme_swiss_p02.png", ["#0A0A0A", "#DC2626", "#1D4ED8", "#FFFFFF"]),
        ("financial", "FT Institutional", "Board Financial Bridges", TMP / "strategy/06_consulting_strategy_bridge_p03.png", ["#881337", "#0F2A4A", "#047857", "#FFF6EE"]),
    ]

    pad_x, top_y = 52, 138
    gap_x, gap_y = 28, 30
    card_w = (W - pad_x * 2 - gap_x * 3) // 4  # 573
    card_h = 432

    for idx, (slug, name, desc, img_path, swatches) in enumerate(cards):
        col = idx % 4
        row = idx // 4
        cx = pad_x + col * (card_w + gap_x)
        cy = top_y + row * (card_h + gap_y)

        # Card frame
        d.rounded_rectangle(
            [cx, cy, cx + card_w, cy + card_h],
            radius=14,
            fill=(255, 255, 255, 255),
            outline=(203, 213, 225, 255),
            width=2,
        )

        # Image preview area
        img_box_w = card_w - 24
        img_box_h = 318
        img = Image.open(img_path).convert("RGBA")
        scale = min(img_box_w / img.width, img_box_h / img.height)
        nw, nh = int(img.width * scale), int(img.height * scale)
        resized = img.resize((nw, nh), Image.Resampling.LANCZOS)
        ix = cx + 12 + (img_box_w - nw) // 2
        iy = cy + 12 + (img_box_h - nh) // 2

        d.rounded_rectangle(
            [cx + 12, cy + 12, cx + 12 + img_box_w, cy + 12 + img_box_h],
            radius=8,
            fill=(241, 245, 249, 255),
        )
        canvas.paste(resized, (ix, iy), resized)
        d.rectangle([ix, iy, ix + nw, iy + nh], outline=(203, 213, 225, 255), width=1)

        # Footer text + palette swatches
        ty = cy + 344
        d.text((cx + 16, ty), f"{slug}", font=load_font(20, True), fill=(29, 78, 216, 255))
        d.text((cx + 16, ty + 28), f"{name} · {desc}", font=load_font(15, False), fill=(71, 85, 105, 255))

        sx = cx + card_w - 18
        for hex_c in reversed(swatches):
            rgb = tuple(int(hex_c[i : i + 2], 16) for i in (1, 3, 5))
            d.ellipse(
                [sx - 15, ty + 3, sx, ty + 18],
                fill=rgb + (255,),
                outline=(148, 163, 184, 255),
                width=1,
            )
            sx -= 20

    # 8th slot: Architecture & v5 Engine Spec Card
    cx = pad_x + 3 * (card_w + gap_x)
    cy = top_y + (card_h + gap_y)
    d.rounded_rectangle(
        [cx, cy, cx + card_w, cy + card_h],
        radius=14,
        fill=(11, 30, 63, 255),
        outline=(56, 189, 248, 255),
        width=2,
    )
    d.text((cx + 26, cy + 28), "ONE .kd SOURCE -> THREE TARGETS", font=load_font(16, True), fill=(56, 189, 248, 255))
    d.text((cx + 26, cy + 58), "Pure-Rust Engine (v5)", font=load_font(28, True), fill=(255, 255, 255, 255))
    bullets = [
        "1. OOXML .pptx (Tables, --native-charts, Media)",
        "2. Vector .pdf (Subset CJK TTF, Clickable TOC)",
        "3. Parallel .png (5.1x Multi-Core SDF Raster)",
        "4. 9 Viz Types (Waterfall, Bubble, Donut, Bar)",
        "5. AI Loop: <1K DSL + 5-Tool MCP + eval --autofix",
        "6. ~0.8 MB Binary · 2 Crates · < 5 ms Cold Start",
    ]
    for i, b in enumerate(bullets):
        d.text((cx + 26, cy + 120 + i * 44), b, font=load_font(16, False), fill=(226, 232, 240, 255))

    out_path = ASSETS / "themes_gallery.png"
    canvas.convert("RGB").save(out_path, format="PNG", optimize=True)
    shutil.rmtree(TMP, ignore_errors=True)
    print(f"Wrote {out_path} ({out_path.stat().st_size / 1024:.1f} KB)")


if __name__ == "__main__":
    main()
