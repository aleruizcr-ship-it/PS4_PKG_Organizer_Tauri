pub mod classifier;
pub mod db;
pub mod duplicates;
pub mod models;
pub mod online;
pub mod pkg_reader;
pub mod renamer;

use std::collections::{HashMap, HashSet};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::UNIX_EPOCH;

use tauri::{AppHandle, Emitter, State};
use walkdir::WalkDir;

use crate::classifier::{analyze_and_classify, link_collection_relationships};
use crate::db::Database;
use crate::duplicates::{compute_quick_hash, find_duplicates};
use crate::models::{
    AppSettings, DlcCheckResult, DuplicateGroup, ErrorLogRecord, OnlineMatch, PackageRecord,
    RenameApplyResult, RenameHistoryRecord, RenameProposal, ScanProgressEvent,
};
use crate::online::{check_official_dlcs, search_online};
use crate::pkg_reader::read_pkg_file;
use crate::renamer::{apply_proposals, build_proposed_filename, generate_rename_proposals, rename_single_file, revert_history};

pub struct AppState {
    pub db: Arc<Database>,
    pub cancel_scan: Arc<AtomicBool>,
}

fn safe_cover_key(key: &str) -> String {
    let cleaned: String = key
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() || c == '_' || c == '-' { c } else { '_' })
        .take(64)
        .collect();
    if cleaned.is_empty() { "cover".to_string() } else { cleaned }
}

fn save_cover_file(covers_dir: &Path, key: &str, bytes: &[u8]) -> Option<String> {
    let out = covers_dir.join(format!("{}.png", safe_cover_key(key)));
    fs::write(&out, bytes).ok()?;
    Some(out.to_string_lossy().to_string())
}

fn discover_pkg_files(folder: &Path, recursive: bool) -> Vec<PathBuf> {
    let mut files = Vec::new();
    if recursive {
        for entry in WalkDir::new(folder).into_iter().flatten() {
            if entry.file_type().is_file()
                && entry
                    .path()
                    .extension()
                    .and_then(|e| e.to_str())
                    .map(|e| e.eq_ignore_ascii_case("pkg"))
                    .unwrap_or(false)
            {
                files.push(entry.path().to_path_buf());
            }
        }
    } else if let Ok(rd) = fs::read_dir(folder) {
        for entry in rd.flatten() {
            let p = entry.path();
            if p.is_file()
                && p.extension()
                    .and_then(|e| e.to_str())
                    .map(|e| e.eq_ignore_ascii_case("pkg"))
                    .unwrap_or(false)
            {
                files.push(p);
            }
        }
    }
    files.sort();
    files
}

#[tauri::command]
fn get_settings(state: State<AppState>) -> AppSettings {
    state.db.get_settings()
}

#[tauri::command]
fn save_settings(state: State<AppState>, settings: AppSettings) -> Result<(), String> {
    state.db.save_settings(&settings)
}

#[tauri::command]
fn get_packages(state: State<AppState>, folder_path: String) -> Result<Vec<PackageRecord>, String> {
    let settings = state.db.get_settings();
    state.db.get_packages_in_folder(&folder_path, settings.recursive_scan)
}

#[tauri::command]
fn cancel_scan(state: State<AppState>) {
    state.cancel_scan.store(true, Ordering::SeqCst);
}

