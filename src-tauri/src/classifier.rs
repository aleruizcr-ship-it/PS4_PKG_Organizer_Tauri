use std::collections::HashMap;
use regex::Regex;

use crate::models::{OnlineMatch, PackageRecord};
use crate::pkg_reader::{format_system_ver, PkgReadResult};

const HOMEBREW_PREFIXES: &[&str] = &[
    "LAPY", "ITEM", "ORBS", "BREW", "HB00", "APOL", "PS4X", "GOLD", "FPGK", "NPXS",
];
const HOMEBREW_KEYWORDS: &[&str] = &[
    "ITEMZFLOW", "APOLLO SAVE TOOL", "PS4-XPLORER", "PS4 XPLORER",
    "GOLDHEN", "ORBISMAN", "RETROARCH", "LAPPY", "HOMEBREW STORE", "PKG-ZONE",
];
const APP_KEYWORDS: &[&str] = &[
    "NETFLIX", "YOUTUBE", "SPOTIFY", "TWITCH", "PLEX", "DISNEY+", "PRIME VIDEO", "MEDIA PLAYER",
];
const TOOL_KEYWORDS: &[&str] = &[
    "SAVE TOOL", "FILE MANAGER", "FTP", "PAYLOAD", "DUMPER", "BACKUP TOOL", "CHEAT MANAGER",
];
const PORT_MARKERS: &[&str] = &[
    "PS2-FPKG", "PS2 CLASSICS", "PS2_EMU", "PS2EMU", "PS1-FPKG", "PSP-FPKG",
    "SLUS", "SLES", "SCUS", "SCES", "SLPM",
];
const MOD_MARKERS: &[&str] = &[
    "MOD MENU", "MODMENU", "MODDED", "TRAINER", "CHEAT MENU", "60FPS PATCH", "60FPS MOD", "MODPACK",
];

fn region_from_cid(cid: &str) -> String {
    if cid.len() < 2 {
        return String::new();
    }
    match &cid[0..2].to_uppercase()[..] {
        "UP" => "USA",
        "EP" => "EUR",
        "JP" => "JPN",
        "HP" => "ASIA",
        "KP" => "KOR",
        "IP" => "INT",
        "CP" => "CHN",
        _ => "",
    }
    .to_string()
}

fn title_id_from_cid(cid: &str) -> String {
    let parts: Vec<&str> = cid.split('-').collect();
    if parts.len() >= 2 {
        let mid = parts[1].split('_').next().unwrap_or("").trim().to_uppercase();
        if mid.len() == 9
            && mid[0..4].chars().all(|c| c.is_ascii_alphabetic())
            && mid[4..9].chars().all(|c| c.is_ascii_digit())
        {
            return mid;
        }
    }
    String::new()
}

fn format_version(raw: &str) -> String {
    let v = raw.trim();
    if v.is_empty() {
        return String::new();
    }
    if let Ok(re) = Regex::new(r"^0*(\d+)\.(\d+(?:\.\d+)?)$") {
        if let Some(cap) = re.captures(v) {
            return format!("{}.{}", &cap[1], &cap[2]);
        }
    }
    v.to_string()
}

fn clean_title(raw: &str) -> String {
    raw.replace("\r\n", " ")
        .replace(['\n', '\r'], " ")
        .split_whitespace()
        .collect::<Vec<&str>>()
        .join(" ")
}

