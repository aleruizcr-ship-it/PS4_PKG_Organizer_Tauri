use std::collections::{HashMap, HashSet};
use std::fs;
use std::path::Path;

use crate::db::Database;
use crate::models::{PackageRecord, RenameApplyResult, RenameHistoryRecord, RenameProposal};

const FORBIDDEN_CHARS: &[char] = &['<', '>', ':', '"', '/', '\\', '|', '?', '*'];
const RESERVED_NAMES: &[&str] = &[
    "CON", "PRN", "AUX", "NUL", "COM1", "COM2", "COM3", "COM4", "COM5", "COM6", "COM7", "COM8",
    "COM9", "LPT1", "LPT2", "LPT3", "LPT4", "LPT5", "LPT6", "LPT7", "LPT8", "LPT9",
];

pub fn sanitize_windows_component(text: &str) -> String {
    let mut s = text.replace(':', " -");
    for &ch in FORBIDDEN_CHARS {
        s = s.replace(ch, " ");
    }
    let filtered: String = s.chars().filter(|&c| (c as u32) >= 32).collect();
    let collapsed = filtered
        .split_whitespace()
        .collect::<Vec<&str>>()
        .join(" ");
    let trimmed = collapsed.trim_matches(|c| c == ' ' || c == '.').to_string();
    if RESERVED_NAMES.contains(&trimmed.to_uppercase().as_str()) {
        format!("{}_PKG", trimmed)
    } else {
        trimmed
    }
}

pub fn build_proposed_filename(pkg: &PackageRecord, rename_order: &str) -> String {
    if !pkg.is_eligible_for_batch_rename() {
        return pkg.current_filename.clone();
    }

    let raw_base = if !pkg.associated_game.is_empty() {
        &pkg.associated_game
    } else if !pkg.commercial_name.is_empty() {
        &pkg.commercial_name
    } else {
        &pkg.game_title
    };

    let base_clean = sanitize_windows_component(raw_base).to_uppercase();
    if base_clean.is_empty() {
        return pkg.current_filename.clone();
    }

    let tid = sanitize_windows_component(&pkg.title_id).to_uppercase();
    let cat = sanitize_windows_component(&pkg.category).to_uppercase();
    let sub = sanitize_windows_component(&pkg.sub_label).to_uppercase();
    let ver = sanitize_windows_component(&pkg.version);

    let type_tag = match cat.as_str() {
        "PORT" => {
            if sub.starts_with("PORT") {
                format!("[{}]", sub)
            } else if !sub.is_empty() {
                format!("[PORT {}]", sub)
            } else {
                "[PORT]".to_string()
            }
        }
        "BASE" => "[BASE]".to_string(),
        "UPDATE" => {
            if !ver.is_empty() {
                format!("[UPDATE {}]", ver)
            } else {
                "[UPDATE]".to_string()
            }
        }
        "DLC" => "[DLC]".to_string(),
        "MOD" => {
            if sub.starts_with("MOD") {
                format!("[{}]", sub)
            } else if !sub.is_empty() {
                format!("[MOD {}]", sub)
            } else {
                "[MOD]".to_string()
            }
        }
        other => {
            if other.is_empty() {
                "[PKG]".to_string()
            } else {
                format!("[{}]", other)
            }
        }
    };

    let mut parts: Vec<String> = Vec::new();
    let include_tid = !tid.is_empty() && !(cat == "PORT" && tid.starts_with("SL"));

    if rename_order == "type_first" {
        parts.push(type_tag);
        parts.push(base_clean.clone());
        if include_tid {
            parts.push(format!("[{}]", tid));
        }
    } else {
        // Default: name_first -> NOMBRE DEL JUEGO [TITLE ID] [TIPO].pkg
        parts.push(base_clean.clone());
        if include_tid {
            parts.push(format!("[{}]", tid));
        }
        parts.push(type_tag);
    }

    if cat == "DLC" && !sub.is_empty() && sub != base_clean && sub != "DLC" {
        let short_sub: String = sub.chars().take(48).collect();
        parts.push(format!("[{}]", short_sub.trim()));
    }

    let mut stem = parts.join(" ");
    if stem.chars().count() > 180 {
        stem = stem
            .chars()
            .take(180)
            .collect::<String>()
            .trim_end_matches([' ', '.'])
            .to_string();
    }
    format!("{}.pkg", stem)
}

fn disambiguate(proposed: &str, pkg: &PackageRecord, taken: &HashSet<String>) -> String {
    let stem = proposed.strip_suffix(".pkg").unwrap_or(proposed);
    if let Some(tail) = pkg.content_id.split('-').next_back() {
        let clean_tail: String = sanitize_windows_component(tail).to_uppercase().chars().take(12).collect();
        if !clean_tail.is_empty() {
            let cand = format!("{} [{}].pkg", stem, clean_tail);
            if !taken.contains(&cand.to_lowercase()) {
                return cand;
            }
        }
    }
    let mut n = 2;
    loop {
        let cand = format!("{} [{}].pkg", stem, n);
        if !taken.contains(&cand.to_lowercase()) {
            return cand;
        }
        n += 1;
    }
}

