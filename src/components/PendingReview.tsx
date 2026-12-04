import { useState, useEffect } from "react";
import { AlertTriangle, Globe, Save, FileEdit, CheckCircle2 } from "lucide-react";
import { invoke } from "@tauri-apps/api/core";
import { ALL_CATEGORIES, OnlineMatch, PackageRecord, formatSize, statusBadge } from "../types";

interface PendingReviewProps {
  packages: PackageRecord[];
  onRefresh: () => void;
  onToast: (msg: string) => void;
}

export function PendingReview({ packages, onRefresh, onToast }: PendingReviewProps) {
  const pending = packages.filter((p) =>
    ["PENDING", "PARTIAL", "UNREADABLE"].includes(p.identification_status)
  );
  const [selectedId, setSelectedId] = useState<number | null>(pending[0]?.id ?? null);
  const [form, setForm] = useState<PackageRecord | null>(pending[0] ?? null);
  const [onlineMsg, setOnlineMsg] = useState("");
  const [searching, setSearching] = useState(false);

  useEffect(() => {
    const found = pending.find((p) => p.id === selectedId) ?? pending[0] ?? null;
    setSelectedId(found?.id ?? null);
    setForm(found ? { ...found } : null);
    setOnlineMsg("");
  }, [packages.length, selectedId]);

  const handleInvestigate = async () => {
    if (!form) return;
    if (!form.title_id.trim()) {
      onToast("Ingresa un Title ID (ej: CUSA34390) para investigar en Internet");
      return;
    }
    setSearching(true);
    setOnlineMsg("Consultando PSN TMDB / ORBISPatches / SerialStation...");
    try {
      const match = await invoke<OnlineMatch | null>("investigate_online", {
        titleId: form.title_id.trim(),
      });
      if (!match) {
        setOnlineMsg("No se encontraron coincidencias fiables. El archivo permanece intacto.");
      } else {
        setOnlineMsg(
          `IDENTIFICACIÓN: ${match.commercial_name} · CONFIANZA: ${match.confidence} · ${match.reason}`
        );
        setForm({
          ...form,
          commercial_name: match.commercial_name || form.commercial_name,
          title_id: match.title_id || form.title_id,
        });
      }
    } catch (e) {
      setOnlineMsg(`Error en consulta online: ${e}`);
    } finally {
      setSearching(false);
    }
  };

  const handleSave = async (renameNow: boolean) => {
    if (!form) return;
    if (!form.commercial_name.trim()) {
      onToast("Indica el nombre comercial del juego antes de aprobar");
      return;
    }
    try {
      const saved = await invoke<PackageRecord>("save_manual_package", { pkg: form });
      if (renameNow && saved.id) {
        const msg = await invoke<string>("rename_single_pkg", {
          packageId: saved.id,
          customName: null,
        });
        onToast(msg);
      } else {
        onToast("Clasificación manual guardada (archivo físico sin cambios)");
      }
      onRefresh();
    } catch (e) {
      onToast(`Error: ${e}`);
    }
  };

  if (pending.length === 0) {
    return (
      <div className="h-full flex flex-col items-center justify-center text-center p-12 ps-glass rounded-3xl">
        <CheckCircle2 className="w-16 h-16 text-emerald-400 mb-4" />
        <h3 className="text-xl font-bold text-white">Sin archivos pendientes</h3>
        <p className="text-sm text-slate-400 mt-1 max-w-md">
          Todos los archivos PKG de esta carpeta están correctamente identificados o verificados manualmente.
        </p>
      </div>
    );
  }

  return (
    <div className="space-y-4">
      <div className="flex items-start gap-3 p-4 rounded-2xl bg-rose-500/10 border border-rose-500/30">
        <AlertTriangle className="w-5 h-5 text-rose-400 shrink-0 mt-0.5" />
        <div>
          <h3 className="font-bold text-rose-200 text-sm">ARCHIVOS PENDIENTES DE IDENTIFICACIÓN</h3>
          <p className="text-xs text-rose-200/80 mt-0.5">
            Estos archivos conservan su nombre físico original intacto y quedan excluidos de los renombrados masivos hasta que los investigues y apruebes manualmente.
          </p>
        </div>
      </div>

      <div className="grid grid-cols-1 lg:grid-cols-12 gap-4">
        {/* Left List */}
        <div className="lg:col-span-5 ps-glass rounded-2xl p-3 space-y-2 max-h-[64vh] overflow-y-auto">
          {pending.map((p) => {
            const st = statusBadge(p.identification_status);
            const active = p.id === selectedId;
            return (
              <button
                key={p.id ?? p.current_filename}
                onClick={() => {
                  setSelectedId(p.id);
                  setForm({ ...p });
                  setOnlineMsg("");
                }}
                className={`w-full text-left p-3.5 rounded-xl border transition cursor-pointer ${
                  active
                    ? "bg-blue-600/25 border-blue-400/50"
                    : "bg-white/[0.02] border-white/[0.06] hover:bg-white/[0.06]"
                }`}
              >
                <div className="flex items-center justify-between gap-2 mb-1">
                  <span className={`px-2 py-0.5 rounded text-[10px] font-bold border ${st.cls}`}>
                    {st.label}
                  </span>
                  <span className="text-[11px] text-slate-400">{formatSize(p.file_size)}</span>
                </div>
                <p className="text-xs font-mono text-white truncate">{p.current_filename}</p>
              </button>
            );
          })}
        </div>

        {/* Right Editor */}
        {form && (
          <div className="lg:col-span-7 ps-glass rounded-2xl p-5 space-y-4">
            <div className="text-xs text-amber-300 bg-amber-500/10 border border-amber-400/20 rounded-xl p-3">
              {form.confidence_reason || form.error_message}
            </div>

            <div className="grid grid-cols-2 gap-3 text-sm">
              <div className="col-span-2">
                <label className="block text-xs text-slate-400 mb-1">Archivo físico actual</label>
                <input
                  readOnly
                  value={form.current_filename}
                  className="w-full px-3 py-2 rounded-xl bg-black/40 border border-white/10 text-slate-300 font-mono text-xs"
                />
              </div>
              <div className="col-span-2">
                <label className="block text-xs text-slate-400 mb-1">Nombre del juego</label>
                <input
                  value={form.commercial_name}
                  placeholder="Ej: GOD OF WAR RAGNARÖK"
                  onChange={(e) => setForm({ ...form, commercial_name: e.target.value })}
                  className="w-full px-3 py-2 rounded-xl bg-slate-950/80 border border-white/10 text-white focus:border-blue-400 outline-none"
                />
              </div>
              <div>
                <label className="block text-xs text-slate-400 mb-1">Title ID (si lo conoces)</label>
                <input
                  value={form.title_id}
                  placeholder="CUSA34390"
                  onChange={(e) => setForm({ ...form, title_id: e.target.value.toUpperCase() })}
                  className="w-full px-3 py-2 rounded-xl bg-slate-950/80 border border-white/10 text-white focus:border-blue-400 outline-none"
                />
              </div>
              <div>
                <label className="block text-xs text-slate-400 mb-1">Categoría</label>
                <select
                  value={form.category}
                  onChange={(e) => setForm({ ...form, category: e.target.value })}
                  className="w-full px-3 py-2 rounded-xl bg-slate-950/90 border border-white/10 text-white focus:border-blue-400 outline-none"
                >
                  {ALL_CATEGORIES.map((c) => (
                    <option key={c} value={c}>
                      {c}
                    </option>
                  ))}
                </select>
              </div>
              <div>
                <label className="block text-xs text-slate-400 mb-1">Subetiqueta / Tipo</label>
                <input
                  value={form.sub_label}
                  placeholder="MOD MENU, PORT PS2, EXPANSIÓN"
                  onChange={(e) => setForm({ ...form, sub_label: e.target.value })}
                  className="w-full px-3 py-2 rounded-xl bg-slate-950/80 border border-white/10 text-white focus:border-blue-400 outline-none"
                />
              </div>
              <div>
                <label className="block text-xs text-slate-400 mb-1">Versión</label>
                <input
                  value={form.version}
                  placeholder="1.05"
                  onChange={(e) => setForm({ ...form, version: e.target.value })}
                  className="w-full px-3 py-2 rounded-xl bg-slate-950/80 border border-white/10 text-white focus:border-blue-400 outline-none"
                />
              </div>
              <div className="col-span-2">
                <label className="block text-xs text-slate-400 mb-1">Observaciones</label>
                <input
                  value={form.notes}
                  onChange={(e) => setForm({ ...form, notes: e.target.value })}
                  className="w-full px-3 py-2 rounded-xl bg-slate-950/80 border border-white/10 text-white focus:border-blue-400 outline-none"
                />
              </div>
            </div>

            {onlineMsg && (
              <div className="text-xs text-blue-200 bg-blue-500/15 border border-blue-400/30 rounded-xl p-3">
                {onlineMsg}
              </div>
            )}

            <div className="flex flex-wrap items-center gap-2.5 pt-2">
              <button
                disabled={searching}
                onClick={handleInvestigate}
                className="inline-flex items-center gap-2 px-4 py-2.5 rounded-xl bg-blue-600 hover:bg-blue-500 text-white font-semibold text-xs transition cursor-pointer"
              >
                <Globe className="w-4 h-4" />
                {searching ? "Buscando..." : "INVESTIGAR EN INTERNET"}
              </button>
              <button
                onClick={() => handleSave(false)}
                className="inline-flex items-center gap-2 px-4 py-2.5 rounded-xl bg-white/[0.08] hover:bg-white/[0.14] text-white font-semibold text-xs transition cursor-pointer"
              >
                <Save className="w-4 h-4" />
                Guardar sin renombrar
              </button>
              <button
                onClick={() => handleSave(true)}
                className="inline-flex items-center gap-2 px-4 py-2.5 rounded-xl bg-emerald-600 hover:bg-emerald-500 text-white font-semibold text-xs transition cursor-pointer"
              >
                <FileEdit className="w-4 h-4" />
                Aprobar y renombrar
              </button>
            </div>
          </div>
        )}
      </div>
    </div>
  );
}
