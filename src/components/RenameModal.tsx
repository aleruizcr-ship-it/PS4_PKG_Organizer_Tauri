import { useState } from "react";
import { motion } from "framer-motion";
import { X, CheckCircle2, ShieldAlert, FileEdit } from "lucide-react";
import { invoke } from "@tauri-apps/api/core";
import { RenameApplyResult, RenameProposal, categoryBadgeClass } from "../types";

interface RenameModalProps {
  proposals: RenameProposal[];
  dryRun: boolean;
  onClose: () => void;
  onApplied: (result: RenameApplyResult) => void;
}

export function RenameModal({ proposals: initial, dryRun, onClose, onApplied }: RenameModalProps) {
  const [items, setItems] = useState<RenameProposal[]>(initial);
  const [applying, setApplying] = useState(false);

  const eligibleCount = items.filter((i) => i.action === "RENOMBRAR").length;
  const selectedCount = items.filter((i) => i.action === "RENOMBRAR" && i.selected).length;
  const excludedCount = items.filter((i) => i.action.includes("EXCLUIDO")).length;

  const toggleAll = (checked: boolean) => {
    setItems((prev) =>
      prev.map((p) => (p.action === "RENOMBRAR" ? { ...p, selected: checked } : p))
    );
  };

  const toggleOne = (idx: number) => {
    setItems((prev) =>
      prev.map((p, i) =>
        i === idx && p.action === "RENOMBRAR" ? { ...p, selected: !p.selected } : p
      )
    );
  };

  const handleApply = async () => {
    if (selectedCount === 0) return;
    setApplying(true);
    try {
      const res = await invoke<RenameApplyResult>("apply_renames", { proposals: items });
      onApplied(res);
    } finally {
      setApplying(false);
    }
  };

  return (
    <div className="fixed inset-0 z-50 flex items-center justify-center bg-black/75 backdrop-blur-md p-6">
      <motion.div
        initial={{ opacity: 0, scale: 0.96, y: 12 }}
        animate={{ opacity: 1, scale: 1, y: 0 }}
        className="w-full max-w-6xl max-h-[86vh] ps-glass-strong rounded-3xl flex flex-col overflow-hidden shadow-2xl border border-white/15"
      >
        {/* Header */}
        <div className="flex items-center justify-between px-6 py-5 border-b border-white/10">
          <div>
            <h2 className="text-xl font-extrabold text-white flex items-center gap-2.5">
              <FileEdit className="w-5 h-5 text-blue-400" />
              Vista previa de renombrado
              {dryRun && (
                <span className="px-2.5 py-0.5 text-xs rounded-full bg-amber-500/20 text-amber-300 border border-amber-400/30">
                  MODO SIMULACIÓN
                </span>
              )}
            </h2>
            <p className="text-xs text-slate-400 mt-1">
              Los archivos pendientes de identificación quedan excluidos automáticamente y conservan su nombre original.
            </p>
          </div>
          <button
            onClick={onClose}
            className="p-2 rounded-full hover:bg-white/10 text-slate-300 transition cursor-pointer"
          >
            <X className="w-5 h-5" />
          </button>
        </div>

        {/* Subbar */}
        <div className="flex flex-wrap items-center justify-between gap-3 px-6 py-3 bg-white/[0.02] border-b border-white/[0.06] text-xs">
          <div className="flex items-center gap-2">
            <button
              onClick={() => toggleAll(true)}
              className="px-3 py-1.5 rounded-lg bg-white/[0.07] hover:bg-white/[0.14] text-slate-200 font-semibold transition cursor-pointer"
            >
              Seleccionar elegibles ({eligibleCount})
            </button>
            <button
              onClick={() => toggleAll(false)}
              className="px-3 py-1.5 rounded-lg bg-white/[0.05] hover:bg-white/[0.12] text-slate-300 font-semibold transition cursor-pointer"
            >
              Deseleccionar todos
            </button>
          </div>

          <div className="flex items-center gap-4 text-slate-400">
            <span>
              Seleccionados: <strong className="text-emerald-300">{selectedCount}</strong>
            </span>
            <span>
              Excluidos (pendientes): <strong className="text-rose-300">{excludedCount}</strong>
            </span>
            <span>
              Total: <strong className="text-white">{items.length}</strong>
            </span>
          </div>
        </div>

        {/* Table */}
        <div className="flex-1 overflow-auto">
          <table className="w-full text-left border-collapse text-xs">
            <thead className="sticky top-0 bg-[#0b1222]/95 backdrop-blur border-b border-white/10 text-slate-400 uppercase tracking-wider text-[11px]">
              <tr>
                <th className="py-3 px-4 w-12">Ok</th>
                <th className="py-3 px-4">Nombre original</th>
                <th className="py-3 px-4">Nombre propuesto</th>
                <th className="py-3 px-4">Categoría</th>
                <th className="py-3 px-4">Confianza</th>
                <th className="py-3 px-4">Acción</th>
              </tr>
            </thead>
            <tbody className="divide-y divide-white/[0.05]">
              {items.map((prop, idx) => {
                const isEligible = prop.action === "RENOMBRAR";
                const isExcluded = prop.action.includes("EXCLUIDO");
                return (
                  <tr
                    key={`${prop.package_id}-${idx}`}
                    onClick={() => toggleOne(idx)}
                    className={`transition ${
                      isEligible
                        ? "hover:bg-blue-500/10 cursor-pointer"
                        : "opacity-70 bg-black/20"
                    }`}
                  >
                    <td className="py-3 px-4">
                      <input
                        type="checkbox"
                        disabled={!isEligible}
                        checked={prop.selected}
                        onChange={() => toggleOne(idx)}
                        onClick={(e) => e.stopPropagation()}
                        className="w-4 h-4 accent-blue-500 rounded cursor-pointer"
                      />
                    </td>
                    <td className="py-3 px-4 font-mono text-slate-300 max-w-xs truncate" title={prop.original_filename}>
                      {prop.original_filename}
                    </td>
                    <td className="py-3 px-4 font-mono text-white font-semibold max-w-sm truncate" title={prop.proposed_filename}>
                      {prop.proposed_filename}
                      {prop.conflict_reason && (
                        <span className="block text-[10px] text-amber-300 font-sans font-normal mt-0.5">
                          {prop.conflict_reason}
                        </span>
                      )}
                    </td>
                    <td className="py-3 px-4">
                      <span className={`px-2 py-0.5 rounded-md font-bold border ${categoryBadgeClass(prop.category)}`}>
                        {prop.category}
                      </span>
                    </td>
                    <td className="py-3 px-4 text-slate-300">
                      {prop.confidence_level} ({prop.confidence_score}%)
                    </td>
                    <td className="py-3 px-4 font-bold">
                      {isEligible ? (
                        <span className="text-emerald-400 inline-flex items-center gap-1">
                          <CheckCircle2 className="w-3.5 h-3.5" /> RENOMBRAR
                        </span>
                      ) : isExcluded ? (
                        <span className="text-rose-400 inline-flex items-center gap-1">
                          <ShieldAlert className="w-3.5 h-3.5" /> EXCLUIDO
                        </span>
                      ) : (
                        <span className="text-slate-500">SIN CAMBIOS</span>
                      )}
                    </td>
                  </tr>
                );
              })}
            </tbody>
          </table>
        </div>

        {/* Footer */}
        <div className="flex items-center justify-end gap-3 px-6 py-4 border-t border-white/10 bg-black/25">
          <button
            onClick={onClose}
            className="px-5 py-2.5 rounded-xl bg-white/[0.06] hover:bg-white/[0.12] text-slate-200 font-semibold text-sm transition cursor-pointer"
          >
            CANCELAR
          </button>
          <button
            disabled={applying || selectedCount === 0}
            onClick={handleApply}
            className="px-6 py-2.5 rounded-xl bg-gradient-to-r from-emerald-600 to-teal-500 hover:from-emerald-500 hover:to-teal-400 disabled:opacity-40 text-white font-bold text-sm shadow-lg shadow-emerald-900/40 transition cursor-pointer"
          >
            {applying
              ? "Aplicando..."
              : `APLICAR CAMBIOS SELECCIONADOS (${selectedCount})`}
          </button>
        </div>
      </motion.div>
    </div>
  );
}
