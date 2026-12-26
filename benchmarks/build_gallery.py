#!/usr/bin/env python3
"""Builds assets/themes_gallery.png showcasing all 5 built-in consulting/keynote themes."""

from pathlib import Path
from PIL import Image, ImageDraw, ImageFont

ROOT = Path(__file__).resolve().parent.parent
SHOW = ROOT / "out" / "final_showcases"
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


def main() -> None:
    ASSETS.mkdir(parents=True, exist_ok=True)

    # Copy curated flagship showcase PNGs into assets/
    copies = [
        (SHOW / "pitch/01_ai_infra_pitch_deck_p01.png", ASSETS / "showcase_pitch_p01.png"),
        (SHOW / "pitch/01_ai_infra_pitch_deck_p06.png", ASSETS / "showcase_pitch_p06.png"),
        (SHOW / "report/02_tech_financial_research_report_p05.png", ASSETS / "showcase_report_p05.png"),
        (SHOW / "keynote/03_dark_product_launch_keynote_p02.png", ASSETS / "showcase_keynote_p02.png"),
        (SHOW / "keynote/03_dark_product_launch_keynote_p07.png", ASSETS / "showcase_keynote_p07.png"),
    ]
    for src, dst in copies:
        dst.write_bytes(src.read_bytes())

    # Build 2x3 (5 themes + architecture badge card) gallery montage (2240 x 1060)
    W, H = 2240, 1080
    canvas = Image.new("RGBA", (W, H), (248, 250, 252, 255))
    d = ImageDraw.Draw(canvas)

    # Top header
    d.rectangle([0, 0, W, 104], fill=(15, 23, 42, 255))
    d.text((54, 20), "KernDeck Built-In Theme Gallery  |  5 Consulting & Keynote Aesthetic Systems", font=load_font(32, True), fill=(255, 255, 255, 255))
    d.text((54, 62), "Every theme is WCAG 2.1 AA contrast-verified across PPTX (OOXML), Vector PDF (Subset TTF), and High-DPI PNG", font=load_font(18, False), fill=(148, 163, 184, 255))

    cards = [
        ("executive", "Executive Navy & Sapphire", "Consulting & Series B Decks", SHOW / "pitch/01_ai_infra_pitch_deck_p06.png", ["#0B1E3F", "#1D4ED8", "#0F766E", "#F8FAFC"]),
        ("keynote-dark", "Obsidian Keynote Dark", "Hardware & AI Launch Keynotes", SHOW / "keynote/03_dark_product_launch_keynote_p02.png", ["#090D18", "#38BDF8", "#818CF8", "#10B981"]),
        ("editorial", "Institutional Editorial Serif", "Equity Research & A4 Reports", SHOW / "report/02_tech_financial_research_report_p01.png", ["#0F172A", "#1E3A8A", "#0F766E", "#FFFFFF"]),
        ("venture", "Venture Violet & Electric Cyan", "High-Growth Startup Storytelling", SHOW / "venture/04_theme_venture_p01.png", ["#1E1B4B", "#6366F1", "#06B6D4", "#F8FAFC"]),
        ("ivory", "Ivory Boardroom & Emerald", "Luxury Strategy & Sovereign Funds", SHOW / "ivory/05_theme_ivory_p02.png", ["#14332A", "#B45309", "#1D4ED8", "#FAF8F3"]),
    ]

    pad_x, top_y = 54, 136
    gap_x, gap_y = 34, 34
    card_w = (W - pad_x * 2 - gap_x * 2) // 3  # 688
    card_h = 442

    for idx, (slug, name, desc, img_path, swatches) in enumerate(cards):
        col = idx % 3
        row = idx // 3
        cx = pad_x + col * (card_w + gap_x)
        cy = top_y + row * (card_h + gap_y)

        # Card frame
        d.rounded_rectangle([cx, cy, cx + card_w, cy + card_h], radius=16, fill=(255, 255, 255, 255), outline=(203, 213, 225, 255), width=2)

        # Image preview area
        img_box_w = card_w - 28
        img_box_h = 336
        img = Image.open(img_path).convert("RGBA")
        # Fit preserving aspect ratio cleanly inside preview box
        scale = min(img_box_w / img.width, img_box_h / img.height)
        nw, nh = int(img.width * scale), int(img.height * scale)
        resized = img.resize((nw, nh), Image.Resampling.LANCZOS)
        ix = cx + 14 + (img_box_w - nw) // 2
        iy = cy + 14 + (img_box_h - nh) // 2

        d.rounded_rectangle([cx + 14, cy + 14, cx + 14 + img_box_w, cy + 14 + img_box_h], radius=10, fill=(241, 245, 249, 255))
        canvas.paste(resized, (ix, iy), resized)
        d.rectangle([ix, iy, ix + nw, iy + nh], outline=(203, 213, 225, 255), width=1)

        # Footer text + palette swatches
        ty = cy + 362
        d.text((cx + 18, ty), f"{slug}", font=load_font(20, True), fill=(29, 78, 216, 255))
        d.text((cx + 18, ty + 28), f"{name} · {desc}", font=load_font(15, False), fill=(71, 85, 105, 255))

        # Swatch dots on top-right of footer
        sx = cx + card_w - 24
        for hex_c in reversed(swatches):
            rgb = tuple(int(hex_c[i:i+2], 16) for i in (1, 3, 5))
            d.ellipse([sx - 16, ty + 2, sx, ty + 18], fill=rgb + (255,), outline=(148, 163, 184, 255), width=1)
            sx -= 22

    # 6th slot: Architecture & Tri-Target Summary Card
    cx = pad_x + 2 * (card_w + gap_x)
    cy = top_y + (card_h + gap_y)
    d.rounded_rectangle([cx, cy, cx + card_w, cy + card_h], radius=16, fill=(11, 30, 63, 255), outline=(56, 189, 248, 255), width=2)
    d.text((cx + 32, cy + 32), "ONE .kd SOURCE -> THREE TARGETS", font=load_font(18, True), fill=(56, 189, 248, 255))
    d.text((cx + 32, cy + 68), "Zero-Dependency Rust Engine", font=load_font(30, True), fill=(255, 255, 255, 255))
    bullets = [
        "1. Native OOXML .pptx (Editable Text, Tables & Groups)",
        "2. Print Vector .pdf (Subset CJK+Latin TrueType CID)",
        "3. High-DPI .png Review Renders (Analytical AA SDF)",
        "4. Compact <1,000-Token AI DSL + 5-Tool MCP Server",
        "5. Deterministic eval --autofix (100% Zero-Defect)",
        "6. 0.70 MB Full / 0.67 MB Lite · < 5 ms Cold Start",
    ]
    for i, b in enumerate(bullets):
        d.text((cx + 32, cy + 132 + i * 44), b, font=load_font(18, False), fill=(226, 232, 240, 255))

    out_path = ASSETS / "themes_gallery.png"
    canvas.convert("RGB").save(out_path, format="PNG", optimize=True)
    print(f"Wrote {out_path} ({out_path.stat().st_size / 1024:.1f} KB)")


if __name__ == "__main__":
    main()