#[tauri::command]
async fn scan_folder(
    app: AppHandle,
    state: State<'_, AppState>,
    folder_path: String,
    force_reanalyze: bool,
) -> Result<Vec<PackageRecord>, String> {
    state.cancel_scan.store(false, Ordering::SeqCst);
    let mut settings = state.db.get_settings();
    settings.last_folder = folder_path.clone();
    let _ = state.db.save_settings(&settings);

    let root = PathBuf::from(&folder_path);
    if !root.exists() || !root.is_dir() {
        return Err("La carpeta seleccionada no existe o no es un directorio válido.".to_string());
    }

    let pkg_files = discover_pkg_files(&root, settings.recursive_scan);
    let total = pkg_files.len();
    let mut existing_by_folder: HashMap<String, HashSet<String>> = HashMap::new();
    existing_by_folder.insert(folder_path.clone(), HashSet::new());

    let mut records: Vec<PackageRecord> = Vec::with_capacity(total);

    for (idx, path) in pkg_files.iter().enumerate() {
        if state.cancel_scan.load(Ordering::SeqCst) {
            break;
        }
        let filename = path.file_name().and_then(|s| s.to_str()).unwrap_or("").to_string();
        let parent_str = path.parent().map(|p| p.to_string_lossy().to_string()).unwrap_or_else(|| folder_path.clone());
        existing_by_folder.entry(parent_str.clone()).or_default().insert(filename.clone());

        let _ = app.emit(
            "scan-progress",
            ScanProgressEvent {
                current: idx + 1,
                total,
                message: format!("Analizando: {}", filename),
            },
        );

        let meta = match fs::metadata(path) {
            Ok(m) => m,
            Err(_) => continue,
        };
        let fsize = meta.len();
        let fmtime = meta
            .modified()
            .ok()
            .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
            .map(|d| d.as_secs() as i64)
            .unwrap_or(0);

        let existing = state.db.get_package_by_path(&parent_str, &filename).ok().flatten();

        // Reuse unchanged cached entry & self-heal missing cover
        if let Some(mut ex) = existing.clone() {
            if !force_reanalyze && ex.file_size == fsize && (ex.file_mtime - fmtime).abs() <= 1 {
                ex.is_missing = false;
                if ex.cover_path.is_empty() || !Path::new(&ex.cover_path).exists() {
                    let read = read_pkg_file(path, true);
                    if let Some(bytes) = read.icon0_bytes {
                        let key = if !ex.title_id.is_empty() { &ex.title_id } else { &filename };
                        if let Some(cp) = save_cover_file(&state.db.covers_dir, key, &bytes) {
                            ex.cover_path = cp;
                        }
                    }
                }
                let _ = state.db.upsert_package(&mut ex);
                records.push(ex);
                continue;
            }
            if ex.is_manual {
                ex.file_size = fsize;
                ex.file_mtime = fmtime;
                ex.is_missing = false;
                let _ = state.db.upsert_package(&mut ex);
                records.push(ex);
                continue;
            }
        }

        let pkg_read = read_pkg_file(path, true);
        let qhash = if fsize > 0 {
            compute_quick_hash(path).unwrap_or_default()
        } else {
            String::new()
        };

        let mut cover_path = existing.as_ref().map(|e| e.cover_path.clone()).unwrap_or_default();
        if let Some(bytes) = &pkg_read.icon0_bytes {
            let tid_key = pkg_read
                .sfo_data
                .get("TITLE_ID")
                .cloned()
                .filter(|s| !s.is_empty())
                .unwrap_or_else(|| if !qhash.is_empty() { qhash.clone() } else { filename.clone() });
            if let Some(cp) = save_cover_file(&state.db.covers_dir, &tid_key, bytes) {
                cover_path = cp;
            }
        }

        let orig_name = existing
            .as_ref()
            .map(|e| e.original_filename.clone())
            .unwrap_or_else(|| filename.clone());

        let mut rec = analyze_and_classify(
            &parent_str,
            &orig_name,
            &filename,
            fmtime,
            &qhash,
            &pkg_read,
            None,
            cover_path,
        );
        if let Some(ex) = existing {
            rec.id = ex.id;
            rec.notes = ex.notes;
        }
        if !pkg_read.error_message.is_empty() && rec.identification_status != "IDENTIFIED" {
            let _ = state.db.log_error(&pkg_read.error_message, &filename, "WARNING");
        }
        let _ = state.db.upsert_package(&mut rec);
        records.push(rec);
    }

    if !state.cancel_scan.load(Ordering::SeqCst) {
        for (fld, names) in existing_by_folder {
            let _ = state.db.mark_missing_except(&fld, &names);
        }
    }

    link_collection_relationships(&mut records);
    for rec in &mut records {
        let _ = state.db.upsert_package(rec);
    }

    Ok(records)
}

#[tauri::command]
fn save_manual_package(state: State<AppState>, mut pkg: PackageRecord) -> Result<PackageRecord, String> {
    pkg.is_manual = true;
    pkg.identification_status = "MANUAL".to_string();
    pkg.confidence_level = "ALTA".to_string();
    pkg.confidence_score = 100;
    pkg.confidence_reason = "Clasificación verificada manualmente por el usuario.".to_string();
    if pkg.associated_game.is_empty() {
        pkg.associated_game = pkg.commercial_name.clone();
    }
    state.db.upsert_package(&mut pkg)?;
    Ok(pkg)
}

