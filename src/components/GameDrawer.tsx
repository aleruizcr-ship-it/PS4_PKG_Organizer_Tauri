import { useEffect, useState } from "react";
import { motion, AnimatePresence } from "framer-motion";
import {
  X,
  FolderOpen,
  Copy,
  Check,
  Edit3,
  FileEdit,
  Disc3,
  ShieldCheck,
  AlertTriangle,
  Save,
  PackageSearch,
  CheckCircle2,
  CircleDashed,
  Loader2,
} from "lucide-react";
import { invoke } from "@tauri-apps/api/core";
import {
  ALL_CATEGORIES,
  DlcCheckResult,
  GameGroup,
  PackageRecord,
  categoryBadgeClass,
  formatSize,
  statusBadge,
} from "../types";

interface GameDrawerProps {
  group: GameGroup | null;
  onClose: () => void;
  onRefresh: () => void;
  onToast: (msg: string) => void;
}

export function GameDrawer({ group, onClose, onRefresh, onToast }: GameDrawerProps) {
  const [editingPkg, setEditingPkg] = useState<PackageRecord | null>(null);
  const [copiedId, setCopiedId] = useState(false);

  const [checkingDlcs, setCheckingDlcs] = useState(false);
  const [dlcResult, setDlcResult] = useState<DlcCheckResult | null>(null);
  const [dlcFilter, setDlcFilter] = useState<"missing" | "owned" | "all">("missing");

  useEffect(() => {
    setEditingPkg(null);
    setDlcResult(null);
    setCheckingDlcs(false);
    setDlcFilter("missing");
  }, [group?.key]);

  const copyText = (txt: string, label: string) => {
    navigator.clipboard.writeText(txt);
    setCopiedId(true);
    onToast(`${label} copiado al portapapeles`);
    setTimeout(() => setCopiedId(false), 1500);
  };

  const handleOpenExplorer = async (pkg: PackageRecord) => {
    try {
      await invoke("open_in_explorer", {
        folderPath: pkg.folder_path,
        filename: pkg.current_filename,
      });
    } catch (e) {
      onToast(`Error: ${e}`);
    }
  };

  const handleRenameSingle = async (pkg: PackageRecord) => {
    if (!pkg.id) return;
    try {
      const msg = await invoke<string>("rename_single_pkg", {
        packageId: pkg.id,
        customName: null,
      });
      onToast(msg);
      onRefresh();
    } catch (e) {
      onToast(`${e}`);
    }
  };

  const handleSaveManual = async () => {
    if (!editingPkg) return;
    try {
      await invoke("save_manual_package", { pkg: editingPkg });
      onToast("Clasificación manual guardada correctamente");
      setEditingPkg(null);
      onRefresh();
    } catch (e) {
      onToast(`Error al guardar: ${e}`);
    }
  };

  const handleCheckMissingDlcs = async () => {
    if (!group || !group.titleId) {
      onToast("Este juego no tiene un Title ID CUSA para verificar DLCs");
      return;
    }
    setCheckingDlcs(true);
    try {
      const ownedDlcs = group.packages.filter((p) => p.category === "DLC");
      const ownedContentIds = ownedDlcs.map((p) => p.content_id).filter(Boolean);
      const ownedDlcNames = ownedDlcs
        .map((p) => p.sub_label || p.game_title || p.current_filename)
        .filter(Boolean);

      const res = await invoke<DlcCheckResult>("check_missing_dlcs", {
        titleId: group.titleId,
        region: group.region || "EUR",
        gameTitle: group.title,
        ownedContentIds,
        ownedDlcNames,
      });
      setDlcResult(res);
      setDlcFilter(res.missing_count > 0 ? "missing" : "all");
    } catch (e) {
      onToast(`Error consultando DLCs: ${e}`);
    } finally {
      setCheckingDlcs(false);
    }
  };

  const visibleDlcItems = dlcResult
    ? dlcResult.items.filter((i) =>
        dlcFilter === "missing" ? !i.owned : dlcFilter === "owned" ? i.owned : true
      )
    : [];

  return (
    <AnimatePresence>
      {group && (
        <>
          <motion.div
            initial={{ opacity: 0 }}
            animate={{ opacity: 1 }}
            exit={{ opacity: 0 }}
            onClick={() => {
              setEditingPkg(null);
              onClose();
            }}
            className="fixed inset-0 z-40 bg-black/65 backdrop-blur-sm"
          />

          <motion.aside
            initial={{ x: "100%" }}
            animate={{ x: 0 }}
            exit={{ x: "100%" }}
            transition={{ type: "spring", damping: 30, stiffness: 320 }}
            className="fixed right-0 top-0 bottom-0 z-50 w-full max-w-2xl ps-glass-strong border-l border-white/10 flex flex-col overflow-hidden shadow-2xl"
          >
            {/* Hero Cover Banner */}
            <div className="relative h-56 shrink-0 overflow-hidden bg-slate-950">
              {group.coverUrl && (
                <img
                  src={group.coverUrl}
                  alt=""
                  className="absolute inset-0 w-full h-full object-cover scale-125 blur-2xl opacity-45"
                />
              )}
              <div className="absolute inset-0 bg-gradient-to-t from-[#0a0f1c] via-[#0a0f1c]/65 to-transparent" />

              <button
                onClick={() => {
                  setEditingPkg(null);
                  onClose();
                }}
                className="absolute top-4 right-4 p-2 rounded-full bg-black/50 hover:bg-white/15 text-slate-200 transition cursor-pointer"
              >
                <X className="w-5 h-5" />
              </button>

              <div className="relative h-full flex items-end gap-5 p-6">
                <div className="w-32 h-32 rounded-2xl overflow-hidden shadow-2xl border border-white/15 bg-slate-900 shrink-0 flex items-center justify-center">
                  {group.coverUrl ? (
                    <img src={group.coverUrl} alt={group.title} className="w-full h-full object-cover" />
                  ) : (
                    <Disc3 className="w-12 h-12 text-blue-400/50" />
                  )}
                </div>

                <div className="min-w-0 flex-1 pb-1">
                  <div className="flex flex-wrap items-center gap-2 mb-2">
                    {group.titleId && (
                      <button
                        onClick={() => copyText(group.titleId, "Title ID")}
                        className="inline-flex items-center gap-1.5 px-2.5 py-0.5 rounded-md text-xs font-bold bg-blue-500/20 text-blue-300 border border-blue-400/30 hover:bg-blue-500/30 transition cursor-pointer"
                      >
                        {copiedId ? <Check className="w-3 h-3" /> : <Copy className="w-3 h-3" />}
                        {group.titleId}
                      </button>
                    )}
                    {group.minFirmware && (
                      <span className="px-2.5 py-0.5 rounded-md text-xs font-bold bg-emerald-500/20 text-emerald-300 border border-emerald-400/30">
                        {group.minFirmware}
                      </span>
                    )}
                    {group.region && (
                      <span className="px-2 py-0.5 rounded-md text-xs font-semibold bg-white/10 text-slate-300">
                        {group.region}
                      </span>
                    )}
                  </div>
                  <h2 className="text-2xl font-extrabold text-white tracking-tight truncate">
                    {group.title}
                  </h2>
                  <p className="text-sm text-slate-400 mt-1">
                    {group.packages.length} archivo(s) PKG · {formatSize(group.totalSize)} en carpeta raíz única
                  </p>
                </div>
              </div>
            </div>

            {/* Body */}
            <div className="flex-1 overflow-y-auto p-6 space-y-5">
              {group.missingBase && (
                <div className="flex items-center gap-3 p-3.5 rounded-xl bg-amber-500/10 border border-amber-400/30 text-amber-200 text-sm">
                  <AlertTriangle className="w-5 h-5 shrink-0 text-amber-400" />
                  <span>
                    Este juego tiene <strong>UPDATE o DLC</strong>, pero no se encontró su paquete <strong>BASE</strong> en esta carpeta.
                  </span>
                </div>
              )}

              {/* Missing DLC Checker Section */}
              {group.titleId && group.titleId.startsWith("CUSA") && !editingPkg && (
                <div className="p-4 rounded-2xl bg-white/[0.035] border border-white/[0.08] space-y-3">
                  <div className="flex flex-wrap items-center justify-between gap-2">
                    <div>
                      <h3 className="text-sm font-bold text-white flex items-center gap-2">
                        <PackageSearch className="w-4 h-4 text-violet-400" />
                        Verificador de DLCs faltantes
                      </h3>
                      <p className="text-xs text-slate-400 mt-0.5">
                        Compara tus PKG contra el catálogo oficial de PlayStation Store.
                      </p>
                    </div>
                    <button
                      disabled={checkingDlcs}
                      onClick={handleCheckMissingDlcs}
                      className="inline-flex items-center gap-1.5 px-3.5 py-2 rounded-xl bg-violet-600/85 hover:bg-violet-500 text-white font-bold text-xs transition cursor-pointer disabled:opacity-50"
                    >
                      {checkingDlcs ? (
                        <>
                          <Loader2 className="w-3.5 h-3.5 animate-spin" />
                          Consultando...
                        </>
                      ) : (
                        <>
                          <PackageSearch className="w-3.5 h-3.5" />
                          {dlcResult ? "Volver a verificar" : "Verificar DLCs faltantes"}
                        </>
                      )}
                    </button>
                  </div>

                  {dlcResult && (
                    <div className="space-y-3 pt-2 border-t border-white/[0.07]">
                      <div
                        className={`text-xs font-semibold px-3 py-2 rounded-xl border ${
                          dlcResult.total_official === 0
                            ? "bg-slate-500/10 border-slate-500/30 text-slate-300"
                            : dlcResult.missing_count === 0
                            ? "bg-emerald-500/10 border-emerald-400/30 text-emerald-300"
                            : "bg-amber-500/10 border-amber-400/30 text-amber-200"
                        }`}
                      >
                        {dlcResult.message}
                      </div>

                      {dlcResult.total_official > 0 && (
                        <>
                          <div className="flex items-center gap-2 text-xs">
                            <button
                              onClick={() => setDlcFilter("missing")}
                              className={`px-3 py-1 rounded-lg font-bold transition cursor-pointer ${
                                dlcFilter === "missing"
                                  ? "bg-rose-500/25 text-rose-200 border border-rose-400/40"
                                  : "bg-white/[0.04] text-slate-400 hover:text-white"
                              }`}
                            >
                              Faltantes ({dlcResult.missing_count})
                            </button>
                            <button
                              onClick={() => setDlcFilter("owned")}
                              className={`px-3 py-1 rounded-lg font-bold transition cursor-pointer ${
                                dlcFilter === "owned"
                                  ? "bg-emerald-500/25 text-emerald-200 border border-emerald-400/40"
                                  : "bg-white/[0.04] text-slate-400 hover:text-white"
                              }`}
                            >
                              Descargados ({dlcResult.owned_count})
                            </button>
                            <button
                              onClick={() => setDlcFilter("all")}
                              className={`px-3 py-1 rounded-lg font-bold transition cursor-pointer ${
                                dlcFilter === "all"
                                  ? "bg-blue-500/25 text-blue-200 border border-blue-400/40"
                                  : "bg-white/[0.04] text-slate-400 hover:text-white"
                              }`}
                            >
                              Todos ({dlcResult.total_official})
                            </button>
                          </div>

                          <div className="max-h-56 overflow-y-auto space-y-1.5 pr-1">
                            {visibleDlcItems.map((item) => (
                              <div
                                key={item.content_id}
                                className={`flex items-center justify-between gap-2 px-3 py-2 rounded-xl border text-xs ${
                                  item.owned
                                    ? "bg-emerald-500/[0.06] border-emerald-500/20"
                                    : "bg-rose-500/[0.06] border-rose-500/20"
                                }`}
                              >
                                <div className="flex items-center gap-2 min-w-0">
                                  {item.owned ? (
                                    <CheckCircle2 className="w-4 h-4 text-emerald-400 shrink-0" />
                                  ) : (
                                    <CircleDashed className="w-4 h-4 text-rose-400 shrink-0" />
                                  )}
                                  <div className="min-w-0">
                                    <p className="font-semibold text-white truncate" title={item.name}>
                                      {item.name}
                                    </p>
                                    <p className="text-[10px] font-mono text-slate-400 truncate">
                                      {item.content_id}
                                    </p>
                                  </div>
                                </div>

                                <div className="flex items-center gap-2 shrink-0">
                                  <span
                                    className={`px-2 py-0.5 rounded text-[10px] font-bold ${
                                      item.owned
                                        ? "bg-emerald-500/20 text-emerald-300"
                                        : "bg-rose-500/20 text-rose-300"
                                    }`}
                                  >
                                    {item.owned ? "LO TIENES" : "NO DESCARGADO"}
                                  </span>
                                  <button
                                    onClick={() => copyText(item.content_id, "Content ID del DLC")}
                                    title="Copiar Content ID"
                                    className="p-1 rounded-md hover:bg-white/10 text-slate-400 hover:text-white cursor-pointer"
                                  >
                                    <Copy className="w-3.5 h-3.5" />
                                  </button>
                                </div>
                              </div>
                            ))}
                          </div>
                        </>
                      )}
                    </div>
                  )}
                </div>
              )}

              {editingPkg ? (
                <div className="p-5 rounded-2xl bg-white/[0.04] border border-blue-400/30 space-y-4">
                  <div className="flex items-center justify-between">
                    <h3 className="font-bold text-white flex items-center gap-2">
                      <Edit3 className="w-4 h-4 text-blue-400" />
                      Clasificación manual
                    </h3>
                    <button
                      onClick={() => setEditingPkg(null)}
                      className="text-xs text-slate-400 hover:text-white cursor-pointer"
                    >
                      Cancelar
                    </button>
                  </div>

                  <div className="grid grid-cols-2 gap-3 text-sm">
                    <div className="col-span-2">
                      <label className="block text-xs text-slate-400 mb-1">Nombre comercial del juego</label>
                      <input
                        value={editingPkg.commercial_name}
                        onChange={(e) =>
                          setEditingPkg({ ...editingPkg, commercial_name: e.target.value })
                        }
                        className="w-full px-3 py-2 rounded-lg bg-slate-950/80 border border-white/10 text-white focus:border-blue-400 outline-none"
                      />
                    </div>
                    <div>
                      <label className="block text-xs text-slate-400 mb-1">Title ID</label>
                      <input
                        value={editingPkg.title_id}
                        onChange={(e) =>
                          setEditingPkg({ ...editingPkg, title_id: e.target.value.toUpperCase() })
                        }
                        className="w-full px-3 py-2 rounded-lg bg-slate-950/80 border border-white/10 text-white focus:border-blue-400 outline-none"
                      />
                    </div>
                    <div>
                      <label className="block text-xs text-slate-400 mb-1">Categoría</label>
                      <select
                        value={editingPkg.category}
                        onChange={(e) =>
                          setEditingPkg({ ...editingPkg, category: e.target.value })
                        }
                        className="w-full px-3 py-2 rounded-lg bg-slate-950/90 border border-white/10 text-white focus:border-blue-400 outline-none"
                      >
                        {ALL_CATEGORIES.map((c) => (
                          <option key={c} value={c}>
                            {c}
                          </option>
                        ))}
                      </select>
                    </div>
                    <div>
                      <label className="block text-xs text-slate-400 mb-1">Subetiqueta (ej: MOD MENU, PORT PS2)</label>
                      <input
                        value={editingPkg.sub_label}
                        onChange={(e) =>
                          setEditingPkg({ ...editingPkg, sub_label: e.target.value })
                        }
                        className="w-full px-3 py-2 rounded-lg bg-slate-950/80 border border-white/10 text-white focus:border-blue-400 outline-none"
                      />
                    </div>
                    <div>
                      <label className="block text-xs text-slate-400 mb-1">Versión</label>
                      <input
                        value={editingPkg.version}
                        onChange={(e) =>
                          setEditingPkg({ ...editingPkg, version: e.target.value })
                        }
                        className="w-full px-3 py-2 rounded-lg bg-slate-950/80 border border-white/10 text-white focus:border-blue-400 outline-none"
                      />
                    </div>
                    <div className="col-span-2">
                      <label className="block text-xs text-slate-400 mb-1">Observaciones</label>
                      <input
                        value={editingPkg.notes}
                        onChange={(e) =>
                          setEditingPkg({ ...editingPkg, notes: e.target.value })
                        }
                        className="w-full px-3 py-2 rounded-lg bg-slate-950/80 border border-white/10 text-white focus:border-blue-400 outline-none"
                      />
                    </div>
                  </div>

                  <button
                    onClick={handleSaveManual}
                    className="inline-flex items-center gap-2 px-4 py-2 rounded-xl bg-blue-600 hover:bg-blue-500 text-white font-semibold text-sm transition cursor-pointer"
                  >
                    <Save className="w-4 h-4" />
                    Guardar clasificación manual
                  </button>
                </div>
              ) : (
                <div className="space-y-3">
                  <div className="flex items-center justify-between">
                    <h3 className="text-xs font-bold uppercase tracking-wider text-slate-400">
                      Orden sugerido de instalación en GoldHEN
                    </h3>
                    <span className="text-xs text-slate-500 flex items-center gap-1">
                      <ShieldCheck className="w-3.5 h-3.5 text-emerald-400" />
                      Solo lectura segura
                    </span>
                  </div>

                  {group.packages.map((pkg, idx) => {
                    const st = statusBadge(pkg.identification_status);
                    const catLabel =
                      pkg.category === "UPDATE" && pkg.version
                        ? `UPDATE ${pkg.version}`
                        : pkg.sub_label && ["MOD", "PORT", "DLC"].includes(pkg.category)
                        ? `${pkg.category} · ${pkg.sub_label}`
                        : pkg.category;

                    return (
                      <div
                        key={pkg.id ?? pkg.current_filename}
                        className="p-4 rounded-2xl bg-white/[0.035] hover:bg-white/[0.06] border border-white/[0.07] transition space-y-3"
                      >
                        <div className="flex items-start justify-between gap-3">
                          <div className="flex items-center gap-2.5 flex-wrap">
                            <span className="w-6 h-6 rounded-full bg-blue-500/20 text-blue-300 text-xs font-extrabold flex items-center justify-center border border-blue-400/30">
                              {idx + 1}
                            </span>
                            <span
                              className={`px-2.5 py-0.5 rounded-md text-xs font-bold border ${categoryBadgeClass(
                                pkg.category
                              )}`}
                            >
                              {catLabel}
                            </span>
                            <span className={`px-2 py-0.5 rounded-md text-[11px] font-bold border ${st.cls}`}>
                              {st.label}
                            </span>
                            {pkg.min_firmware && (
                              <span className="text-xs text-emerald-300/90 font-semibold">
                                {pkg.min_firmware}
                              </span>
                            )}
                          </div>
                          <span className="text-xs font-semibold text-slate-400 shrink-0">
                            {formatSize(pkg.file_size)}
                          </span>
                        </div>

                        <p className="text-sm font-mono text-slate-200 break-all bg-black/30 px-3 py-2 rounded-lg border border-white/[0.05]">
                          {pkg.current_filename}
                        </p>

                        <p className="text-xs text-slate-400">
                          {pkg.confidence_reason || pkg.error_message}
                        </p>

                        <div className="flex flex-wrap items-center gap-2 pt-1">
                          <button
                            onClick={() => handleOpenExplorer(pkg)}
                            className="inline-flex items-center gap-1.5 px-3 py-1.5 rounded-lg text-xs font-semibold bg-white/[0.06] hover:bg-white/[0.12] text-slate-200 transition cursor-pointer"
                          >
                            <FolderOpen className="w-3.5 h-3.5" />
                            Explorador
                          </button>
                          <button
                            onClick={() => setEditingPkg({ ...pkg })}
                            className="inline-flex items-center gap-1.5 px-3 py-1.5 rounded-lg text-xs font-semibold bg-white/[0.06] hover:bg-white/[0.12] text-slate-200 transition cursor-pointer"
                          >
                            <Edit3 className="w-3.5 h-3.5" />
                            Editar / Clasificar
                          </button>
                          {(pkg.identification_status === "IDENTIFIED" ||
                            pkg.identification_status === "MANUAL") && (
                            <button
                              onClick={() => handleRenameSingle(pkg)}
                              className="inline-flex items-center gap-1.5 px-3 py-1.5 rounded-lg text-xs font-semibold bg-blue-600/80 hover:bg-blue-500 text-white transition cursor-pointer"
                            >
                              <FileEdit className="w-3.5 h-3.5" />
                              Renombrar este PKG
                            </button>
                          )}
                        </div>
                      </div>
                    );
                  })}
                </div>
              )}
            </div>
          </motion.aside>
        </>
      )}
    </AnimatePresence>
  );
}
