// Demo backend used when the UI is opened in a regular browser (for design work
// and `npm run preview`). The real Tauri build never touches this module's data.

import type {
  AppInfo,
  CategoryGroup,
  DuplicateItem,
  HistoryEntry,
  MonthGroup,
  Preview,
  PreviewItem,
  RunSummary,
  SortOutcome,
  SortRequest,
  UndoOutcome,
  Usage,
  UsageCategory,
} from "./api";

const DEMO_ROOT = "C:\\Users\\you\\Downloads";
const DEMO_DEST = "C:\\Users\\you\\Sorted";

let appInfo: AppInfo = {
  version: "0.1.3",
  configPath: "C:\\Users\\you\\.config\\foldersorter\\config.toml",
  journalPath: "C:\\Users\\you\\.config\\foldersorter\\journal.json",
  dataDir: "C:\\Users\\you\\.config\\foldersorter",
  date: "modified",
  duplicates: "rename",
  ignore: [
    ".ds_store",
    "thumbs.db",
    "desktop.ini",
    ".git",
    ".hg",
    ".svn",
    "node_modules",
    "__pycache__",
    ".venv",
    "target",
    "*.tmp",
  ],
  ignoreDefaults: true,
  extensions: { drawing: "Images", psd: "Images", heic: "Images", srt: "Videos" },
};

const DEMO_MONTHS: {
  month: string;
  categories: { category: string; names: string[] }[];
}[] = [
  {
    month: "2026-12",
    categories: [
      {
        category: "Images",
        names: ["screenshot-2026-12-18.png", "holiday-photo.jpg", "design-mockup.png"],
      },
      { category: "Documents", names: ["invoice-2041.pdf", "lease-agreement.docx"] },
      { category: "Videos", names: ["clip-001.mp4"] },
    ],
  },
  {
    month: "2026-11",
    categories: [
      { category: "Documents", names: ["tax-notes.txt", "budget.xlsx"] },
      { category: "Archives", names: ["backup.zip"] },
    ],
  },
  {
    month: "2026-10",
    categories: [
      { category: "Audio", names: ["voice-memo.m4a"] },
      { category: "Code", names: ["scraper.py"] },
    ],
  },
];

function joinPath(base: string, ...parts: string[]): string {
  return [base.replace(/[\\/]+$/, ""), ...parts].join("\\");
}

function buildPreview(request: SortRequest): Preview {
  const sourceRoot = request.path.trim() || DEMO_ROOT;
  const destRoot = request.dest?.trim() || sourceRoot;
  const policy = request.duplicates || appInfo.duplicates;

  const counts: Record<string, number> = {};
  let total = 0;
  const months: MonthGroup[] = DEMO_MONTHS.map((group) => {
    const categories: CategoryGroup[] = group.categories.map((category) => {
      const items: PreviewItem[] = category.names.map((name) => ({
        name,
        from: joinPath(sourceRoot, name),
        to: joinPath(destRoot, group.month, category.category, name),
      }));
      counts[category.category] = (counts[category.category] ?? 0) + items.length;
      total += items.length;
      return { category: category.category, files: items.length, items };
    });
    return {
      month: group.month,
      files: categories.reduce((sum, category) => sum + category.files, 0),
      categories,
    };
  });

  const duplicates: DuplicateItem[] =
    policy === "rename"
      ? []
      : [
          {
            source: joinPath(sourceRoot, "holiday-photo (copy).jpg"),
            existing: joinPath(destRoot, "2026-11", "Images", "holiday-photo.jpg"),
          },
        ];

  return {
    sourceRoot,
    destRoot,
    total,
    deduplicated: policy === "dedupe" ? duplicates.length : 0,
    skipped: policy === "skip" ? duplicates.length : 0,
    counts,
    months,
    duplicates,
  };
}

function previewMoves(preview: Preview): HistoryEntry[] {
  return preview.months.flatMap((month) =>
    month.categories.flatMap((category) =>
      category.items.map((item) => ({ from: item.from, to: item.to, dedupe: false })),
    ),
  );
}

function makeRun(id: string, createdAt: string, moves: HistoryEntry[], undone: boolean): RunSummary {
  return {
    id,
    createdAt,
    sourceRoot: DEMO_ROOT,
    destRoot: DEMO_ROOT,
    entries: moves.length,
    undone,
    moves,
  };
}

const hoursAgo = (hours: number) => new Date(Date.now() - hours * 3_600_000).toISOString();

