# KernDeck

**亚 1 MB 纯 Rust 打造的世界级 AI 原生商业演示稿（`.pptx`）与研报（`.pdf`）三端排版引擎。**

[English](README.md) · [简体中文](README_ZH.md) · [DSL 语法手册](DSL_REFERENCE.md) · [同机 A/B 基准报告](BENCHMARK_REPORT.md) · [竞品拆解分析](COMPETITOR_ANALYSIS.md) · [版本迭代日志](ITERATION_LOG.md)

---

> **彻底终结 AI 生成 PPT 的文字溢出、框体重叠，以及 400 MB+ Chromium / LibreOffice 笨重导出管线。**
>
> 一份紧凑的声明式 `.kd` 源码（完整规范 `< 1,000 tokens`），基于**真实 TrueType 字形度量与中英混排断行引擎**，单次编译原生无损输出三大目标：
> 1. **原生可编辑 `.pptx`（ISO/IEC 29500 OOXML）** — 完美支持 PowerPoint、Keynote 与 WPS 二次编辑，内含 `<a:latin>` + `<a:ea>` 中英双字体 Run、原生 `<a:tbl>` 数据表、`<p:grpSp>` 组合矢量图表与演讲者备注。
> 2. **印刷级矢量 `.pdf`（PDF 1.7）** — 内置纯 Rust TrueType 字形子集化器（`CIDFontType2` + `Identity-H` + `ToUnicode` CMap），55 MB 系统 CJK 字体自动压缩至 `< 30 KB`，12 页双语路演 PDF 仅 `175 KB` 且支持全文中英文检索复制。
> 3. **高清逐页 `.png` 审稿图** — 纯 Rust 解析抗锯齿 SDF 图形与 TTF 轮廓光栅化器，与 Poppler PDF 渲染达到 99.9%+ 像素一致性。

![KernDeck 5 套商业咨询与发布会级内置主题](assets/themes_gallery.png)

---

## 核心实测对比（Apple M5 / macOS 26.3.1 同机 A/B 基准）

![KernDeck 同机 A/B 性能与体积对比](assets/benchmark_comparison.png)

| 评估维度 | **KernDeck (`release-lite`)** | `python-pptx 1.0.2` | `ReportLab 5.2.0` | `Chrome 159 Headless` |
| :--- | :--- | :--- | :--- | :--- |
| **单二进制 / 运行时磁盘体积** | **0.70 MB** 全功能（**0.67 MB** 轻量档） | 92.8 MB（132×） | 76.0 MB（108×） | 1,504.4 MB（2,146×） |
| **外部运行时依赖** | **0**（全工作区仅 2 个 Rust crate：`ttf-parser`、`miniz_oxide`） | Python + lxml + Pillow | Python + Pillow | 完整 Chromium 浏览器 |
| **CLI 冷启动耗时（中位数）** | **1.83–4.36 ms** | 127.1 ms | 110.1 ms | 734.7 ms（空白 PDF 启动） |
| **12 页中英双语融资路演 Deck** | **32.2 ms** `.pptx` · **38.3 ms** `.pdf` · **47.2 ms** **双端同时导出** | 139.9 ms（仅 `.pptx`） | 不支持 | 714.5 ms（仅 `.pdf`） |
| **6 页 A4 深度技术财务研报** | **38.5 ms** `.pdf` · **46.4 ms** **`.pptx + .pdf` 双端** | 不支持 | 246.1 ms（仅 `.pdf`） | 716.5 ms（仅 `.pdf`） |
| **10 项 AI 极端混沌负载零缺陷率** | **10 / 10 (100.0%)**（4.3–19.4 ms 收敛） | **0 / 10 (0.0%)** | 不适用 | **0 / 10 (0.0%)** |

完整同机实测环境、脚本与原始 JSON 数据见 [`BENCHMARK_REPORT.md`](BENCHMARK_REPORT.md) 与 [`benchmarks/run_ab_benchmark.py`](benchmarks/run_ab_benchmark.py)。

---

## 杀手级特性：`eval --autofix` 确定性版面质检与零溢出自愈

传统 `python-pptx` 盲目硬编码坐标、浏览器导出直接静默裁切（`overflow: hidden`）；而 KernDeck 基于真实字形包围盒与 WCAG 2.1 亮度公式逐元素精准检测 5 类版面缺陷：

