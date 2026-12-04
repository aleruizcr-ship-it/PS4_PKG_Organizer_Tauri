use std::collections::HashMap;
use std::fs::File;
use std::io::{Read, Seek, SeekFrom};
use std::path::Path;

pub const PKG_MAGIC: &[u8; 4] = b"\x7fCNT";
pub const SFO_MAGIC: &[u8; 4] = b"\x00PSF";
pub const PNG_MAGIC: &[u8; 8] = b"\x89PNG\r\n\x1a\n";

pub const ENTRY_ID_PARAM_SFO: u32 = 0x00001000;
pub const ENTRY_ID_ICON0_PNG: u32 = 0x00001200;

const MAX_SFO_SIZE: usize = 2 * 1024 * 1024;
const MAX_ICON_SIZE: usize = 10 * 1024 * 1024;
const MAX_ENTRIES_SCAN: usize = 20_000;

#[derive(Debug, Default, Clone)]
pub struct PkgReadResult {
    pub is_valid_pkg: bool,
    pub is_readable: bool,
    pub error_message: String,
    pub file_size: u64,
    pub pkg_content_id: String,
    pub pkg_content_type_label: String,
    pub sfo_found: bool,
    pub sfo_data: HashMap<String, String>,
    pub sfo_system_ver: u32,
    pub icon0_bytes: Option<Vec<u8>>,
}

fn read_be_u32(buf: &[u8], off: usize) -> u32 {
    u32::from_be_bytes([buf[off], buf[off + 1], buf[off + 2], buf[off + 3]])
}

fn read_le_u16(buf: &[u8], off: usize) -> u16 {
    u16::from_le_bytes([buf[off], buf[off + 1]])
}

fn read_le_u32(buf: &[u8], off: usize) -> u32 {
    u32::from_le_bytes([buf[off], buf[off + 1], buf[off + 2], buf[off + 3]])
}

pub fn format_system_ver(val: u32) -> String {
    if val == 0 {
        return String::new();
    }
    let high = (val >> 16) & 0xFFFF;
    let major_bcd = (high >> 8) & 0xFF;
    let minor_bcd = high & 0xFF;
    let major = ((major_bcd >> 4) * 10) + (major_bcd & 0x0F);
    let minor = ((minor_bcd >> 4) * 10) + (minor_bcd & 0x0F);
    if (1..=20).contains(&major) && minor <= 99 {
        format!("FW {}.{:02}", major, minor)
    } else {
        String::new()
    }
}

pub fn parse_param_sfo(raw: &[u8]) -> Result<(HashMap<String, String>, u32), String> {
    if raw.len() < 20 {
        return Err("param.sfo demasiado pequeño o truncado.".to_string());
    }
    if &raw[0..4] != SFO_MAGIC {
        return Err("Firma de param.sfo inválida.".to_string());
    }
    let key_table_start = read_le_u32(raw, 8) as usize;
    let data_table_start = read_le_u32(raw, 12) as usize;
    let entry_count = read_le_u32(raw, 16) as usize;

    if entry_count > 4096 {
        return Err(format!("Cantidad de entradas en param.sfo inválida: {}", entry_count));
    }

    let mut map = HashMap::new();
    let mut system_ver: u32 = 0;

    for i in 0..entry_count {
        let entry_off = 20 + i * 16;
        if entry_off + 16 > raw.len() {
            break;
        }
        let key_offset = read_le_u16(raw, entry_off) as usize;
        let data_fmt = read_le_u16(raw, entry_off + 2);
        let data_len = read_le_u32(raw, entry_off + 4) as usize;
        let data_offset = read_le_u32(raw, entry_off + 12) as usize;

        let k_start = key_table_start + key_offset;
        if k_start >= raw.len() {
            continue;
        }
        let k_end = raw[k_start..]
            .iter()
            .position(|&b| b == 0)
            .map(|p| k_start + p)
            .unwrap_or(raw.len());
        let key = String::from_utf8_lossy(&raw[k_start..k_end]).trim().to_string();
        if key.is_empty() {
            continue;
        }

        let d_start = data_table_start + data_offset;
        if d_start > raw.len() {
            continue;
        }
        let d_end = (d_start + data_len).min(raw.len());
        let val_bytes = &raw[d_start..d_end];

        let val_str = if data_fmt == 0x0404 && val_bytes.len() >= 4 {
            let num = read_le_u32(val_bytes, 0);
            if key == "SYSTEM_VER" {
                system_ver = num;
            }
            num.to_string()
        } else {
            let trimmed = val_bytes
                .iter()
                .rev()
                .skip_while(|&&b| b == 0)
                .count();
            String::from_utf8_lossy(&val_bytes[..trimmed])
                .trim()
                .to_string()
        };

        map.insert(key, val_str);
    }

    Ok((map, system_ver))
}