#[allow(clippy::too_many_arguments)]
pub fn analyze_and_classify(
    folder_path: &str,
    original_filename: &str,
    current_filename: &str,
    file_mtime: i64,
    quick_hash: &str,
    pkg: &PkgReadResult,
    online: Option<&OnlineMatch>,
    cover_path: String,
) -> PackageRecord {
    let upper_fn = current_filename.to_uppercase();
    let sfo = &pkg.sfo_data;

    // Content ID & Title ID
    let sfo_cid = sfo.get("CONTENT_ID").cloned().unwrap_or_default();
    let content_id = if !sfo_cid.is_empty() {
        sfo_cid
    } else {
        pkg.pkg_content_id.clone()
    };

    let sfo_tid = sfo.get("TITLE_ID").cloned().unwrap_or_default().to_uppercase();
    let (title_id, tid_source) = if !sfo_tid.is_empty() {
        (sfo_tid, "sfo")
    } else {
        let from_cid = title_id_from_cid(&content_id);
        if !from_cid.is_empty() {
            (from_cid, "header")
        } else {
            let re_tid = Regex::new(r"\b((?:CUSA|PPSA|PCAS|PLAS|CUSB)\d{5})\b").ok();
            let from_fn = re_tid
                .and_then(|r| r.captures(&upper_fn))
                .map(|c| c[1].to_string())
                .unwrap_or_default();
            if !from_fn.is_empty() {
                (from_fn, "filename")
            } else {
                (String::new(), "")
            }
        }
    };

    // Game Title from SFO
    let mut game_title = clean_title(sfo.get("TITLE").map(|s| s.as_str()).unwrap_or(""));
    if game_title.is_empty() {
        for idx in 0..20 {
            if let Some(alt) = sfo.get(&format!("TITLE_{:02}", idx)) {
                let c = clean_title(alt);
                if !c.is_empty() {
                    game_title = c;
                    break;
                }
            }
        }
    }

    let sfo_cat = sfo.get("CATEGORY").cloned().unwrap_or_default().to_lowercase();
    let pubtool = sfo.get("PUBTOOLINFO").cloned().unwrap_or_default();
    let sfo_ver_raw = sfo.get("VERSION").cloned().unwrap_or_default();
    let app_ver = format_version(sfo.get("APP_VER").map(|s| s.as_str()).unwrap_or(""));
    let version = if !app_ver.is_empty() {
        app_ver
    } else {
        format_version(&sfo_ver_raw)
    };
    let min_firmware = format_system_ver(pkg.sfo_system_ver);
    let region = region_from_cid(&content_id);
    let title_upper = game_title.to_uppercase();
    let cid_upper = content_id.to_uppercase();
    let pub_upper = pubtool.to_uppercase();
    let sfo_ver_upper = sfo_ver_raw.to_uppercase();

    // Detect MOD (including -V0MENU-, -V0MOD-, known PS4 Mod Menus)
    let re_mod_fn = Regex::new(
        r"\b(MOD\s*MENU|MODMENU|TRAINER|CHEAT\s*MENU|MODPACK|MODDED|60FPS\s*MOD|60FPS\s*PATCH|ARABICGUY|LAMANCE|BEEFQUEEF|NIGHTKING|WILDEMODZ)\b"
    ).ok();
    let re_v0menu = Regex::new(r"[-_\s\[]V\d*(MENU|MOD)\b").ok();
    let has_mod_fn = re_mod_fn.as_ref().map(|r| r.is_match(&upper_fn)).unwrap_or(false)
        || re_v0menu.as_ref().map(|r| r.is_match(&upper_fn)).unwrap_or(false)
        || upper_fn.contains("[MOD");
    let has_mod_sfo = MOD_MARKERS.iter().any(|m| title_upper.contains(m) || pub_upper.contains(m))
        || sfo_ver_upper.contains("MENU")
        || sfo_ver_upper.contains("MOD");

    // Detect PORT
    let re_port_fn = Regex::new(
        r"\b(PORT\s*PS[123]|PS2\s*PORT|PS2\s*CLASSICS?|PS2[-_\s]?FPKG|PS1\s*PORT|PSP\s*PORT|PORT\s*PSP)\b"
    ).ok();
    let has_port = PORT_MARKERS
        .iter()
        .any(|m| pub_upper.contains(m) || title_upper.contains(m) || cid_upper.contains(m))
        || re_port_fn.as_ref().map(|r| r.is_match(&upper_fn)).unwrap_or(false)
        || upper_fn.contains("[PORT");

    // Classification
    let (category, sub_label, is_ambiguous): (String, String, bool) =
        if !pkg.is_valid_pkg || !pkg.is_readable {
            ("DESCONOCIDO".to_string(), String::new(), true)
        } else if has_mod_sfo || has_mod_fn {
            let mut sub = if upper_fn.contains("MENU") || title_upper.contains("MENU") || sfo_ver_upper.contains("MENU") {
                "MOD MENU".to_string()
            } else if title_upper.contains("60FPS") || upper_fn.contains("60FPS") {
                "MOD 60FPS".to_string()
            } else {
                "MOD".to_string()
            };
            if sub == "MOD MENU" && !version.is_empty() {
                sub = format!("MOD MENU {}", version);
            }
            ("MOD".to_string(), sub, false)
        } else if has_port {
            let plat = if pub_upper.contains("PS2")
                || upper_fn.contains("PS2")
                || ["SLUS", "SLES", "SCUS", "SCES", "SLPM"].iter().any(|p| cid_upper.contains(p))
            {
                "PORT PS2"
            } else if upper_fn.contains("PS1") || upper_fn.contains("PSX") {
                "PORT PS1"
            } else if upper_fn.contains("PSP") {
                "PORT PSP"
            } else {
                "PORT"
            };
            ("PORT".to_string(), plat.to_string(), false)
        } else if matches!(sfo_cat.as_str(), "gp" | "gpc" | "gpe")
            || matches!(pkg.pkg_content_type_label.as_str(), "GP" | "DP")
        {
            ("UPDATE".to_string(), String::new(), false)
        } else if sfo_cat == "ac" || matches!(pkg.pkg_content_type_label.as_str(), "AC" | "AL") {
            ("DLC".to_string(), game_title.clone(), false)
        } else if sfo_cat == "gde" || title_upper.contains(" DEMO") {
            ("DEMO".to_string(), String::new(), false)
        } else if HOMEBREW_PREFIXES.iter().any(|p| title_id.starts_with(p))
            || HOMEBREW_KEYWORDS.iter().any(|k| title_upper.contains(k))
        {
            if TOOL_KEYWORDS.iter().any(|k| title_upper.contains(k)) {
                ("HERRAMIENTA".to_string(), String::new(), false)
            } else {
                ("HOMEBREW".to_string(), String::new(), false)
            }
        } else if APP_KEYWORDS.iter().any(|k| title_upper.contains(k)) {
            ("APLICACIÓN".to_string(), String::new(), false)
        } else if sfo_cat == "gd" || pkg.pkg_content_type_label == "GD" {
            ("BASE".to_string(), String::new(), false)
        } else {
            ("DESCONOCIDO".to_string(), String::new(), true)
        };

    // Confidence Engine (Strict Rule 6)
    let mut commercial_name = game_title.clone();
    if let Some(m) = online {
        if !m.commercial_name.is_empty() && (commercial_name.is_empty() || m.confidence == "ALTA") {
            commercial_name = m.commercial_name.clone();
        }
    }

    let (status, level, score, reason) = if !pkg.is_valid_pkg {
        (
            "UNREADABLE".to_string(),
            "NINGUNA".to_string(),
            0,
            if !pkg.error_message.is_empty() {
                pkg.error_message.clone()
            } else {
                "Archivo PKG dañado, incompleto o formato no compatible.".to_string()
            },
        )
    } else if !pkg.is_readable {
        (
            "PENDING".to_string(),
            "NINGUNA".to_string(),
            0,
            "No se pudo determinar a qué juego pertenece este archivo. Es necesario investigar su contenido antes de renombrarlo.".to_string(),
        )
    } else {
        let mut sc = 0i32;
        let mut reasons: Vec<String> = Vec::new();
        if pkg.sfo_found {
            sc += 40;
            reasons.push("param.sfo leído correctamente".to_string());
        }
        if !title_id.is_empty() {
            match tid_source {
                "sfo" => {
                    sc += 30;
                    reasons.push(format!("Title ID confirmado ({})", title_id));
                }
                "header" => {
                    sc += 20;
                    reasons.push(format!("Title ID en encabezado ({})", title_id));
                }
                _ => {
                    sc += 10;
                }
            }
        }
        if !game_title.is_empty() {
            sc += 20;
            reasons.push("título interno extraído".to_string());
        }
        if category != "DESCONOCIDO" && !is_ambiguous {
            sc += 10;
            reasons.push(format!("categoría {}", category));
        } else {
            sc -= 15;
        }
        if let Some(m) = online {
            if m.confidence == "ALTA" {
                sc = (sc + 15).min(100);
                reasons.push(format!("confirmado en {}", m.source));
            }
        }
        sc = sc.clamp(0, 100);

        let has_name = !commercial_name.is_empty();
        let has_cat = category != "DESCONOCIDO" && !is_ambiguous;

        if sc >= 75 && has_name && has_cat {
            (
                "IDENTIFIED".to_string(),
                "ALTA".to_string(),
                sc,
                format!("Identificación confiable: {}.", reasons.join(", ")),
            )
        } else if sc >= 45 && (!title_id.is_empty() || has_name) {
            (
                "PARTIAL".to_string(),
                "MEDIA".to_string(),
                sc,
                format!("Identificación parcial (requiere revisión manual): {}.", reasons.join(", ")),
            )
        } else {
            (
                "PENDING".to_string(),
                if sc > 0 { "BAJA" } else { "NINGUNA" }.to_string(),
                sc,
                "No se pudo determinar a qué juego pertenece este archivo. Es necesario investigar su contenido antes de renombrarlo.".to_string(),
            )
        }
    };

    let raw_json = serde_json::json!({
        "is_valid_pkg": pkg.is_valid_pkg,
        "sfo_found": pkg.sfo_found,
        "sfo_category": sfo_cat,
        "pkg_content_type": pkg.pkg_content_type_label,
        "system_ver": pkg.sfo_system_ver,
        "sfo": pkg.sfo_data,
    })
    .to_string();

    let associated_game = if category == "BASE" || category == "PORT" {
        commercial_name.clone()
    } else {
        String::new()
    };

    PackageRecord {
        id: None,
        folder_path: folder_path.to_string(),
        original_filename: original_filename.to_string(),
        current_filename: current_filename.to_string(),
        file_size: pkg.file_size,
        file_mtime,
        file_hash: String::new(),
        quick_hash: quick_hash.to_string(),
        title_id: title_id.clone(),
        content_id,
        game_title,
        commercial_name,
        category,
        sub_label,
        version,
        min_firmware,
        region,
        developer: String::new(),
        associated_game,
        associated_title_id: title_id,
        identification_status: status,
        confidence_level: level,
        confidence_score: score,
        confidence_reason: reason,
        error_message: pkg.error_message.clone(),
        notes: String::new(),
        cover_path,
        is_manual: false,
        is_missing: false,
        raw_metadata_json: raw_json,
        last_analyzed: chrono::Utc::now().format("%Y-%m-%d %H:%M:%S").to_string(),
    }
}