pub fn generate_rename_proposals(packages: &[PackageRecord], rename_order: &str) -> Vec<RenameProposal> {
    let mut proposals = Vec::new();
    let mut disk_map: HashMap<String, HashSet<String>> = HashMap::new();
    let mut planned: HashMap<String, HashSet<String>> = HashMap::new();

    for p in packages {
        disk_map.entry(p.folder_path.clone()).or_insert_with(|| {
            let mut set = HashSet::new();
            if let Ok(rd) = fs::read_dir(&p.folder_path) {
                for entry in rd.flatten() {
                    if let Some(name) = entry.file_name().to_str() {
                        set.insert(name.to_lowercase());
                    }
                }
            }
            set
        });
        if !p.is_eligible_for_batch_rename() {
            planned
                .entry(p.folder_path.clone())
                .or_default()
                .insert(p.current_filename.to_lowercase());
        }
    }

    for p in packages {
        let pkg_id = p.id.unwrap_or(0);
        if !p.is_eligible_for_batch_rename() {
            proposals.push(RenameProposal {
                package_id: pkg_id,
                folder_path: p.folder_path.clone(),
                original_filename: p.current_filename.clone(),
                proposed_filename: p.current_filename.clone(),
                category: p.category.clone(),
                identification_summary: if p.confidence_reason.is_empty() {
                    "Pendiente de identificación".to_string()
                } else {
                    p.confidence_reason.clone()
                },
                confidence_level: p.confidence_level.clone(),
                confidence_score: p.confidence_score,
                action: "EXCLUIDO (PENDIENTE)".to_string(),
                selected: false,
                conflict_reason: String::new(),
            });
            continue;
        }

        let mut proposed = build_proposed_filename(p, rename_order);
        let taken = planned.entry(p.folder_path.clone()).or_default();
        let disk_set = disk_map.get(&p.folder_path);

        if proposed == p.current_filename {
            taken.insert(proposed.to_lowercase());
            proposals.push(RenameProposal {
                package_id: pkg_id,
                folder_path: p.folder_path.clone(),
                original_filename: p.current_filename.clone(),
                proposed_filename: proposed,
                category: p.category.clone(),
                identification_summary: p.display_game_name(),
                confidence_level: p.confidence_level.clone(),
                confidence_score: p.confidence_score,
                action: "SIN CAMBIOS".to_string(),
                selected: false,
                conflict_reason: String::new(),
            });
            continue;
        }

        let lower = proposed.to_lowercase();
        let collides_planned = taken.contains(&lower);
        let collides_disk = disk_set
            .map(|d| d.contains(&lower) && lower != p.current_filename.to_lowercase())
            .unwrap_or(false);

        let mut conflict_reason = String::new();
        if collides_planned || collides_disk {
            let mut combined = taken.clone();
            if let Some(d) = disk_set {
                for item in d {
                    if item != &p.current_filename.to_lowercase() {
                        combined.insert(item.clone());
                    }
                }
            }
            let original_prop = proposed.clone();
            proposed = disambiguate(&proposed, p, &combined);
            conflict_reason = format!("Colisión con '{}'; se agregó identificador único.", original_prop);
        }

        taken.insert(proposed.to_lowercase());
        proposals.push(RenameProposal {
            package_id: pkg_id,
            folder_path: p.folder_path.clone(),
            original_filename: p.current_filename.clone(),
            proposed_filename: proposed,
            category: p.category.clone(),
            identification_summary: p.display_game_name(),
            confidence_level: p.confidence_level.clone(),
            confidence_score: p.confidence_score,
            action: "RENOMBRAR".to_string(),
            selected: true,
            conflict_reason,
        });
    }

    proposals.sort_by(|a, b| {
        let rank = |cat: &str| -> u8 {
            match cat {
                "BASE" => 0,
                "UPDATE" => 1,
                "DLC" => 2,
                "MOD" => 3,
                "PORT" => 4,
                _ => 9,
            }
        };
        a.identification_summary
            .to_lowercase()
            .cmp(&b.identification_summary.to_lowercase())
            .then_with(|| rank(&a.category).cmp(&rank(&b.category)))
            .then_with(|| a.original_filename.to_lowercase().cmp(&b.original_filename.to_lowercase()))
    });

    proposals
}