pub fn read_pkg_file(path: &Path, extract_icon: bool) -> PkgReadResult {
    let mut res = PkgReadResult::default();

    let meta = match std::fs::metadata(path) {
        Ok(m) => m,
        Err(e) => {
            res.error_message = format!("No se pudo acceder al archivo: {}", e);
            return res;
        }
    };

    res.file_size = meta.len();
    if res.file_size == 0 {
        res.error_message = "El archivo está vacío (0 bytes).".to_string();
        return res;
    }
    if res.file_size < 0x90 {
        res.error_message = format!(
            "Archivo incompleto o dañado ({} bytes, menor al encabezado mínimo PS4 PKG).",
            res.file_size
        );
        return res;
    }

    let mut file = match File::open(path) {
        Ok(f) => f,
        Err(e) => {
            res.error_message = format!("Error de lectura del archivo PKG: {}", e);
            return res;
        }
    };

    let mut header = [0u8; 0x90];
    if let Err(e) = file.read_exact(&mut header) {
        res.error_message = format!("No se pudo leer el encabezado del PKG: {}", e);
        return res;
    }

    if &header[0..4] != PKG_MAGIC {
        if &header[0..4] == b"\x7fPKG" {
            res.error_message =
                "Formato PKG de PS3/PSP/Vita detectado (0x7FPKG), no es un PKG nativo de PS4."
                    .to_string();
        } else {
            res.error_message =
                "El archivo no tiene firma válida de PKG de PS4 (posiblemente dañado o incompleto)."
                    .to_string();
        }
        return res;
    }

    res.is_valid_pkg = true;
    let entry_count = (read_be_u32(&header, 0x10) as usize).min(MAX_ENTRIES_SCAN);
    let table_offset = read_be_u32(&header, 0x18) as u64;

    let raw_cid = &header[0x40..0x64];
    let cid_end = raw_cid.iter().position(|&b| b == 0).unwrap_or(raw_cid.len());
    res.pkg_content_id = String::from_utf8_lossy(&raw_cid[..cid_end])
        .trim()
        .to_string();

    let content_type = read_be_u32(&header, 0x74);
    res.pkg_content_type_label = match content_type {
        0x1A => "GD",
        0x1B => "AC",
        0x1C => "AL",
        0x1D => "DP",
        0x1E => "GP",
        _ => "",
    }
    .to_string();

    if table_offset == 0 || table_offset >= res.file_size {
        res.is_readable = !res.pkg_content_id.is_empty();
        res.error_message =
            "Encabezado PS4 válido, pero la tabla de entradas apunta fuera del archivo."
                .to_string();
        return res;
    }

    let available_entries = ((res.file_size - table_offset) / 32) as usize;
    let count = entry_count.min(available_entries);

    if file.seek(SeekFrom::Start(table_offset)).is_err() {
        res.error_message = "No se pudo posicionar en la tabla de entradas.".to_string();
        return res;
    }

    let mut table_buf = vec![0u8; count * 32];
    if file.read_exact(&mut table_buf).is_err() {
        res.error_message = "Error leyendo la tabla de entradas del PKG.".to_string();
        return res;
    }

    let mut sfo_loc: Option<(u64, usize)> = None;
    let mut icon_loc: Option<(u64, usize)> = None;

    for i in 0..count {
        let off = i * 32;
        let eid = read_be_u32(&table_buf, off);
        let data_offset = read_be_u32(&table_buf, off + 16) as u64;
        let data_size = read_be_u32(&table_buf, off + 20) as usize;

        if eid == ENTRY_ID_PARAM_SFO && data_size > 0 {
            sfo_loc = Some((data_offset, data_size));
        } else if eid == ENTRY_ID_ICON0_PNG && data_size > 0 {
            icon_loc = Some((data_offset, data_size));
        }
    }

    if let Some((sfo_off, sfo_size)) = sfo_loc {
        if sfo_size <= MAX_SFO_SIZE
            && sfo_off + (sfo_size as u64) <= res.file_size
            && file.seek(SeekFrom::Start(sfo_off)).is_ok()
        {
            let mut sfo_raw = vec![0u8; sfo_size];
            if file.read_exact(&mut sfo_raw).is_ok() {
                match parse_param_sfo(&sfo_raw) {
                    Ok((map, sys_ver)) => {
                        res.sfo_data = map;
                        res.sfo_system_ver = sys_ver;
                        res.sfo_found = true;
                    }
                    Err(e) => {
                        res.error_message = format!("param.sfo ilegible: {}", e);
                    }
                }
            }
        }
    }

    if extract_icon {
        if let Some((ic_off, ic_size)) = icon_loc {
            if ic_size <= MAX_ICON_SIZE
                && ic_off + (ic_size as u64) <= res.file_size
                && file.seek(SeekFrom::Start(ic_off)).is_ok()
            {
                let mut ic_raw = vec![0u8; ic_size];
                if file.read_exact(&mut ic_raw).is_ok() && ic_raw.starts_with(PNG_MAGIC) {
                    res.icon0_bytes = Some(ic_raw);
                }
            }
        }
    }

    res.is_readable = res.sfo_found || !res.pkg_content_id.is_empty();
    if !res.sfo_found && res.error_message.is_empty() {
        res.error_message =
            "No se encontró param.sfo legible dentro del paquete (paquete protegido o sin metadatos)."
                .to_string();
    }

    res
}
