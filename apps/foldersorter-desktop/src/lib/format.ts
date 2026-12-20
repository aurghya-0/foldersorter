export function plural(count: number, singular: string, pluralForm = `${singular}s`): string {
  return `${count} ${count === 1 ? singular : pluralForm}`;
}

export function formatBytes(bytes: number): string {
  const units = ["B", "KB", "MB", "GB", "TB"];
  let value = bytes;
  let unit = 0;
  while (value >= 1024 && unit < units.length - 1) {
    value /= 1024;
    unit += 1;
  }
  return `${value.toFixed(unit === 0 ? 0 : value >= 100 ? 0 : 1)} ${units[unit]}`;
}

export function formatTimestamp(iso: string): string {
  const date = new Date(iso);
  if (Number.isNaN(date.getTime())) {
    return iso;
  }
  return new Intl.DateTimeFormat(undefined, {
    dateStyle: "medium",
    timeStyle: "short",
  }).format(date);
}

export function baseName(path: string): string {
  const parts = path.split(/[\\/]/).filter(Boolean);
  return parts[parts.length - 1] ?? path;
}

/** Renders `full` relative to `root` with forward slashes, for compact display. */
export function relativePath(root: string, full: string): string {
  const normalizedRoot = root.replace(/[\\/]+$/, "");
  if (!normalizedRoot) {
    return full;
  }
  const prefix = normalizedRoot.replace(/\\/g, "/").toLowerCase();
  const normalizedFull = full.replace(/\\/g, "/");
  if (normalizedFull.toLowerCase().startsWith(`${prefix}/`)) {
    return normalizedFull.slice(prefix.length + 1);
  }
  return normalizedFull;
}

export function samePath(first: string, second: string): boolean {
  return first.replace(/[\\/]+$/, "").toLowerCase() === second.replace(/[\\/]+$/, "").toLowerCase();
}
