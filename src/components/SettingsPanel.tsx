import { Palette, Shield, Globe, Download, Tag } from "lucide-react";
import { save } from "@tauri-apps/plugin-dialog";
import { invoke } from "@tauri-apps/api/core";
import { AppSettings } from "../types";

interface SettingsPanelProps {
  settings: AppSettings;
  currentFolder: string;
  onChange: (next: AppSettings) => void;
  onToast: (msg: string) => void;
}

const THEMES = [
  {
    id: "ps5-midnight",
    name: "PS5 Midnight",
    desc: "Obsidiana + brillo ambiental azul PlayStation",
    swatch: "from-[#0d2957] via-[#080c17] to-[#05070e]",
    dot: "bg-blue-500",
  },
  {
    id: "ps5-glacier",
    name: "PS5 Glacier Blue",
    desc: "Zafiro clásico PlayStation + destellos cian",
    swatch: "from-[#005bb5] via-[#081d4a] to-[#040c1f]",
    dot: "bg-sky-400",
  },
  {
    id: "obsidian-studio",
    name: "Obsidian Studio",
    desc: "Minimalista carbono puro de alto contraste",
    swatch: "from-[#1e2230] via-[#11131a] to-[#07080c]",
    dot: "bg-slate-200",
  },
];

export function SettingsPanel({
  settings,
  currentFolder,
  onChange,
  onToast,
}: SettingsPanelProps) {
  const update = (patch: Partial<AppSettings>) => {
    onChange({ ...settings, ...patch });
  };

  const handleExport = async (format: "csv" | "json") => {
    if (!currentFolder) {
      onToast("Selecciona primero una carpeta de PKG");
      return;
    }
    const target = await save({
      defaultPath: `ps4_library.${format}`,
      filters: [{ name: format.toUpperCase(), extensions: [format] }],
    });
    if (!target) return;
    try {
      const cnt = await invoke<number>("export_library", {
        folderPath: currentFolder,
        outputPath: target,
        format,
      });
      onToast(`Se exportaron ${cnt} paquetes a ${format.toUpperCase()}`);
    } catch (e) {
      onToast(`Error al exportar: ${e}`);
    }
  };

  return (
    <div className="max-w-4xl space-y-6 pb-8">
      {/* Themes */}
      <section className="ps-glass rounded-3xl p-6 space-y-4">
        <div className="flex items-center gap-2.5">
          <Palette className="w-5 h-5 text-blue-400" />
          <h3 className="text-base font-bold text-white">Apariencia y tema PlayStation</h3>
        </div>

        <div className="grid grid-cols-1 md:grid-cols-3 gap-4">
          {THEMES.map((t) => {
            const active = settings.theme === t.id;
            return (
              <button
                key={t.id}
                onClick={() => update({ theme: t.id })}
                className={`text-left p-4 rounded-2xl border transition cursor-pointer ${
                  active
                    ? "border-blue-400 ring-2 ring-blue-500/30 bg-white/[0.06]"
                    : "border-white/10 bg-white/[0.02] hover:bg-white/[0.05]"
                }`}
              >
                <div
                  className={`h-16 rounded-xl bg-gradient-to-br ${t.swatch} border border-white/10 mb-3 flex items-end justify-end p-2`}
                >
                  <span className={`w-3 h-3 rounded-full ${t.dot} shadow`} />
                </div>
                <p className="font-bold text-sm text-white">{t.name}</p>
                <p className="text-xs text-slate-400 mt-0.5">{t.desc}</p>
              </button>
            );
          })}
        </div>
      </section>

      {/* Rename format */}
      <section className="ps-glass rounded-3xl p-6 space-y-4">
        <div className="flex items-center gap-2.5">
          <Tag className="w-5 h-5 text-blue-400" />
          <h3 className="text-base font-bold text-white">Formato de renombrado inteligente</h3>
        </div>

        <div className="grid grid-cols-1 md:grid-cols-2 gap-3">
          <button
            onClick={() => update({ rename_order: "name_first" })}
            className={`text-left p-4 rounded-2xl border transition cursor-pointer ${
              settings.rename_order !== "type_first"
                ? "border-blue-400 bg-blue-500/15"
                : "border-white/10 bg-white/[0.02] hover:bg-white/[0.05]"
            }`}
          >
            <p className="font-bold text-sm text-white">Nombre del juego primero (Recomendado)</p>
            <p className="text-xs font-mono text-blue-300 mt-1">
              GOD OF WAR RAGNARÖK [CUSA34390] [BASE].pkg
            </p>
          </button>

          <button
            onClick={() => update({ rename_order: "type_first" })}
            className={`text-left p-4 rounded-2xl border transition cursor-pointer ${
              settings.rename_order === "type_first"
                ? "border-blue-400 bg-blue-500/15"
                : "border-white/10 bg-white/[0.02] hover:bg-white/[0.05]"
            }`}
          >
            <p className="font-bold text-sm text-white">Tipo primero (Agrupado por categoría)</p>
            <p className="text-xs font-mono text-blue-300 mt-1">
              [BASE] GOD OF WAR RAGNARÖK [CUSA34390].pkg
            </p>
          </button>
        </div>
      </section>

      {/* Safety & GoldHEN */}
      <section className="ps-glass rounded-3xl p-6 space-y-3">
        <div className="flex items-center gap-2.5 mb-2">
          <Shield className="w-5 h-5 text-emerald-400" />
          <h3 className="text-base font-bold text-white">Seguridad y comportamiento GoldHEN</h3>
        </div>

        <label className="flex items-center justify-between p-3.5 rounded-xl bg-white/[0.03] border border-white/[0.06] cursor-pointer">
          <div>
            <p className="text-sm font-semibold text-white">Modo simulación (sin modificar disco)</p>
            <p className="text-xs text-slate-400">Prueba los renombrados sin cambiar ningún archivo real.</p>
          </div>
          <input
            type="checkbox"
            checked={settings.dry_run_mode}
            onChange={(e) => update({ dry_run_mode: e.target.checked })}
            className="w-5 h-5 accent-blue-500"
          />
        </label>

        <label className="flex items-center justify-between p-3.5 rounded-xl bg-white/[0.03] border border-white/[0.06] cursor-pointer">
          <div>
            <p className="text-sm font-semibold text-white">Búsqueda recursiva en subcarpetas</p>
            <p className="text-xs text-slate-400">Desactivado por defecto para mantener todos los PKG en carpeta raíz única.</p>
          </div>
          <input
            type="checkbox"
            checked={settings.recursive_scan}
            onChange={(e) => update({ recursive_scan: e.target.checked })}
            className="w-5 h-5 accent-blue-500"
          />
        </label>
      </section>

      {/* Online Sources */}
      <section className="ps-glass rounded-3xl p-6 space-y-3">
        <div className="flex items-center gap-2.5 mb-2">
          <Globe className="w-5 h-5 text-sky-400" />
          <h3 className="text-base font-bold text-white">Fuentes de investigación online</h3>
        </div>

        {[
          { key: "source_psn_tmdb", label: "PSN TMDB (metadatos oficiales por Title ID)" },
          { key: "source_orbispatches", label: "ORBISPatches (base pública de parches PS4)" },
          { key: "source_serialstation", label: "SerialStation (identificadores PlayStation)" },
        ].map((src) => (
          <label
            key={src.key}
            className="flex items-center justify-between p-3 rounded-xl bg-white/[0.03] border border-white/[0.06] cursor-pointer"
          >
            <span className="text-sm text-slate-200">{src.label}</span>
            <input
              type="checkbox"
              checked={Boolean((settings as unknown as Record<string, unknown>)[src.key])}
              onChange={(e) => update({ [src.key]: e.target.checked } as Partial<AppSettings>)}
              className="w-5 h-5 accent-blue-500"
            />
          </label>
        ))}
      </section>

      {/* Export */}
      <section className="ps-glass rounded-3xl p-6 space-y-4">
        <div className="flex items-center gap-2.5">
          <Download className="w-5 h-5 text-violet-400" />
          <h3 className="text-base font-bold text-white">Exportación de biblioteca</h3>
        </div>
        <div className="flex flex-wrap gap-3">
          <button
            onClick={() => handleExport("csv")}
            className="px-4 py-2.5 rounded-xl bg-white/[0.07] hover:bg-white/[0.14] text-white font-semibold text-sm transition cursor-pointer"
          >
            Exportar a CSV
          </button>
          <button
            onClick={() => handleExport("json")}
            className="px-4 py-2.5 rounded-xl bg-white/[0.07] hover:bg-white/[0.14] text-white font-semibold text-sm transition cursor-pointer"
          >
            Exportar a JSON
          </button>
        </div>
      </section>
    </div>
  );
}