const runs: RunSummary[] = [
  makeRun(
    "20261218-094212-118",
    hoursAgo(31),
    [
      {
        from: joinPath(DEMO_ROOT, "budget.xlsx"),
        to: joinPath(DEMO_ROOT, "2026-11", "Documents", "budget.xlsx"),
        dedupe: false,
      },
      {
        from: joinPath(DEMO_ROOT, "backup.zip"),
        to: joinPath(DEMO_ROOT, "2026-11", "Archives", "backup.zip"),
        dedupe: false,
      },
      {
        from: joinPath(DEMO_ROOT, "holiday-photo (copy).jpg"),
        to: joinPath(DEMO_ROOT, ".config", "foldersorter", "trash", "run-1", "holiday-photo (copy).jpg"),
        dedupe: true,
      },
    ],
    true,
  ),
  makeRun(
    "20261220-073015-402",
    hoursAgo(3),
    [
      {
        from: joinPath(DEMO_ROOT, "tax-notes.txt"),
        to: joinPath(DEMO_ROOT, "2026-11", "Documents", "tax-notes.txt"),
        dedupe: false,
      },
      {
        from: joinPath(DEMO_ROOT, "screenshot-2026-12-18.png"),
        to: joinPath(DEMO_ROOT, "2026-12", "Images", "screenshot-2026-12-18.png"),
        dedupe: false,
      },
      {
        from: joinPath(DEMO_ROOT, "invoice-2041.pdf"),
        to: joinPath(DEMO_ROOT, "2026-12", "Documents", "invoice-2041.pdf"),
        dedupe: false,
      },
    ],
    false,
  ),
];

const usageCategories: UsageCategory[] = [
  { category: "Videos", bytes: 2_938_091_776, files: 18 },
  { category: "Images", bytes: 1_821_100_032, files: 412 },
  { category: "Archives", bytes: 512_491_520, files: 9 },
  { category: "Documents", bytes: 348_127_232, files: 156 },
  { category: "Audio", bytes: 121_634_816, files: 27 },
  { category: "Apps", bytes: 64_225_280, files: 3 },
  { category: "Setup Files", bytes: 38_797_312, files: 2 },
  { category: "Code", bytes: 12_451_840, files: 84 },
  { category: "Other", bytes: 5_242_880, files: 11 },
];

const copyInfo = (): AppInfo => ({
  ...appInfo,
  ignore: [...appInfo.ignore],
  extensions: { ...appInfo.extensions },
});

export const mock = {
  appInfo(): AppInfo {
    return copyInfo();
  },

  saveDefaults(date: string, duplicates: string): AppInfo {
    appInfo = { ...appInfo, date, duplicates };
    return copyInfo();
  },

  preview(request: SortRequest): Preview {
    return buildPreview(request);
  },

  sort(request: SortRequest): SortOutcome {
    const preview = buildPreview(request);
    const moves = previewMoves(preview);
    const createdAt = new Date().toISOString();
    const id = createdAt.replace(/[-:.TZ]/g, "").slice(0, 18);
    runs.unshift({
      id,
      createdAt,
      sourceRoot: preview.sourceRoot,
      destRoot: preview.destRoot,
      entries: moves.length,
      undone: false,
      moves,
    });
    return {
      moved: preview.total,
      deduplicated: preview.deduplicated,
      failures: [],
      journalRunId: id,
      journalError: null,
      sourceRoot: preview.sourceRoot,
      destRoot: preview.destRoot,
    };
  },

  undo(): UndoOutcome | null {
    const run = runs.find((item) => !item.undone && item.moves.length > 0);
    if (!run) {
      return null;
    }
    run.undone = true;
    return {
      runId: run.id,
      sourceRoot: run.sourceRoot,
      destRoot: run.destRoot,
      restored: run.moves.length,
      remaining: 0,
      dryRun: false,
      failures: [],
    };
  },

  usage(path: string): Usage {
    return {
      path: path.trim() || DEMO_ROOT,
      totalBytes: usageCategories.reduce((sum, category) => sum + category.bytes, 0),
      totalFiles: usageCategories.reduce((sum, category) => sum + category.files, 0),
      categories: usageCategories.map((category) => ({ ...category })),
    };
  },

  history(): RunSummary[] {
    return runs.map((run) => ({ ...run, moves: run.moves.map((move) => ({ ...move })) }));
  },

  pickFolder(title: string): string {
    return title.toLowerCase().includes("destination") ? DEMO_DEST : DEMO_ROOT;
  },
};
