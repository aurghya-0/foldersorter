import { invoke, isTauri } from "@tauri-apps/api/core";
import { open } from "@tauri-apps/plugin-dialog";
import { mock } from "./mock";

/** True when the page is opened in a regular browser instead of Tauri. */
export const isMock = !isTauri();

export type Screen = "sort" | "usage" | "history" | "settings";

export interface AppInfo {
  version: string;
  configPath: string;
  journalPath: string;
  dataDir: string;
  date: string;
  duplicates: string;
  ignore: string[];
  ignoreDefaults: boolean;
  extensions: Record<string, string>;
}

export interface SortRequest {
  path: string;
  dest?: string | null;
  date?: string | null;
  duplicates?: string | null;
}

export interface PreviewItem {
  name: string;
  from: string;
  to: string;
}

export interface CategoryGroup {
  category: string;
  files: number;
  items: PreviewItem[];
}

export interface MonthGroup {
  month: string;
  files: number;
  categories: CategoryGroup[];
}

export interface DuplicateItem {
  source: string;
  existing: string;
}

export interface Preview {
  sourceRoot: string;
  destRoot: string;
  total: number;
  deduplicated: number;
  skipped: number;
  counts: Record<string, number>;
  months: MonthGroup[];
  duplicates: DuplicateItem[];
}

export interface Failure {
  path: string;
  error: string;
}

export interface SortOutcome {
  moved: number;
  deduplicated: number;
  failures: Failure[];
  journalRunId: string | null;
  journalError: string | null;
  sourceRoot: string;
  destRoot: string;
}

export interface UndoOutcome {
  runId: string;
  sourceRoot: string;
  destRoot: string;
  restored: number;
  remaining: number;
  dryRun: boolean;
  failures: Failure[];
}

export interface UsageCategory {
  category: string;
  bytes: number;
  files: number;
}

export interface Usage {
  path: string;
  totalBytes: number;
  totalFiles: number;
  categories: UsageCategory[];
}

export interface HistoryEntry {
  from: string;
  to: string;
  dedupe: boolean;
}

export interface RunSummary {
  id: string;
  createdAt: string;
  sourceRoot: string;
  destRoot: string;
  entries: number;
  undone: boolean;
  moves: HistoryEntry[];
}

export function errorMessage(error: unknown): string {
  if (error instanceof Error) {
    return error.message;
  }
  if (typeof error === "string") {
    return error;
  }
  try {
    return JSON.stringify(error);
  } catch {
    return String(error);
  }
}

export async function getAppInfo(): Promise<AppInfo> {
  return isMock ? mock.appInfo() : invoke<AppInfo>("app_info");
}

export async function saveDefaults(date: string, duplicates: string): Promise<AppInfo> {
  return isMock ? mock.saveDefaults(date, duplicates) : invoke<AppInfo>("save_defaults", { date, duplicates });
}

export async function preview(request: SortRequest): Promise<Preview> {
  return isMock ? mock.preview(request) : invoke<Preview>("preview", { request });
}

export async function sort(request: SortRequest): Promise<SortOutcome> {
  return isMock ? mock.sort(request) : invoke<SortOutcome>("sort", { request });
}

export async function undoRun(): Promise<UndoOutcome | null> {
  return isMock ? mock.undo() : invoke<UndoOutcome | null>("undo", { dryRun: false });
}

export async function getUsage(path: string): Promise<Usage> {
  return isMock ? mock.usage(path) : invoke<Usage>("usage", { path });
}

export async function getHistory(): Promise<RunSummary[]> {
  return isMock ? mock.history() : invoke<RunSummary[]>("history");
}

export async function pickFolder(title: string, defaultPath?: string): Promise<string | null> {
  if (isMock) {
    return mock.pickFolder(title);
  }
  const selected = await open({
    directory: true,
    multiple: false,
    title,
    defaultPath: defaultPath || undefined,
  });
  if (Array.isArray(selected)) {
    return selected[0] ?? null;
  }
  return selected;
}
