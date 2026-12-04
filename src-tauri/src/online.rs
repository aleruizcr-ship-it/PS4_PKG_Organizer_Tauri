use hmac::{Hmac, Mac};
use regex::Regex;
use sha1::Sha1;
use std::time::Duration;

use crate::db::Database;
use crate::models::{AppSettings, DlcCheckResult, DlcItemStatus, OnlineMatch};

type HmacSha1 = Hmac<Sha1>;

const PS4_TMDB_KEY_HEX: &str =
    "F5DE66D2680E255B2DF79E74F890EBF349262F618BCAE2A9ACCDEE5156CE8DF2CDF2D48C71173CDC2594465B87405D197CF1AED3B7E9671EEB56CA6753C2E6B0";

fn client() -> reqwest::Client {
    reqwest::Client::builder()
        .timeout(Duration::from_secs(8))
        .user_agent("PS4-PKG-Organizer/2.0")
        .build()
        .unwrap_or_else(|_| reqwest::Client::new())
}

async fn query_psn_tmdb(tid: &str) -> Option<OnlineMatch> {
    let re = Regex::new(r"^[A-Z]{4}\d{5}$").ok()?;
    if !re.is_match(tid) {
        return None;
    }
    let key = hex::decode(PS4_TMDB_KEY_HEX).ok()?;
    let np_id = format!("{}_00", tid);
    let mut mac = HmacSha1::new_from_slice(&key).ok()?;
    mac.update(np_id.as_bytes());
    let digest = hex::encode(mac.finalize().into_bytes()).to_uppercase();
    let url = format!("https://tmdb.np.dl.playstation.net/tmdb2/{}_{}/{}.json", np_id, digest, np_id);

    let resp = client().get(&url).send().await.ok()?;
    if !resp.status().is_success() {
        return None;
    }
    let data: serde_json::Value = resp.json().await.ok()?;
    let name = data.get("names")?.get(0)?.get("name")?.as_str()?.trim().to_string();
    if name.is_empty() {
        return None;
    }
    let cover_url = data
        .get("icons")
        .and_then(|v| v.as_array())
        .and_then(|arr| arr.last())
        .and_then(|ic| ic.get("icon"))
        .and_then(|s| s.as_str())
        .unwrap_or("")
        .to_string();

    Some(OnlineMatch {
        source: "PSN TMDB".to_string(),
        commercial_name: name,
        title_id: tid.to_string(),
        cover_url,
        confidence: "ALTA".to_string(),
        confidence_score: 95,
        reason: format!("Coincidencia exacta de Title ID ({}) en PSN TMDB.", tid),
    })
}

