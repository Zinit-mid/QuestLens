use std::collections::HashSet;
use std::fs;
use std::path::Path;

use serde::{Deserialize, Serialize};

use crate::models::LootRarity;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum RemnantWorld {
    Earth,
    Rhom,
    Corsus,
    Yaesha,
    Reisum,
    Ward13,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum RollMode {
    Campaign,
    Adventure,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WorldRollItem {
    pub event_key: String,
    pub mode: RollMode,
    pub world: RemnantWorld,
    pub event_type: String,
    pub location: String,
    pub reward: String,
    pub rarity: LootRarity,
    pub guide: String,
    pub already_owned: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WorldAnalysisResult {
    pub save_file: String,
    pub profile_checked: bool,
    pub campaign_items: Vec<WorldRollItem>,
    pub adventure_items: Vec<WorldRollItem>,
    pub total_found: usize,
    pub missing_count: usize,
    pub raw_tokens_scanned: usize,
}

struct KnownEvent {
    token: &'static str,
    profile_tokens: &'static [&'static str],
    world: RemnantWorld,
    event_type: &'static str,
    location: &'static str,
    reward: &'static str,
    rarity: LootRarity,
    guide: &'static str,
}

/// Built-in database of Remnant: From the Ashes iconic events, dungeons, bosses & rare items,
/// mapped to their corresponding `profile.sav` unlock tokens to highlight Missing vs Owned gear.
const KNOWN_EVENTS: &[KnownEvent] = &[
    // --- EARTH ---
    KnownEvent {
        token: "Quest_Event_LizAndLiz",
        profile_tokens: &["Weapon_ChicagoTypewriter", "ChicagoTypewriter"],
        world: RemnantWorld::Earth,
        event_type: "Sự kiện / Rương",
        location: "The Warren — Land's End",
        reward: "Chicago Typewriter + Warrior Trait",
        rarity: LootRarity::Legendary,
        guide: "Giữ cả 2 chị em Liz sống sót qua đợt quái để nhận chìa khóa mở phòng chứa súng.",
    },
    KnownEvent {
        token: "Quest_SmallD_LetoLab",
        profile_tokens: &["Armor_Head_Leto", "Armor_Body_Leto"],
        world: RemnantWorld::Earth,
        event_type: "Hầm bí mật",
        location: "Research Station Alpha (Leto's Lab)",
        reward: "Leto's Armor Set + Flicker Cloak",
        rarity: LootRarity::Secret,
        guide: "Tắt thuật toán trên máy tính dịch chuyển rồi bước qua cổng nhiều lần đến phòng giáp.",
    },
    KnownEvent {
        token: "Quest_Event_AssaultRifle",
        profile_tokens: &["Weapon_AssaultRifle"],
        world: RemnantWorld::Earth,
        event_type: "Vũ khí hiếm",
        location: "Sorrow's Field",
        reward: "Assault Rifle + Spirit Trait",
        rarity: LootRarity::Legendary,
        guide: "Tìm Monkey Key trong hầm rồi mở cửa khóa ở cuối khu vực.",
    },
    KnownEvent {
        token: "Quest_Event_HuntersHideout",
        profile_tokens: &["Weapon_HuntingPistol"],
        world: RemnantWorld::Earth,
        event_type: "Vũ khí hiếm",
        location: "Hidden Grotto",
        reward: "Hunting Pistol + Shadow Walker Trait",
        rarity: LootRarity::Epic,
        guide: "Nói chuyện với Hunter trong hầm hoặc lén mở khóa lấy súng.",
    },
    KnownEvent {
        token: "Quest_Event_MudTooth",
        profile_tokens: &["Amulet_PocketWatch", "PocketWatch"],
        world: RemnantWorld::Earth,
        event_type: "NPC / Trang bị",
        location: "Mud Tooth's Hideout",
        reward: "Pocket Watch (Đồng hồ giảm stamina)",
        rarity: LootRarity::Epic,
        guide: "Nghe hết toàn bộ câu chuyện của ông lão Mud Tooth để nhận đồng hồ.",
    },
    KnownEvent {
        token: "Quest_Event_WailingWood",
        profile_tokens: &["Trait_BarkSkin", "Amulet_TwistedIdol"],
        world: RemnantWorld::Earth,
        event_type: "Sự kiện",
        location: "Junk Town / Wailing Wood",
        reward: "Twisted Idol / Bark Skin Trait",
        rarity: LootRarity::Rare,
        guide: "Đeo Twisted Mask nói chuyện với cây Wailing Wood để lấy Trait Bark Skin.",
    },
    KnownEvent {
        token: "Quest_MiniBoss_Brabus",
        profile_tokens: &["Armor_Head_Bandit", "Armor_Body_Bandit"],
        world: RemnantWorld::Earth,
        event_type: "Mini-Boss",
        location: "Cutthroat Channel (Brabus)",
        reward: "Bandit Armor Set / Explosive Shot",
        rarity: LootRarity::Epic,
        guide: "Đưa Pocket Watch của Mud Tooth cho Brabus để nhận bộ giáp Bandit mà không cần đánh.",
    },
    KnownEvent {
        token: "Quest_Boss_Singe",
        profile_tokens: &["Weapon_Spitfire", "Weapon_Smolder"],
        world: RemnantWorld::Earth,
        event_type: "World Boss",
        location: "The Ash Yard (Singe)",
        reward: "Spitfire (bình thường) / Smolder (chặt đuôi)",
        rarity: LootRarity::Legendary,
        guide: "Bắn đứt đuôi rồng Singe trước khi kết liễu để nhận kiếm lửa Smolder.",
    },
    KnownEvent {
        token: "Quest_Boss_Ent",
        profile_tokens: &["Weapon_Sporebloom", "Weapon_PetrifiedMaul"],
        world: RemnantWorld::Earth,
        event_type: "World Boss",
        location: "Choking Hollow (The Ent)",
        reward: "Sporebloom / Petrified Maul (bắn gãy chân)",
        rarity: LootRarity::Legendary,
        guide: "Bắn gãy chân boss trước khi hạ để lấy búa Petrified Maul.",
    },
    // --- RHOM ---
    KnownEvent {
        token: "Quest_Event_LostGantry",
        profile_tokens: &["Weapon_BeamRifle"],
        world: RemnantWorld::Rhom,
        event_type: "Vũ khí hiếm",
        location: "The Lost Gantry",
        reward: "Beam Rifle",
        rarity: LootRarity::Legendary,
        guide: "Kích hoạt bảng điều khiển và trụ vững qua đợt tấn công để mở cửa lấy Beam Rifle.",
    },
    KnownEvent {
        token: "Quest_Event_Monolith",
        profile_tokens: &["Armor_Head_Void", "Armor_Body_Void"],
        world: RemnantWorld::Rhom,
        event_type: "Giải đố / Giáp",
        location: "The Monolith",
        reward: "Void Armor Set",
        rarity: LootRarity::Secret,
        guide: "Giải ô bàn cờ dưới chân tháp Monolith để mở hầm chứa bộ giáp Void.",
    },
    KnownEvent {
        token: "Quest_Event_Akari",
        profile_tokens: &["Armor_Head_Akari", "Armor_Body_Akari"],
        world: RemnantWorld::Rhom,
        event_type: "Hầm bí mật",
        location: "Vault of the Herald",
        reward: "Akari Armor Set",
        rarity: LootRarity::Epic,
        guide: "Thu thập 3 Glowing Rods trong các hầm Rhom để mở cả 3 cửa lấy đủ set Akari.",
    },
    KnownEvent {
        token: "Quest_Boss_Harrow",
        profile_tokens: &["Weapon_Defiler", "Weapon_LostHarpoon"],
        world: RemnantWorld::Rhom,
        event_type: "World Boss",
        location: "The Bunker (The Harrow)",
        reward: "Defiler / Lost Harpoon (rút giáo trên lưng)",
        rarity: LootRarity::Legendary,
        guide: "Bắn vào chân làm boss quỳ xuống rồi chạy ra sau lưng rút cây giáo Lost Harpoon.",
    },
    KnownEvent {
        token: "Quest_Boss_Claviger",
        profile_tokens: &["Weapon_ParticleAccelerator", "Weapon_WorldBreaker"],
        world: RemnantWorld::Rhom,
        event_type: "World Boss",
        location: "The Spindle (Claviger)",
        reward: "Particle Accelerator / World Breaker",
        rarity: LootRarity::Legendary,
        guide: "Giết hết đệ trước khi boss xoay bệ để lấy World Breaker; để boss hấp thụ đệ lấy Particle Accelerator.",
    },
    KnownEvent {
        token: "Quest_MiniBoss_Maul",
        profile_tokens: &["Mod_IronSentinel"],
        world: RemnantWorld::Rhom,
        event_type: "Mini-Boss",
        location: "Stalker's Den (Maul)",
        reward: "Control Rod -> Ancient Construct (Iron Sentinel)",
        rarity: LootRarity::Epic,
        guide: "Bắn vào đầu Houndmaster để lấy Control Rod cắm vào tượng đá gần Wud.",
    },
    // --- CORSUS ---
    KnownEvent {
        token: "Quest_Event_GraveyardElf",
        profile_tokens: &["Armor_Head_Carapace", "Trait_Potency"],
        world: RemnantWorld::Corsus,
        event_type: "Sự kiện / Giáp",
        location: "The Capillaries (Graveyard Elf)",
        reward: "Carapace Armor / Potency Trait",
        rarity: LootRarity::Secret,
        guide: "Dùng Parasite debuff để nói chuyện và giao dịch với Iskal Queen / Graveyard Elf.",
    },
    KnownEvent {
        token: "Quest_Event_FetidPools",
        profile_tokens: &["Ring_HerosRing", "Amulet_RustedAmulet"],
        world: RemnantWorld::Corsus,
        event_type: "Hầm kho báu",
        location: "Fetid Pools",
        reward: "Hero's Ring + Rusted Amulet -> Acid Cleaned Key",
        rarity: LootRarity::Secret,
        guide: "Đeo Rusted Amulet đứng trong hồ axit để biến thành chìa khóa mở phòng kho báu.",
    },
    KnownEvent {
        token: "Quest_Boss_Ixillis",
        profile_tokens: &["Weapon_HiveCannon", "Weapon_GuardianAxe"],
        world: RemnantWorld::Corsus,
        event_type: "World Boss",
        location: "The Grotto (Ixillis XV & XVI)",
        reward: "Hive Cannon / Guardian Axe",
        rarity: LootRarity::Legendary,
        guide: "Hạ 2 con gần cùng lúc lấy Guardian Axe; giết lệch thời gian lấy Hive Cannon.",
    },
    KnownEvent {
        token: "Quest_Boss_UncleanOne",
        profile_tokens: &["Weapon_Devastator", "Weapon_ButchersFlail"],
        world: RemnantWorld::Corsus,
        event_type: "World Boss",
        location: "The Shack (The Unclean One)",
        reward: "Devastator / Butcher's Flail (tầng hầm)",
        rarity: LootRarity::Legendary,
        guide: "Chui xuống tầng hầm trước khi đánh để kích hoạt kiểu đánh ẩn nhận Butcher's Flail.",
    },
    // --- YAESHA ---
    KnownEvent {
        token: "Quest_Event_StuckMerchant",
        profile_tokens: &["Armor_Head_Radiant", "Armor_Body_Radiant"],
        world: RemnantWorld::Yaesha,
        event_type: "NPC / Giáp",
        location: "Stuck Merchant",
        reward: "Radiant Armor Set + Guardian's Ring",
        rarity: LootRarity::Epic,
        guide: "Mua 2 mảnh giáp ở xe hàng, lấy Strange Curio mở cửa lấy mũ Radiant.",
    },
    KnownEvent {
        token: "Quest_Event_Flautist",
        profile_tokens: &["Ring_HeartOfTheWolf", "Trait_Swiftness"],
        world: RemnantWorld::Yaesha,
        event_type: "Giải đố chuông",
        location: "Pan Flautist",
        reward: "Heart of the Wolf / Swiftness Trait",
        rarity: LootRarity::Epic,
        guide: "Bắn 5 quả chuông theo đúng giai điệu người thổi sáo để nhận phần thưởng.",
    },
    KnownEvent {
        token: "Quest_Event_WolfShrine",
        profile_tokens: &["Armor_Head_Elder", "Armor_Body_Elder"],
        world: RemnantWorld::Yaesha,
        event_type: "Hầm bí mật",
        location: "Martyr's Sanctuary",
        reward: "Elder Armor Set",
        rarity: LootRarity::Epic,
        guide: "Trụ vững qua đợt quái bảo vệ đền thờ để mở khóa set giáp Elder.",
    },
    KnownEvent {
        token: "Quest_Boss_Ravager",
        profile_tokens: &["Weapon_ScarOfTheJungleGod"],
        world: RemnantWorld::Yaesha,
        event_type: "World Boss",
        location: "The Ravager's Haunt",
        reward: "Scar of the Jungle God / Jungle God's Lullaby",
        rarity: LootRarity::Legendary,
        guide: "Bắn chuông ru ngủ Ravager (5-1-5-1-2-3-4-1) để nhận vũ khí cận chiến mà không cần đánh.",
    },
    KnownEvent {
        token: "Quest_Boss_TotemFather",
        profile_tokens: &["Weapon_EyeOfTheStorm", "Weapon_VoiceOfTheTempest"],
        world: RemnantWorld::Yaesha,
        event_type: "World Boss",
        location: "The Tempest Court (Totem Father)",
        reward: "Eye of the Storm (xanh) / Voice of the Tempest (đỏ)",
        rarity: LootRarity::Legendary,
        guide: "Bắn đổi màu cột Totem trước cửa boss sang Xanh hoặc Đỏ để chọn vũ khí rơi ra.",
    },
    KnownEvent {
        token: "Quest_MiniBoss_BlinkThief",
        profile_tokens: &["Weapon_RicochetRifle"],
        world: RemnantWorld::Yaesha,
        event_type: "Mini-Boss",
        location: "Forgotten Undercroft (Blink Thief)",
        reward: "Ricochet Rifle",
        rarity: LootRarity::Epic,
        guide: "Đuổi theo và hạ gục Blink Thief trước khi hắn chạy thoát để lấy Ricochet Rifle.",
    },
    // --- REISUM (DLC) ---
    KnownEvent {
        token: "Quest_Event_Sebum",
        profile_tokens: &["Armor_Head_Warlord", "Armor_Body_Warlord"],
        world: RemnantWorld::Reisum,
        event_type: "NPC / Giáp",
        location: "Sebum's Ship",
        reward: "Warlord Armor Set",
        rarity: LootRarity::Legendary,
        guide: "Đưa Tusk cho Sebum để mở khóa mua trọn bộ giáp Warlord.",
    },
    KnownEvent {
        token: "Quest_Boss_Brudvaak",
        profile_tokens: &["Weapon_Alternator", "Weapon_ChainBlade"],
        world: RemnantWorld::Reisum,
        event_type: "World Boss",
        location: "Drolniir Woods (Brudvaak & Vargr)",
        reward: "Alternator / Chain Blade",
        rarity: LootRarity::Legendary,
        guide: "Hạ kỵ sĩ Brudvaak trước lấy Alternator; hạ thú cưỡi Vargr trước lấy Chain Blade.",
    },
    // --- ICONIC OVERWORLD RINGS & ITEMS ---
    KnownEvent {
        token: "Ring_DevouringLoop",
        profile_tokens: &["Ring_DevouringLoop"],
        world: RemnantWorld::Corsus,
        event_type: "Nhẫn hiếm",
        location: "Corsus Overworld",
        reward: "Devouring Loop (Crit x300% sát thương)",
        rarity: LootRarity::Legendary,
        guide: "Vật phẩm rơi ngẫu nhiên trên mặt đất khu vực Corsus — cực mạnh cho build Crit.",
    },
    KnownEvent {
        token: "Ring_BraidedThorns",
        profile_tokens: &["Ring_BraidedThorns"],
        world: RemnantWorld::Earth,
        event_type: "Nhẫn hiếm",
        location: "Earth Overworld",
        reward: "Braided Thorns (+10% Crit Chance)",
        rarity: LootRarity::Epic,
        guide: "Nhặt trực tiếp trên bản đồ Earth.",
    },
    KnownEvent {
        token: "Ring_StoneOfBalance",
        profile_tokens: &["Ring_StoneOfBalance"],
        world: RemnantWorld::Yaesha,
        event_type: "Nhẫn hiếm",
        location: "Yaesha Overworld",
        reward: "Stone of Balance (+12% sát thương toàn diện)",
        rarity: LootRarity::Epic,
        guide: "Nhặt trực tiếp trên bản đồ Yaesha.",
    },
    KnownEvent {
        token: "Amulet_GunslingersCharm",
        profile_tokens: &["Amulet_GunslingersCharm"],
        world: RemnantWorld::Earth,
        event_type: "Dây chuyền hiếm",
        location: "Earth Overworld",
        reward: "Gunslinger's Charm (+10% Fire Rate, +20% Reload Speed)",
        rarity: LootRarity::Epic,
        guide: "Nhặt trực tiếp trên bản đồ Earth — rất tốt cho mọi khẩu súng.",
    },
    KnownEvent {
        token: "Item_Simulacrum",
        profile_tokens: &[],
        world: RemnantWorld::Earth,
        event_type: "Tài nguyên cực hiếm",
        location: "Spawn trong thế giới hiện tại",
        reward: "Simulacrum (Nâng cấp Dragon Heart & vũ khí +20)",
        rarity: LootRarity::Legendary,
        guide: "Luôn kiểm tra kỹ các ngóc ngách cuối hầm chính ở mỗi thế giới để không bỏ sót.",
    },
];

/// Parses a Remnant: From the Ashes `save_*.sav` file and (if present alongside it) `profile.sav`
/// to identify all rolled events/items and flag which rewards your character is still missing.
pub fn analyze_save_file(save_path: &Path) -> std::io::Result<WorldAnalysisResult> {
    let bytes = fs::read(save_path)?;
    let profile_bytes = save_path
        .parent()
        .map(|dir| dir.join("profile.sav"))
        .filter(|p| p.is_file())
        .and_then(|p| fs::read(p).ok());

    Ok(analyze_save_bytes(
        &save_path.to_string_lossy(),
        &bytes,
        profile_bytes.as_deref(),
    ))
}

pub fn analyze_save_bytes(
    label: &str,
    bytes: &[u8],
    profile_bytes: Option<&[u8]>,
) -> WorldAnalysisResult {
    let text = extract_ascii_runs(bytes);
    let profile_text = profile_bytes.map(extract_ascii_runs);
    let profile_checked = profile_text.is_some();

    let campaign_marker = text.find("Quest_Campaign_Main");
    let adventure_marker = text.find("Quest_AdventureMode_");

    let (campaign_slice, adventure_slice) = match (campaign_marker, adventure_marker) {
        (Some(c), Some(a)) if c < a => (&text[c..a], &text[a..]),
        (Some(c), Some(a)) => (&text[c..], &text[a..c]),
        (Some(c), None) => (&text[c..], ""),
        (None, Some(a)) => ("", &text[a..]),
        (None, None) => (text.as_str(), ""),
    };

    let campaign_items =
        match_known_events(campaign_slice, RollMode::Campaign, profile_text.as_deref());
    let adventure_items =
        match_known_events(adventure_slice, RollMode::Adventure, profile_text.as_deref());

    let total_found = campaign_items.len() + adventure_items.len();
    let missing_count = campaign_items
        .iter()
        .chain(adventure_items.iter())
        .filter(|i| !i.already_owned)
        .count();
    let raw_tokens_scanned = text.lines().count();

    WorldAnalysisResult {
        save_file: label.to_string(),
        profile_checked,
        campaign_items,
        adventure_items,
        total_found,
        missing_count,
        raw_tokens_scanned,
    }
}

fn match_known_events(
    section: &str,
    mode: RollMode,
    profile_text: Option<&str>,
) -> Vec<WorldRollItem> {
    if section.is_empty() {
        return Vec::new();
    }
    let mut seen = HashSet::new();
    let mut found = Vec::new();

    for ev in KNOWN_EVENTS {
        if section.contains(ev.token) && seen.insert(ev.token) {
            let already_owned = match profile_text {
                Some(pt) if !ev.profile_tokens.is_empty() => {
                    ev.profile_tokens.iter().any(|tok| pt.contains(tok))
                }
                _ => false,
            };

            found.push(WorldRollItem {
                event_key: ev.token.to_string(),
                mode: mode.clone(),
                world: ev.world.clone(),
                event_type: ev.event_type.to_string(),
                location: ev.location.to_string(),
                reward: ev.reward.to_string(),
                rarity: ev.rarity.clone(),
                guide: ev.guide.to_string(),
                already_owned,
            });
        }
    }

    found
}

fn extract_ascii_runs(bytes: &[u8]) -> String {
    let mut out = String::with_capacity(bytes.len() / 3);
    let mut current = Vec::with_capacity(64);

    for &b in bytes {
        if (0x20..=0x7E).contains(&b) {
            current.push(b);
        } else {
            if current.len() >= 6 {
                if let Ok(s) = std::str::from_utf8(&current) {
                    out.push_str(s);
                    out.push('\n');
                }
            }
            current.clear();
        }
    }
    if current.len() >= 6 {
        if let Ok(s) = std::str::from_utf8(&current) {
            out.push_str(s);
            out.push('\n');
        }
    }

    out
}

/// Finds the first `save_0.sav` (or any `save_*.sav`) inside a SaveGames directory.
pub fn locate_remnant_save_file(save_dir: &Path) -> Option<std::path::PathBuf> {
    let preferred = save_dir.join("save_0.sav");
    if preferred.is_file() {
        return Some(preferred);
    }
    let entries = fs::read_dir(save_dir).ok()?;
    for entry in entries.flatten() {
        let p = entry.path();
        if let Some(name) = p.file_name().and_then(|n| n.to_str()) {
            if name.starts_with("save_") && name.ends_with(".sav") && p.is_file() {
                return Some(p);
            }
        }
    }
    None
}