#[tauri::command]
fn preview_renames(state: State<AppState>, folder_path: String) -> Result<Vec<RenameProposal>, String> {
    let settings = state.db.get_settings();
    let pkgs = state.db.get_packages_in_folder(&folder_path, settings.recursive_scan)?;
    Ok(generate_rename_proposals(&pkgs, &settings.rename_order))
}

#[tauri::command]
fn apply_renames(state: State<AppState>, proposals: Vec<RenameProposal>) -> RenameApplyResult {
    let settings = state.db.get_settings();
    apply_proposals(&state.db, &proposals, settings.dry_run_mode)
}

#[tauri::command]
fn rename_single_pkg(
    state: State<AppState>,
    package_id: i64,
    custom_name: Option<String>,
) -> Result<String, String> {
    let settings = state.db.get_settings();
    let mut pkg = state
        .db
        .get_package_by_id(package_id)?
        .ok_or_else(|| "Paquete no encontrado.".to_string())?;
    let target = custom_name
        .filter(|s| !s.trim().is_empty())
        .unwrap_or_else(|| build_proposed_filename(&pkg, &settings.rename_order));
    rename_single_file(&state.db, &mut pkg, &target, settings.dry_run_mode)
}

#[tauri::command]
fn get_rename_history(state: State<AppState>, folder_path: Option<String>) -> Result<Vec<RenameHistoryRecord>, String> {
    state.db.get_rename_history(folder_path.as_deref())
}

#[tauri::command]
fn revert_rename_entry(state: State<AppState>, entry: RenameHistoryRecord) -> Result<String, String> {
    let settings = state.db.get_settings();
    revert_history(&state.db, &entry, settings.dry_run_mode)
}

#[tauri::command]
fn get_error_logs(state: State<AppState>) -> Result<Vec<ErrorLogRecord>, String> {
    state.db.get_error_logs()
}

#[tauri::command]
fn clear_error_logs(state: State<AppState>) -> Result<(), String> {
    state.db.clear_error_logs()
}

#[tauri::command]
async fn investigate_online(
    state: State<'_, AppState>,
    title_id: String,
) -> Result<Option<OnlineMatch>, String> {
    let settings = state.db.get_settings();
    Ok(search_online(&state.db, &settings, &title_id, true).await)
}

#[tauri::command]
async fn check_missing_dlcs(
    state: State<'_, AppState>,
    title_id: String,
    region: String,
    game_title: String,
    owned_content_ids: Vec<String>,
    owned_dlc_names: Vec<String>,
) -> Result<DlcCheckResult, String> {
    Ok(check_official_dlcs(
        &state.db,
        &title_id,
        &region,
        &game_title,
        &owned_content_ids,
        &owned_dlc_names,
    )
    .await)
}

#[tauri::command]
fn scan_duplicates(state: State<AppState>, folder_path: String) -> Result<Vec<DuplicateGroup>, String> {
    let settings = state.db.get_settings();
    let mut pkgs = state.db.get_packages_in_folder(&folder_path, settings.recursive_scan)?;
    Ok(find_duplicates(&state.db, &mut pkgs))
}

#[tauri::command]
fn open_in_explorer(folder_path: String, filename: String) -> Result<(), String> {
    let full = Path::new(&folder_path).join(&filename);
    if !full.exists() {
        return Err("El archivo no existe en disco.".to_string());
    }
    #[cfg(target_os = "windows")]
    {
        std::process::Command::new("explorer")
            .arg(format!("/select,{}", full.to_string_lossy()))
            .spawn()
            .map_err(|e| e.to_string())?;
    }
    Ok(())
}