pub fn rename_single_file(
    db: &Database,
    pkg: &mut PackageRecord,
    new_filename: &str,
    dry_run: bool,
) -> Result<String, String> {
    if !pkg.is_eligible_for_batch_rename() {
        return Err(format!(
            "Bloqueado por seguridad: '{}' está pendiente de identificación.",
            pkg.current_filename
        ));
    }

    if Path::new(new_filename).file_name().and_then(|s| s.to_str()) != Some(new_filename) {
        return Err("Nombre inválido: no se permiten subcarpetas ni rutas.".to_string());
    }

    let mut clean_name = if new_filename.to_lowercase().ends_with(".pkg") {
        format!("{}.pkg", sanitize_windows_component(&new_filename[..new_filename.len() - 4]))
    } else {
        format!("{}.pkg", sanitize_windows_component(new_filename))
    };
    if clean_name == ".pkg" {
        return Err("El nombre resultante es inválido.".to_string());
    }
    if clean_name == pkg.current_filename {
        return Ok("El archivo ya posee ese nombre.".to_string());
    }

    let src = Path::new(&pkg.folder_path).join(&pkg.current_filename);
    let dst = Path::new(&pkg.folder_path).join(&clean_name);

    if !src.exists() {
        return Err(format!("No se encontró el archivo origen: {}", pkg.current_filename));
    }
    let case_only = pkg.current_filename.to_lowercase() == clean_name.to_lowercase();
    if dst.exists() && !case_only {
        return Err(format!("Operación detenida para evitar sobrescritura: ya existe '{}'.", clean_name));
    }

    if dry_run {
        return Ok(format!("[SIMULACIÓN] '{}' -> '{}'", pkg.current_filename, clean_name));
    }

    let old_name = pkg.current_filename.clone();
    if case_only {
        let tmp = Path::new(&pkg.folder_path).join(format!(".__tmp_ren_{}", clean_name));
        fs::rename(&src, &tmp).map_err(|e| e.to_string())?;
        fs::rename(&tmp, &dst).map_err(|e| e.to_string())?;
    } else {
        fs::rename(&src, &dst).map_err(|e| e.to_string())?;
    }

    pkg.current_filename = clean_name.clone();
    if let Some(id) = pkg.id {
        let _ = db.update_package_filename(id, &clean_name);
    }
    let _ = db.add_rename_history(pkg.id, &pkg.folder_path, &old_name, &clean_name);
    clean_name = format!("Renombrado: '{}' -> '{}'", old_name, clean_name);
    Ok(clean_name)
}

pub fn apply_proposals(
    db: &Database,
    proposals: &[RenameProposal],
    dry_run: bool,
) -> RenameApplyResult {
    let mut succeeded = Vec::new();
    let mut failed = Vec::new();
    let mut skipped = 0usize;

    for prop in proposals {
        if !prop.selected || prop.action != "RENOMBRAR" {
            skipped += 1;
            continue;
        }
        match db.get_package_by_id(prop.package_id) {
            Ok(Some(mut pkg)) => match rename_single_file(db, &mut pkg, &prop.proposed_filename, dry_run) {
                Ok(msg) => succeeded.push(msg),
                Err(err) => {
                    let _ = db.log_error(&err, &prop.original_filename, "WARNING");
                    failed.push(err);
                }
            },
            _ => failed.push(format!("No se encontró el registro para '{}'.", prop.original_filename)),
        }
    }

    RenameApplyResult {
        succeeded,
        failed,
        skipped,
    }
}

pub fn revert_history(db: &Database, entry: &RenameHistoryRecord, dry_run: bool) -> Result<String, String> {
    if entry.reverted {
        return Err("Este cambio ya fue restaurado.".to_string());
    }
    let src = Path::new(&entry.folder_path).join(&entry.new_filename);
    let dst = Path::new(&entry.folder_path).join(&entry.old_filename);
    if !src.exists() {
        return Err(format!("No se encontró '{}' para restaurar.", entry.new_filename));
    }
    let case_only = entry.new_filename.to_lowercase() == entry.old_filename.to_lowercase();
    if dst.exists() && !case_only {
        return Err(format!("Ya existe otro archivo llamado '{}'.", entry.old_filename));
    }
    if dry_run {
        return Ok(format!("[SIMULACIÓN] Restaurar '{}' -> '{}'", entry.new_filename, entry.old_filename));
    }
    if case_only {
        let tmp = Path::new(&entry.folder_path).join(format!(".__tmp_rev_{}", entry.old_filename));
        fs::rename(&src, &tmp).map_err(|e| e.to_string())?;
        fs::rename(&tmp, &dst).map_err(|e| e.to_string())?;
    } else {
        fs::rename(&src, &dst).map_err(|e| e.to_string())?;
    }
    if let Some(pid) = entry.package_id {
        let _ = db.update_package_filename(pid, &entry.old_filename);
    }
    let _ = db.mark_history_reverted(entry.id);
    Ok(format!("Restaurado: '{}' -> '{}'", entry.new_filename, entry.old_filename))
}
