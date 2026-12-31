//! Shared, UI-agnostic types for the three Dying Light family save editors.

pub mod gzip_meta;

use chrono::Local;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum GameId {
    Dl1,
    Dl2,
    Beast,
}

impl GameId {
    pub fn key(self) -> &'static str {
        match self {
            GameId::Dl1 => "dl1",
            GameId::Dl2 => "dl2",
            GameId::Beast => "beast",
        }
    }
    pub fn folder(self) -> &'static str {
        match self {
            GameId::Dl1 => "DyingLight1",
            GameId::Dl2 => "DyingLight2",
            GameId::Beast => "DyingLightTheBeast",
        }
    }
    pub fn from_key(s: &str) -> Option<Self> {
        match s {
            "dl1" => Some(GameId::Dl1),
            "dl2" => Some(GameId::Dl2),
            "beast" => Some(GameId::Beast),
            _ => None,
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct GameProfile {
    pub game: GameId,
    pub title: String,
    pub short_title: String,
    pub exe_name: String,
    pub identifier: String,
    pub steam_app_id: u32,
    pub save_prefix: String,
    pub save_folder_hint: String,
    pub supported_version: String,
    pub game_install_dir: String,
    pub process_name: String,
    pub accent: String,
    pub accent_2: String,
}

pub fn profile(game: GameId) -> GameProfile {
    match game {
        GameId::Dl1 => GameProfile {
            game,
            title: "Dying Light — Save Editor".into(),
            short_title: "Dying Light".into(),
            exe_name: "DyingLightSaveEditor".into(),
            identifier: "com.dlfamily.editor.dl1".into(),
            steam_app_id: 239140,
            save_prefix: "save_coop_".into(),
            save_folder_hint: "Steam/userdata/<id>/239140/remote/out/save; Documents/DyingLight/out/save".into(),
            supported_version: "1.55.0 · build 24076292".into(),
            game_install_dir: "Dying Light".into(),
            process_name: "DyingLightGame".into(),
            accent: "#f5a524".into(),
            accent_2: "#c2410c".into(),
        },
        GameId::Dl2 => GameProfile {
            game,
            title: "Dying Light 2 — Save Editor".into(),
            short_title: "Dying Light 2".into(),
            exe_name: "DyingLight2SaveEditor".into(),
            identifier: "com.dlfamily.editor.dl2".into(),
            steam_app_id: 534380,
            save_prefix: "save_main_".into(),
            save_folder_hint: "Steam/userdata/<id>/534380/remote/out/save; Documents/dying light 2/out/save".into(),
            supported_version: "Patch31_v142".into(),
            game_install_dir: "Dying Light 2".into(),
            process_name: "DyingLightGame_x64_rwdi".into(),
            accent: "#facc15".into(),
            accent_2: "#06b6d4".into(),
        },
        GameId::Beast => GameProfile {
            game,
            title: "Dying Light: The Beast — Save Editor".into(),
            short_title: "Dying Light: The Beast".into(),
            exe_name: "DyingLightBeastSaveEditor".into(),
            identifier: "com.dlfamily.editor.beast".into(),
            steam_app_id: 3008130,
            save_prefix: "save_ft_".into(),
            save_folder_hint: "Steam/userdata/<id>/3008130/remote/out/save; Documents/dying light the beast/out/save".into(),
            supported_version: "DLTB_Patch07_v220".into(),
            game_install_dir: "Dying Light The Beast".into(),
            process_name: "DyingLightGame_x64_rwdi".into(),
            accent: "#d97706".into(),
            accent_2: "#4d7c0f".into(),
        },
    }
}

// ---------------------------------------------------------------------------
// Generic view models exchanged with the frontend
// ---------------------------------------------------------------------------

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ItemChoice {
    pub value: String,
    pub label_ru: String,
    pub label_en: String,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ItemField {
    pub key: String,
    pub label: String,
    pub kind: String, // "int" | "float" | "text" | "select" | "sockets"
    pub value: String,
    pub soft_max: Option<f64>,
    pub hard_max: Option<f64>,
    pub hint: Option<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub choices: Vec<ItemChoice>,
}

/// One DL1 item prototype from the installed game's `validitemids.scr`.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Dl1CatalogItem {
    pub id: i32,
    pub internal: String,
    pub name_ru: String,
    pub name_en: String,
    pub category: String,
}

/// A named DL1 script identifier (blueprint / weapon upgrade) with localized names.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Dl1NamedOption {
    pub internal: String,
    pub name_ru: String,
    pub name_en: String,
}

/// Options for DL1 item editing, read at runtime from the installed game.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Dl1ItemOptions {
    pub available: bool,
    pub catalog: Vec<Dl1CatalogItem>,
    pub craftplans: Vec<Dl1NamedOption>,
    pub upgrades: Vec<Dl1NamedOption>,
    pub ammo: Vec<Dl1CatalogItem>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ItemView {
    pub uid: String,
    pub group: String,
    pub group_label: String,
    pub index: usize,
    /// Internal identifier from the save (e.g. `Melee_Punk_Queen`).
    pub name: String,
    pub display_name: String,
    pub category: String, // weapon | armor | consumable | other
    pub category_ru: String,
    pub category_en: String,
    pub type_ru: String,
    pub type_en: String,
    pub icon: Option<String>,
    /// Ready-to-display stats (label -> value).
    pub stats: Vec<(String, String)>,
    /// Values available for Item List export, keyed by field id, [ru, en].
    pub list_fields_ru: BTreeMap<String, String>,
    pub list_fields_en: BTreeMap<String, String>,
    pub editable: Vec<ItemField>,
    pub can_delete: bool,
    pub can_duplicate: bool,
}

/// One unlockable appearance (player outfit or buggy paint job) in DL1 saves.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct CosmeticView {
    /// Stable id: `cos:player:<id>` or `cos:vehicle:<id>`.
    pub uid: String,
    /// `player` or `vehicle`.
    pub kind: String,
    /// In-game appearance id stored in the save.
    pub id: i32,
    pub internal: String,
    pub name_ru: String,
    pub name_en: String,
    pub category: String,
    pub category_ru: String,
    pub category_en: String,
    pub unlocked: bool,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct CosmeticEdit {
    pub uid: String,
    pub unlocked: bool,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct GlobalField {
    pub key: String,
    pub label: String,
    pub kind: String,
    pub value: String,
    pub soft_max: Option<f64>,
    pub hard_max: Option<f64>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct SkillView {
    pub uid: String,
    pub name: String,
    pub display_name: String,
    pub points: u32,
    pub group_label: String,
    pub editable: bool,
}

/// User-defined name and tags for a save. Stored locally by path and
/// optionally embedded into the save's gzip header (FEXTRA). `author` and
/// `author_id` record which profile created the label (and travel with it in
/// the embedded copy).
#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq, Eq)]
pub struct SaveLabel {
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub tags: Vec<String>,
    #[serde(default)]
    pub author: String,
    #[serde(default)]
    pub author_id: String,
}

impl SaveLabel {
    pub fn normalized(&self) -> Self {
        let name: String = self.name.trim().chars().take(80).collect();
        let mut tags: Vec<String> = Vec::new();
        for raw in &self.tags {
            for part in raw.split([',', ';', '\n']) {
                let t = part.trim().trim_start_matches('#').trim();
                if t.is_empty() {
                    continue;
                }
                let t: String = t.chars().take(32).collect();
                if !tags.iter().any(|x| x.to_lowercase() == t.to_lowercase()) {
                    if tags.len() >= 16 {
                        break;
                    }
                    tags.push(t);
                }
            }
        }
        let has_content = !name.is_empty() || !tags.is_empty();
        let author = if has_content { self.author.trim().chars().take(80).collect() } else { String::new() };
        let author_id = if has_content { self.author_id.trim().chars().take(120).collect() } else { String::new() };
        Self { name, tags, author, author_id }
    }

    /// True if the label carries a name or tags (author alone does not count).
    pub fn has_content(&self) -> bool {
        !self.name.trim().is_empty() || !self.tags.is_empty()
    }

    pub fn is_empty(&self) -> bool {
        !self.has_content() && self.author.trim().is_empty() && self.author_id.trim().is_empty()
    }
}

pub const STEAMID64_BASE: u64 = 76561197960265728;

/// Local editor profile. Purely declarative: it identifies who is editing
/// saves and signs labels authored from this editor. No accounts or network
/// verification are involved.
#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq, Eq)]
pub struct UserProfile {
    #[serde(default)]
    pub id: String,
    #[serde(default)]
    pub name: String,
    /// SteamID64, 32-bit account ID or custom Steam vanity name (optional).
    #[serde(default)]
    pub steam_id: String,
    /// GitHub username (optional).
    #[serde(default)]
    pub github: String,
}

impl UserProfile {
    pub fn normalized(&self) -> Self {
        let id: String = self.id.trim().chars().take(48).collect();
        let name: String = self.name.trim().chars().take(60).collect();
        let mut steam = self.steam_id.trim().to_string();
        for prefix in [
            "https://steamcommunity.com/profiles/",
            "http://steamcommunity.com/profiles/",
            "steamcommunity.com/profiles/",
        ] {
            if let Some(rest) = steam.strip_prefix(prefix) {
                steam = rest.to_string();
                break;
            }
        }
        for prefix in [
            "https://steamcommunity.com/id/",
            "http://steamcommunity.com/id/",
            "steamcommunity.com/id/",
        ] {
            if let Some(rest) = steam.strip_prefix(prefix) {
                steam = rest.to_string();
                break;
            }
        }
        steam = steam.split(['/', '?', '#']).next().unwrap_or("").trim().to_string();
        if steam.chars().all(|c| c.is_ascii_digit()) && !steam.is_empty() {
            if let Ok(account) = steam.parse::<u64>() {
                if account < STEAMID64_BASE {
                    steam = (account + STEAMID64_BASE).to_string();
                }
            }
        }
        let steam: String = steam.chars().take(64).collect();
        let mut github = self.github.trim().to_string();
        for prefix in ["https://github.com/", "http://github.com/", "github.com/"] {
            if let Some(rest) = github.strip_prefix(prefix) {
                github = rest.to_string();
                break;
            }
        }
        github = github.trim_start_matches('@').split(['/', '?', '#']).next().unwrap_or("").trim().to_string();
        let github: String = github.chars().take(39).collect();
        Self { id, name, steam_id: steam, github }
    }

    /// Portable identity string embedded with labels (`steam:<id>` or
    /// `github:<user>`), preferring Steam when present.
    pub fn author_id(&self) -> String {
        let p = self.normalized();
        if !p.steam_id.is_empty() {
            format!("steam:{}", p.steam_id)
        } else if !p.github.is_empty() {
            format!("github:{}", p.github)
        } else {
            String::new()
        }
    }

    pub fn steam_url(&self) -> Option<String> {
        let p = self.normalized();
        if p.steam_id.is_empty() {
            return None;
        }
        if p.steam_id.chars().all(|c| c.is_ascii_digit()) {
            Some(format!("https://steamcommunity.com/profiles/{}", p.steam_id))
        } else {
            Some(format!("https://steamcommunity.com/id/{}", p.steam_id))
        }
    }

    pub fn github_url(&self) -> Option<String> {
        let p = self.normalized();
        if p.github.is_empty() {
            None
        } else {
            Some(format!("https://github.com/{}", p.github))
        }
    }
}

/// Local profile store (shared by the three editors via
/// `%LOCALAPPDATA%\\DLFamilyEditors\\profiles.json`).
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct ProfilesFile {
    #[serde(default)]
    pub active: String,
    #[serde(default)]
    pub profiles: Vec<UserProfile>,
}

impl ProfilesFile {
    pub fn active_profile(&self) -> Option<&UserProfile> {
        self.profiles
            .iter()
            .find(|p| p.id == self.active)
            .or_else(|| self.profiles.first())
    }

    pub fn ensure_valid(&mut self) -> bool {
        let valid = self.profiles.iter().any(|p| p.id == self.active);
        if !valid {
            if let Some(first) = self.profiles.first() {
                self.active = first.id.clone();
                return true;
            }
            if !self.active.is_empty() {
                self.active.clear();
                return true;
            }
        }
        false
    }
}

pub fn load_profiles(path: &Path) -> ProfilesFile {
    let mut data = fs::read_to_string(path)
        .ok()
        .and_then(|s| serde_json::from_str::<ProfilesFile>(&s).ok())
        .unwrap_or_default();
    data.ensure_valid();
    data
}

pub fn save_profiles(path: &Path, data: &ProfilesFile) -> Result<(), String> {
    let json = serde_json::to_string_pretty(data).map_err(|e| e.to_string())?;
    write_file_atomic(path, json.as_bytes())
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct SaveView {
    pub game: GameId,
    pub path: String,
    pub file_name: String,
    pub game_version: String,
    pub supported_version: String,
    pub version_status: String, // supported | read_only_newer | unknown
    pub read_only: bool,
    pub status_note: String,
    pub warnings: Vec<String>,
    pub globals: Vec<GlobalField>,
    pub items: Vec<ItemView>,
    pub skills: Vec<SkillView>,
    #[serde(default)]
    pub cosmetics: Vec<CosmeticView>,
    pub can_add_item: bool,
    #[serde(default)]
    pub label: SaveLabel,
    #[serde(default)]
    pub label_embedded: bool,
    #[serde(default)]
    pub steam_id: Option<String>,
    #[serde(default)]
    pub steam_name: Option<String>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct FieldEdit {
    pub uid: String,
    pub key: String,
    pub value: String,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct SkillEdit {
    pub uid: String,
    pub points: u32,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct GlobalEdit {
    pub key: String,
    pub value: String,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ExportRequest {
    pub item_uids: Vec<String>,
    pub fields: Vec<String>,
    pub language: String, // ru | en
    pub format: String,   // lines | comma
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct PresetItem {
    pub name: String,
    pub display_name: String,
    pub category: String,
    pub fields: BTreeMap<String, String>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Preset {
    pub schema: u32,
    pub game: String,
    pub created_at: String,
    pub title: String,
    pub items: Vec<PresetItem>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct BackupEntry {
    pub file_name: String,
    pub path: String,
    pub source_name: String,
    pub size: u64,
    pub created_at: String,
    pub note: String,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Settings {
    pub auto_backup: bool,
    pub backup_before_install: bool,
    pub max_backups: usize,
    pub backup_dir: Option<String>,
    pub game_path: Option<String>,
    pub use_cover: bool,
    pub cover_path: Option<String>,
    pub export_language: String,
    pub export_format: String,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            auto_backup: true,
            backup_before_install: true,
            max_backups: 20,
            backup_dir: None,
            game_path: None,
            use_cover: true,
            cover_path: None,
            export_language: "ru".into(),
            export_format: "lines".into(),
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct BootstrapInfo {
    pub game: GameId,
    pub profile: GameProfile,
    pub supported_version: String,
    pub detected_game_version: String,
    pub detected_save_version: Option<String>,
    pub save_version_status: String,
    pub covers_available: bool,
    pub settings: Settings,
    pub data_dir: String,
    pub backups_dir: String,
}

// ---------------------------------------------------------------------------
// Item naming helpers
// ---------------------------------------------------------------------------

pub fn prettify_identifier(raw: &str) -> String {
    let mut s = raw.to_string();
    for prefix in [
        "Melee_", "Firearm_", "Armor_", "Outfit_", "OutfitPart_", "Craftplan_", "CraftPlan_",
        "CraftPart_", "CraftComponent_", "Collectable_", "Consumable_", "Ammo_", "Mod_",
        "Accessory_", "EasterEgg_", "Evolving_", "Weapon_", "Item_", "Perk_", "Tool_",
    ] {
        if let Some(rest) = s.strip_prefix(prefix) {
            s = rest.to_string();
            break;
        }
    }
    let mut out = String::new();
    let mut upper_next = true;
    for ch in s.chars() {
        if ch == '_' || ch == '-' {
            out.push(' ');
            upper_next = true;
        } else if upper_next {
            out.extend(ch.to_uppercase());
            upper_next = false;
        } else {
            out.push(ch);
        }
    }
    out.trim().to_string()
}

/// Classify an item by its internal identifier/ID-list tab name.
/// Returns (category_key, category_ru, category_en, type_ru, type_en).
pub fn classify_item(raw_name: &str, tab: Option<&str>) -> (String, String, String, String, String) {
    let n = raw_name.to_lowercase();
    let tab_l = tab.unwrap_or("").to_lowercase();

    // Ranged weapons (DL1 `Firearm_*`, DL2 `Weapon_Firearm_*`, `wpn_*crossbow*`,
    // `dlc_ft_firearm_*`, etc.).
    let ranged_name = n.contains("firearm")
        || n.starts_with("pistol_")
        || n.starts_with("rifle_")
        || n.starts_with("shotgun_")
        || n.contains("_pistol_")
        || n.contains("_rifle_")
        || n.contains("_shotgun_")
        || n.contains("revolver")
        || n.contains("crossbow")
        || n.contains("flamethrower")
        || n.contains("grenadelauncher")
        || n.contains("_smg_")
        || n.ends_with("_bow")
        || n.starts_with("bow_");

    let weapon_name = n.starts_with("weapon_")
        || n.starts_with("wpn_")
        || n.contains("_wpn_")
        || n.starts_with("melee_")
        || n.contains("_melee_")
        || n.starts_with("easteregg_")
        || n.starts_with("harpoon_");
    let weapon_tab = tab_l == "melee" || tab_l == "firearm" || tab_l == "weapons";

    let is_firearm = ranged_name || tab_l == "firearm" || (tab_l == "weapons" && ranged_name);
    let is_melee = (weapon_name || weapon_tab) && !is_firearm;

    let is_armor = n.starts_with("armor_")
        || n.starts_with("outfit_")
        || n.starts_with("outfitset_")
        || n.starts_with("outfitpart_")
        || n.starts_with("accessory_")
        || n.starts_with("helmet_")
        || n.starts_with("gloves_")
        || n.starts_with("shoes_")
        || n.starts_with("shin_")
        || n.starts_with("bracers_")
        || tab_l == "outfitpart"
        || tab_l == "equipment"
        || tab_l == "экипировка";

    let consumable_name = n.starts_with("consumable_")
        || n.starts_with("medkit")
        || n.starts_with("lockpick")
        || n.starts_with("throwable_")
        || n.starts_with("syringe")
        || n.starts_with("antizin")
        || n.starts_with("honey")
        || n.starts_with("powerup")
        || n.starts_with("potion_")
        || n.starts_with("cookies_")
        || n.starts_with("drinks_")
        || n.starts_with("driedmeats_")
        || n.starts_with("driedfoods_")
        || n.starts_with("energybars_")
        || n.starts_with("mine_")
        || n.starts_with("remote_")
        || n.starts_with("gl_")
        || n.starts_with("beast_");
    let consumable_tab = tab_l == "medkit"
        || tab_l == "lockpick"
        || tab_l == "powerup"
        || tab_l == "syringeantizin"
        || tab_l == "consumables"
        || tab_l == "consumable";
    let is_consumable = consumable_name || consumable_tab;

    let is_ammo = n.starts_with("ammo_") || n.starts_with("bullet_") || tab_l == "ammo" || tab_l == "ammunition";

    let is_craft = n.starts_with("craftpart_")
        || n.starts_with("craftcomponent_")
        || n.starts_with("craftplan_")
        || tab_l == "craftpart"
        || tab_l == "craftcomponent"
        || tab_l == "craftplan";

    if is_firearm {
        ("weapon".into(), "Оружие".into(), "Weapon".into(), "Огнестрельное".into(), "Firearm".into())
    } else if is_melee {
        ("weapon".into(), "Оружие".into(), "Weapon".into(), "Ближний бой".into(), "Melee weapon".into())
    } else if is_armor {
        let (tr, en) = if tab_l == "outfitpart" || n.starts_with("outfitpart_") {
            ("Часть брони", "Armor part")
        } else if tab_l == "accessory" || tab_l == "accessories" || n.starts_with("accessory_") {
            ("Аксессуар", "Accessory")
        } else if n.starts_with("outfitset_") {
            ("Костюм", "Outfit")
        } else {
            ("Броня", "Armor")
        };
        ("armor".into(), "Броня".into(), "Armor".into(), tr.into(), en.into())
    } else if is_consumable {
        ("consumable".into(), "Расходник".into(), "Consumable".into(), "Расходник".into(), "Consumable".into())
    } else if is_ammo {
        ("ammo".into(), "Патроны".into(), "Ammo".into(), "Патроны".into(), "Ammo".into())
    } else if is_craft {
        ("craft".into(), "Материал/чертёж".into(), "Craft item".into(), "Материал или чертёж".into(), "Craft part or blueprint".into())
    } else {
        ("other".into(), "Другое".into(), "Other".into(), "Предмет".into(), "Item".into())
    }
}

/// Try to parse a version string out of a save's "EVersion::..." marker.
pub fn extract_ev_version(haystack: &[u8]) -> Option<String> {
    let pos = haystack.windows(10).position(|w| w == b"EVersion::")?;
    let rest = &haystack[pos + 10..];
    let end = rest.iter().position(|b| *b == 0 || *b < 0x20 || *b > 0x7e).unwrap_or(rest.len());
    let s = String::from_utf8_lossy(&rest[..end.min(80)]).to_string();
    Some(s)
}

// ---------------------------------------------------------------------------
// Item List export
// ---------------------------------------------------------------------------

pub const LIST_FIELD_ORDER: &[&str] = &[
    "name", "type", "rarity", "damage", "durability", "armor", "quantity", "level", "repairs", "sockets", "seed", "id",
];

pub fn field_label(key: &str, lang: &str) -> &'static str {
    match (key, lang) {
        ("name", "ru") => "Название",
        ("name", _) => "Name",
        ("type", "ru") => "Тип",
        ("type", _) => "Type",
        ("rarity", "ru") => "Редкость",
        ("rarity", _) => "Rarity",
        ("damage", "ru") => "Урон",
        ("damage", _) => "Damage",
        ("durability", "ru") => "Прочность",
        ("durability", _) => "Durability",
        ("armor", "ru") => "Броня",
        ("armor", _) => "Armor",
        ("quantity", "ru") => "Количество",
        ("quantity", _) => "Quantity",
        ("level", "ru") => "Уровень",
        ("level", _) => "Level",
        ("repairs", "ru") => "Ремонты",
        ("repairs", _) => "Repairs",
        ("sockets", "ru") => "Сокеты",
        ("sockets", _) => "Sockets",
        ("seed", "ru") => "Сид",
        ("seed", _) => "Seed",
        ("id", _) => "ID",
        _ => "",
    }
}

pub fn field_available(key: &str, ru: &BTreeMap<String, String>, en: &BTreeMap<String, String>) -> bool {
    ru.contains_key(key) || en.contains_key(key)
}

/// Render the Item List text. `items` are already selected and ordered by the caller.
pub fn render_item_list(items: &[&ItemView], req: &ExportRequest) -> String {
    let lang = if req.language == "en" { "en" } else { "ru" };
    let comma = req.format == "comma";
    let mut wanted: Vec<&str> = Vec::new();
    for key in LIST_FIELD_ORDER {
        if req.fields.iter().any(|f| f == key) {
            wanted.push(key);
        }
    }
    if wanted.is_empty() {
        for key in LIST_FIELD_ORDER {
            let k = *key;
            if k == "name" || items.iter().any(|it| field_available(k, &it.list_fields_ru, &it.list_fields_en)) {
                wanted.push(k);
            }
        }
    }
    let mut blocks: Vec<String> = Vec::new();
    for it in items {
        let mut parts: Vec<String> = Vec::new();
        for key in &wanted {
            let val = if lang == "ru" {
                it.list_fields_ru.get(*key).or_else(|| it.list_fields_en.get(*key))
            } else {
                it.list_fields_en.get(*key).or_else(|| it.list_fields_ru.get(*key))
            };
            if let Some(v) = val {
                if v.trim().is_empty() {
                    continue;
                }
                parts.push(format!("{}: {}", field_label(key, lang), v));
            }
        }
        if parts.is_empty() {
            continue;
        }
        if comma {
            blocks.push(parts.join(", "));
        } else {
            blocks.push(parts.join("\n"));
        }
    }
    blocks.join("\n\n")
}

// ---------------------------------------------------------------------------
// Presets
// ---------------------------------------------------------------------------

pub fn make_preset(game: GameId, title: &str, items: Vec<PresetItem>) -> Preset {
    Preset {
        schema: 1,
        game: game.key().to_string(),
        created_at: Local::now().to_rfc3339(),
        title: title.to_string(),
        items,
    }
}

pub fn validate_preset(preset: &Preset, game: GameId) -> Result<(), String> {
    if preset.schema != 1 {
        return Err(format!("Неподдерживаемая версия пресета: {}", preset.schema));
    }
    if preset.game != game.key() {
        return Err(format!(
            "Пресет создан для другой игры ({}), а редактор — для {}",
            preset.game,
            game.key()
        ));
    }
    if preset.items.is_empty() {
        return Err("Пресет не содержит предметов".into());
    }
    Ok(())
}

// ---------------------------------------------------------------------------
// Backups and settings
// ---------------------------------------------------------------------------

pub fn backups_dir(base: &Path, settings: &Settings) -> PathBuf {
    match &settings.backup_dir {
        Some(d) if !d.trim().is_empty() => PathBuf::from(d),
        _ => base.join("backups"),
    }
}

pub fn create_backup(source: &Path, backups_dir: &Path, note: &str) -> Result<BackupEntry, String> {
    let bytes = fs::read(source).map_err(|e| format!("Не удалось прочитать сейв для бэкапа: {e}"))?;
    fs::create_dir_all(backups_dir).map_err(|e| format!("Не удалось создать папку бэкапов: {e}"))?;
    let stem = source.file_stem().and_then(|s| s.to_str()).unwrap_or("save");
    let ts = Local::now().format("%Y%m%d-%H%M%S").to_string();
    let ext = source.extension().and_then(|s| s.to_str()).unwrap_or("sav");
    let mut file_name = format!("{ts}_{stem}.{ext}.bak");
    let mut n = 1;
    while backups_dir.join(&file_name).exists() {
        file_name = format!("{ts}-{n}_{stem}.{ext}.bak");
        n += 1;
    }
    let dest = backups_dir.join(&file_name);
    fs::write(&dest, &bytes).map_err(|e| format!("Не удалось записать бэкап: {e}"))?;
    if !note.is_empty() {
        let meta = backups_dir.join(format!("{file_name}.note.txt"));
        let _ = fs::write(meta, note);
    }
    Ok(BackupEntry {
        file_name,
        path: dest.to_string_lossy().to_string(),
        source_name: source.file_name().and_then(|s| s.to_str()).unwrap_or("save").to_string(),
        size: bytes.len() as u64,
        created_at: Local::now().to_rfc2822(),
        note: note.to_string(),
    })
}

pub fn list_backups(backups_dir: &Path) -> Vec<BackupEntry> {
    let mut out = Vec::new();
    let Ok(rd) = fs::read_dir(backups_dir) else { return out };
    for ent in rd.flatten() {
        let p = ent.path();
        if !p.is_file() {
            continue;
        }
        if p.extension().and_then(|e| e.to_str()) != Some("bak") {
            continue;
        }
        let file_name = p.file_name().and_then(|s| s.to_str()).unwrap_or("").to_string();
        let source_name = file_name
            .split_once('_')
            .map(|(_, r)| r.trim_end_matches(".bak").to_string())
            .unwrap_or_else(|| file_name.clone());
        let meta = p.with_file_name(format!("{file_name}.note.txt"));
        let note = fs::read_to_string(meta).unwrap_or_default();
        let meta_data = fs::metadata(&p).ok();
        let created_at = meta_data
            .as_ref()
            .and_then(|m| m.modified().ok())
            .map(|t| chrono::DateTime::<Local>::from(t).to_rfc2822())
            .unwrap_or_default();
        out.push(BackupEntry {
            file_name,
            path: p.to_string_lossy().to_string(),
            source_name,
            size: meta_data.map(|m| m.len()).unwrap_or(0),
            created_at,
            note,
        });
    }
    out.sort_by(|a, b| b.file_name.cmp(&a.file_name));
    out
}

/// Remove oldest automatic/manual backups above `keep` (newest are kept).
pub fn prune_backups(backups_dir: &Path, keep: usize) -> usize {
    let keep = keep.max(1);
    let list = list_backups(backups_dir);
    let mut removed = 0;
    for b in list.into_iter().skip(keep) {
        let p = PathBuf::from(&b.path);
        if fs::remove_file(&p).is_ok() {
            let _ = fs::remove_file(p.with_file_name(format!("{}.note.txt", b.file_name)));
            removed += 1;
        }
    }
    removed
}

/// Stable key for local labels: canonical path with normalized separators and
/// lowercase on Windows-like paths.
pub fn label_key(path: &Path) -> String {
    let resolved = fs::canonicalize(path).unwrap_or_else(|_| path.to_path_buf());
    let s = resolved.to_string_lossy().replace('/', "\\");
    let s = s.strip_prefix("\\\\?\\").unwrap_or(&s);
    s.to_lowercase()
}

pub fn load_labels(path: &Path) -> BTreeMap<String, SaveLabel> {
    fs::read_to_string(path)
        .ok()
        .and_then(|s| serde_json::from_str::<BTreeMap<String, SaveLabel>>(&s).ok())
        .unwrap_or_default()
}

pub fn save_labels(path: &Path, labels: &BTreeMap<String, SaveLabel>) -> Result<(), String> {
    let json = serde_json::to_string_pretty(labels).map_err(|e| e.to_string())?;
    write_file_atomic(path, json.as_bytes())
}

pub fn load_settings(path: &Path) -> Settings {
    fs::read_to_string(path)
        .ok()
        .and_then(|s| serde_json::from_str::<Settings>(&s).ok())
        .unwrap_or_default()
}

pub fn save_settings(path: &Path, settings: &Settings) -> Result<(), String> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }
    let json = serde_json::to_string_pretty(settings).map_err(|e| e.to_string())?;
    fs::write(path, json).map_err(|e| e.to_string())
}

/// Atomic file write: write to a sibling temp file first, then replace.
pub fn write_file_atomic(path: &Path, bytes: &[u8]) -> Result<(), String> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|e| format!("Не удалось создать папку: {e}"))?;
    }
    let tmp = path.with_extension(format!(
        "{}tmp{}",
        path.extension().and_then(|e| e.to_str()).map(|e| format!("{e}.")).unwrap_or_default(),
        std::process::id()
    ));
    fs::write(&tmp, bytes).map_err(|e| format!("Не удалось записать временный файл: {e}"))?;
    if path.exists() {
        fs::remove_file(path).map_err(|e| format!("Не удалось заменить файл: {e}"))?;
    }
    fs::rename(&tmp, path).map_err(|e| format!("Не удалось переименовать файл: {e}"))?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn item(name: &str, ru: &[(&str, &str)], en: &[(&str, &str)]) -> ItemView {
        ItemView {
            uid: "g:0".into(),
            group: "g".into(),
            group_label: "Инвентарь".into(),
            index: 0,
            name: name.into(),
            display_name: name.into(),
            category: "weapon".into(),
            category_ru: "Оружие".into(),
            category_en: "Weapon".into(),
            type_ru: "Ближний бой".into(),
            type_en: "Melee weapon".into(),
            icon: None,
            stats: vec![],
            list_fields_ru: ru.iter().map(|(k, v)| (k.to_string(), v.to_string())).collect(),
            list_fields_en: en.iter().map(|(k, v)| (k.to_string(), v.to_string())).collect(),
            editable: vec![],
            can_delete: true,
            can_duplicate: true,
        }
    }

    #[test]
    fn item_list_lines_ru() {
        let a = item("Меч", &[("name", "Меч"), ("type", "Ближний бой"), ("durability", "99 / 100")], &[]);
        let b = item("Топор", &[("name", "Топор"), ("type", "Ближний бой"), ("durability", "50 / 100")], &[]);
        let req = ExportRequest {
            item_uids: vec![],
            fields: vec!["name".into(), "durability".into()],
            language: "ru".into(),
            format: "lines".into(),
        };
        let out = render_item_list(&[&a, &b], &req);
        assert_eq!(out, "Название: Меч\nПрочность: 99 / 100\n\nНазвание: Топор\nПрочность: 50 / 100");
    }

    #[test]
    fn item_list_comma_en() {
        let a = item("Sword", &[], &[("name", "Sword"), ("type", "Melee weapon"), ("durability", "99 / 100")]);
        let b = item("Axe", &[], &[("name", "Axe"), ("type", "Melee weapon"), ("durability", "50 / 100")]);
        let req = ExportRequest {
            item_uids: vec![],
            fields: vec!["name".into(), "type".into(), "durability".into()],
            language: "en".into(),
            format: "comma".into(),
        };
        let out = render_item_list(&[&a, &b], &req);
        assert_eq!(
            out,
            "Name: Sword, Type: Melee weapon, Durability: 99 / 100\n\nName: Axe, Type: Melee weapon, Durability: 50 / 100"
        );
    }

    #[test]
    fn preset_rejects_other_game() {
        let p = make_preset(GameId::Dl1, "x", vec![]);
        assert!(validate_preset(&p, GameId::Dl2).is_err());
        assert!(validate_preset(&p, GameId::Dl1).is_err());
    }

    #[test]
    fn prettify() {
        assert_eq!(prettify_identifier("Melee_Punk_Queen"), "Punk Queen");
        assert_eq!(prettify_identifier("LockpickItem"), "LockpickItem");
    }
}