pub fn link_collection_relationships(packages: &mut [PackageRecord]) {
    let mut base_names: HashMap<String, String> = HashMap::new();
    let mut any_names: HashMap<String, String> = HashMap::new();

    for p in packages.iter() {
        let tid = p.title_id.trim().to_uppercase();
        if tid.is_empty() {
            continue;
        }
        let name = if !p.commercial_name.is_empty() {
            p.commercial_name.clone()
        } else {
            p.game_title.clone()
        };
        if name.is_empty() {
            continue;
        }
        if p.category == "BASE" {
            base_names.insert(tid.clone(), name.clone());
            any_names.insert(tid, name);
        } else if p.category == "UPDATE" && !any_names.contains_key(&tid) {
            any_names.insert(tid, name);
        }
    }

    for p in packages.iter_mut() {
        if p.is_manual && !p.associated_game.is_empty() {
            continue;
        }
        let tid = p.title_id.trim().to_uppercase();
        if tid.is_empty() {
            continue;
        }
        if let Some(parent_name) = base_names.get(&tid).or_else(|| any_names.get(&tid)) {
            p.associated_game = parent_name.clone();
            p.associated_title_id = tid;
            if p.category == "DLC" {
                if !p.game_title.is_empty()
                    && p.game_title.to_uppercase() != parent_name.to_uppercase()
                    && p.sub_label.is_empty()
                {
                    p.sub_label = p.game_title.clone();
                }
                p.commercial_name = parent_name.clone();
            } else if (p.category == "UPDATE" || p.category == "MOD") && p.commercial_name.is_empty() {
                p.commercial_name = parent_name.clone();
            }
        }
    }
}
