//! Runtime localization and appearance definitions read from the user's local
//! Dying Light installation (Data0/DataEn/DataRu paks). Nothing from the game
//! is bundled with the editor; if the paks are unavailable every lookup falls
//! back to a prettified internal identifier.

use dl_core::{classify_item, prettify_identifier};
use flate2::read::DeflateDecoder;
use regex::Regex;
use std::collections::{BTreeMap, HashMap, HashSet};
use std::fs;
use std::io::Read;
use std::path::{Path, PathBuf};

#[derive(Clone, Debug, Default)]
pub struct AppearanceDef {
    pub id: i32,
    /// Last identifier from `Appearance(...)` (used as fallback display name).
    pub internal: String,
    pub name_ru: String,
    pub name_en: String,
    /// Raw script category (`0`, `1`, ... or `AppearanceCategory_Preset`).
    pub category: String,
    pub category_ru: String,
    pub category_en: String,
    pub image: String,
    pub hint: String,
    pub file: String,
    /// Game order (as encountered while reading scripts).
    pub order: usize,
}

/// A named internal identifier with Russian and English display names.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct NamedDef {
    pub internal: String,
    pub name_ru: String,
    pub name_en: String,
}

/// A DL1 item prototype from `validitemids.scr`.
#[derive(Clone, Debug, Default)]
pub struct ProtoDef {
    pub id: i32,
    pub internal: String,
    pub name_ru: String,
    pub name_en: String,
    pub category: String,
}

#[derive(Clone, Debug, Default)]
pub struct Dl1Loc {
    texts_ru: HashMap<String, String>,
    texts_en: HashMap<String, String>,
    lower_ru: HashMap<String, String>,
    lower_en: HashMap<String, String>,
    pub player_apps: Vec<AppearanceDef>,
    pub vehicle_apps: Vec<AppearanceDef>,
    /// Blueprint/craft-plan definitions (`Craftplan_*`) with localized names.
    pub craftplans: Vec<NamedDef>,
    /// Weapon upgrade definitions (`Craft_Upgrade_*`) with localized names.
    pub upgrades: Vec<NamedDef>,
    /// All item prototypes from `validitemids.scr`, deduplicated by internal name.
    pub item_catalog: Vec<ProtoDef>,
    /// Ammunition prototypes (Bullet_*/Ammo_*) for weapon `ammoId`.
    pub ammo: Vec<ProtoDef>,
}

impl Dl1Loc {
    pub fn load(game_dir: &Path) -> Option<Self> {
        let dw = find_dw_dir(game_dir)?;
        let data0 = PakZip::open(&dw.join("Data0.pak")).ok()?;
        let en = PakZip::open(&dw.join("DataEn.pak")).ok();
        let ru = PakZip::open(&dw.join("DataRu.pak")).ok();
        let mut texts_en = HashMap::new();
        let mut texts_ru = HashMap::new();
        if let Some(z) = &en {
            load_texts(z, &mut texts_en);
        }
        if let Some(z) = &ru {
            load_texts(z, &mut texts_ru);
        }
        if texts_en.is_empty() {
            texts_en = texts_ru.clone();
        }
        if texts_ru.is_empty() {
            texts_ru = texts_en.clone();
        }
        let lower_en = lower_map(&texts_en);
        let lower_ru = lower_map(&texts_ru);
        let mut loc = Self {
            texts_ru,
            texts_en,
            lower_ru,
            lower_en,
            player_apps: Vec::new(),
            vehicle_apps: Vec::new(),
            craftplans: Vec::new(),
            upgrades: Vec::new(),
            item_catalog: Vec::new(),
            ammo: Vec::new(),
        };
        load_item_lists(&data0, &mut loc);
        load_appearances(&data0, &mut loc);
        Some(loc)
    }

    pub fn ru_text(&self, key: &str) -> Option<&str> {
        self.texts_ru.get(key).map(|s| s.as_str())
    }

    pub fn en_text(&self, key: &str) -> Option<&str> {
        self.texts_en.get(key).map(|s| s.as_str())
    }

    /// Resolve a localized text key (case-insensitive), following `&Alias&`.
    pub fn find_text(&self, key: &str, lang: &str) -> Option<String> {
        let (map, lower) = if lang == "en" {
            (&self.texts_en, &self.lower_en)
        } else {
            (&self.texts_ru, &self.lower_ru)
        };
        let found = map.get(key).or_else(|| lower.get(&key.to_lowercase()))?;
        Some(resolve_alias(found, map, &lower, 0))
    }

