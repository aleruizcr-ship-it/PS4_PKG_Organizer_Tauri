import { useEffect, useMemo, useState } from "react";
import { motion, AnimatePresence } from "framer-motion";
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { open } from "@tauri-apps/plugin-dialog";
import {
  LayoutGrid,
  List,
  FolderSearch,
  RefreshCw,
  RotateCcw,
  FileEdit,
  Search,
  Layers,
  Gamepad2,
  PackagePlus,
  ArrowUpCircle,
  Wrench,
  Cpu,
  AlertTriangle,
  CopyCheck,
  History,
  Settings,
  Disc3,
  FolderOpen,
  Trash2,
  Undo2,
  X,
} from "lucide-react";

import {
  AppSettings,
  CAT_ORDER,
  DuplicateGroup,
  ErrorLogRecord,
  GameGroup,
  PackageRecord,
  RenameApplyResult,
  RenameHistoryRecord,
  RenameProposal,
  ScanProgressEvent,
  categoryBadgeClass,
  formatSize,
  groupPackagesByGame,
  statusBadge,
} from "./types";
import { GameDrawer } from "./components/GameDrawer";
import { RenameModal } from "./components/RenameModal";
import { PendingReview } from "./components/PendingReview";
import { SettingsPanel } from "./components/SettingsPanel";

type NavKey =
  | "library"
  | "all"
  | "BASE"
  | "DLC"
  | "UPDATE"
  | "MOD"
  | "PORT"
  | "pending"
  | "duplicates"
  | "history"
  | "settings";

const DEFAULT_SETTINGS: AppSettings = {
  last_folder: "",
  theme: "ps5-midnight",
  library_view_mode: "grid",
  rename_order: "name_first",
  recursive_scan: false,
  dry_run_mode: false,
  enable_online_search: true,
  source_psn_tmdb: true,
  source_orbispatches: true,
  source_serialstation: true,
  custom_categories: [],
};

