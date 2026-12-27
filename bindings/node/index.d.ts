export interface BuildOptions {
  outDir: string;
  stem?: string;
  formats?: Array<"pptx" | "pdf" | "png" | "svg">;
  scale?: number;
  autofix?: boolean;
  nativeCharts?: boolean;
  brand?: string;
  binary?: string;
}

export interface EvalReport {
  pages: number;
  score: number;
  defects_count?: number;
  defects: Array<{ page: number; kind: string; message: string }>;
  composition?: Array<{
    page: number;
    whitespace_pct: number;
    word_count: number;
    element_count: number;
    has_visual_anchor: boolean;
  }>;
}

export interface BuildResult {
  pages: number;
  elapsed_ms: number;
  eval: EvalReport;
  outputs: Array<{ format: string; path: string; bytes: number }>;
}

export function findBinary(explicit?: string): string;
export function evalLayout(source: string, opts?: { brand?: string; binary?: string }): EvalReport;
export function autofix(source: string, opts?: { brand?: string; binary?: string }): {
  iterations: number;
  initial_defects: number;
  final_report: EvalReport;
  actions: string[];
  fixed_source: string;
};
export function build(source: string, opts: BuildOptions): BuildResult;
export function importBrand(pptxPath: string, opts?: { outPath?: string; binary?: string }): Record<string, unknown>;
export function inspect(artifactPath: string, opts?: { binary?: string }): Record<string, unknown>;
