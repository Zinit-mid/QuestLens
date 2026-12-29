//! Crimson Desert real mods integrated from `Zinit-mid/Viet-hoa`:
//! 1. Inventory Slot Expansion (`TangO_1440_AnToan.json` & `TangO_1440_TatCa.json` — DMM V3 field-intent format)
//! 2. Rare Chest Map Visibility (`RuongHiem.json` — configurable radius in meters, pattern-matched by record name)
//! 3. World Map Chest Zoom (`mods/RuongZoom/` — keeps chest icons visible at any world map zoom level)
//! 4. Game Structure Re-scan (`0008/0.pamt`) for safe regeneration after Steam patches.

use std::fs;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use crate::cd_format as cd;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CdScanSummary {
    pub files_in_0008: usize,
    pub inventory_found: bool,
    pub inventory_slots_found: usize,
    pub rare_chest_table_found: bool,
    pub chest_zoom_installed: bool,
    pub report_lines: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CdModOutput {
    pub mod_name: String,
    pub output_files: Vec<String>,
    pub report_lines: Vec<String>,
}

/// Inventory storage categories in Crimson Desert (`inventory.staticinfobody`):
/// `(Vietnamese label, record name, kind: "tui" safe cap 732 | "kho" 1440)`.
const STORAGE_TYPES: &[(&str, &str, &str)] = &[
    ("Túi đồ (balo)", "Character", "tui"),
    ("Kho riêng ở trại", "CampWareHouse", "kho"),
    ("Kho thành phố / nồi Kuku", "WareHouse", "tui"),
    ("Tủ quần áo", "Housing_Dresser", "kho"),
    ("Tủ lạnh Kuku", "Housing_Refrigerator", "kho"),
    ("Biểu tượng", "Housing_Symbol", "kho"),
    ("Đồ sưu tầm", "Housing_Collecting", "kho"),
    ("Đồ hái lượm", "Housing_GatheredMaterials", "kho"),
];

pub struct InventorySlotMatch {
    pub label: &'static str,
    pub default_slots: u16,
    pub max_slots: u16,
}

/// Scans `0008/0.pamt` of Crimson Desert to verify inventory & rare chest tables
/// before generating or updating mods after a game patch.
pub fn scan_cd_game(game_dir: &Path) -> Result<CdScanSummary, String> {
    let group_0008 = game_dir.join("0008");
    let ds = cd::read_pamt(&group_0008.join("0.pamt"))?;
    let mut lines = vec![format!(
        "Đã quét nhóm 0008 của Crimson Desert ({} tệp dữ liệu).",
        ds.len()
    )];

    let mut inventory_found = false;
    let mut inventory_slots_found = 0;

    if let Some(f) = ds
        .iter()
        .find(|f| f.name == "inventory" && f.ext == ".staticinfobody")
    {
        inventory_found = true;
        let body = cd::read_paz_entry(&group_0008, f)?;
        let header = ds
            .iter()
            .find(|h| h.name == "inventory" && h.ext == ".staticinfoheader")
            .and_then(|h| cd::read_paz_entry(&group_0008, h).ok());
        let (matches, _) = find_inventory_slots(&body, header.as_deref());
        inventory_slots_found = matches.len();
        lines.push(format!(
            "• Ô chứa đồ: {}/{}{} ({} byte — nhận diện {}/{} loại túi/kho)",
            f.dir,
            f.name,
            f.ext,
            body.len(),
            matches.len(),
            STORAGE_TYPES.len()
        ));
    } else {
        lines.push("• Không thấy inventory.staticinfobody trong nhóm 0008.".into());
    }

    let mut rare_chest_table_found = false;
    if let Some(f) = ds
        .iter()
        .find(|f| f.name == "levelgimmicksceneobjectinfo" && f.ext == ".staticinfobody")
    {
        rare_chest_table_found = true;
        let body = cd::read_paz_entry(&group_0008, f)?;
        lines.push(format!(
            "• Bảng rương hiếm: {}/{}{} ({} byte)",
            f.dir,
            f.name,
            f.ext,
            body.len()
        ));
    } else {
        lines.push("• Không thấy levelgimmicksceneobjectinfo.staticinfobody trong nhóm 0008.".into());
    }

    let chest_zoom_installed = game_dir.join("mods").join("RuongZoom").is_dir()
        || game_dir.join("mods").join("RuongZoom-27311695").is_dir();
    lines.push(if chest_zoom_installed {
        "• Mod Hiện Rương Khi Zoom Xa Bản Đồ: Đang cài trong thư mục mods/".into()
    } else {
        "• Mod Hiện Rương Khi Zoom Xa Bản Đồ: Chưa cài".into()
    });

    Ok(CdScanSummary {
        files_in_0008: ds.len(),
        inventory_found,
        inventory_slots_found,
        rare_chest_table_found,
        chest_zoom_installed,
        report_lines: lines,
    })
}

/// Generates DMM V3 JSON Inventory Expansion mods (`TangO_1440_AnToan.json` & `TangO_1440_TatCa.json`)
/// into `<game_dir>/ModForge_Mods/`.
pub fn generate_cd_inventory_mod(game_dir: &Path) -> Result<CdModOutput, String> {
    let group_0008 = game_dir.join("0008");
    let ds = cd::read_pamt(&group_0008.join("0.pamt"))?;
    let f = ds
        .iter()
        .find(|f| f.name == "inventory" && f.ext == ".staticinfobody")
        .ok_or_else(|| "Không thấy inventory.staticinfobody trong nhóm 0008".to_string())?;
    let body = cd::read_paz_entry(&group_0008, f)?;
    let header = ds
        .iter()
        .find(|h| h.name == "inventory" && h.ext == ".staticinfoheader")
        .and_then(|h| cd::read_paz_entry(&group_0008, h).ok());

    let (matches, report_lines) = find_inventory_slots(&body, header.as_deref());
    if matches.is_empty() {
        return Err(format!(
            "Không tìm thấy bản ghi ô chứa đồ nào — {}",
            report_lines.join("; ")
        ));
    }

    let out_dir = game_dir.join("ModForge_Mods");
    fs::create_dir_all(&out_dir).map_err(|e| format!("Không tạo được thư mục xuất mod: {}", e))?;

    let mut output_files = Vec::new();
    for (bag_max, filename, desc) in [
        (
            732u16,
            "TangO_1440_AnToan.json",
            "Balo & kho thành phố 732 ô (mức an toàn), kho trại / tủ / sưu tầm 1440 ô",
        ),
        (
            1440u16,
            "TangO_1440_TatCa.json",
            "TẤT CẢ 1440 ô kể cả balo (vượt mức an toàn)",
        ),
    ] {
        let json = build_inventory_dmm_v3_json(bag_max, desc);
        let dest = out_dir.join(filename);
        let pretty = serde_json::to_string_pretty(&json).map_err(|e| e.to_string())?;
        fs::write(&dest, pretty).map_err(|e| format!("Lỗi ghi {}: {}", dest.display(), e))?;
        output_files.push(dest.to_string_lossy().to_string());
    }

    Ok(CdModOutput {
        mod_name: "Tăng ô chứa đồ (732 An toàn / 1440 Tất cả — DMM V3)".into(),
        output_files,
        report_lines,
    })
}

/// Generates DMM JSON byte-patch mod `RuongHiem.json` showing rare chests on the map
/// within `radius_m` meters by locating `TreasureBox` & `TreasureBox_Sector` by record name.
pub fn generate_cd_rare_chest_mod(game_dir: &Path, radius_m: u32) -> Result<CdModOutput, String> {
    if radius_m == 0 {
        return Err("Khoảng cách hiển thị phải lớn hơn 0 m".into());
    }
    let group_0008 = game_dir.join("0008");
    let ds = cd::read_pamt(&group_0008.join("0.pamt"))?;
    let table = "levelgimmicksceneobjectinfo";
    let find_entry = |ext: &str| {
        ds.iter()
            .find(|f| f.name == table && f.ext == ext)
            .ok_or_else(|| format!("Không thấy {}{} trong nhóm 0008", table, ext))
    };
    let body_entry = find_entry(".staticinfobody")?;
    let game_file = format!("{}/{}{}", body_entry.dir, body_entry.name, body_entry.ext);
    let body = cd::read_paz_entry(&group_0008, body_entry)?;
    let header = cd::read_paz_entry(&group_0008, find_entry(".staticinfoheader")?)?;
    let index = parse_static_header_index(&header)
        .ok_or_else(|| format!("Không đọc được chỉ mục {}", table))?;

    let mut report_lines = vec![format!(
        "Đã tạo mod Hiện Rương Hiếm ({} m) khớp chính xác bản game hiện tại.",
        radius_m
    )];
    let mut offsets = Vec::new();

    for record_name in ["TreasureBox", "TreasureBox_Sector"] {
        let (_, o, sz) = index
            .iter()
            .find(|x| x.0 == record_name)
            .ok_or_else(|| format!("Không thấy bản ghi {}", record_name))?;
        let slice = body
            .get(*o..*o + *sz)
            .ok_or_else(|| format!("Bản ghi {} bị hỏng", record_name))?;

        // Pattern: u32(3) immediately before f32(2.0) = [3, 0, 0, 0, 0, 0, 0, 0x40]
        let mut matches = slice
            .windows(8)
            .enumerate()
            .filter(|(i, w)| (26..86).contains(i) && *w == [3, 0, 0, 0, 0, 0, 0, 0x40]);
        let (i, _) = matches
            .next()
            .ok_or_else(|| format!("Không xác định được vị trí bán kính của {}", record_name))?;
        let target_offset = *o + i + 4;
        if matches.next().is_some() || offsets.contains(&target_offset) {
            return Err(format!("Vị trí bán kính {} không duy nhất", record_name));
        }
        offsets.push(target_offset);
        report_lines.push(format!("+ {}: bán kính tại byte {}", record_name, target_offset));
    }

    let out_dir = game_dir.join("ModForge_Mods");
    fs::create_dir_all(&out_dir).map_err(|e| format!("Không tạo được thư mục xuất mod: {}", e))?;

    let patched_hex = hex_bytes(&(radius_m as f32).to_le_bytes());
    let changes: Vec<serde_json::Value> = offsets
        .iter()
        .map(|o| {
            serde_json::json!({
                "offset": o,
                "label": format!("Rương hiếm: khoảng hiện trên bản đồ -> {} m", radius_m),
                "original": "00000040",
                "patched": patched_hex
            })
        })
        .collect();

    let json = serde_json::json!({
        "name": format!("Hiện rương hiếm – {}m", radius_m),
        "version": "3.0.0",
        "author": "ModForge Studio",
        "description": format!("Hiện rương hiếm trên bản đồ trong bán kính {} m (giữ biểu tượng gốc).", radius_m),
        "dmm_v3upgrade_disable": "true",
        "patches": [
            { "game_file": game_file, "changes": changes }
        ]
    });

    let dest = out_dir.join("RuongHiem.json");
    let pretty = serde_json::to_string_pretty(&json).map_err(|e| e.to_string())?;
    fs::write(&dest, pretty).map_err(|e| format!("Lỗi ghi {}: {}", dest.display(), e))?;

    Ok(CdModOutput {
        mod_name: format!("Hiện Rương Hiếm trên bản đồ ({} m)", radius_m),
        output_files: vec![dest.to_string_lossy().to_string()],
        report_lines,
    })
}

/// Installs the World Map Chest Zoom mod into `<game_dir>/mods/RuongZoom/`
/// by patching `ui/xml/gamemain/template/worldmapicon.thtml` from group `0012`.
/// Keeps `LevelTreasureBox` & `LevelTreasureBoxOpened` visible even when zoomed far out.
pub fn install_cd_chest_zoom_mod(game_dir: &Path) -> Result<CdModOutput, String> {
    const ENTRY: &str = "ui/xml/gamemain/template/worldmapicon.thtml";
    let group_0012 = game_dir.join("0012");
    let index = cd::read_pamt(&group_0012.join("0.pamt"))?;
    let f = index
        .iter()
        .find(|f| format!("{}/{}{}", f.dir, f.name, f.ext) == ENTRY)
        .ok_or_else(|| format!("Không thấy {} trong nhóm 0012", ENTRY))?;

    let raw_bytes = cd::read_paz_entry(&group_0012, f)?;
    let stock_sha = format!("{:X}", Sha256::digest(&raw_bytes));
    let src = String::from_utf8(raw_bytes)
        .map_err(|e| format!("worldmapicon.thtml không phải UTF-8: {}", e))?;

    let patched = patch_worldmapicon_zoom(&src)?;
    let patched_sha = format!("{:X}", Sha256::digest(patched.as_bytes()));

    let meta = serde_json::json!({
        "format": "crimson_browser_mod_v1",
        "schema_version": 1,
        "kind": "ui_template_loose_mod",
        "game": "Crimson Desert",
        "id": "modforge-chest-zoom",
        "title": "Rương - Hiện khi Zoom xa bản đồ",
        "name": "Rương - Hiện khi Zoom xa bản đồ",
        "author": "ModForge Studio",
        "version": "1.0.0",
        "enabled": true,
        "priority": 2,
        "files_dir": "files",
        "manager_targets": ["universal"],
        "asset_count": 1,
        "file_count": 1,
        "assets": [{
            "entry_path": ENTRY,
            "package_group": "0012",
            "stock_sha256": stock_sha,
            "sha256": patched_sha
        }],
        "conflicts": [ENTRY]
    });

    let mods_dir = game_dir.join("mods");
    fs::create_dir_all(&mods_dir).map_err(|e| format!("Không tạo được thư mục mods: {}", e))?;
    let dest: PathBuf = mods_dir.join("RuongZoom");
    if dest.exists() {
        let _ = fs::remove_dir_all(&dest);
    }

    let file_dest = dest.join("files").join("0012").join(ENTRY);
    if let Some(parent) = file_dest.parent() {
        fs::create_dir_all(parent).map_err(|e| format!("Lỗi tạo thư mục: {}", e))?;
    }
    fs::write(&file_dest, patched).map_err(|e| format!("Lỗi ghi worldmapicon.thtml: {}", e))?;
    fs::write(
        dest.join("manifest.json"),
        serde_json::to_vec_pretty(&meta).map_err(|e| e.to_string())?,
    )
    .map_err(|e| format!("Lỗi ghi manifest.json: {}", e))?;

    Ok(CdModOutput {
        mod_name: "Hiện Rương khi Zoom xa bản đồ (RuongZoom)".into(),
        output_files: vec![dest.to_string_lossy().to_string()],
        report_lines: vec![
            format!("Đã cài trực tiếp vào {}", dest.display()),
            "Biểu tượng rương (LevelTreasureBox) giờ luôn hiển thị ngay cả khi thu nhỏ bản đồ thế giới.".into(),
        ],
    })
}

/// Safely disables/removes the World Map Chest Zoom mod from `<game_dir>/mods/`.
pub fn disable_cd_chest_zoom_mod(game_dir: &Path) -> Result<String, String> {
    let mut removed = 0;
    for name in ["RuongZoom", "RuongZoom-27311695"] {
        let dir = game_dir.join("mods").join(name);
        if dir.is_dir() {
            fs::remove_dir_all(&dir)
                .map_err(|e| format!("Không gỡ được {}: {}", dir.display(), e))?;
            removed += 1;
        }
    }
    if removed == 0 {
        Ok("Mod Zoom Rương hiện chưa được cài.".into())
    } else {
        Ok("Đã gỡ Mod Hiện Rương Khi Zoom Xa khỏi thư mục mods/.".into())
    }
}

pub fn patch_worldmapicon_zoom(src: &str) -> Result<String, String> {
    let key = r#"<OverrideByProperty PropertyCondition="!Object !Vehicle !Abyss_Bridge_Gate !Tesla_Coil !Subinner_Map !Item_Visione_Memory_Chip_Boss !Management !Mission !Region_Housing" override-type="merge" changePoint="0.88 0.93 1 1" />"#;
    if src.matches(key).count() != 1 {
        return Err(
            "Không tìm thấy đúng 1 quy tắc OverrideByProperty trong worldmapicon.thtml (game có thể đã đổi cấu trúc UI).".into(),
        );
    }

    let mut rules = key.replace(
        "!Object",
        "!LevelTreasureBox !LevelTreasureBoxOpened !Object",
    );
    let nl = if src.contains("\r\n") { "\r\n" } else { "\n" };
    for tag in ["LevelTreasureBox", "LevelTreasureBoxOpened"] {
        rules.push_str(nl);
        rules.push_str("\t\t");
        rules.push_str(
            &key.replace("!Object", &format!("{} !Object", tag))
                .replace("0.88 0.93", "0 0"),
        );
    }
    Ok(src.replace(key, &rules))
}

fn hex_bytes(b: &[u8]) -> String {
    b.iter().map(|x| format!("{:02X}", x)).collect()
}

fn parse_static_header_index(h: &[u8]) -> Option<Vec<(String, usize, usize)>> {
    let rd = |o: usize, n: usize| -> Option<usize> {
        let s = h.get(o..o + n)?;
        Some(
            s.iter()
                .enumerate()
                .fold(0usize, |v, (i, b)| v | ((*b as usize) << (8 * i))),
        )
    };
    for cw in [2usize, 4] {
        for kw in [2usize, 4] {
            let Some(n) = rd(0, cw) else { continue };
            let (mut p, mut out, mut ok) = (cw, Vec::new(), true);
            for _ in 0..n {
                let Some(l) = rd(p + kw, 4).filter(|l| *l < 300) else {
                    ok = false;
                    break;
                };
                let (Some(nm), Some(o), Some(sz)) = (
                    h.get(p + kw + 4..p + kw + 4 + l),
                    rd(p + kw + 4 + l, 4),
                    rd(p + kw + 8 + l, 4),
                ) else {
                    ok = false;
                    break;
                };
                out.push((String::from_utf8_lossy(nm).into_owned(), o, sz));
                p += kw + 12 + l;
            }
            if ok && p == h.len() {
                return Some(out);
            }
        }
    }
    None
}

fn find_by_header(b: &[u8], h: &[u8], name: &str) -> Option<(usize, usize)> {
    let rd32 = |o: usize| {
        h.get(o..o + 4)
            .map(|x| u32::from_le_bytes(x.try_into().unwrap()) as usize)
    };
    let n = u16::from_le_bytes([*h.first()?, *h.get(1)?]) as usize;
    let mut p = 2;
    for _ in 0..n {
        let l = rd32(p + 2)?;
        let nm = h.get(p + 6..p + 6 + l)?;
        let (o, c) = (rd32(p + 6 + l)?, rd32(p + 10 + l)?);
        p += 14 + l;
        if nm == name.as_bytes() {
            let r = b.get(o..o + c)?;
            let i = (6..16.min(r.len().saturating_sub(3)))
                .find(|&i| r[i..i + 3] == [1, 1, 1] || r[i..i + 3] == [1, 0, 1])?;
            let a = o + i + 3;
            return (a + 8 <= b.len()).then_some((a, a + 6));
        }
    }
    None
}

pub fn find_inventory_slots(b: &[u8], header: Option<&[u8]>) -> (Vec<InventorySlotMatch>, Vec<String>) {
    let u16_at = |o: usize| u16::from_le_bytes([b[o], b[o + 1]]);
    let mut found = Vec::new();
    let mut report = Vec::new();

    for &(label, name, _kind) in STORAGE_TYPES {
        if let Some((vd, vm)) = header.and_then(|h| find_by_header(b, h, name)) {
            let (md, td) = (u16_at(vd), u16_at(vm));
            if (1..=5000).contains(&td) && md >= 1 && md <= td {
                report.push(format!("+ {}: {} ô (tối đa {})", label, md, td));
                found.push(InventorySlotMatch {
                    label,
                    default_slots: md,
                    max_slots: td,
                });
                continue;
            }
        }

        let pat = name.as_bytes();
        let pos = b.windows(pat.len()).enumerate().find_map(|(i, w)| {
            (w == pat
                && i >= 4
                && u32::from_le_bytes(b[i - 4..i].try_into().unwrap()) as usize == pat.len())
            .then_some(i)
        });
        let Some(pos) = pos else {
            report.push(format!("- {}: không thấy bản ghi {}", label, name));
            continue;
        };
        let end = pos + pat.len();
        let (vd, vm) = (end + 7, end + 13);
        if vm + 2 > b.len() {
            continue;
        }
        let (md, td) = (u16_at(vd), u16_at(vm));
        if (1..=5000).contains(&td) && md >= 1 && md <= td {
            report.push(format!("+ {}: {} ô (tối đa {})", label, md, td));
            found.push(InventorySlotMatch {
                label,
                default_slots: md,
                max_slots: td,
            });
        }
    }

    (found, report)
}

pub fn build_inventory_dmm_v3_json(bag_max: u16, desc: &str) -> serde_json::Value {
    let mut intents = Vec::new();
    for &(_, name, kind) in STORAGE_TYPES {
        let (def_slots, max_slots) = if kind == "tui" {
            (bag_max.min(448), bag_max)
        } else {
            (1440, 1440)
        };
        intents.push(serde_json::json!({
            "entry": name,
            "field": "default_slot_count",
            "op": "set",
            "new": def_slots
        }));
        intents.push(serde_json::json!({
            "entry": name,
            "field": "max_slot_count",
            "op": "set",
            "new": max_slots
        }));
    }
    serde_json::json!({
        "modinfo": {
            "title": format!("Tăng ô chứa đồ – {}", desc),
            "version": "3.2.0",
            "author": "ModForge Studio",
            "description": format!("{} (chuẩn DMM V3 theo tên trường, bền qua các bản cập nhật game).", desc)
        },
        "format": 3,
        "format_minor": 1,
        "targets": [
            {
                "file": "inventory.pabgb",
                "intents": intents
            }
        ]
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_inventory_slot_records_and_builds_dmm_v3_json() {
        let mut b = vec![0u8; 8];
        b.extend(9u32.to_le_bytes());
        b.extend(b"Character");
        b.extend([0u8; 7]);
        b.extend(240u16.to_le_bytes());
        b.extend([0u8; 4]);
        b.extend(732u16.to_le_bytes());

        let (found, _) = find_inventory_slots(&b, None);
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].label, "Túi đồ (balo)");
        assert_eq!(found[0].default_slots, 240);
        assert_eq!(found[0].max_slots, 732);

        let j = build_inventory_dmm_v3_json(732, "An toàn");
        assert_eq!(j["format"], 3);
        assert_eq!(j["targets"][0]["file"], "inventory.pabgb");
    }

    #[test]
    fn patches_worldmapicon_zoom_rules_cleanly() {
        let sample = "<Root>\n\t\t<OverrideByProperty PropertyCondition=\"!Object !Vehicle !Abyss_Bridge_Gate !Tesla_Coil !Subinner_Map !Item_Visione_Memory_Chip_Boss !Management !Mission !Region_Housing\" override-type=\"merge\" changePoint=\"0.88 0.93 1 1\" />\n</Root>";
        let patched = patch_worldmapicon_zoom(sample).unwrap();
        assert!(patched.contains("!LevelTreasureBox !LevelTreasureBoxOpened !Object"));
        assert!(patched.contains("LevelTreasureBox !Object"));
        assert!(patched.contains("changePoint=\"0 0 1 1\""));
    }
}
