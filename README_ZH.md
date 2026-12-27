# KernDeck

[![CI](https://github.com/bary-lab/kerndeck/actions/workflows/ci.yml/badge.svg)](https://github.com/bary-lab/kerndeck/actions/workflows/ci.yml)
[![Release](https://img.shields.io/github/v/release/bary-lab/kerndeck)](https://github.com/bary-lab/kerndeck/releases)
[![License: MIT](https://img.shields.io/badge/license-MIT-blue.svg)](LICENSE)

**亚 1 MB 纯 Rust 打造的世界级 AI 原生商业演示稿（`.pptx`）与研报（`.pdf`）三端排版引擎。**

[English](README.md) · [简体中文](README_ZH.md) · [DSL 语法手册](DSL_REFERENCE.md) · [同机 A/B 基准报告](BENCHMARK_REPORT.md) · [50 场景通用商业评测](GENERAL_BENCHMARK_REPORT.md) · [竞品拆解分析](COMPETITOR_ANALYSIS.md) · [版本迭代日志](ITERATION_LOG.md)

---

> **彻底终结 AI 生成 PPT 的文字溢出、框体重叠，以及 400 MB+ Chromium / LibreOffice 笨重导出管线。**
>
> 直接写**标准 Markdown（`.md`）**（支持 GFM 表格、CSV 图表与 LaTeX 数学公式）或 `< 1,000 tokens` 声明式 `.kd`——并可直接**提取企业现有 `.pptx` 品牌母版（`--brand corp.pptx`）或逆向导入现有 `.pptx`（`import-pptx`）**——单次编译原生无损输出五大目标：
> 1. **原生可编辑 `.pptx`（ISO/IEC 29500 OOXML）** — 完美支持 PowerPoint、Keynote、WPS 二次编辑；`--native-charts` 输出带**真实内嵌 Excel `.xlsx` 工作簿**的 `<c:chartSpace>` 原生图表，含原生可编辑 Mermaid 架构图形、表格、去重 PNG/JPEG 插图、动态 `theme1.xml` 母版、切页动效与演讲者备注。
> 2. **印刷级矢量 `.pdf`（PDF 1.7 + 竖版 A4 `--handout` 讲义）** — 纯 Rust TrueType 字形子集化器（55 MB 中文字体压至 `< 30 KB`），支持 A4 Form XObject 演讲者备注讲义 PDF、可点击目录与超链接、透明通道 `/SMask`、矢量渐变与完整 `/Info` 元数据。
> 3. **单文件交互式 HTML5 演示稿（`-f html`）** — 零外部 CDN 的纯离线矢量 SVG 演示播放器，支持键盘/触屏翻页、演讲者备注模式（`S` + 下一页预览 + 实时计时器）、全览网格（`G`）、激光笔（`L`）、全屏（`F`）与原生 CSS 切页动效。
> 4. **多核并行高清 `.png` 审稿图** — 12 页 1080p `.png` + `.pptx` + `.pdf` 三端齐发仅 **`160.7 ms`**（**比 Chrome 仅导出单个 `.pdf` 还快 3.5×**）。
> 5. **无损矢量 `.svg`、并行 `mailmerge` 批量生成与浏览器实时工作台** — 多核并行 CSV/JSON 批量定制演示稿（`kerndeck mailmerge`）、`kerndeck serve` 分屏 IDE、`kerndeck-wasm` 与 **Python / Node.js SDK**！

![KernDeck 7 套商业咨询、金融研报与发布会级内置主题](assets/themes_gallery.png)

---

## 核心实测对比（Apple M5 / macOS 26.3.1 同机 A/B 基准）

![KernDeck 同机 A/B 性能与体积对比](assets/benchmark_comparison.png)

| 评估维度 | **KernDeck (`release-lite`)** | `python-pptx 1.0.2` | `ReportLab 5.2.0` | `Chrome 159 Headless` |
| :--- | :--- | :--- | :--- | :--- |
| **单二进制 / 运行时磁盘体积** | **0.80 MB** 全功能（**0.75 MB** 轻量档） | 90.9 MB（114×） | 74.7 MB（94×） | 1,504.4 MB（1,888×） |
| **外部运行时依赖** | **0**（全工作区仅 2 个 Rust crate：`ttf-parser`、`miniz_oxide`） | Python + lxml + Pillow | Python + Pillow | 完整 Chromium 浏览器 |
| **CLI 冷启动耗时（15 次中位数）** | **1.72 ms** | 64.1 ms（37×） | 36.4 ms（21×） | 512.8 ms（298×） |
| **12 页双语路演（`.pptx` + `.pdf`）** | **28.9 ms** `.pptx` · **31.3 ms** `.pdf` · **38.4 ms** **双端齐发** | 94.7 ms（仅 `.pptx`） | 不支持 | 568.0 ms（仅 `.pdf`） |
| **12 页双语路演（含 12× 1080p PNG）** | **160.7 ms**（`.pptx` + `.pdf` + 12× 并行 `.png`） | 不支持 | 不支持 | 不支持 |
| **6 页 A4 深度技术财务研报** | **32.3 ms** `.pdf` · **35.5 ms** **`.pptx + .pdf` 双端** | 不支持 | 188.3 ms（仅 `.pdf`） | 594.7 ms（仅 `.pdf`） |
| **12 项 AI 极端混沌负载零缺陷率** | **12 / 12 (100.0%)**（3.3–16.8 ms 收敛） | **0 / 12 (0.0%)** | 不适用 | **0 / 12 (0.0%)** |
| **50 场景通用商业评测（10 大类）** | **50 / 50 (100.0%)** · 中位 **12.7 ms** · 20 份内嵌 `.xlsx` · 省 **3.92× Token** | — | — | — |

完整基准报告：[`BENCHMARK_REPORT.md`](BENCHMARK_REPORT.md) · [`GENERAL_BENCHMARK_REPORT.md`](GENERAL_BENCHMARK_REPORT.md)。

![KernDeck 50 场景通用商业文档评测](assets/general_domain_benchmark.png)

---

## 杀手级特性：`eval --autofix` 确定性版面质检、留白遥测与自愈

传统 `python-pptx` 盲目硬编码坐标、浏览器导出直接静默裁切（`overflow: hidden`）；而 KernDeck 基于真实字形包围盒、WCAG 2.1 亮度公式与 **48×27 网格留白遥测** 逐元素精准审计：

- **`text_overflow`**：精确捕捉文字水平或垂直超出容器边界。
- **`element_overlap`**：检测卡片、列容器、标题、图表与标注框之间的像素级重叠碰撞。
- **`margin_violation`**：防止内容越过安全留白边界或撞击页脚/页码区。
- **`font_too_small`**：强制守护商业演示可读字号下限（PPT 正文 `>= 10.0pt`，A4 研报 `>= 8.5pt`）。
- **`wcag_contrast`**：严格校验 WCAG 2.1 AA 对比度（正文 `>= 4.5:1`，大字/粗体 `>= 3.0:1`），自动翻转极性。
- **`composition` 构图遥测**：在 `eval --json` 与 MCP `eval_layout` 中输出每页 `whitespace_pct` 留白率、中英双语字数、视觉锚点检测与密度优化建议。

执行 `--autofix` 后，引擎按确定性流水线自动修复对比度、抬升过小字号、无损微调间距，并对超载组件执行**基于权重的语义智能拆页**（长列表、带自动复用表头的超大表格、卡片网格、进度条列表、代码块、时间轴与长段落），直至收敛到 **`0` 缺陷（100/100 满分）**。

![KernDeck eval --autofix 修复前后对比图](assets/autofix_before_after.png)

---

## 商业级实战大样本（11 份源码 · 55 页全覆盖 · 全部 0 缺陷人工审稿）

仓库 [`examples/`](examples/) 内置 11 份商业与开发者示范文件，全部通过 `kerndeck eval` **0 缺陷满分**、OOXML 严格结构校验（`inspect` / `inspect-pptx`）及 Poppler 中英文 PDF 文本抽取验证：

| 示范案例 | 源码文件 | 页数 | 核心特性覆盖 | 主题 |
| :--- | :--- | :-: | :--- | :--- |
| **1. AI 基础设施 B 轮融资路演 Deck（中英双语）** | [`examples/01_ai_infra_pitch_deck.kd`](examples/01_ai_infra_pitch_deck.kd) | 12 | `54.4 KB` `.pptx` · `176.2 KB` `.pdf` · 趋势 KPI、7 种图表、Rust 高亮、备注 | `executive` |
| **2. 分布式 AI 推理架构与财务深度研报（A4）** | [`examples/02_tech_financial_research_report.kd`](examples/02_tech_financial_research_report.kd) | 6 | `188.3 KB` `.pdf` · `35.8 KB` `.pptx` · 机构来源脚注、DCF 估值敏感性矩阵 | `editorial` |
| **3. 极简深色硬件新品发布会 Keynote（`NOVA-X1`）** | [`examples/03_dark_product_launch_keynote.kd`](examples/03_dark_product_launch_keynote.kd) | 8 | `31.9 KB` `.pptx` · `151.3 KB` `.pdf` · 径向光晕暗夜主视觉、参数矩阵 | `keynote-dark` |
| **4. 机构级战略与 EBITDA 价值桥分析报告** | [`examples/06_consulting_strategy_bridge.kd`](examples/06_consulting_strategy_bridge.kd) | 8 | 可点击 `toc`、麦肯锡 `waterfall` 瀑布桥、气泡 `scatter`、`progress`、`quote`、原生 `image`、SQL+Rust `code`、`link` | `financial` |
| **5. 标准 Markdown 直出路演 Deck（零 DSL 门槛）** | [`examples/08_markdown_pitch.md`](examples/08_markdown_pitch.md) | 4 | 标准 `.md` Frontmatter、GFM 表格、CSV 柱状图、LaTeX 数学公式、GitHub 标注 | `executive` |
| **6. 通用商业信息图、SVG 矢量与全屏摄影封面** | [`examples/09_infographics_svg_hero.kd`](examples/09_infographics_svg_hero.kd) | 4 | 全屏 `bg_image` 封面、漏斗图 `funnel`、6 轴雷达图 `radar`、甘特图 `gantt`、SVG 嵌入、18 矢量图标 | `executive` |
| **7. 开发者 Keynote：原生可编辑 Mermaid、多栏与 8 语言代码** | [`examples/10_dev_keynote_code.md`](examples/10_dev_keynote_code.md) | 5 | 原生可编辑 ` ```mermaid ` 架构图（`<p:sp>`+连接器）、`::: columns`、8 语言代码高亮、OOXML 切页动效 | `keynote-dark` |
| **8. 企业大客户 QBR 并行 Mail-Merge 模板 + CSV 数据集** | [`examples/11_qbr_mailmerge_template.kd`](examples/11_qbr_mailmerge_template.kd) + [`enterprise_qbr_accounts.csv`](examples/data/enterprise_qbr_accounts.csv) | 2 | 多核并行 CSV/JSON `{{占位符}}` 批量生成个性化 `.pptx` + `.pdf` + 单文件交互式 `-f html` | `executive` |
| **9. 主题巡礼：`venture` / `ivory` / `swiss`** | [`04_theme_venture.kd`](examples/04_theme_venture.kd)、[`05_theme_ivory.kd`](examples/05_theme_ivory.kd)、[`07_theme_swiss.kd`](examples/07_theme_swiss.kd) | 2+2+2 | 7 套主题完整 WCAG 对比度与五端一致性覆盖 | `venture`, `ivory`, `swiss` |

<table>
  <tr>
    <td width="50%"><img src="assets/showcase_dev_mermaid_p03.png" alt="原生可编辑 Mermaid 架构流程图" /><br/><sub><b>样本 7（第 3 页）：</b>零依赖原生可编辑 <code>mermaid</code> 架构图（Sugiyama 分层 + 子图 + 循环边，<code>keynote-dark</code>）</sub></td>
    <td width="50%"><img src="assets/showcase_dev_code_p02.png" alt="开发者发布会多栏语法高亮代码" /><br/><sub><b>样本 7（第 2 页）：</b>多栏 Markdown + Rust/Python 焦点高亮带代码块（<code>keynote-dark</code>）</sub></td>
  </tr>
  <tr>
    <td width="50%"><img src="assets/showcase_pitch_p01.png" alt="中英双语融资路演封面" /><br/><sub><b>样本 1（第 1 页）：</b>中英双语 B 轮融资路演封面（<code>executive</code>）</sub></td>
    <td width="50%"><img src="assets/showcase_pitch_p04.png" alt="技术架构流与代码高亮" /><br/><sub><b>样本 1（第 4 页）：</b>解耦式推理架构流 + Rust 语法高亮代码块（<code>executive</code>）</sub></td>
  </tr>
  <tr>
    <td width="50%"><img src="assets/showcase_strategy_p03.png" alt="EBITDA 瀑布价值桥与估值倍数表" /><br/><sub><b>样本 4（第 3 页）：</b>Adjusted EBITDA 瀑布桥 + 同业估值表 + 来源脚注（<code>financial</code>）</sub></td>
    <td width="50%"><img src="assets/showcase_strategy_p04.png" alt="气泡前沿图与 OKR 进度条" /><br/><sub><b>样本 4（第 4 页）：</b>多维气泡前沿图 + OKR 进度条 + 衬线拉引语（<code>financial</code>）</sub></td>
  </tr>
  <tr>
    <td width="50%"><img src="assets/showcase_infographics_p02.png" alt="商业转化漏斗与六轴雷达图" /><br/><sub><b>样本 6（第 2 页）：</b>GTM 销售转化漏斗 + 6 轴能力对比雷达图（<code>executive</code>）</sub></td>
    <td width="50%"><img src="assets/showcase_keynote_p02.png" alt="深色新品发布会主视觉" /><br/><sub><b>样本 3（第 2 页）：</b>径向光晕极简深色新品发布主视觉（<code>keynote-dark</code>）</sub></td>
  </tr>
</table>

<p align="center">
  <img src="assets/showcase_mailmerge_html5_v65.png" alt="多核并行 Mail-Merge 批量定制与单文件交互式 HTML5 演示播放器" width="96%" /><br/>
  <sub><b>v6.5.0 多核并行 Mail-Merge 与第 5 原生目标（<code>-f html</code>）：</b>从 CSV/JSON 并发生成个性化企业 QBR 演示稿（<code>4/4</code> 零缺陷，~100 ms），同步导出 <code>.pptx</code>、<code>.pdf</code> 与零外部 CDN 单文件交互式 HTML5 播放器（备注模式 <code>S</code> / 全览网格 <code>G</code> / 激光笔 <code>L</code> / 切页动效）。</sub>
</p>

<p align="center">
  <img src="assets/showcase_import_restyle_v64.png" alt="企业 .pptx 逆向导入、一键换肤与 A4 演讲者讲义 PDF" width="96%" /><br/>
  <sub><b>v6.4.0 企业 PPTX 逆向导入与讲义全链路：</b>通过 <code>kerndeck import-pptx --theme keynote-dark</code> 逆向导入任意企业 <code>.pptx</code> 并一键换肤（0 缺陷），配合 <code>--handout</code> 导出印刷级竖版 A4 演讲者讲义 PDF。</sub>
</p>

<p align="center">
  <img src="assets/showcase_report_p05.png" alt="A4 财务预测与 DCF 估值研报" width="58%" /><br/>
  <sub><b>样本 2（第 5 页）：</b>机构级 A4 财务模型、DCF 敏感性矩阵与估值方法论脚注（<code>editorial</code> 衬线中英混排）</sub>
</p>

---

## 快速开始

### 1. 一行命令自动校验安装（推荐，macOS / Linux / Windows）
一行命令从 [GitHub Releases](https://github.com/bary-lab/kerndeck/releases) 自动识别系统架构、严格校验 `SHA256SUMS.txt` 并安装到 `~/.local/bin`（支持通过 `KERNDECK_INSTALL_DIR` / `KERNDECK_VERSION` 覆盖）：

```bash
# macOS (Apple Silicon arm64) & Linux (x86_64) — 自动检测架构并校验 SHA-256
curl -fsSL https://raw.githubusercontent.com/bary-lab/kerndeck/main/install.sh | sh
```

```powershell
# Windows (x86_64 PowerShell) — 下载 .zip、校验 SHA-256 并安装到 %USERPROFILE%\.local\bin
irm https://raw.githubusercontent.com/bary-lab/kerndeck/main/install.ps1 | iex
```

或使用 Cargo 从源码编译超轻量生产二进制：
```bash
# 全功能档（1.04 MB / 1,060 KB）：五大原生目标（PPTX + PDF/讲义 + HTML5 + SVG + PNG）+ Mail-Merge + import-pptx + Mermaid + 实时工作台 + MCP
cargo build --profile release-lite -p kerndeck-cli

# 极简轻量档（0.99 MB / 1,011 KB）：PPTX + PDF/讲义 + HTML5 + SVG + Mail-Merge + import-pptx + Mermaid + MCP（裁剪 PNG）
cargo build --profile release-lite -p kerndeck-cli --no-default-features
```

### 2. 脚手架初始化、三端编译、质检自愈、回归对比与实时预览
```bash
# 一键初始化商业模板（deck | report | keynote | strategy）
./target/release-lite/kerndeck init strategy my_board_deck.kd

# 直接编译标准 Markdown (.md) 或 .kd 到 PPTX + PDF + 交互式 HTML5 + PNG + SVG 五端
./target/release-lite/kerndeck build examples/10_dev_keynote_code.md -o out/dev_keynote -f pptx,pdf,html,png,svg

# 多核并行数据驱动 Mail-Merge 批量生成个性化客户演示稿（自动 --autofix 零溢出）
./target/release-lite/kerndeck mailmerge examples/11_qbr_mailmerge_template.kd \
  --data examples/data/enterprise_qbr_accounts.csv -o out/qbr -f pptx,pdf,html --name-col account_name

# 逆向导入任意企业 .pptx 为可编辑 .kd 或 .md，一键换肤并零缺陷重编译！
./target/release-lite/kerndeck import-pptx company_deck.pptx -o restyled.kd --theme keynote-dark
./target/release-lite/kerndeck import-pptx company_deck.pptx -o restyled.md --format md

# 导出印刷级竖版 A4 演讲者备注讲义 PDF（<stem>_handout.pdf，支持中英文检索）
./target/release-lite/kerndeck build examples/01_ai_infra_pitch_deck.kd -o out/handout -f pdf --handout

# 直接提取任意企业现有 .pptx 模板的品牌配色/字体/Logo，并一键换肤！
./target/release-lite/kerndeck theme import company_template.pptx -o brand.kdtheme
./target/release-lite/kerndeck build examples/01_ai_infra_pitch_deck.kd --brand company_template.pptx -o out/branded

# 导出带原生内嵌 Excel (.xlsx) 数据工作簿的可编辑图表 .pptx
./target/release-lite/kerndeck build examples/01_ai_infra_pitch_deck.kd -o out/pitch -f pptx --native-charts

# 启动零依赖本地浏览器实时分屏工作台（所见即所得 SVG 预览 + 一键 Autofix / 导出）
./target/release-lite/kerndeck serve examples/08_markdown_pitch.md --port 4173

# Python & Node.js/TypeScript 原生 SDK（3 行代码平替 python-pptx / PptxGenJS）
# Python: bindings/python/kerndeck/   |   Node/TS: bindings/node/   |   WASM: crates/kerndeck-wasm/

# 版面质检 + 留白构图遥测（溢出 / 重叠 / 边距 / 字号 / WCAG 对比度 / 留白率）
./target/release-lite/kerndeck eval examples/06_consulting_strategy_bridge.kd --json

# 自动迭代自愈直至 0 缺陷，并将规范 DSL 写回文件
./target/release-lite/kerndeck eval benchmarks/chaos_demo.kd --autofix --write fixed.kd

# 对比两版 .kd 的版面几何偏移、留白变化与 QA 缺陷回归
./target/release-lite/kerndeck diff old.kd new.kd --strict

# 规范格式化 & 亚 40ms 实时监听热重载
./target/release-lite/kerndeck fmt my_board_deck.kd --write
./target/release-lite/kerndeck watch my_board_deck.kd -o out/live -f png

# 校验生成的 OOXML .pptx / PDF 1.7 或深度审计任意企业 .pptx（配色/字体/图形/动效）
./target/release-lite/kerndeck inspect out/pitch/01_ai_infra_pitch_deck.pptx
./target/release-lite/kerndeck inspect-pptx out/pitch/01_ai_infra_pitch_deck.pptx --json
./target/release-lite/kerndeck inspect out/pitch/01_ai_infra_pitch_deck.pdf
```

### 3. 接入 AI Agent（极简 5 工具 MCP stdio 服务）
KernDeck 内置零依赖 **MCP JSON-RPC 2.0 stdio 服务**，仅暴露 5 个高内聚工具（`get_dsl_spec`、`list_themes`、`eval_layout`、`autofix_document`、`render_document`）：

```json
{
  "mcpServers": {
    "kerndeck": {
      "command": "/path/to/kerndeck/target/release-lite/kerndeck",
      "args": ["mcp"]
    }
  }
}
```

### 4. 一键运行全量工程发布门禁
```bash
./scripts/check_release_gates.sh
```
自动验证：工作区 83 项单元/交互式 HTML5 演示稿/并行 CSV·JSON Mail-Merge/企业 `.pptx` 逆向导入闭环/竖版 A4 演讲讲义 PDF/Mermaid 架构图/OOXML 切页动效/`inspect-pptx`/8 语言语法高亮/多栏 Markdown/OOXML/原生图表/Poppler PDF/40·100·200 页压测/对抗混沌/无系统字体可移植性/MCP E2E 测试（`-D warnings`）、`clippy --all-targets -D warnings`、轻量档 `<= 1.2 MB`、全功能档 `<= 2.5 MB`、冷启动 `< 20 ms`、`sh -n install.sh`、`init`/`fmt --check`/`import-pptx`/`--handout`/`-f html`/`mailmerge`、全部 11 份示例（55 页）0 缺陷满分以及 Python / Node.js SDK 端到端测试。

---

## 11-Crate 纯 Rust 模块化架构

| Crate | 核心职责 | 第三方依赖 |
| :--- | :--- | :--- |
| `kerndeck-core` | RGBA/WCAG 算法、统一 `Scene`/`NativeChart`、纯 Rust PNG/JPEG 解码、JSON、CRC32、Deflate、XML 校验器 | `miniz_oxide` |
| `kerndeck-font` | 惰性跨平台 TTF/TTC 加载、中英避头尾（Kinsoku）、视觉平衡标题、非断行单位斜杠、`*斜体*`/`**粗体**`/`` `代码` ``、TTF 子集化 | `ttf-parser` |
| `kerndeck-dsl` | 手写递归下降 `.kd` 解析器、AST、规范格式化序列化器（支撑 `fmt` 与 `--autofix`）与 `< 1,000 tokens` AI 规范 | 无 |
| `kerndeck-layout` | 两阶段 Flexbox/Grid 弹性布局、A4 研报自动分页、7 套主题、9 种图表及 `toc`/`quote`/`progress`/`image`/`footnote` 组件 | 无 |
| `kerndeck-eval` | 精确碰撞/溢出/边距/字号/WCAG 检测 + 48×27 构图留白遥测 + 权重感知 `--autofix` 求解器 | 无 |
| `kerndeck-pptx` | 原生 ISO/IEC 29500 OOXML 编译器（`<a:tbl>`、`<c:chartSpace>`、`<p:grpSp>`、`<p:pic>`、动态 `theme1.xml`、超链接、备注）与校验器 | 无 |
| `kerndeck-pdf` | PDF 1.7 矢量编译器（子集化 `CIDFontType2`、`ToUnicode`、可点击 `/Link`、JPEG/PNG `/XObject`、`/Outlines`、`/Info`）与校验器 | 无 |
| `kerndeck-png` | 纯 Rust `std::thread::scope` 多核并行 SDF + TTF 扫描线光栅化器与自适应 RGB8/RGBA8 PNG 编码器 | 无 |
| `kerndeck-mcp` | 极简 5 工具 MCP JSON-RPC 2.0 stdio 服务器（支持 `native_charts`、`autofix` 与构图遥测） | 无 |
| `kerndeck-cli` | 统一命令行入口（`build`/`mailmerge`/`eval`/`diff`/`inspect`/`inspect-pptx`/`import-pptx`/`init`/`fmt`/`watch`/`serve`/`spec`/`themes`/`theme import`/`mcp`）与 `full`/`lite` 档位 | 无 |
| `kerndeck-wasm` | 零文件系统纯内存 SVG / Autofix / PPTX 编译库（面向浏览器与嵌入式 WASM 运行时） | 无 |
