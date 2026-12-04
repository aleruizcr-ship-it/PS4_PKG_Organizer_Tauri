use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PackageRecord {
    pub id: Option<i64>,
    pub folder_path: String,
    pub original_filename: String,
    pub current_filename: String,
    pub file_size: u64,
    pub file_mtime: i64,
    pub file_hash: String,
    pub quick_hash: String,
    pub title_id: String,
    pub content_id: String,
    pub game_title: String,
    pub commercial_name: String,
    pub category: String,
    pub sub_label: String,
    pub version: String,
    pub min_firmware: String,
    pub region: String,
    pub developer: String,
    pub associated_game: String,
    pub associated_title_id: String,
    pub identification_status: String, // IDENTIFIED, PARTIAL, PENDING, UNREADABLE, MANUAL
    pub confidence_level: String,      // ALTA, MEDIA, BAJA, NINGUNA
    pub confidence_score: i32,
    pub confidence_reason: String,
    pub error_message: String,
    pub notes: String,
    pub cover_path: String,
    pub is_manual: bool,
    pub is_missing: bool,
    pub raw_metadata_json: String,
    pub last_analyzed: String,
}

impl PackageRecord {
    pub fn is_eligible_for_batch_rename(&self) -> bool {
        self.identification_status == "IDENTIFIED" || self.identification_status == "MANUAL"
    }

    pub fn display_game_name(&self) -> String {
        if !self.associated_game.is_empty() {
            self.associated_game.clone()
        } else if !self.commercial_name.is_empty() {
            self.commercial_name.clone()
        } else if !self.game_title.is_empty() {
            self.game_title.clone()
        } else {
            self.current_filename.clone()
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RenameProposal {
    pub package_id: i64,
    pub folder_path: String,
    pub original_filename: String,
    pub proposed_filename: String,
    pub category: String,
    pub identification_summary: String,
    pub confidence_level: String,
    pub confidence_score: i32,
    pub action: String, // RENOMBRAR, SIN CAMBIOS, EXCLUIDO (PENDIENTE)
    pub selected: bool,
    pub conflict_reason: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RenameApplyResult {
    pub succeeded: Vec<String>,
    pub failed: Vec<String>,
    pub skipped: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RenameHistoryRecord {
    pub id: i64,
    pub package_id: Option<i64>,
    pub folder_path: String,
    pub old_filename: String,
    pub new_filename: String,
    pub timestamp: String,
    pub reverted: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ErrorLogRecord {
    pub id: i64,
    pub timestamp: String,
    pub level: String,
    pub filename: String,
    pub message: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct OnlineMatch {
    pub source: String,
    pub commercial_name: String,
    pub title_id: String,
    pub cover_url: String,
    pub confidence: String,
    pub confidence_score: i32,
    pub reason: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DlcItemStatus {
    pub content_id: String,
    pub name: String,
    pub dlc_type: String,
    pub owned: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DlcCheckResult {
    pub source: String,
    pub title_id: String,
    pub total_official: usize,
    pub owned_count: usize,
    pub missing_count: usize,
    pub items: Vec<DlcItemStatus>,
    pub message: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DuplicateGroup {
    pub file_hash: String,
    pub file_size: u64,
    pub packages: Vec<PackageRecord>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ScanProgressEvent {
    pub current: usize,
    pub total: usize,
    pub message: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AppSettings {
    pub last_folder: String,
    pub theme: String,              // ps5-midnight, ps5-glacier, obsidian-studio
    pub library_view_mode: String,  // grid, list
    pub rename_order: String,       // name_first, type_first
    pub recursive_scan: bool,
    pub dry_run_mode: bool,
    pub enable_online_search: bool,
    pub source_psn_tmdb: bool,
    pub source_orbispatches: bool,
    pub source_serialstation: bool,
    pub custom_categories: Vec<String>,
}

impl Default for AppSettings {
    fn default() -> Self {
        Self {
            last_folder: String::new(),
            theme: "ps5-midnight".to_string(),
            library_view_mode: "grid".to_string(),
            rename_order: "name_first".to_string(),
            recursive_scan: false,
            dry_run_mode: false,
            enable_online_search: true,
            source_psn_tmdb: true,
            source_orbispatches: true,
            source_serialstation: true,
            custom_categories: Vec::new(),
        }
    }
}
