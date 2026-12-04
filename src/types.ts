import { convertFileSrc } from "@tauri-apps/api/core";

export interface PackageRecord {
  id: number | null;
  folder_path: string;
  original_filename: string;
  current_filename: string;
  file_size: number;
  file_mtime: number;
  file_hash: string;
  quick_hash: string;
  title_id: string;
  content_id: string;
  game_title: string;
  commercial_name: string;
  category: string;
  sub_label: string;
  version: string;
  min_firmware: string;
  region: string;
  developer: string;
  associated_game: string;
  associated_title_id: string;
  identification_status: "IDENTIFIED" | "PARTIAL" | "PENDING" | "UNREADABLE" | "MANUAL" | string;
  confidence_level: string;
  confidence_score: number;
  confidence_reason: string;
  error_message: string;
  notes: string;
  cover_path: string;
  is_manual: boolean;
  is_missing: boolean;
  raw_metadata_json: string;
  last_analyzed: string;
}

export interface RenameProposal {
  package_id: number;
  folder_path: string;
  original_filename: string;
  proposed_filename: string;
  category: string;
  identification_summary: string;
  confidence_level: string;
  confidence_score: number;
  action: string;
  selected: boolean;
  conflict_reason: string;
}

export interface RenameApplyResult {
  succeeded: string[];
  failed: string[];
  skipped: number;
}

export interface RenameHistoryRecord {
  id: number;
  package_id: number | null;
  folder_path: string;
  old_filename: string;
  new_filename: string;
  timestamp: string;
  reverted: boolean;
}

export interface ErrorLogRecord {
  id: number;
  timestamp: string;
  level: string;
  filename: string;
  message: string;
}

export interface OnlineMatch {
  source: string;
  commercial_name: string;
  title_id: string;
  cover_url: string;
  confidence: string;
  confidence_score: number;
  reason: string;
}

export interface DlcItemStatus {
  content_id: string;
  name: string;
  dlc_type: string;
  owned: boolean;
}

export interface DlcCheckResult {
  source: string;
  title_id: string;
  total_official: number;
  owned_count: number;
  missing_count: number;
  items: DlcItemStatus[];
  message: string;
}

export interface DuplicateGroup {
  file_hash: string;
  file_size: number;
  packages: PackageRecord[];
}

export interface ScanProgressEvent {
  current: number;
  total: number;
  message: string;
}

export interface AppSettings {
  last_folder: string;
  theme: "ps5-midnight" | "ps5-glacier" | "obsidian-studio" | string;
  library_view_mode: "grid" | "list" | string;
  rename_order: "name_first" | "type_first" | string;
  recursive_scan: boolean;
  dry_run_mode: boolean;
  enable_online_search: boolean;
  source_psn_tmdb: boolean;
  source_orbispatches: boolean;
  source_serialstation: boolean;
  custom_categories: string[];
}

export interface GameGroup {
  key: string;
  title: string;
  titleId: string;
  coverUrl: string;
  minFirmware: string;
  region: string;
  totalSize: number;
  packages: PackageRecord[];
  worstStatus: string;
  missingBase: boolean;
  multipleUpdates: number;
}

export const ALL_CATEGORIES = [
  "BASE",
  "UPDATE",
  "DLC",
  "MOD",
  "PORT",
  "DEMO",
  "HOMEBREW",
  "APLICACIÓN",
  "HERRAMIENTA",
  "CONTENIDO ADICIONAL",
  "DESCONOCIDO",
];

export const CAT_ORDER: Record<string, number> = {
  BASE: 0,
  UPDATE: 1,
  DLC: 2,
  MOD: 3,
  PORT: 4,
};

export function formatSize(bytes: number): string {
  if (!bytes || bytes <= 0) return "0 B";
  const units = ["B", "KB", "MB", "GB", "TB"];
  let val = bytes;
  for (const u of units) {
    if (val < 1024 || u === "TB") {
      return `${val.toFixed(u === "GB" || u === "TB" ? 2 : 1)} ${u}`;
    }
    val /= 1024;
  }
  return `${bytes} B`;
}

export function getCoverUrl(coverPath: string): string {
  if (!coverPath) return "";
  try {
    return convertFileSrc(coverPath);
  } catch {
    return "";
  }
}

export function categoryBadgeClass(cat: string): string {
  switch (cat.toUpperCase()) {
    case "BASE":
      return "bg-blue-500/20 text-blue-300 border-blue-400/30";
    case "UPDATE":
      return "bg-emerald-500/20 text-emerald-300 border-emerald-400/30";
    case "DLC":
      return "bg-violet-500/20 text-violet-300 border-violet-400/30";
    case "MOD":
      return "bg-amber-500/20 text-amber-300 border-amber-400/30";
    case "PORT":
      return "bg-cyan-500/20 text-cyan-300 border-cyan-400/30";
    case "DEMO":
    case "HOMEBREW":
      return "bg-indigo-500/20 text-indigo-300 border-indigo-400/30";
    default:
      return "bg-slate-500/20 text-slate-300 border-slate-400/30";
  }
}