    pub fn item_name(&self, internal: &str, lang: &str) -> Option<String> {
        if internal.is_empty() {
            return None;
        }
        let key = format!("{internal}_N");
        self.find_text(&key, lang)
    }

    pub fn item_desc(&self, internal: &str, lang: &str) -> Option<String> {
        if internal.is_empty() {
            return None;
        }
        let key = format!("{internal}_D");
        self.find_text(&key, lang)
    }
}

fn find_dw_dir(game_dir: &Path) -> Option<PathBuf> {
    for cand in [game_dir.join("DW"), game_dir.to_path_buf(), game_dir.join("Dying Light").join("DW")] {
        if cand.join("Data0.pak").is_file() {
            return Some(cand);
        }
    }
    None
}

fn lower_map(map: &HashMap<String, String>) -> HashMap<String, String> {
    let mut out = HashMap::with_capacity(map.len());
    for (k, v) in map {
        out.entry(k.to_lowercase()).or_insert_with(|| v.clone());
    }
    out
}

fn resolve_alias(
    value: &str,
    map: &HashMap<String, String>,
    lower: &HashMap<String, String>,
    depth: usize,
) -> String {
    if depth >= 8 {
        return value.to_string();
    }
    let v = value.trim();
    if v.len() > 2 && v.starts_with('&') && v.ends_with('&') {
        let key = &v[1..v.len() - 1];
        if let Some(next) = map.get(key).or_else(|| lower.get(&key.to_lowercase())) {
            if next.trim() != v {
                return resolve_alias(next, map, lower, depth + 1);
            }
        }
    }
    value.to_string()
}

fn load_texts(z: &PakZip, out: &mut HashMap<String, String>) {
    for name in z.names() {
        let lower = name.to_lowercase();
        if !lower.ends_with("_texts_all.bin") {
            continue;
        }
        let Some(data) = z.read_entry(&name) else { continue };
        parse_text_bin(&data, out);
    }
}

fn parse_text_bin(data: &[u8], out: &mut HashMap<String, String>) {
    if data.len() < 8 {
        return;
    }
    let read_u32 = |off: usize| -> Option<u32> {
        data.get(off..off + 4).map(|b| u32::from_le_bytes([b[0], b[1], b[2], b[3]]))
    };
    let version = read_u32(0).unwrap_or(0);
    let count = read_u32(4).unwrap_or(0) as usize;
    if version != 1 || count > 2_000_000 {
        return;
    }
    let mut off = 8usize;
    for _ in 0..count {
        if off + 2 > data.len() {
            break;
        }
        let klen = u16::from_le_bytes([data[off], data[off + 1]]) as usize;
        off += 2;
        if off + klen + 2 > data.len() {
            break;
        }
        let key: String = data[off..off + klen].iter().map(|&b| b as char).collect();
        off += klen;
        let vlen = u16::from_le_bytes([data[off], data[off + 1]]) as usize;
        off += 2;
        let bytes = vlen.saturating_mul(2);
        if off + bytes > data.len() {
            break;
        }
        let mut units = Vec::with_capacity(vlen);
        let mut i = off;
        while i + 1 < off + bytes {
            units.push(u16::from_le_bytes([data[i], data[i + 1]]));
            i += 2;
        }
        off += bytes;
        let value = String::from_utf16_lossy(&units);
        out.insert(key, value);
    }
}

fn parse_args(raw: &str) -> Vec<String> {
    raw.split(',')
        .map(|a| a.trim().trim_matches('"').trim().to_string())
        .filter(|a| !a.is_empty())
        .collect()
}

fn sort_named(list: &mut Vec<NamedDef>) {
    list.sort_by(|a, b| {
        a.name_ru
            .to_lowercase()
            .cmp(&b.name_ru.to_lowercase())
            .then_with(|| a.internal.cmp(&b.internal))
    });
}

fn sort_protos(list: &mut Vec<ProtoDef>) {
    list.sort_by(|a, b| {
        a.name_ru
            .to_lowercase()
            .cmp(&b.name_ru.to_lowercase())
            .then_with(|| a.id.cmp(&b.id))
            .then_with(|| a.internal.cmp(&b.internal))
    });
}