- **`text_overflow`**：精确捕捉文字水平或垂直超出容器边界。
- **`element_overlap`**：检测卡片、列容器、标题、图表与标注框之间的像素级重叠碰撞。
- **`margin_violation`**：防止内容越过安全留白边界或撞击页脚/页码区。
- **`font_too_small`**：强制守护商业演示可读字号下限（PPT 正文 `>= 10.0pt`，A4 研报 `>= 8.5pt`）。
- **`wcag_contrast`**：严格校验 WCAG 2.1 AA 对比度（正文 `>= 4.5:1`，大字/粗体 `>= 3.0:1`），亮色表头自动翻转高对比深邃文字。

执行 `--autofix` 后，引擎按确定性流水线自动修复对比度、抬升过小字号、无损微调间距，并对超载组件执行**基于权重的语义智能拆页**（保留引语与首段上下文、自动为拆页表格复用表头、均匀拆分长列表/卡片网格/代码块/时间轴），直至收敛到 **`0` 缺陷（100/100 满分）**。

![KernDeck eval --autofix 修复前后对比图](assets/autofix_before_after.png)

---

## 商业级实战大样本（全部 0 缺陷 + 逐页人工视觉审稿）

仓库 [`examples/`](examples/) 内置 5 份完整商业示范文件，全部通过 `kerndeck eval` **0 缺陷满分**、OOXML 严格结构校验及 Poppler 中英文 PDF 文本抽取验证：

| 示范案例 | 源码文件 | 页数 | 三端实测体积 | 主题 |
| :--- | :--- | :-: | :--- | :--- |
| **1. AI 基础设施 B 轮融资路演 Deck（中英双语）** | [`examples/01_ai_infra_pitch_deck.kd`](examples/01_ai_infra_pitch_deck.kd) | 12 | `53.8 KB` `.pptx` · `175.0 KB` `.pdf` · 12× 1080p PNG | `executive` |
| **2. 分布式 AI 推理架构与财务深度研报（A4）** | [`examples/02_tech_financial_research_report.kd`](examples/02_tech_financial_research_report.kd) | 6 | `176.3 KB` `.pdf` · `34.9 KB` `.pptx` · 6× 高清 PNG | `editorial` |
| **3. 极简深色硬件新品发布会 Keynote（`NOVA-X1`）** | [`examples/03_dark_product_launch_keynote.kd`](examples/03_dark_product_launch_keynote.kd) | 8 | `31.4 KB` `.pptx` · `151.2 KB` `.pdf` · 8× 1080p PNG | `keynote-dark` |
| **4. 主题巡礼：`venture` & `ivory`** | [`examples/04_theme_venture.kd`](examples/04_theme_venture.kd)、[`examples/05_theme_ivory.kd`](examples/05_theme_ivory.kd) | 2 + 2 | 原生 `.pptx` + `.pdf` + `.png` | `venture`, `ivory` |

<table>
  <tr>
    <td width="50%"><img src="assets/showcase_pitch_p01.png" alt="中英双语融资路演封面" /><br/><sub><b>样本 1（第 1 页）：</b>中英双语 B 轮融资路演封面（<code>executive</code>）</sub></td>
    <td width="50%"><img src="assets/showcase_pitch_p06.png" alt="ARR 增长与 KPI 卡片" /><br/><sub><b>样本 1（第 6 页）：</b>带迷你趋势图的 KPI 卡片 + 面积折线图（<code>executive</code>）</sub></td>
  </tr>
  <tr>
    <td width="50%"><img src="assets/showcase_keynote_p02.png" alt="深色新品发布会主视觉" /><br/><sub><b>样本 3（第 2 页）：</b>径向光晕极简深色新品发布主视觉（<code>keynote-dark</code>）</sub></td>
    <td width="50%"><img src="assets/showcase_keynote_p07.png" alt="硬件参数矩阵与发布时间轴" /><br/><sub><b>样本 3（第 7 页）：</b>产品矩阵表 + 全球交付时间轴（<code>keynote-dark</code>）</sub></td>
  </tr>
</table>

<p align="center">
  <img src="assets/showcase_report_p05.png" alt="A4 财务预测与 DCF 估值研报" width="58%" /><br/>
  <sub><b>样本 2（第 5 页）：</b>机构级 A4 财务模型与 DCF 敏感性矩阵（<code>editorial</code> 衬线中英混排）</sub>
</p>

---

## 快速开始