#[tauri::command]
fn export_library(
    state: State<AppState>,
    folder_path: String,
    output_path: String,
    format: String,
) -> Result<usize, String> {
    let settings = state.db.get_settings();
    let pkgs = state.db.get_packages_in_folder(&folder_path, settings.recursive_scan)?;
    if format.eq_ignore_ascii_case("json") {
        let json = serde_json::to_string_pretty(&pkgs).map_err(|e| e.to_string())?;
        fs::write(&output_path, json).map_err(|e| e.to_string())?;
    } else {
        let mut wtr = csv::Writer::from_path(&output_path).map_err(|e| e.to_string())?;
        wtr.write_record([
            "current_filename", "original_filename", "commercial_name", "title_id",
            "content_id", "category", "version", "min_firmware", "region",
            "file_size", "identification_status", "confidence_level",
        ])
        .map_err(|e| e.to_string())?;
        for p in &pkgs {
            wtr.write_record([
                &p.current_filename, &p.original_filename, &p.commercial_name, &p.title_id,
                &p.content_id, &p.category, &p.version, &p.min_firmware, &p.region,
                &p.file_size.to_string(), &p.identification_status, &p.confidence_level,
            ])
            .map_err(|e| e.to_string())?;
        }
        wtr.flush().map_err(|e| e.to_string())?;
    }
    Ok(pkgs.len())
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let db = Arc::new(Database::open_default().expect("Failed to open SQLite database"));
    let state = AppState {
        db,
        cancel_scan: Arc::new(AtomicBool::new(false)),
    };

    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .manage(state)
        .invoke_handler(tauri::generate_handler![
            get_settings,
            save_settings,
            get_packages,
            cancel_scan,
            scan_folder,
            save_manual_package,
            preview_renames,
            apply_renames,
            rename_single_pkg,
            get_rename_history,
            revert_rename_entry,
            get_error_logs,
            clear_error_logs,
            investigate_online,
            check_missing_dlcs,
            scan_duplicates,
            open_in_explorer,
            export_library,
        ])
        .run(tauri::generate_context!())
        .expect("error while running PS4 PKG Organizer");
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::pkg_reader::{format_system_ver, PkgReadResult};

    #[test]
    fn test_firmware_decoder() {
        assert_eq!(format_system_ver(0x09008000), "FW 9.00");
        assert_eq!(format_system_ver(0x06720000), "FW 6.72");
        assert_eq!(format_system_ver(0x11000000), "FW 11.00");
        assert_eq!(format_system_ver(0), "");
    }

    #[test]
    fn test_v0menu_mod_detection_and_rename_orders() {
        let mut sfo = HashMap::new();
        sfo.insert("TITLE".to_string(), "Grand Theft Auto V".to_string());
        sfo.insert("TITLE_ID".to_string(), "CUSA00411".to_string());
        sfo.insert("CONTENT_ID".to_string(), "EP1004-CUSA00411_00-GTAVDIGITALDOWNL".to_string());
        sfo.insert("CATEGORY".to_string(), "gp".to_string());
        sfo.insert("APP_VER".to_string(), "01.53".to_string());

        let pkg_read = PkgReadResult {
            is_valid_pkg: true,
            is_readable: true,
            sfo_found: true,
            sfo_data: sfo,
            sfo_system_ver: 0x09000000,
            file_size: 1024,
            ..Default::default()
        };

        let rec = analyze_and_classify(
            "E:\\",
            "EP1004-CUSA00411_00-GTAVDIGITALDOWNL-A0153-V0MENU-TEST.pkg",
            "EP1004-CUSA00411_00-GTAVDIGITALDOWNL-A0153-V0MENU-TEST.pkg",
            0,
            "qh",
            &pkg_read,
            None,
            String::new(),
        );
        assert_eq!(rec.category, "MOD");
        assert_eq!(rec.identification_status, "IDENTIFIED");
        assert_eq!(rec.min_firmware, "FW 9.00");
        assert_eq!(
            build_proposed_filename(&rec, "name_first"),
            "GRAND THEFT AUTO V [CUSA00411] [MOD MENU 1.53].pkg"
        );
        assert_eq!(
            build_proposed_filename(&rec, "type_first"),
            "[MOD MENU 1.53] GRAND THEFT AUTO V [CUSA00411].pkg"
        );
    }

    #[test]
    fn test_unidentified_file_never_renamed() {
        let pkg_read = PkgReadResult {
            is_valid_pkg: true,
            is_readable: false,
            sfo_found: false,
            file_size: 512,
            ..Default::default()
        };
        let rec = analyze_and_classify(
            "E:\\",
            "ABCD123456789.pkg",
            "ABCD123456789.pkg",
            0,
            "",
            &pkg_read,
            None,
            String::new(),
        );
        assert_eq!(rec.identification_status, "PENDING");
        assert!(!rec.is_eligible_for_batch_rename());
        assert_eq!(build_proposed_filename(&rec, "name_first"), "ABCD123456789.pkg");
    }
}