fn load_item_lists(z: &PakZip, loc: &mut Dl1Loc) {
    // Blueprints and weapon upgrades come from localization keys:
    // Craftplan_<Name>_N and Craft_Upgrade_<Name>_N.
    let mut keys: HashSet<String> = HashSet::new();
    keys.extend(loc.texts_ru.keys().cloned());
    keys.extend(loc.texts_en.keys().cloned());
    let mut craft: BTreeMap<String, NamedDef> = BTreeMap::new();
    let mut upgrades: BTreeMap<String, NamedDef> = BTreeMap::new();
    for key in keys {
        if !key.ends_with("_N") || key.len() <= 4 {
            continue;
        }
        let low = key.to_lowercase();
        let is_craft = low.starts_with("craftplan_");
        let is_upgrade = low.starts_with("craft_upgrade_");
        if !is_craft && !is_upgrade {
            continue;
        }
        let internal = key[..key.len() - 2].to_string();
        let target = if is_craft { &mut craft } else { &mut upgrades };
        target.entry(internal.clone()).or_insert_with(|| {
            let fallback = prettify_identifier(&internal);
            let name_ru = loc.find_text(&key, "ru").unwrap_or_else(|| fallback.clone());
            let name_en = loc.find_text(&key, "en").unwrap_or_else(|| fallback.clone());
            NamedDef { internal, name_ru, name_en }
        });
    }
    loc.craftplans = craft.into_values().collect();
    sort_named(&mut loc.craftplans);
    loc.upgrades = upgrades.into_values().collect();
    sort_named(&mut loc.upgrades);

    // Item prototypes with prototype IDs come from validitemids.scr in Data0.pak.
    // The game lists a few variants per name (pristine/damaged); keep the first
    // ID, which is the pristine item (matching unmodified saves).
    let Some(entry) = z
        .names()
        .into_iter()
        .find(|n| n.to_lowercase().ends_with("validitemids.scr"))
    else {
        return;
    };
    let Some(bytes) = z.read_entry(&entry) else { return };
    let text = String::from_utf8_lossy(&bytes);
    let Ok(re) = Regex::new(r#"Item\s*\(\s*(\d+)\s*,\s*"([^"]+)"\s*\)"#) else {
        return;
    };
    let mut seen: HashSet<String> = HashSet::new();
    let mut items: Vec<ProtoDef> = Vec::new();
    for cap in re.captures_iter(&text) {
        let Ok(id) = cap[1].parse::<i32>() else { continue };
        let internal = cap[2].to_string();
        if internal.is_empty() || !seen.insert(internal.clone()) {
            continue;
        }
        let fallback = prettify_identifier(&internal);
        let name_ru = loc.item_name(&internal, "ru").unwrap_or_else(|| fallback.clone());
        let name_en = loc.item_name(&internal, "en").unwrap_or_else(|| fallback.clone());
        let category = classify_item(&internal, None).0;
        items.push(ProtoDef { id, internal, name_ru, name_en, category });
    }
    sort_protos(&mut items);
    // `ammoId` in saves points at Bullet_* prototypes (Bullet_Pistol, Bullet_Rifle,
    // Bullet_Shotgun, arrow/bolt/toy-gun variants).
    loc.ammo = items
        .iter()
        .filter(|p| p.internal.to_lowercase().contains("bullet"))
        .cloned()
        .collect();
    loc.item_catalog = items;
}

/// Skip whitespace and comments between `Appearance(...)` and its `{`.
fn find_block_start(text: &str, mut i: usize) -> Option<usize> {
    let bytes = text.as_bytes();
    while i < bytes.len() {
        let c = bytes[i];
        if c.is_ascii_whitespace() {
            i += 1;
        } else if c == b'/' && i + 1 < bytes.len() && bytes[i + 1] == b'/' {
            i += 2;
            while i < bytes.len() && bytes[i] != b'\n' {
                i += 1;
            }
        } else if c == b'/' && i + 1 < bytes.len() && bytes[i + 1] == b'*' {
            i += 2;
            while i + 1 < bytes.len() && !(bytes[i] == b'*' && bytes[i + 1] == b'/') {
                i += 1;
            }
            i = (i + 2).min(bytes.len());
        } else if c == b'{' {
            return Some(i);
        } else {
            return None;
        }
    }
    None
}

