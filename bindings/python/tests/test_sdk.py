import shutil
import sys
import tempfile
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
import kerndeck  # noqa: E402


def main() -> None:
    tmp = Path(tempfile.mkdtemp(prefix="kerndeck_py_test_"))
    try:
        # 1. Fluent Deck builder -> PPTX (with embedded Excel charts) + PDF + SVG
        deck = (
            kerndeck.Deck("Python SDK Deck", theme="executive", footer="PYTHON SDK TEST")
            .cover("Python Native Drop-In", subtitle="3 lines of Python -> zero-overflow PPTX & PDF")
            .slide(
                "Quarterly ARR",
                'chart bar title="ARR ($M)" unit="M" {\n  labels: ["Q1", "Q2", "Q3", "Q4"]\n  series "Cloud": [10, 18, 29, 44]\n}',
                kicker="01 · METRICS",
            )
        )
        res = deck.build(tmp / "fluent", formats=("pptx", "pdf", "svg"), native_charts=True)
        assert res["pages"] == 2
        assert res["eval"]["score"] == 100
        pptx_path = next(o["path"] for o in res["outputs"] if o["format"] == "pptx")
        audit = kerndeck.inspect(pptx_path)
        assert audit["valid"] is True
        assert audit["native_charts"] == 1
        assert audit["embedded_xlsx"] == 1

        # 2. Corporate PPTX Brand Import via Python SDK
        brand = kerndeck.import_brand(pptx_path)
        assert brand["accent"].startswith("#")

        # 3. Direct Markdown + Autofix via Python SDK
        md = "# Markdown via Python\nDirect build with math $E = mc^2$.\n"
        qa = kerndeck.eval_layout(md)
        assert qa["score"] == 100
        print("Python SDK E2E PASS (fluent Deck, native XLSX charts, brand import, Markdown)")
    finally:
        shutil.rmtree(tmp, ignore_errors=True)


if __name__ == "__main__":
    main()