async fn query_orbispatches(tid: &str) -> Option<OnlineMatch> {
    let re = Regex::new(r"^CUSA\d{5}$").ok()?;
    if !re.is_match(tid) {
        return None;
    }
    let url = format!("https://orbispatches.com/{}", tid);
    let resp = client().get(&url).send().await.ok()?;
    if !resp.status().is_success() {
        return None;
    }
    let body = resp.text().await.ok()?;
    let re_title = Regex::new(r#"(?i)<meta\s+property=["']og:title["']\s+content=["']([^"']+)["']"#).ok()?;
    let raw_title = re_title.captures(&body)?.get(1)?.as_str().trim();
    let re_strip = Regex::new(r"(?i)\s*[-|]\s*(CUSA\d{5}|ORBISPatches).*$").ok()?;
    let clean = re_strip.replace(raw_title, "").trim().to_string();
    if clean.is_empty() || clean.eq_ignore_ascii_case(tid) || clean.to_uppercase().contains("NOT FOUND") {
        return None;
    }
    let re_img = Regex::new(r#"(?i)<meta\s+property=["']og:image["']\s+content=["']([^"']+)["']"#).ok()?;
    let cover_url = re_img
        .captures(&body)
        .and_then(|c| c.get(1))
        .map(|m| m.as_str().to_string())
        .unwrap_or_default();

    Some(OnlineMatch {
        source: "ORBISPatches".to_string(),
        commercial_name: clean,
        title_id: tid.to_string(),
        cover_url,
        confidence: "ALTA".to_string(),
        confidence_score: 90,
        reason: format!("Coincidencia exacta de Title ID ({}) en ORBISPatches.", tid),
    })
}

async fn query_serialstation(tid: &str) -> Option<OnlineMatch> {
    let re = Regex::new(r"^([A-Z]{4})(\d{5})$").ok()?;
    let caps = re.captures(tid)?;
    let url = format!("https://serialstation.com/titles/{}/{}", &caps[1], &caps[2]);
    let resp = client().get(&url).send().await.ok()?;
    if !resp.status().is_success() {
        return None;
    }
    let body = resp.text().await.ok()?;
    let re_title = Regex::new(r#"(?i)<meta\s+property=["']og:title["']\s+content=["']([^"']+)["']"#).ok()?;
    let raw_title = re_title.captures(&body)?.get(1)?.as_str().trim();
    let re_strip = Regex::new(r"(?i)\s*[-|]\s*SerialStation.*$").ok()?;
    let clean = re_strip.replace(raw_title, "").trim().to_string();
    if clean.is_empty() || clean.eq_ignore_ascii_case(tid) {
        return None;
    }
    Some(OnlineMatch {
        source: "SerialStation".to_string(),
        commercial_name: clean,
        title_id: tid.to_string(),
        cover_url: String::new(),
        confidence: "ALTA".to_string(),
        confidence_score: 88,
        reason: format!("Coincidencia exacta de Title ID ({}) en SerialStation.", tid),
    })
}

pub async fn search_online(
    db: &Database,
    settings: &AppSettings,
    title_id: &str,
    bypass_cache: bool,
) -> Option<OnlineMatch> {
    let tid = title_id.trim().to_uppercase();
    if tid.is_empty() {
        return None;
    }
    let cache_key = format!("tid:{}", tid);
    if !bypass_cache {
        if let Some(cached) = db.get_online_cache(&cache_key) {
            if cached == "null" {
                return None;
            }
            if let Ok(m) = serde_json::from_str::<OnlineMatch>(&cached) {
                return Some(m);
            }
        }
    }

    let mut result = None;
    if settings.source_psn_tmdb {
        result = query_psn_tmdb(&tid).await;
    }
    if result.is_none() && settings.source_orbispatches {
        result = query_orbispatches(&tid).await;
    }
    if result.is_none() && settings.source_serialstation {
        result = query_serialstation(&tid).await;
    }

    match &result {
        Some(m) => {
            if let Ok(json) = serde_json::to_string(m) {
                db.set_online_cache(&cache_key, &m.source, &json);
            }
        }
        None => db.set_online_cache(&cache_key, "none", "null"),
    }

    result
}

fn normalize_dlc_name(name: &str, game_title: &str) -> String {
    let clean = |s: &str| -> String {
        s.to_lowercase()
            .replace(['™', '®', '©', ':', '-', '_', '(', ')', '[', ']'], " ")
            .split_whitespace()
            .collect::<Vec<&str>>()
            .join(" ")
    };
    let n = clean(name);
    let g = clean(game_title);
    if !g.is_empty() && n.starts_with(&g) {
        n[g.len()..].trim().to_string()
    } else {
        n
    }
}

pub async fn check_official_dlcs(
    db: &Database,
    title_id: &str,
    region: &str,
    game_title: &str,
    owned_content_ids: &[String],
    owned_dlc_names: &[String],
) -> DlcCheckResult {
    let tid = title_id.trim().to_uppercase();
    let re = Regex::new(r"^CUSA\d{5}$").ok();
    if re.as_ref().map(|r| !r.is_match(&tid)).unwrap_or(true) {
        return DlcCheckResult {
            source: "PlayStation Store".to_string(),
            title_id: tid,
            total_official: 0,
            owned_count: 0,
            missing_count: 0,
            items: Vec::new(),
            message: "La verificación oficial de DLC solo está disponible para títulos nativos de PS4 (CUSAxxxxx).".to_string(),
        };
    }

    let cache_key = format!("dlcs:{}:{}", tid, region.to_uppercase());
    let raw_list: Option<Vec<(String, String, String)>> = if let Some(cached) = db.get_online_cache(&cache_key) {
        serde_json::from_str(&cached).ok()
    } else {
        let stores: Vec<(&str, &str)> = match region.to_uppercase().as_str() {
            "EUR" => vec![("ES", "es"), ("GB", "en"), ("US", "en")],
            "USA" => vec![("US", "en"), ("ES", "es"), ("GB", "en")],
            "JPN" => vec![("JP", "ja"), ("US", "en")],
            "ASIA" => vec![("HK", "en"), ("US", "en")],
            _ => vec![("ES", "es"), ("US", "en"), ("GB", "en")],
        };

        let mut fetched: Option<Vec<(String, String, String)>> = None;
        let http = client();
        for (country, lang) in stores {
            let url = format!(
                "https://store.playstation.com/store/api/chihiro/00_09_000/titlecontainer/{}/{}/999/{}_00?size=200&game_content_type=addons",
                country, lang, tid
            );
            if let Ok(resp) = http.get(&url).send().await {
                if resp.status().is_success() {
                    if let Ok(data) = resp.json::<serde_json::Value>().await {
                        if let Some(links) = data.get("links").and_then(|v| v.as_array()) {
                            let mut parsed = Vec::new();
                            let mut seen = std::collections::HashSet::new();
                            for l in links {
                                let cid = l.get("id").and_then(|v| v.as_str()).unwrap_or("").trim().to_string();
                                let name = l.get("name").and_then(|v| v.as_str()).unwrap_or("").trim().to_string();
                                let dtype = l
                                    .get("game_contentType")
                                    .and_then(|v| v.as_str())
                                    .unwrap_or("Add-On")
                                    .to_string();
                                if !cid.is_empty() && !name.is_empty() && seen.insert(cid.clone()) {
                                    parsed.push((cid, name, dtype));
                                }
                            }
                            if !parsed.is_empty() {
                                if let Ok(json) = serde_json::to_string(&parsed) {
                                    db.set_online_cache(&cache_key, "PS Store", &json);
                                }
                                fetched = Some(parsed);
                                break;
                            }
                        }
                    }
                }
            }
        }
        fetched
    };

    let Some(official) = raw_list else {
        return DlcCheckResult {
            source: "PlayStation Store".to_string(),
            title_id: tid,
            total_official: 0,
            owned_count: 0,
            missing_count: 0,
            items: Vec::new(),
            message: "No se encontraron DLCs oficiales registrados en PlayStation Store para este Title ID (el juego podría no tener DLCs o estar retirado de la tienda).".to_string(),
        };
    };

    let owned_cids_upper: std::collections::HashSet<String> = owned_content_ids
        .iter()
        .map(|s| s.trim().to_uppercase())
        .collect();
    let owned_suffixes: std::collections::HashSet<String> = owned_content_ids
        .iter()
        .filter_map(|s| s.split('-').next_back())
        .map(|s| s.trim().to_uppercase())
        .filter(|s| s.len() >= 6)
        .collect();
    let owned_norm_names: Vec<String> = owned_dlc_names
        .iter()
        .map(|n| normalize_dlc_name(n, game_title))
        .filter(|n| n.len() >= 4)
        .collect();

    let mut items: Vec<DlcItemStatus> = official
        .into_iter()
        .map(|(cid, name, dtype)| {
            let cid_up = cid.to_uppercase();
            let suffix_up = cid_up.split('-').next_back().unwrap_or("").to_string();
            let norm_name = normalize_dlc_name(&name, game_title);

            let owned = owned_cids_upper.contains(&cid_up)
                || (!suffix_up.is_empty() && owned_suffixes.contains(&suffix_up))
                || (!norm_name.is_empty()
                    && owned_norm_names
                        .iter()
                        .any(|on| on == &norm_name || on.contains(&norm_name) || norm_name.contains(on)));

            DlcItemStatus {
                content_id: cid,
                name,
                dlc_type: dtype,
                owned,
            }
        })
        .collect();

    // Show missing DLCs first, then owned DLCs
    items.sort_by(|a, b| a.owned.cmp(&b.owned).then_with(|| a.name.cmp(&b.name)));
    let total_official = items.len();
    let owned_count = items.iter().filter(|i| i.owned).count();
    let missing_count = total_official - owned_count;

    let message = if missing_count == 0 {
        format!("¡Colección completa! Tienes los {} DLCs oficiales registrados.", total_official)
    } else {
        format!(
            "Tienes {} de {} DLCs oficiales. Te faltan {} por descargar.",
            owned_count, total_official, missing_count
        )
    };

    DlcCheckResult {
        source: "PlayStation Store".to_string(),
        title_id: tid,
        total_official,
        owned_count,
        missing_count,
        items,
        message,
    }
}