/// Return the body inside the braces starting at `open` and the index after it.
fn brace_body(text: &str, open: usize) -> Option<(String, usize)> {
    let bytes = text.as_bytes();
    let mut depth = 0usize;
    let mut i = open;
    let mut in_str = false;
    let mut in_line_comment = false;
    let mut in_block_comment = false;
    while i < bytes.len() {
        let c = bytes[i];
        if in_line_comment {
            if c == b'\n' {
                in_line_comment = false;
            }
            i += 1;
            continue;
        }
        if in_block_comment {
            if c == b'*' && i + 1 < bytes.len() && bytes[i + 1] == b'/' {
                in_block_comment = false;
                i += 2;
            } else {
                i += 1;
            }
            continue;
        }
        if in_str {
            if c == b'\\' {
                i += 2;
                continue;
            }
            if c == b'"' {
                in_str = false;
            }
            i += 1;
            continue;
        }
        if c == b'/' && i + 1 < bytes.len() && bytes[i + 1] == b'/' {
            in_line_comment = true;
            i += 2;
            continue;
        }
        if c == b'/' && i + 1 < bytes.len() && bytes[i + 1] == b'*' {
            in_block_comment = true;
            i += 2;
            continue;
        }
        if c == b'"' {
            in_str = true;
            i += 1;
            continue;
        }
        if c == b'{' {
            depth += 1;
        } else if c == b'}' {
            depth = depth.saturating_sub(1);
            if depth == 0 {
                let body = text.get(open + 1..i).unwrap_or("").to_string();
                return Some((body, i + 1));
            }
        }
        i += 1;
    }
    None
}

fn parse_category(raw: &str) -> (String, String) {
    let trimmed = raw.trim();
    let (ru, en) = match trimmed {
        "AppearanceCategory_Preset" => ("Окраски", "Paint jobs"),
        "AppearanceCategory_Decoration" => ("Декор", "Decorations"),
        "0" => ("Основные", "Core"),
        "1" => ("Бонусные", "Bonus"),
        "2" => ("DLC и события", "DLC & Events"),
        "3" => ("Выживание", "Survivor"),
        "4" => ("Репутация", "Reputation"),
        "5" => ("Коллекции", "Collectables"),
        "6" | "7" | "8" => ("Маски", "Masks"),
        other => {
            if other.is_empty() {
                return ("Прочее".into(), "Other".into());
            }
            return (prettify_identifier(other), prettify_identifier(other));
        }
    };
    (ru.to_string(), en.to_string())
}