export function statusBadge(status: string): { label: string; cls: string } {
  switch (status) {
    case "IDENTIFIED":
      return { label: "IDENTIFICADO", cls: "bg-emerald-500/15 text-emerald-300 border-emerald-400/30" };
    case "MANUAL":
      return { label: "MANUAL (OK)", cls: "bg-emerald-500/15 text-emerald-300 border-emerald-400/30" };
    case "PARTIAL":
      return { label: "REVISIÓN PARCIAL", cls: "bg-amber-500/15 text-amber-300 border-amber-400/30" };
    case "UNREADABLE":
      return { label: "NO LEGIBLE", cls: "bg-rose-500/15 text-rose-300 border-rose-400/30" };
    default:
      return { label: "PENDIENTE", cls: "bg-rose-500/15 text-rose-300 border-rose-400/30" };
  }
}

export function groupPackagesByGame(packages: PackageRecord[], sortBy: string): GameGroup[] {
  const map = new Map<string, PackageRecord[]>();
  const meta = new Map<string, { title: string; tid: string }>();

  for (const pkg of packages) {
    if (pkg.identification_status === "PENDING" || pkg.identification_status === "UNREADABLE") {
      const k = `__pending__${pkg.id ?? pkg.current_filename}`;
      map.set(k, [pkg]);
      meta.set(k, { title: pkg.current_filename, tid: pkg.title_id });
    } else if (pkg.title_id) {
      const k = `tid:${pkg.title_id.toUpperCase()}`;
      const list = map.get(k) ?? [];
      list.push(pkg);
      map.set(k, list);
      const t = pkg.associated_game || pkg.commercial_name || pkg.game_title || pkg.title_id;
      if (!meta.has(k) || pkg.category === "BASE") {
        meta.set(k, { title: t, tid: pkg.title_id.toUpperCase() });
      }
    } else {
      const name = pkg.associated_game || pkg.commercial_name || pkg.game_title || pkg.current_filename;
      const k = `name:${name.toLowerCase()}`;
      const list = map.get(k) ?? [];
      list.push(pkg);
      map.set(k, list);
      meta.set(k, { title: name, tid: "" });
    }
  }

  const groups: GameGroup[] = [];
  for (const [key, list] of map.entries()) {
    list.sort((a, b) => {
      const catDiff = (CAT_ORDER[a.category] ?? 99) - (CAT_ORDER[b.category] ?? 99);
      if (catDiff !== 0) return catDiff;
      return a.current_filename.localeCompare(b.current_filename);
    });
    const info = meta.get(key)!;
    const coverPkg = list.find((p) => p.cover_path);
    const fwPkg = list.find((p) => p.min_firmware);
    const regPkg = list.find((p) => p.region);
    const statuses = new Set(list.map((p) => p.identification_status));
    const worstStatus = statuses.has("UNREADABLE")
      ? "UNREADABLE"
      : statuses.has("PENDING")
      ? "PENDING"
      : statuses.has("PARTIAL")
      ? "PARTIAL"
      : statuses.has("MANUAL")
      ? "MANUAL"
      : "IDENTIFIED";

    const cats = list.map((p) => p.category);
    const hasBase = cats.includes("BASE") || cats.includes("PORT");
    const hasDep = cats.includes("UPDATE") || cats.includes("DLC");
    const updCount = cats.filter((c) => c === "UPDATE").length;

    groups.push({
      key,
      title: info.title,
      titleId: info.tid,
      coverUrl: coverPkg ? getCoverUrl(coverPkg.cover_path) : "",
      minFirmware: fwPkg?.min_firmware ?? "",
      region: regPkg?.region ?? "",
      totalSize: list.reduce((acc, p) => acc + p.file_size, 0),
      packages: list,
      worstStatus,
      missingBase: hasDep && !hasBase,
      multipleUpdates: updCount > 1 ? updCount : 0,
    });
  }

  if (sortBy === "size") {
    groups.sort((a, b) => b.totalSize - a.totalSize);
  } else if (sortBy === "date") {
    groups.sort((a, b) =>
      (b.packages[0]?.last_analyzed ?? "").localeCompare(a.packages[0]?.last_analyzed ?? "")
    );
  } else {
    groups.sort((a, b) => a.title.localeCompare(b.title));
  }
  return groups;
}