export function App() {
  const [nav, setNav] = useState<NavKey>("library");
  const [settings, setSettings] = useState<AppSettings>(DEFAULT_SETTINGS);
  const [folder, setFolder] = useState("");
  const [packages, setPackages] = useState<PackageRecord[]>([]);
  const [search, setSearch] = useState("");
  const [sortBy, setSortBy] = useState("name");

  const [scanning, setScanning] = useState(false);
  const [progress, setProgress] = useState<ScanProgressEvent | null>(null);
  const [ambientCover, setAmbientCover] = useState("");
  const [activeGroupKey, setActiveGroupKey] = useState<string | null>(null);

  const [renameProposals, setRenameProposals] = useState<RenameProposal[] | null>(null);
  const [duplicates, setDuplicates] = useState<DuplicateGroup[]>([]);
  const [scanningDups, setScanningDups] = useState(false);

  const [history, setHistory] = useState<RenameHistoryRecord[]>([]);
  const [errorLogs, setErrorLogs] = useState<ErrorLogRecord[]>([]);
  const [historyTab, setHistoryTab] = useState<"renames" | "errors">("renames");

  const [toast, setToast] = useState<string | null>(null);

  const showToast = (msg: string) => {
    setToast(msg);
    setTimeout(() => setToast((cur) => (cur === msg ? null : cur)), 3400);
  };

  // Apply theme attribute to document root
  useEffect(() => {
    document.documentElement.setAttribute("data-theme", settings.theme || "ps5-midnight");
  }, [settings.theme]);

  // Initial load & scan progress listener
  useEffect(() => {
    (async () => {
      try {
        const s = await invoke<AppSettings>("get_settings");
        setSettings(s);
        if (s.last_folder) {
          setFolder(s.last_folder);
          const list = await invoke<PackageRecord[]>("get_packages", {
            folderPath: s.last_folder,
          });
          setPackages(list);
        }
      } catch (e) {
        console.error(e);
      }
    })();

    const unlistenPromise = listen<ScanProgressEvent>("scan-progress", (ev) => {
      setProgress(ev.payload);
    });
    return () => {
      unlistenPromise.then((fn) => fn());
    };
  }, []);

  const refreshPackages = async (targetFolder = folder) => {
    if (!targetFolder) return;
    try {
      const list = await invoke<PackageRecord[]>("get_packages", { folderPath: targetFolder });
      setPackages(list);
    } catch (e) {
      showToast(`Error cargando paquetes: ${e}`);
    }
  };

  const refreshHistory = async () => {
    try {
      const [h, errs] = await Promise.all([
        invoke<RenameHistoryRecord[]>("get_rename_history", {
          folderPath: folder || null,
        }),
        invoke<ErrorLogRecord[]>("get_error_logs"),
      ]);
      setHistory(h);
      setErrorLogs(errs);
    } catch (e) {
      console.error(e);
    }
  };

  useEffect(() => {
    if (nav === "history") {
      refreshHistory();
    }
  }, [nav, folder]);

  const handleSelectFolder = async () => {
    const picked = await open({
      directory: true,
      multiple: false,
      title: "Seleccionar carpeta raíz de archivos PKG de PS4",
    });
    if (typeof picked === "string" && picked) {
      setFolder(picked);
      await runScan(picked, false);
    }
  };

  const runScan = async (targetFolder: string, force: boolean) => {
    if (!targetFolder) {
      showToast("Selecciona primero una carpeta de PKG");
      return;
    }
    setScanning(true);
    setProgress({ current: 0, total: 0, message: "Escaneando carpeta..." });
    try {
      const list = await invoke<PackageRecord[]>("scan_folder", {
        folderPath: targetFolder,
        forceReanalyze: force,
      });
      setPackages(list);
      showToast(`Análisis completado: ${list.length} archivo(s) PKG`);
    } catch (e) {
      showToast(`Error al analizar: ${e}`);
    } finally {
      setScanning(false);
      setProgress(null);
    }
  };

  const handleUpdateSettings = async (next: AppSettings) => {
    setSettings(next);
    try {
      await invoke("save_settings", { settings: next });
    } catch (e) {
      showToast(`Error guardando configuración: ${e}`);
    }
  };

  const handleOpenRenamePreview = async () => {
    if (!folder || packages.length === 0) {
      showToast("Analiza primero una carpeta con archivos PKG");
      return;
    }
    try {
      const props = await invoke<RenameProposal[]>("preview_renames", { folderPath: folder });
      setRenameProposals(props);
    } catch (e) {
      showToast(`Error generando vista previa: ${e}`);
    }
  };

  const handleRenamesApplied = async (res: RenameApplyResult) => {
    setRenameProposals(null);
    await refreshPackages();
    showToast(
      `Renombrados: ${res.succeeded.length}` +
        (res.failed.length > 0 ? ` · Errores: ${res.failed.length}` : "")
    );
  };

  const handleScanDuplicates = async () => {
    if (!folder) {
      showToast("Selecciona una carpeta primero");
      return;
    }
    setScanningDups(true);
    try {
      const groups = await invoke<DuplicateGroup[]>("scan_duplicates", { folderPath: folder });
      setDuplicates(groups);
      showToast(
        groups.length > 0
          ? `Se encontraron ${groups.length} grupo(s) duplicados por SHA-256`
          : "No se encontraron duplicados exactos por SHA-256"
      );
    } catch (e) {
      showToast(`Error buscando duplicados: ${e}`);
    } finally {
      setScanningDups(false);
    }
  };

  const handleRevertHistory = async (entry: RenameHistoryRecord) => {
    try {
      const msg = await invoke<string>("revert_rename_entry", { entry });
      showToast(msg);
      await refreshPackages();
      await refreshHistory();
    } catch (e) {
      showToast(`${e}`);
    }
  };

  // Filtered list
  const filteredPackages = useMemo(() => {
    const q = search.trim().toLowerCase();
    const catFilter = ["BASE", "DLC", "UPDATE", "MOD", "PORT"].includes(nav) ? nav : "";
    let list = packages.filter((p) => {
      if (catFilter && p.category !== catFilter) return false;
      if (!q) return true;
      return (
        p.current_filename.toLowerCase().includes(q) ||
        p.commercial_name.toLowerCase().includes(q) ||
        p.game_title.toLowerCase().includes(q) ||
        p.associated_game.toLowerCase().includes(q) ||
        p.title_id.toLowerCase().includes(q)
      );
    });
    if (sortBy === "size") {
      list = [...list].sort((a, b) => b.file_size - a.file_size);
    } else if (sortBy === "date") {
      list = [...list].sort((a, b) => b.last_analyzed.localeCompare(a.last_analyzed));
    } else {
      list = [...list].sort((a, b) => {
        const nameA = a.associated_game || a.commercial_name || a.game_title || a.current_filename;
        const nameB = b.associated_game || b.commercial_name || b.game_title || b.current_filename;
        const cmp = nameA.localeCompare(nameB);
        if (cmp !== 0) return cmp;
        const catDiff = (CAT_ORDER[a.category] ?? 99) - (CAT_ORDER[b.category] ?? 99);
        if (catDiff !== 0) return catDiff;
        return a.current_filename.localeCompare(b.current_filename);
      });
    }
    return list;
  }, [packages, search, nav, sortBy]);

  const gameGroups = useMemo(
    () => groupPackagesByGame(filteredPackages, sortBy),
    [filteredPackages, sortBy]
  );

  const activeGroup: GameGroup | null = useMemo(
    () => (activeGroupKey ? gameGroups.find((g) => g.key === activeGroupKey) ?? null : null),
    [activeGroupKey, gameGroups]
  );

  const pendingCount = useMemo(
    () =>
      packages.filter((p) =>
        ["PENDING", "PARTIAL", "UNREADABLE"].includes(p.identification_status)
      ).length,
    [packages]
  );

  const totalSize = useMemo(
    () => packages.reduce((acc, p) => acc + p.file_size, 0),
    [packages]
  );

  const alertCount = useMemo(
    () =>
      pendingCount +
      gameGroups.filter((g) => g.missingBase || g.multipleUpdates > 0).length,
    [pendingCount, gameGroups]
  );

  const navItems: { id: NavKey; label: string; icon: typeof LayoutGrid; badge?: number }[] = [
    { id: "library", label: "Biblioteca", icon: LayoutGrid },
    { id: "all", label: "Todos los PKG", icon: Layers },
    { id: "BASE", label: "Juegos BASE", icon: Gamepad2 },
    { id: "UPDATE", label: "UPDATES", icon: ArrowUpCircle },
    { id: "DLC", label: "DLC", icon: PackagePlus },
    { id: "MOD", label: "MODS", icon: Wrench },
    { id: "PORT", label: "PORTS", icon: Cpu },
    { id: "pending", label: "Pendientes", icon: AlertTriangle, badge: pendingCount },
    { id: "duplicates", label: "Duplicados", icon: CopyCheck },
    { id: "history", label: "Historial", icon: History },
    { id: "settings", label: "Configuración", icon: Settings },
  ];

  return (
    <div className="relative h-screen w-screen flex overflow-hidden bg-[var(--ps-bg-0)] text-slate-100">
      {/* Dynamic PS5 Ambient Backdrop */}
      <div className="pointer-events-none fixed inset-0 z-0 overflow-hidden">
        <div
          className="absolute inset-0"
          style={{
            background:
              "radial-gradient(ellipse 80% 60% at 20% 0%, var(--ps-glow), transparent 65%), linear-gradient(160deg, var(--ps-bg-1) 0%, var(--ps-bg-0) 65%)",
          }}
        />
        {ambientCover && (
          <img
            src={ambientCover}
            alt=""
            className="absolute inset-0 w-full h-full object-cover scale-125 blur-[90px] opacity-[0.18] transition-all duration-700"
          />
        )}
      </div>

      {/* Frosted Glass Sidebar */}
      <aside className="relative z-10 w-64 shrink-0 ps-glass border-r border-white/[0.08] flex flex-col p-4 gap-4">
        {/* PlayStation Brand Card — by Pirka */}
        <div className="relative overflow-hidden p-4 rounded-2xl bg-gradient-to-br from-[#0d2d66]/80 via-[#0a1838]/90 to-[#060c1b]/95 border border-blue-400/25 shadow-lg shadow-blue-950/50">
          <div className="pointer-events-none absolute -top-8 -right-8 w-24 h-24 rounded-full bg-blue-500/20 blur-2xl" />
          <div className="flex items-center justify-between mb-3">
            <div className="flex items-center gap-2">
              <span className="w-2 h-2 rounded-full bg-emerald-400 shadow-[0_0_8px_#34d399]" />
              <span className="text-[10px] font-bold tracking-[0.2em] text-slate-300/80 uppercase">
                PS4 · GoldHEN
              </span>
            </div>
            <div className="flex items-center gap-1.5 text-[11px] font-bold opacity-90">
              <span className="text-emerald-400">△</span>
              <span className="text-rose-400">○</span>
              <span className="text-blue-400">×</span>
              <span className="text-violet-400">□</span>
            </div>
          </div>

          <h1 className="text-[17px] font-black tracking-tight bg-gradient-to-r from-white via-blue-100 to-sky-300 bg-clip-text text-transparent leading-tight">
            PS4 PKG Organizer
          </h1>

          <div className="mt-2 flex items-center justify-between pt-2 border-t border-white/10">
            <span className="inline-flex items-center gap-1.5 text-[11px] font-semibold text-slate-300">
              <span className="text-slate-400 font-normal">by</span>
              <span className="px-2 py-0.5 rounded-md bg-blue-500/20 border border-blue-400/35 text-sky-200 font-extrabold tracking-wide">
                Pirka
              </span>
            </span>
            <span className="text-[9px] font-bold tracking-widest text-blue-300/70 uppercase">
              Carpeta Única
            </span>
          </div>
        </div>

        {/* Navigation */}
        <nav className="flex-1 overflow-y-auto space-y-1 pr-1">
          {navItems.map((item) => {
            const Icon = item.icon;
            const active = nav === item.id;
            return (
              <button
                key={item.id}
                onClick={() => setNav(item.id)}
                className={`w-full flex items-center justify-between px-3.5 py-2.5 rounded-xl text-sm font-medium transition cursor-pointer ${
                  active
                    ? "bg-gradient-to-r from-[#0070d1] to-blue-600 text-white font-semibold shadow-lg shadow-blue-900/40"
                    : "text-slate-400 hover:text-white hover:bg-white/[0.06]"
                }`}
              >
                <span className="flex items-center gap-3">
                  <Icon className="w-4 h-4 shrink-0" />
                  {item.label}
                </span>
                {item.badge !== undefined && item.badge > 0 && (
                  <span className="px-2 py-0.5 text-[10px] font-bold rounded-full bg-rose-500/85 text-white">
                    {item.badge}
                  </span>
                )}
              </button>
            );
          })}
        </nav>

        {/* Bottom Stats Card */}
        <div className="p-3.5 rounded-2xl bg-black/35 border border-white/[0.07] text-xs space-y-1">
          <div className="flex justify-between text-slate-400">
            <span>Total PKG</span>
            <span className="font-bold text-white">{packages.length}</span>
          </div>
          <div className="flex justify-between text-slate-400">
            <span>Espacio</span>
            <span className="font-bold text-blue-300">{formatSize(totalSize)}</span>
          </div>
          {settings.dry_run_mode && (
            <div className="pt-1 text-[10px] font-bold text-amber-300 uppercase tracking-wider">
              ● Modo simulación activo
            </div>
          )}
        </div>
      </aside>

      {/* Main Content Area */}
      <div className="relative z-10 flex-1 flex flex-col min-w-0 overflow-hidden">
        {/* Top Command Bar */}
        <header className="shrink-0 ps-glass border-b border-white/[0.08] px-6 py-3.5 space-y-3">
          <div className="flex flex-wrap items-center gap-3">
            <button
              onClick={handleSelectFolder}
              disabled={scanning}
              className="inline-flex items-center gap-2 px-4 py-2 rounded-xl bg-gradient-to-r from-[#0070d1] to-blue-500 hover:from-blue-500 hover:to-blue-400 text-white font-bold text-xs tracking-wide shadow-lg shadow-blue-900/40 transition cursor-pointer disabled:opacity-50"
            >
              <FolderSearch className="w-4 h-4" />
              SELECCIONAR CARPETA DE PKG
            </button>

            <div className="flex-1 min-w-[180px] text-xs text-slate-400 truncate">
              {folder ? (
                <span>
                  Carpeta raíz: <strong className="text-slate-200 font-mono">{folder}</strong>
                </span>
              ) : (
                "Ninguna carpeta seleccionada"
              )}
            </div>

            <button
              disabled={scanning || !folder}
              onClick={() => runScan(folder, false)}
              className="inline-flex items-center gap-1.5 px-3.5 py-2 rounded-xl bg-white/[0.06] hover:bg-white/[0.12] text-slate-200 font-semibold text-xs transition cursor-pointer disabled:opacity-40"
            >
              <RefreshCw className={`w-3.5 h-3.5 ${scanning ? "animate-spin" : ""}`} />
              Analizar
            </button>

            <button
              disabled={scanning || !folder}
              onClick={() => runScan(folder, true)}
              title="Vuelve a analizar todos los PKG conservando tus clasificaciones manuales"
              className="inline-flex items-center gap-1.5 px-3.5 py-2 rounded-xl bg-white/[0.06] hover:bg-white/[0.12] text-slate-200 font-semibold text-xs transition cursor-pointer disabled:opacity-40"
            >
              <RotateCcw className="w-3.5 h-3.5" />
              Re-analizar
            </button>

            <button
              disabled={scanning || packages.length === 0}
              onClick={handleOpenRenamePreview}
              className="inline-flex items-center gap-1.5 px-4 py-2 rounded-xl bg-gradient-to-r from-emerald-600 to-teal-500 hover:from-emerald-500 hover:to-teal-400 text-white font-bold text-xs shadow-lg shadow-emerald-950/40 transition cursor-pointer disabled:opacity-40"
            >
              <FileEdit className="w-3.5 h-3.5" />
              Revisar renombrados
            </button>
          </div>

          {/* Search & Sort Row */}
          {["library", "all", "BASE", "DLC", "UPDATE", "MOD", "PORT"].includes(nav) && (
            <div className="flex items-center gap-3">
              <div className="relative flex-1">
                <Search className="w-4 h-4 text-slate-400 absolute left-3.5 top-1/2 -translate-y-1/2" />
                <input
                  value={search}
                  onChange={(e) => setSearch(e.target.value)}
                  placeholder="Buscar por nombre de juego, archivo o Title ID (ej: CUSA34390)..."
                  className="w-full pl-10 pr-4 py-2 rounded-full bg-black/40 border border-white/10 text-sm text-white placeholder:text-slate-500 focus:border-blue-400/70 outline-none transition"
                />
              </div>

              <select
                value={sortBy}
                onChange={(e) => setSortBy(e.target.value)}
                className="px-3.5 py-2 rounded-xl bg-black/50 border border-white/10 text-xs font-semibold text-slate-200 outline-none focus:border-blue-400 cursor-pointer"
              >
                <option value="name">Orden: Alfabético</option>
                <option value="size">Orden: Tamaño</option>
                <option value="date">Orden: Fecha</option>
              </select>

              {nav === "library" && (
                <div className="flex items-center p-1 rounded-xl bg-black/40 border border-white/10">
                  <button
                    onClick={() => handleUpdateSettings({ ...settings, library_view_mode: "grid" })}
                    className={`p-1.5 rounded-lg transition cursor-pointer ${
                      settings.library_view_mode !== "list"
                        ? "bg-blue-600 text-white"
                        : "text-slate-400 hover:text-white"
                    }`}
                    title="Cuadrícula PS5"
                  >
                    <LayoutGrid className="w-4 h-4" />
                  </button>
                  <button
                    onClick={() => handleUpdateSettings({ ...settings, library_view_mode: "list" })}
                    className={`p-1.5 rounded-lg transition cursor-pointer ${
                      settings.library_view_mode === "list"
                        ? "bg-blue-600 text-white"
                        : "text-slate-400 hover:text-white"
                    }`}
                    title="Lista"
                  >
                    <List className="w-4 h-4" />
                  </button>
                </div>
              )}
            </div>
          )}

          {/* Progress Bar */}
          {scanning && progress && (
            <div className="flex items-center gap-3 pt-1">
              <div className="flex-1 h-2 rounded-full bg-white/10 overflow-hidden">
                <div
                  className="h-full bg-gradient-to-r from-blue-500 to-cyan-400 transition-all duration-200"
                  style={{
                    width:
                      progress.total > 0
                        ? `${Math.round((progress.current / progress.total) * 100)}%`
                        : "40%",
                  }}
                />
              </div>
              <span className="text-xs text-blue-200 font-medium truncate max-w-xs">
                [{progress.current}/{progress.total}] {progress.message}
              </span>
              <button
                onClick={() => invoke("cancel_scan")}
                className="px-2.5 py-1 rounded-lg bg-rose-600/80 hover:bg-rose-500 text-white text-xs font-bold cursor-pointer"
              >
                Cancelar
              </button>
            </div>
          )}
        </header>

        {/* Scrollable Workspace */}
        <main className="flex-1 overflow-y-auto p-6">
          {/* LIBRARY VIEW */}
          {nav === "library" && (
            <div className="space-y-6">
              {/* Hero KPI Row */}
              <div className="grid grid-cols-2 lg:grid-cols-4 gap-4">
                {[
                  { label: "Juegos en biblioteca", val: String(gameGroups.length), accent: "text-blue-400" },
                  { label: "Archivos PKG", val: String(packages.length), accent: "text-emerald-400" },
                  { label: "Espacio total", val: formatSize(totalSize), accent: "text-violet-400" },
                  { label: "Pendientes / Alertas", val: String(alertCount), accent: "text-amber-400" },
                ].map((kpi) => (
                  <div
                    key={kpi.label}
                    className="ps-glass rounded-2xl p-4 flex flex-col justify-between"
                  >
                    <span className="text-[11px] font-bold uppercase tracking-wider text-slate-400">
                      {kpi.label}
                    </span>
                    <span className={`text-2xl font-extrabold mt-1 ${kpi.accent}`}>
                      {kpi.val}
                    </span>
                  </div>
                ))}
              </div>

              {gameGroups.length === 0 ? (
                <div className="ps-glass rounded-3xl p-16 text-center space-y-4">
                  <Disc3 className="w-16 h-16 text-blue-400/50 mx-auto" />
                  <h2 className="text-xl font-bold text-white">Tu biblioteca PS4 está lista</h2>
                  <p className="text-sm text-slate-400 max-w-md mx-auto">
                    Haz clic en <strong>SELECCIONAR CARPETA DE PKG</strong> para analizar tus archivos sin moverlos ni crear subcarpetas.
                  </p>
                </div>
              ) : settings.library_view_mode !== "list" ? (
                /* PS5 COVER GRID */
                <div className="grid grid-cols-2 sm:grid-cols-3 lg:grid-cols-4 xl:grid-cols-5 2xl:grid-cols-6 gap-5">
                  {gameGroups.map((grp) => (
                    <motion.div
                      key={grp.key}
                      layout
                      onMouseEnter={() => grp.coverUrl && setAmbientCover(grp.coverUrl)}
                      onClick={() => setActiveGroupKey(grp.key)}
                      className="group ps-glass ps-card-glow rounded-2xl overflow-hidden cursor-pointer flex flex-col"
                    >
                      <div className="relative aspect-square bg-slate-950 overflow-hidden flex items-center justify-center">
                        {grp.coverUrl ? (
                          <img
                            src={grp.coverUrl}
                            alt={grp.title}
                            loading="lazy"
                            className="w-full h-full object-cover group-hover:scale-105 transition-transform duration-500"
                          />
                        ) : (
                          <div className="flex flex-col items-center gap-2 text-blue-400/40">
                            <Disc3 className="w-14 h-14" />
                            <span className="text-[10px] font-bold tracking-widest uppercase">PS4 PKG</span>
                          </div>
                        )}
                        <div className="absolute inset-x-0 bottom-0 h-20 bg-gradient-to-t from-[#090e1c] via-[#090e1c]/40 to-transparent" />
                        {grp.minFirmware && (
                          <span className="absolute top-2.5 right-2.5 px-2 py-0.5 rounded-md text-[10px] font-extrabold bg-black/70 backdrop-blur text-emerald-300 border border-emerald-400/30">
                            {grp.minFirmware}
                          </span>
                        )}
                        {(grp.missingBase || grp.worstStatus === "PENDING" || grp.worstStatus === "UNREADABLE") && (
                          <span className="absolute top-2.5 left-2.5 px-2 py-0.5 rounded-md text-[10px] font-extrabold bg-rose-600/90 text-white">
                            {grp.missingBase ? "SIN BASE" : "PENDIENTE"}
                          </span>
                        )}
                      </div>

                      <div className="p-3.5 flex-1 flex flex-col justify-between gap-2">
                        <div>
                          <h3 className="text-sm font-bold text-white line-clamp-2 leading-snug group-hover:text-blue-300 transition">
                            {grp.title}
                          </h3>
                          <div className="flex flex-wrap gap-1 mt-2">
                            {Array.from(new Set(grp.packages.map((p) => p.category)))
                              .slice(0, 3)
                              .map((c) => (
                                <span
                                  key={c}
                                  className={`px-1.5 py-0.5 rounded text-[10px] font-bold border ${categoryBadgeClass(c)}`}
                                >
                                  {c}
                                </span>
                              ))}
                          </div>
                        </div>
                        <div className="flex items-center justify-between text-[11px] text-slate-400 pt-1 border-t border-white/[0.06]">
                          <span>{grp.packages.length} PKG · {formatSize(grp.totalSize)}</span>
                          {grp.titleId && <span className="font-mono text-blue-400/90">{grp.titleId}</span>}
                        </div>
                      </div>
                    </motion.div>
                  ))}
                </div>
              ) : (
                /* EXPANDABLE LIST MODE */
                <div className="space-y-3">
                  {gameGroups.map((grp) => (
                    <div
                      key={grp.key}
                      onMouseEnter={() => grp.coverUrl && setAmbientCover(grp.coverUrl)}
                      onClick={() => setActiveGroupKey(grp.key)}
                      className="ps-glass hover:bg-white/[0.06] hover:border-blue-400/40 rounded-2xl p-4 flex items-center gap-4 transition cursor-pointer"
                    >
                      <div className="w-16 h-16 rounded-xl overflow-hidden bg-slate-950 shrink-0 flex items-center justify-center border border-white/10">
                        {grp.coverUrl ? (
                          <img src={grp.coverUrl} alt="" className="w-full h-full object-cover" />
                        ) : (
                          <Disc3 className="w-8 h-8 text-blue-400/40" />
                        )}
                      </div>
                      <div className="flex-1 min-w-0">
                        <div className="flex items-center gap-2 flex-wrap">
                          <h3 className="font-bold text-white truncate">{grp.title}</h3>
                          {grp.titleId && (
                            <span className="px-2 py-0.5 rounded text-[11px] font-mono font-bold bg-blue-500/20 text-blue-300">
                              {grp.titleId}
                            </span>
                          )}
                          {grp.minFirmware && (
                            <span className="px-2 py-0.5 rounded text-[11px] font-bold bg-emerald-500/20 text-emerald-300">
                              {grp.minFirmware}
                            </span>
                          )}
                        </div>
                        <div className="flex items-center gap-1.5 mt-1.5 flex-wrap">
                          {grp.packages.map((p) => (
                            <span
                              key={p.id ?? p.current_filename}
                              className={`px-2 py-0.5 rounded text-[10px] font-bold border ${categoryBadgeClass(p.category)}`}
                            >
                              {p.category === "UPDATE" && p.version ? `UPDATE ${p.version}` : p.category}
                            </span>
                          ))}
                        </div>
                      </div>
                      <div className="text-right shrink-0">
                        <p className="text-sm font-bold text-white">{formatSize(grp.totalSize)}</p>
                        <p className="text-xs text-slate-400">{grp.packages.length} PKG</p>
                      </div>
                    </div>
                  ))}
                </div>
              )}
            </div>
          )}

          {/* TABLE VIEWS (ALL / BASE / DLC / UPDATE / MOD / PORT) */}
          {["all", "BASE", "DLC", "UPDATE", "MOD", "PORT"].includes(nav) && (
            <div className="ps-glass rounded-3xl overflow-hidden">
              <div className="overflow-x-auto">
                <table className="w-full text-left border-collapse text-xs">
                  <thead className="bg-black/35 border-b border-white/10 text-slate-400 uppercase tracking-wider text-[11px]">
                    <tr>
                      <th className="py-3.5 px-4">Archivo actual</th>
                      <th className="py-3.5 px-4">Juego</th>
                      <th className="py-3.5 px-4">Title ID</th>
                      <th className="py-3.5 px-4">Categoría</th>
                      <th className="py-3.5 px-4">FW</th>
                      <th className="py-3.5 px-4">Tamaño</th>
                      <th className="py-3.5 px-4">Estado</th>
                      <th className="py-3.5 px-4 text-right">Acciones</th>
                    </tr>
                  </thead>
                  <tbody className="divide-y divide-white/[0.05]">
                    {filteredPackages.map((pkg) => {
                      const st = statusBadge(pkg.identification_status);
                      return (
                        <tr
                          key={pkg.id ?? pkg.current_filename}
                          className="hover:bg-white/[0.05] transition"
                        >
                          <td className="py-3 px-4 font-mono text-slate-200 max-w-xs truncate" title={pkg.current_filename}>
                            {pkg.current_filename}
                          </td>
                          <td className="py-3 px-4 font-semibold text-white">
                            {pkg.associated_game || pkg.commercial_name || pkg.game_title || "—"}
                          </td>
                          <td className="py-3 px-4 font-mono text-blue-300">{pkg.title_id || "—"}</td>
                          <td className="py-3 px-4">
                            <span className={`px-2 py-0.5 rounded font-bold border ${categoryBadgeClass(pkg.category)}`}>
                              {pkg.category === "UPDATE" && pkg.version ? `UPDATE ${pkg.version}` : pkg.category}
                            </span>
                          </td>
                          <td className="py-3 px-4 text-emerald-300 font-semibold">{pkg.min_firmware || "—"}</td>
                          <td className="py-3 px-4 text-slate-300">{formatSize(pkg.file_size)}</td>
                          <td className="py-3 px-4">
                            <span className={`px-2 py-0.5 rounded text-[10px] font-bold border ${st.cls}`}>
                              {st.label}
                            </span>
                          </td>
                          <td className="py-3 px-4 text-right">
                            <button
                              onClick={() =>
                                invoke("open_in_explorer", {
                                  folderPath: pkg.folder_path,
                                  filename: pkg.current_filename,
                                })
                              }
                              className="p-1.5 rounded-lg hover:bg-white/10 text-slate-300 hover:text-white transition cursor-pointer"
                              title="Abrir en Explorador"
                            >
                              <FolderOpen className="w-4 h-4" />
                            </button>
                          </td>
                        </tr>
                      );
                    })}
                  </tbody>
                </table>
              </div>
            </div>
          )}

          {/* PENDING REVIEW */}
          {nav === "pending" && (
            <PendingReview
              packages={packages}
              onRefresh={() => refreshPackages()}
              onToast={showToast}
            />
          )}

          {/* DUPLICATES */}
          {nav === "duplicates" && (
            <div className="space-y-4">
              <div className="ps-glass rounded-2xl p-5 flex items-center justify-between gap-4">
                <div>
                  <h2 className="font-bold text-white">Detector de duplicados exactos (SHA-256 nativo en Rust)</h2>
                  <p className="text-xs text-slate-400 mt-0.5">
                    Compara contenido binario real por bloques sin eliminar ningún archivo automáticamente.
                  </p>
                </div>
                <button
                  disabled={scanningDups || !folder}
                  onClick={handleScanDuplicates}
                  className="px-4 py-2.5 rounded-xl bg-blue-600 hover:bg-blue-500 text-white font-bold text-xs transition cursor-pointer disabled:opacity-40"
                >
                  {scanningDups ? "Calculando SHA-256..." : "Buscar duplicados por SHA-256"}
                </button>
              </div>

              {duplicates.map((grp, i) => (
                <div key={grp.file_hash} className="ps-glass rounded-2xl p-4 space-y-2">
                  <div className="flex items-center justify-between text-xs">
                    <span className="font-bold text-amber-300">Grupo #{i + 1} · {formatSize(grp.file_size)}</span>
                    <span className="font-mono text-slate-400 truncate max-w-md">{grp.file_hash}</span>
                  </div>
                  {grp.packages.map((p) => (
                    <div key={p.id ?? p.current_filename} className="flex items-center justify-between p-2.5 rounded-xl bg-black/30 text-xs">
                      <span className="font-mono text-white">{p.current_filename}</span>
                      <button
                        onClick={() =>
                          invoke("open_in_explorer", {
                            folderPath: p.folder_path,
                            filename: p.current_filename,
                          })
                        }
                        className="text-blue-400 hover:underline cursor-pointer"
                      >
                        Abrir en Explorador
                      </button>
                    </div>
                  ))}
                </div>
              ))}
            </div>
          )}

          {/* HISTORY & ERROR LOGS */}
          {nav === "history" && (
            <div className="space-y-4">
              <div className="flex items-center justify-between">
                <div className="flex gap-2">
                  <button
                    onClick={() => setHistoryTab("renames")}
                    className={`px-4 py-2 rounded-xl text-xs font-bold transition cursor-pointer ${
                      historyTab === "renames" ? "bg-blue-600 text-white" : "ps-glass text-slate-300"
                    }`}
                  >
                    Historial de renombrados ({history.length})
                  </button>
                  <button
                    onClick={() => setHistoryTab("errors")}
                    className={`px-4 py-2 rounded-xl text-xs font-bold transition cursor-pointer ${
                      historyTab === "errors" ? "bg-blue-600 text-white" : "ps-glass text-slate-300"
                    }`}
                  >
                    Registro de errores ({errorLogs.length})
                  </button>
                </div>
                {historyTab === "errors" && errorLogs.length > 0 && (
                  <button
                    onClick={async () => {
                      await invoke("clear_error_logs");
                      refreshHistory();
                    }}
                    className="inline-flex items-center gap-1.5 px-3 py-1.5 rounded-xl bg-white/[0.06] hover:bg-white/[0.12] text-xs text-slate-300 cursor-pointer"
                  >
                    <Trash2 className="w-3.5 h-3.5" /> Limpiar
                  </button>
                )}
              </div>

              {historyTab === "renames" ? (
                <div className="ps-glass rounded-3xl overflow-hidden">
                  <table className="w-full text-left border-collapse text-xs">
                    <thead className="bg-black/35 border-b border-white/10 text-slate-400 uppercase text-[11px]">
                      <tr>
                        <th className="py-3 px-4">Fecha</th>
                        <th className="py-3 px-4">Nombre anterior</th>
                        <th className="py-3 px-4">Nombre nuevo</th>
                        <th className="py-3 px-4 text-right">Restaurar</th>
                      </tr>
                    </thead>
                    <tbody className="divide-y divide-white/[0.05]">
                      {history.map((h) => (
                        <tr key={h.id} className="hover:bg-white/[0.04]">
                          <td className="py-3 px-4 text-slate-400">{h.timestamp}</td>
                          <td className="py-3 px-4 font-mono text-slate-300">{h.old_filename}</td>
                          <td className="py-3 px-4 font-mono text-white">{h.new_filename}</td>
                          <td className="py-3 px-4 text-right">
                            {h.reverted ? (
                              <span className="text-slate-500 font-semibold">Restaurado</span>
                            ) : (
                              <button
                                onClick={() => handleRevertHistory(h)}
                                className="inline-flex items-center gap-1 px-3 py-1 rounded-lg bg-amber-600/80 hover:bg-amber-500 text-white font-bold cursor-pointer"
                              >
                                <Undo2 className="w-3 h-3" /> Deshacer
                              </button>
                            )}
                          </td>
                        </tr>
                      ))}
                    </tbody>
                  </table>
                </div>
              ) : (
                <div className="ps-glass rounded-3xl overflow-hidden">
                  <table className="w-full text-left border-collapse text-xs">
                    <thead className="bg-black/35 border-b border-white/10 text-slate-400 uppercase text-[11px]">
                      <tr>
                        <th className="py-3 px-4">Fecha</th>
                        <th className="py-3 px-4">Nivel</th>
                        <th className="py-3 px-4">Archivo</th>
                        <th className="py-3 px-4">Mensaje</th>
                      </tr>
                    </thead>
                    <tbody className="divide-y divide-white/[0.05]">
                      {errorLogs.map((lg) => (
                        <tr key={lg.id}>
                          <td className="py-3 px-4 text-slate-400">{lg.timestamp}</td>
                          <td className="py-3 px-4 font-bold text-amber-300">{lg.level}</td>
                          <td className="py-3 px-4 font-mono text-slate-300">{lg.filename}</td>
                          <td className="py-3 px-4 text-slate-200">{lg.message}</td>
                        </tr>
                      ))}
                    </tbody>
                  </table>
                </div>
              )}
            </div>
          )}

          {/* SETTINGS */}
          {nav === "settings" && (
            <SettingsPanel
              settings={settings}
              currentFolder={folder}
              onChange={handleUpdateSettings}
              onToast={showToast}
            />
          )}
        </main>
      </div>

      {/* PS5 Slide-Over Game Drawer */}
      <GameDrawer
        group={activeGroup}
        onClose={() => setActiveGroupKey(null)}
        onRefresh={() => refreshPackages()}
        onToast={showToast}
      />

      {/* Rename Preview Modal */}
      {renameProposals && (
        <RenameModal
          proposals={renameProposals}
          dryRun={settings.dry_run_mode}
          onClose={() => setRenameProposals(null)}
          onApplied={handleRenamesApplied}
        />
      )}

      {/* Toast Notification */}
      <AnimatePresence>
        {toast && (
          <motion.div
            initial={{ opacity: 0, y: 20 }}
            animate={{ opacity: 1, y: 0 }}
            exit={{ opacity: 0, y: 20 }}
            className="fixed bottom-5 right-5 z-50 ps-glass-strong border border-blue-400/40 px-4 py-3 rounded-2xl shadow-2xl flex items-center gap-3 text-sm text-white"
          >
            <span>{toast}</span>
            <button onClick={() => setToast(null)} className="text-slate-400 hover:text-white cursor-pointer">
              <X className="w-4 h-4" />
            </button>
          </motion.div>
        )}
      </AnimatePresence>
    </div>
  );
}
export default App;
