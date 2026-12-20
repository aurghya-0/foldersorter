const CATEGORY_COLORS: Record<string, string> = {
  Documents: "#5b9bf8",
  Images: "#f07ab0",
  Videos: "#a78bfa",
  Audio: "#f5b942",
  "Setup Files": "#2dd4bf",
  Apps: "#4ade80",
  Archives: "#fb923c",
  Code: "#38bdf8",
  Other: "#9ca3af",
};

/** Maps a folder label such as "Images Folder" or "Images" to its accent color. */
export function categoryColor(label: string): string {
  const base = label.replace(/ Folder$/, "");
  for (const [name, color] of Object.entries(CATEGORY_COLORS)) {
    if (base === name || base.startsWith(`${name} `)) {
      return color;
    }
  }
  return CATEGORY_COLORS.Other;
}

export function categoryBase(label: string): string {
  return label.replace(/ Folder$/, "");
}