fn load_appearances(z: &PakZip, loc: &mut Dl1Loc) {
    let re_call = Regex::new(r"Appearance\s*\(([^)]*)\)").unwrap();
    let re_id = Regex::new(r"\bID\s*\(\s*(\d+)\s*\)").unwrap();
    let re_hint = Regex::new(r#"\bHint\s*\(\s*"([^"]*)""#).unwrap();
    let re_image = Regex::new(r#"\bImage\s*\(\s*"([^"]*)""#).unwrap();
    let re_cat = Regex::new(r"\bCategory\s*\(\s*([^)]*)\)").unwrap();

    let mut names: Vec<String> = z
        .names()
        .into_iter()
        .filter(|n| {
            let low = n.to_lowercase();
            low.ends_with(".scr")
                && (low.contains("playerappearances") || low.contains("vehicleappearances"))
                && !low.contains("appearanceperks")
        })
        .collect();
    names.sort();

    let mut player_order = 0usize;
    let mut vehicle_order = 0usize;
    for name in names {
        let low = name.to_lowercase();
        let is_player = low.contains("playerappearances");
        let Some(bytes) = z.read_entry(&name) else { continue };
        let text = String::from_utf8_lossy(&bytes);
        for m in re_call.find_iter(&text) {
            let caps = re_call.captures(&text[m.start()..m.end()]);
            let Some(caps) = caps else { continue };
            let args = parse_args(&caps[1]);
            let Some(open) = find_block_start(&text, m.end()) else { continue };
            let Some((body, _end)) = brace_body(&text, open) else { continue };
            let Some(id_cap) = re_id.captures(&body) else { continue };
            let Ok(id) = id_cap[1].parse::<i32>() else { continue };
            let hint = re_hint.captures(&body).map(|c| c[1].to_string()).unwrap_or_default();
            let image = re_image.captures(&body).map(|c| c[1].to_string()).unwrap_or_default();
            let category = re_cat.captures(&body).map(|c| c[1].trim().to_string()).unwrap_or_default();
            let internal = args.last().cloned().unwrap_or_default();

            let mut candidates: Vec<String> = Vec::new();
            if is_player {
                if let Some(last) = args.last() {
                    candidates.push(format!("Outfit_{last}"));
                }
                if args.len() > 1 {
                    candidates.push(format!("Outfit_{}", args[1]));
                }
                if hint.starts_with("Outfit_") {
                    candidates.push(hint.clone());
                }
            } else {
                if let Some(first) = args.first() {
                    candidates.push(format!("CarApp_{first}"));
                }
                if hint.starts_with("CarApp_") {
                    candidates.push(hint.clone());
                }
            }
            let mut name_ru = None;
            let mut name_en = None;
            for cand in &candidates {
                if name_ru.is_none() {
                    name_ru = loc.find_text(cand, "ru");
                }
                if name_en.is_none() {
                    name_en = loc.find_text(cand, "en");
                }
                if name_ru.is_some() && name_en.is_some() {
                    break;
                }
            }
            let fallback = {
                let base = args.get(1).filter(|s| !s.is_empty()).unwrap_or(&internal);
                prettify_identifier(base)
            };
            let (category_ru, category_en) = parse_category(&category);
            let def = AppearanceDef {
                id,
                internal,
                name_ru: name_ru.unwrap_or_else(|| fallback.clone()),
                name_en: name_en.unwrap_or(fallback),
                category,
                category_ru,
                category_en,
                image,
                hint,
                file: name.clone(),
                order: if is_player { player_order } else { vehicle_order },
            };
            if is_player {
                player_order += 1;
                if let Some(existing) = loc.player_apps.iter_mut().find(|x| x.id == id) {
                    // Prefer DLC definitions when the base script defines a placeholder.
                    if existing.file == "data/scripts/playerappearances.scr" && def.file != existing.file {
                        *existing = def;
                    }
                } else {
                    loc.player_apps.push(def);
                }
            } else {
                vehicle_order += 1;
                if let Some(existing) = loc.vehicle_apps.iter_mut().find(|x| x.id == id) {
                    if existing.file == "data/scripts/vehicleappearances.scr" && def.file != existing.file {
                        *existing = def;
                    }
                } else {
                    loc.vehicle_apps.push(def);
                }
            }
        }
    }
    sort_apps(&mut loc.player_apps);
    sort_apps(&mut loc.vehicle_apps);
}

fn sort_apps(apps: &mut Vec<AppearanceDef>) {
    apps.sort_by(|a, b| a.category.cmp(&b.category).then(a.id.cmp(&b.id)));
}

// ---------------------------------------------------------------------------
// Minimal ZIP reader (all DL1 paks are stored/deflated entries, no encryption)
// ---------------------------------------------------------------------------

#[derive(Clone, Debug)]
struct ZipEntry {
    method: u16,
    comp_size: usize,
    local_off: usize,
}

#[derive(Clone, Debug)]
struct PakZip {
    data: Vec<u8>,
    entries: HashMap<String, ZipEntry>,
    ordered: Vec<(String, ZipEntry)>,
}

impl PakZip {
    fn open(path: &Path) -> Result<Self, String> {
        let data = fs::read(path).map_err(|e| e.to_string())?;
        if data.len() < 22 {
            return Err("pak is too small".into());
        }
        let min = data.len().saturating_sub(65557);
        let mut eocd = None;
        let mut i = data.len() - 22;
        loop {
            if &data[i..i + 4] == b"PK\x05\x06" {
                eocd = Some(i);
                break;
            }
            if i == min {
                break;
            }
            i -= 1;
        }
        let eocd = eocd.ok_or_else(|| "ZIP EOCD not found".to_string())?;
        let rd16 = |off: usize| u16::from_le_bytes([data[off], data[off + 1]]) as usize;
        let rd32 = |off: usize| {
            u32::from_le_bytes([data[off], data[off + 1], data[off + 2], data[off + 3]]) as usize
        };
        let count = rd16(eocd + 10);
        let cd_off = rd32(eocd + 16);
        let mut off = cd_off;
        let mut entries = HashMap::new();
        let mut ordered = Vec::with_capacity(count);
        for _ in 0..count {
            if off + 46 > data.len() || &data[off..off + 4] != b"PK\x01\x02" {
                break;
            }
            let method = rd16(off + 10) as u16;
            let comp_size = rd32(off + 20);
            let name_len = rd16(off + 28);
            let extra_len = rd16(off + 30);
            let comment_len = rd16(off + 32);
            let local_off = rd32(off + 42);
            let name_bytes = data.get(off + 46..off + 46 + name_len).unwrap_or(&[]);
            let raw_name: String = name_bytes.iter().map(|&b| b as char).collect();
            let key = raw_name.to_lowercase();
            let ent = ZipEntry { method, comp_size, local_off };
            entries.insert(key, ent.clone());
            ordered.push((raw_name, ent));
            off += 46 + name_len + extra_len + comment_len;
        }
        Ok(Self { data, entries, ordered })
    }

    fn names(&self) -> Vec<String> {
        self.ordered.iter().map(|(n, _)| n.clone()).collect()
    }

    fn read_entry(&self, name: &str) -> Option<Vec<u8>> {
        let ent = self.entries.get(&name.to_lowercase())?;
        let off = ent.local_off;
        if off + 30 > self.data.len() || &self.data[off..off + 4] != b"PK\x03\x04" {
            return None;
        }
        let name_len = u16::from_le_bytes([self.data[off + 26], self.data[off + 27]]) as usize;
        let extra_len = u16::from_le_bytes([self.data[off + 28], self.data[off + 29]]) as usize;
        let start = off + 30 + name_len + extra_len;
        let end = start.checked_add(ent.comp_size)?;
        let raw = self.data.get(start..end)?;
        match ent.method {
            0 => Some(raw.to_vec()),
            8 => {
                let mut out = Vec::new();
                DeflateDecoder::new(raw).read_to_end(&mut out).ok()?;
                Some(out)
            }
            _ => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn loads_local_game_definitions_if_available() {
        let Ok(dir) = std::env::var("DL1_GAME_DIR") else {
            eprintln!("skip: DL1_GAME_DIR is not set");
            return;
        };
        let loc = Dl1Loc::load(Path::new(&dir)).expect("load localization from game paks");
        eprintln!(
            "loaded: ru_texts={} en_texts={} player_apps={} vehicle_apps={}",
            loc.texts_ru.len(),
            loc.texts_en.len(),
            loc.player_apps.len(),
            loc.vehicle_apps.len()
        );
        eprintln!(
            "loaded item lists: craftplans={} upgrades={} catalog={} ammo={}",
            loc.craftplans.len(),
            loc.upgrades.len(),
            loc.item_catalog.len(),
            loc.ammo.len()
        );
        assert!(loc.player_apps.len() >= 150, "player apps: {}", loc.player_apps.len());
        assert!(loc.vehicle_apps.len() >= 95, "vehicle apps: {}", loc.vehicle_apps.len());
        assert!(loc.craftplans.len() >= 200, "craftplans: {}", loc.craftplans.len());
        assert!(loc.upgrades.len() >= 20, "upgrades: {}", loc.upgrades.len());
        assert!(loc.item_catalog.len() >= 2000, "item catalog: {}", loc.item_catalog.len());
        assert!(loc.ammo.iter().any(|p| p.internal == "Bullet_Shotgun"), "ammo list missing Bullet_Shotgun");
        assert!(loc.upgrades.iter().any(|u| u.internal == "Craft_Upgrade_DamL2DurL2BalL2" && !u.name_ru.is_empty()));
        assert!(loc.item_name("Melee_Expcalibur", "en").is_some());
        assert!(loc.item_name("Melee_Expcalibur", "ru").is_some());
        // IDs are unique and sorted.
        let mut ids: Vec<i32> = loc.player_apps.iter().map(|a| a.id).collect();
        let before = ids.len();
        ids.sort_unstable();
        ids.dedup();
        assert_eq!(before, ids.len(), "duplicate player appearance ids");
    }

    #[test]
    fn parses_text_bin_and_alias() {
        let mut data = Vec::new();
        data.extend_from_slice(&1u32.to_le_bytes());
        data.extend_from_slice(&2u32.to_le_bytes());
        for (k, v) in [("A", "&B&"), ("B", "Hello")] {
            data.extend_from_slice(&(k.len() as u16).to_le_bytes());
            data.extend_from_slice(k.as_bytes());
            let units: Vec<u16> = v.encode_utf16().collect();
            data.extend_from_slice(&(units.len() as u16).to_le_bytes());
            for u in units {
                data.extend_from_slice(&u.to_le_bytes());
            }
        }
        let mut map = HashMap::new();
        parse_text_bin(&data, &mut map);
        assert_eq!(map.get("A").unwrap(), "&B&");
        let lower = lower_map(&map);
        assert_eq!(resolve_alias("&A&", &map, &lower, 0), "Hello");
    }
}
