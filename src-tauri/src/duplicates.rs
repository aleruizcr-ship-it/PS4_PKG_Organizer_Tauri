use std::collections::HashMap;
use std::fs::File;
use std::io::{Read, Seek, SeekFrom};
use std::path::Path;

use sha2::{Digest, Sha256};

use crate::db::Database;
use crate::models::{DuplicateGroup, PackageRecord};

const QUICK_SAMPLE: usize = 1024 * 1024;
const STREAM_CHUNK: usize = 4 * 1024 * 1024;

pub fn compute_quick_hash(path: &Path) -> Result<String, String> {
    let meta = std::fs::metadata(path).map_err(|e| e.to_string())?;
    let size = meta.len();
    let mut file = File::open(path).map_err(|e| e.to_string())?;
    let mut hasher = Sha256::new();
    hasher.update(size.to_string().as_bytes());

    let mut buf = vec![0u8; QUICK_SAMPLE.min(size as usize)];
    let n = file.read(&mut buf).map_err(|e| e.to_string())?;
    hasher.update(&buf[..n]);

    if size > QUICK_SAMPLE as u64 {
        let tail_start = size - QUICK_SAMPLE as u64;
        file.seek(SeekFrom::Start(tail_start)).map_err(|e| e.to_string())?;
        let mut tail = vec![0u8; QUICK_SAMPLE];
        let m = file.read(&mut tail).map_err(|e| e.to_string())?;
        hasher.update(&tail[..m]);
    }

    Ok(hex::encode(hasher.finalize()))
}

pub fn compute_sha256(path: &Path) -> Result<String, String> {
    let mut file = File::open(path).map_err(|e| e.to_string())?;
    let mut hasher = Sha256::new();
    let mut buf = vec![0u8; STREAM_CHUNK];
    loop {
        let n = file.read(&mut buf).map_err(|e| e.to_string())?;
        if n == 0 {
            break;
        }
        hasher.update(&buf[..n]);
    }
    Ok(hex::encode(hasher.finalize()))
}

pub fn find_duplicates(db: &Database, packages: &mut [PackageRecord]) -> Vec<DuplicateGroup> {
    // 1. Group by exact file_size
    let mut by_size: HashMap<u64, Vec<usize>> = HashMap::new();
    for (idx, p) in packages.iter().enumerate() {
        let full = Path::new(&p.folder_path).join(&p.current_filename);
        if p.file_size > 0 && full.exists() {
            by_size.entry(p.file_size).or_default().push(idx);
        }
    }

    // 2. Quick hash filter
    let mut by_quick: HashMap<String, Vec<usize>> = HashMap::new();
    for indices in by_size.values().filter(|v| v.len() >= 2) {
        for &idx in indices {
            if packages[idx].quick_hash.is_empty() {
                let full = Path::new(&packages[idx].folder_path).join(&packages[idx].current_filename);
                if let Ok(qh) = compute_quick_hash(&full) {
                    packages[idx].quick_hash = qh;
                    let _ = db.upsert_package(&mut packages[idx]);
                }
            }
            if !packages[idx].quick_hash.is_empty() {
                by_quick.entry(packages[idx].quick_hash.clone()).or_default().push(idx);
            }
        }
    }

    // 3. Full SHA-256 verification
    let mut by_sha: HashMap<String, Vec<PackageRecord>> = HashMap::new();
    for indices in by_quick.values().filter(|v| v.len() >= 2) {
        for &idx in indices {
            if packages[idx].file_hash.is_empty() {
                let full = Path::new(&packages[idx].folder_path).join(&packages[idx].current_filename);
                if let Ok(sha) = compute_sha256(&full) {
                    packages[idx].file_hash = sha;
                    let _ = db.upsert_package(&mut packages[idx]);
                }
            }
            if !packages[idx].file_hash.is_empty() {
                by_sha
                    .entry(packages[idx].file_hash.clone())
                    .or_default()
                    .push(packages[idx].clone());
            }
        }
    }

    by_sha
        .into_iter()
        .filter(|(_, grp)| grp.len() >= 2)
        .map(|(hash, grp)| DuplicateGroup {
            file_size: grp[0].file_size,
            file_hash: hash,
            packages: grp,
        })
        .collect()
}