### 1. 编译超轻量生产二进制
```bash
# 全功能档（0.70 MB）：PPTX + 矢量 PDF + 原生 PNG + Eval/Autofix + Inspect + MCP
cargo build --profile release-lite -p kerndeck-cli

# 极简轻量档（0.67 MB）：PPTX + 矢量 PDF + Eval/Autofix + Inspect + MCP（裁剪 PNG 光栅化器）
cargo build --profile release-lite -p kerndeck-cli --no-default-features
```

### 2. 三端编译、版面质检、一键自愈与合规校验
```bash
# 一键将单份 .kd 编译为可编辑 .pptx、印刷级矢量 .pdf 及 1920×1080 审稿 .png
./target/release-lite/kerndeck build examples/01_ai_infra_pitch_deck.kd -o out/pitch -s 2.0

# 执行版面质检（文字溢出 / 框体重叠 / 安全边距 / 字号下限 / WCAG 对比度）
./target/release-lite/kerndeck eval benchmarks/chaos_demo.kd

# 自动迭代修复直至 0 缺陷，并将修复后的规范 DSL 写回文件
./target/release-lite/kerndeck eval benchmarks/chaos_demo.kd --autofix --write fixed.kd

# 编译时自动开启 --autofix 零溢出安全门禁
./target/release-lite/kerndeck build benchmarks/chaos_demo.kd --autofix -o out/fixed

# 直接校验生成的 OOXML .pptx 或 PDF 1.7 规范结构
./target/release-lite/kerndeck inspect out/pitch/01_ai_infra_pitch_deck.pptx
./target/release-lite/kerndeck inspect out/pitch/01_ai_infra_pitch_deck.pdf
```

### 3. 接入 AI Agent（极简 5 工具 MCP stdio 服务）
KernDeck 内置零依赖 **MCP JSON-RPC 2.0 stdio 服务**，仅暴露 5 个高内聚工具（`get_dsl_spec`、`list_themes`、`eval_layout`、`autofix_document`、`render_document`），上下文开销极低：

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

### 4. 一键运行全量工程门禁
```bash
./scripts/check_release_gates.sh
```
自动验证：工作区 34 项单元/OOXML/Poppler PDF/百页压测/混沌测试/MCP E2E（`-D warnings`）、`clippy --all-targets -D warnings`、轻量档 `<= 1.2 MB`、全功能档 `<= 2.5 MB`、冷启动 `< 20 ms` 及 5 份示例 0 缺陷满分。

---

## 10-Crate 纯 Rust 模块化架构

| Crate | 核心职责 | 第三方依赖 |
| :--- | :--- | :--- |
| `kerndeck-core` | RGBA 色彩与 WCAG 2.1 算法、统一 `Scene` 渲染指令流、零依赖 JSON、CRC32、Deflate/Zlib、XML 校验器 | `miniz_oxide` |
| `kerndeck-font` | 惰性按需加载系统 TTF/TTC、中英混排与中文避头尾（Kinsoku）、行内 `**加粗**`/`` `代码` ``、纯 Rust TTF 子集化 | `ttf-parser` |
| `kerndeck-dsl` | 手写递归下降 `.kd` 解析器、AST、确定性序列化器（支撑 `--autofix` 回写）与 `< 1,000 tokens` AI 规范 | 无 |
| `kerndeck-layout` | 两阶段 Flexbox/Grid 弹性布局、A4 研报自动流式分页、5 套主题、7 种商业矢量图表及全套商业组件 | 无 |
| `kerndeck-eval` | 精确碰撞/溢出/边距/字号/WCAG 检测引擎 + 权重感知多策略 `--autofix` 求解器 | 无 |
| `kerndeck-pptx` | 原生 ISO/IEC 29500 OOXML `.pptx` 编译器（`<a:tbl>`、`<p:grpSp>`、`<a:ea>`、备注页）与严格校验器 | 无 |
| `kerndeck-pdf` | PDF 1.7 矢量编译器（子集化 `CIDFontType2`、`Identity-H`、`ToUnicode`、矢量渐变、书签）与 xref 校验器 | 无 |
| `kerndeck-png` | 纯 Rust 解析抗锯齿圆角 SDF、高斯阴影、TTF 扫描线轮廓光栅化器与 PNG 编码器 | 无 |
| `kerndeck-mcp` | 极简 5 工具 MCP JSON-RPC 2.0 stdio 服务器 | 无 |
| `kerndeck-cli` | 统一命令行入口（`build` / `eval` / `inspect` / `spec` / `themes` / `mcp`）与 `full`/`lite` 编译档位 | 无 |
