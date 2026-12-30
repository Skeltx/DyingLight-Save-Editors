//! Dying Light 1 engine.
//!
//! The DL1 binary property-tree is currently handled by the proven SteffenL
//! CLI (`editor.exe sample/update`), which converts it to/from JSON losslessly.
//! Shipping that helper is an explicit deviation from the approved plan and is
//! documented in the README; the rest of the app talks to this adapter only,
//! so a native Rust parser can replace it without touching the UI.

use crate::dl1_cosmetics::{self, Appearances};
use crate::dl1_loc::Dl1Loc;
use dl_core::*;
use flate2::read::GzDecoder;
use serde_json::{json, Value};
use std::io::Read;
use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;

static SEQ: AtomicU64 = AtomicU64::new(1);

const DL1_GROUPS: &[(&str, &str)] = &[
    ("player.inventory.items1", "Рюкзак · вкладка 1"),
    ("player.inventory.items2", "Рюкзак · вкладка 2"),
    ("player.inventory.items3", "Рюкзак · вкладка 3"),
    ("player.inventory.equipmentSlots", "Экипировка"),
    ("player.inventory.quickSlots", "Быстрый доступ"),
    ("player.storage.items1", "Хранилище · вкладка 1"),
    ("player.storage.items2", "Хранилище · вкладка 2"),
    ("player.storage.items3", "Хранилище · вкладка 3"),
];

pub fn temp_work_dir() -> PathBuf {
    let d = std::env::temp_dir().join("dlfamily").join("dl1");
    let _ = fs::create_dir_all(&d);
    d
}

pub fn find_helper(app_dir: Option<&Path>) -> Option<PathBuf> {
    let mut candidates: Vec<PathBuf> = Vec::new();
    if let Ok(p) = std::env::var("DLFAMILY_EDITOR_EXE") {
        candidates.push(PathBuf::from(p));
    }
    if let Some(d) = app_dir {
        candidates.push(d.join("tools").join("editor.exe"));
        candidates.push(d.join("editor.exe"));
    }
    if let Ok(exe) = std::env::current_exe() {
        if let Some(dir) = exe.parent() {
            candidates.push(dir.join("tools").join("editor.exe"));
            candidates.push(dir.join("editor.exe"));
            // dev builds live under target/debug or target/release
            candidates.push(dir.join("..").join("..").join("crates").join("dl-formats").join("bin").join("editor.exe"));
        }
    }
    let mut bases: Vec<PathBuf> = Vec::new();
    if let Ok(exe) = std::env::current_exe() {
        bases.extend(exe.ancestors().skip(1).take(7).map(|p| p.to_path_buf()));
    }
    if let Ok(cwd) = std::env::current_dir() {
        bases.extend(cwd.ancestors().take(7).map(|p| p.to_path_buf()));
    }
    for base in bases {
        candidates.push(base.join("crates").join("dl-formats").join("bin").join("editor.exe"));
        candidates.push(base.join("tools").join("editor.exe"));
        candidates.push(base.join("editor.exe"));
    }
    candidates.into_iter().find(|p| p.is_file())
}

fn run_helper(helper: &Path, args: &[String]) -> Result<(), String> {
    let out = Command::new(helper)
        .args(args)
        .output()
        .map_err(|e| format!("Не удалось запустить helper DL1: {e}"))?;
    if !out.status.success() {
        return Err(format!(
            "Helper DL1 завершился с ошибкой: {}",
            String::from_utf8_lossy(&out.stderr)
        ));
    }
    Ok(())
}

/// Cheap structural check so that a broken file or a save of another game is
/// rejected instead of being silently treated as an empty DL1 save by the helper
/// (the helper returns an all-zero default document for any non-DL1 input).
fn validate_dl1(bytes: &[u8], json: &Value) -> Result<(), String> {
    let not_dl1 = || "Файл не является сейвом Dying Light 1 (или повреждён).";
    let mut inner = Vec::new();
    GzDecoder::new(bytes)
        .read_to_end(&mut inner)
        .map_err(|_| format!("{} Файл не распаковался как gzip.", not_dl1()))?;
    if inner.len() < 32 || inner[..8] != [0xff, 0xff, 0xff, 0xff, 0, 0, 0, 0] {
        return Err(format!("{} Неизвестный заголовок.", not_dl1()));
    }
    let health = json.pointer("/player/health").and_then(|v| v.as_f64()).unwrap_or(0.0);
    let tod = json.pointer("/daytime/timeOfDay").and_then(|v| v.as_f64()).unwrap_or(0.0);
    if health <= 0.0 || !health.is_finite() {
        return Err(format!("{} Нет данных игрока.", not_dl1()));
    }
    let has_bytes = |v: f64| {
        let raw = (v as f32).to_le_bytes();
        inner.windows(4).any(|w| w == raw)
    };
    if !has_bytes(health) {
        return Err(format!("{} Значения игрока не совпадают с содержимым файла.", not_dl1()));
    }
    let items_present = json
        .pointer("/player/inventory/items1")
        .and_then(|v| v.as_array())
        .map(|a| !a.is_empty())
        .unwrap_or(false);
    if tod > 0.0 && !has_bytes(tod) && !items_present {
        return Err(format!("{} Значения мира не совпадают с содержимым файла.", not_dl1()));
    }
    Ok(())
}

#[derive(Clone)]
pub struct Dl1Save {
    pub json: Value,
    pub source_path: PathBuf,
    pub helper: PathBuf,
    /// Runtime localization + appearance definitions from the local game.
    pub loc: Option<Arc<Dl1Loc>>,
    /// Appearance unlock lists read from the save (`SgAppearances` / vehicles).
    pub appearances: Option<Appearances>,
    /// True once the user changed a cosmetic unlock in this session.
    pub cosmetics_dirty: bool,
}

impl Dl1Save {
    pub fn load(path: &Path, helper: &Path) -> Result<Self, String> {
        let bytes = fs::read(path).map_err(|e| format!("Не удалось открыть сейв: {e}"))?;
        let work = temp_work_dir();
        let id = SEQ.fetch_add(1, Ordering::SeqCst);
        let src_tmp = work.join(format!("in_{}_{}.sav", std::process::id(), id));
        let json_tmp = work.join(format!("in_{}_{}.json", std::process::id(), id));
        fs::write(&src_tmp, &bytes).map_err(|e| e.to_string())?;
        let args = vec![
            "sample".to_string(),
            src_tmp.to_string_lossy().to_string(),
            format!("--patch={}", json_tmp.to_string_lossy()),
        ];
        let res = run_helper(helper, &args);
        let _ = fs::remove_file(&src_tmp);
        if let Err(e) = res {
            let _ = fs::remove_file(&json_tmp);
            return Err(e);
        }
        let content = fs::read_to_string(&json_tmp).map_err(|e| format!("JSON DL1 не создан: {e}"))?;
        let _ = fs::remove_file(&json_tmp);
        let json: Value = serde_json::from_str(&content).map_err(|e| format!("Некорректный JSON DL1: {e}"))?;
        if let Err(e) = validate_dl1(&bytes, &json) {
            return Err(e);
        }
        let appearances = dl1_cosmetics::read_appearances(&bytes).ok();
        Ok(Self {
            json,
            source_path: path.to_path_buf(),
            helper: helper.to_path_buf(),
            loc: None,
            appearances,
            cosmetics_dirty: false,
        })
    }

    pub fn set_loc(&mut self, loc: Option<Arc<Dl1Loc>>) {
        self.loc = loc;
    }

    pub fn view(&self, prof: &GameProfile) -> SaveView {
        let mut items = Vec::new();
        for (group, label) in DL1_GROUPS {
            if let Some(arr) = self.json.pointer(&pointer(group)).and_then(|v| v.as_array()) {
                for (i, it) in arr.iter().enumerate() {
                    if let Some(v) = item_view(it, group, label, i, self.loc.as_deref()) {
                        items.push(v);
                    }
                }
            }
        }
        let globals = vec![
            g_field("health", "Здоровье", self.json.pointer("/player/health"), 500.0, 1e12),
            g_field("fury", "Ярость", self.json.pointer("/player/fury"), 1.0, 1e12),
            g_field("cash", "Наличные (инвентарь)", self.json.pointer("/player/inventory/cash"), 9_999_999.0, 2_147_483_647.0),
            g_field("storage_cash", "Наличные (хранилище)", self.json.pointer("/player/storage/cash"), 9_999_999.0, 2_147_483_647.0),
            g_field("days", "Прошло дней", self.json.pointer("/daytime/daysElapsed"), 9_999.0, 2_147_483_647.0),
            g_field("time", "Время суток (0–1)", self.json.pointer("/daytime/timeOfDay"), 1.0, 1e12),
        ];
        let mut skills = Vec::new();
        if let Some(arr) = self.json.pointer("/player/skills").and_then(|v| v.as_array()) {
            for (i, s) in arr.iter().enumerate() {
                let name = s.get("name").and_then(|v| v.as_str()).unwrap_or("").to_string();
                if name.is_empty() {
                    continue;
                }
                let (group_label, display_name) = dl1_skill_info(&name);
                skills.push(SkillView {
                    uid: format!("skill:{i}"),
                    display_name,
                    name,
                    points: s
                        .get("unknown")
                        .and_then(|u| u.get("unknown001"))
                        .and_then(|v| v.as_u64())
                        .unwrap_or(0) as u32,
                    group_label: group_label.into(),
                    editable: true,
                });
            }
        }
        let mut cosmetics: Vec<CosmeticView> = Vec::new();
        match (&self.loc, &self.appearances) {
            (Some(loc), Some(app)) => {
                for def in &loc.player_apps {
                    cosmetics.push(cosmetic_view("player", def, app.player_has(def.id)));
                }
                for def in &loc.vehicle_apps {
                    cosmetics.push(cosmetic_view("vehicle", def, app.vehicle_has(def.id)));
                }
            }
            _ => {}
        }
        let mut warnings = vec![
            "DL1-сейвы не содержат версию в заголовке; поддержка определяется по формату.".into(),
            "После записи проверьте копию в игре; оригинал не перезаписывается без бэкапа.".into(),
        ];
        if self.loc.is_none() {
            warnings.push(
                "Локализация и список косметики недоступны: не найдена папка игры Dying Light (Data0/DataEn/DataRu.pak). Названия предметов показаны внутренними именами.".into(),
            );
        } else if self.appearances.is_none() {
            warnings.push("Не удалось прочитать список открытой косметики из этого сейва (незнакомый формат секции).".into());
        }
        SaveView {
            game: GameId::Dl1,
            path: self.source_path.to_string_lossy().to_string(),
            file_name: self.source_path.file_name().and_then(|s| s.to_str()).unwrap_or("save").to_string(),
            game_version: "сейв DL1 (версия в файле не указана)".into(),
            supported_version: prof.supported_version.clone(),
            version_status: "supported".into(),
            read_only: false,
            status_note: "DL1: редактирование через проверенный JSON-конвертер (SteffenL).".into(),
            warnings,
            globals,
            items,
            skills,
            cosmetics,
            can_add_item: true,
            label: SaveLabel::default(),
            label_embedded: false,
            steam_id: None,
            steam_name: None,
        }
    }

    pub fn apply_item_edits(&mut self, edits: &[FieldEdit]) -> Result<(), String> {
        for e in edits {
            let (group, idx_s) = e.uid.rsplit_once(':').ok_or_else(|| format!("Некорректный uid: {}", e.uid))?;
            let idx: usize = idx_s.parse().map_err(|_| format!("Некорректный индекс: {}", e.uid))?;
            let arr = self
                .json
                .pointer_mut(&pointer(group))
                .and_then(|v| v.as_array_mut())
                .ok_or_else(|| format!("Группа не найдена: {group}"))?;
            let obj = arr.get_mut(idx).and_then(|v| v.as_object_mut()).ok_or_else(|| format!("Предмет не найден: {}", e.uid))?;
            match e.key.as_str() {
                "quantity" => {
                    let v: i64 = e.value.trim().parse().map_err(|_| "Количество должно быть целым числом".to_string())?;
                    if v < i64::MIN / 2 || v > 2_147_483_647 {
                        return Err("Количество вне допустимого диапазона".into());
                    }
                    obj.insert("quantity".into(), json!(v));
                }
                "condition" => {
                    let v: f64 = e.value.trim().replace(',', ".").parse().map_err(|_| "Прочность должна быть числом".to_string())?;
                    if !v.is_finite() || v < -1e12 || v > 1e12 {
                        return Err("Прочность вне допустимого диапазона".into());
                    }
                    obj.insert("condition".into(), json!(v));
                }
                "id" => {
                    let v: i64 = e.value.trim().parse().map_err(|_| "ID должен быть целым числом".to_string())?;
                    obj.insert("id".into(), json!(v));
                }
                "repairs" => {
                    let v: i64 = e.value.trim().parse().map_err(|_| "Ремонты должны быть целым числом".to_string())?;
                    obj.insert("repairs".into(), json!(v));
                }
                "name" => {
                    let v = e.value.trim();
                    if v.is_empty() || v.len() > 120 {
                        return Err("Некорректное внутреннее имя предмета".into());
                    }
                    obj.insert("name".into(), json!(v));
                }
                other => return Err(format!("Поле {other} нельзя менять у предмета DL1")),
            }
        }
        Ok(())
    }

    pub fn apply_global_edits(&mut self, edits: &[GlobalEdit]) -> Result<(), String> {
        for e in edits {
            let val = parse_num(&e.value)?;
            let (ptr, is_int) = match e.key.as_str() {
                "health" => ("/player/health", false),
                "fury" => ("/player/fury", false),
                "cash" => ("/player/inventory/cash", true),
                "storage_cash" => ("/player/storage/cash", true),
                "days" => ("/daytime/daysElapsed", true),
                "time" => ("/daytime/timeOfDay", false),
                other => return Err(format!("Неизвестное поле: {other}")),
            };
            let slot = self.json.pointer_mut(ptr).ok_or_else(|| format!("Поле не найдено: {ptr}"))?;
            if is_int {
                if val.fract() != 0.0 || val < 0.0 || val > 2_147_483_647.0 {
                    return Err("Ожидается целое неотрицательное число".into());
                }
                *slot = json!(val as i64);
            } else {
                *slot = json!(val);
            }
        }
        Ok(())
    }

    pub fn apply_skill_edits(&mut self, edits: &[SkillEdit]) -> Result<(), String> {
        // Validate everything first so a bad edit doesn't leave partial changes.
        let mut prepared: Vec<(usize, u32, String)> = Vec::new();
        for e in edits {
            let idx_s = e.uid.strip_prefix("skill:").ok_or_else(|| "Некорректный uid навыка".to_string())?;
            let idx: usize = idx_s.parse().map_err(|_| "Некорректный индекс навыка".to_string())?;
            if e.points > u16::MAX as u32 {
                return Err("Уровень навыка должен быть в диапазоне 0…65535".into());
            }
            let name = self
                .json
                .pointer("/player/skills")
                .and_then(|v| v.as_array())
                .and_then(|a| a.get(idx))
                .and_then(|s| s.get("name"))
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .to_string();
            if name.is_empty() {
                return Err("Навык не найден".into());
            }
            prepared.push((idx, e.points, name));
        }
        for (idx, points, name) in prepared {
            {
                let arr = self
                    .json
                    .pointer_mut("/player/skills")
                    .and_then(|v| v.as_array_mut())
                    .ok_or_else(|| "Навыки не найдены".to_string())?;
                let skill = arr.get_mut(idx).and_then(|v| v.as_object_mut()).ok_or_else(|| "Навык не найден".to_string())?;
                let unknown = skill
                    .entry("unknown")
                    .or_insert_with(|| json!({ "unknown001": 0, "unknown002": 0, "unknown003": 0 }));
                let unknown = unknown.as_object_mut().ok_or_else(|| "Неизвестная структура навыка".to_string())?;
                unknown.insert("unknown001".into(), json!(points));
            }
            // Most DL1 skills also have a matching `<name>_skill` buff whose
            // stacks mirror the skill level; keep it in sync.
            let buff_name = format!("{name}_skill");
            if let Some(buffs) = self.json.pointer_mut("/player/buffs").and_then(|v| v.as_array_mut()) {
                for b in buffs.iter_mut() {
                    let matches = b.get("name").and_then(|v| v.as_str()) == Some(buff_name.as_str());
                    if matches {
                        if let Some(obj) = b.as_object_mut() {
                            obj.insert("stacks".into(), json!(points));
                        }
                    }
                }
            }
        }
        Ok(())
    }

    pub fn apply_cosmetic_edits(&mut self, edits: &[CosmeticEdit]) -> Result<(), String> {
        if edits.is_empty() {
            return Ok(());
        }
        // Validate all edits first so a bad uid never leaves partial changes.
        let mut prepared: Vec<(String, i32, bool)> = Vec::new();
        for e in edits {
            let rest = e
                .uid
                .strip_prefix("cos:")
                .ok_or_else(|| "Некорректный uid косметики".to_string())?;
            let (kind, id_s) = rest
                .split_once(':')
                .ok_or_else(|| "Некорректный uid косметики".to_string())?;
            let id: i32 = id_s.parse().map_err(|_| "Некорректный id косметики".to_string())?;
            if kind != "player" && kind != "vehicle" {
                return Err("Неизвестный тип косметики".into());
            }
            if let Some(loc) = &self.loc {
                let known = if kind == "player" {
                    loc.player_apps.iter().any(|d| d.id == id)
                } else {
                    loc.vehicle_apps.iter().any(|d| d.id == id)
                };
                if !known {
                    return Err(format!("Облик {kind}:{id} не найден в определениях игры"));
                }
            }
            prepared.push((kind.to_string(), id, e.unlocked));
        }
        let app = self
            .appearances
            .as_mut()
            .ok_or_else(|| "Не удалось прочитать список косметики из этого сейва — изменения не применены".to_string())?;
        let mut changed = false;
        for (kind, id, unlocked) in prepared {
            let did = if kind == "player" {
                app.set_player(id, unlocked)
            } else {
                app.set_vehicle(id, unlocked)
            };
            changed |= did;
        }
        if changed {
            self.cosmetics_dirty = true;
        }
        Ok(())
    }

    pub fn delete_item(&mut self, uid: &str) -> Result<(), String> {
        let (group, idx_s) = uid.rsplit_once(':').ok_or_else(|| "Некорректный uid".to_string())?;
        let idx: usize = idx_s.parse().map_err(|_| "Некорректный индекс".to_string())?;
        let arr = self
            .json
            .pointer_mut(&pointer(group))
            .and_then(|v| v.as_array_mut())
            .ok_or_else(|| "Группа не найдена".to_string())?;
        if idx >= arr.len() {
            return Err("Предмет не найден".into());
        }
        arr.remove(idx);
        Ok(())
    }

    pub fn duplicate_item(&mut self, uid: &str) -> Result<(), String> {
        let (group, idx_s) = uid.rsplit_once(':').ok_or_else(|| "Некорректный uid".to_string())?;
        let idx: usize = idx_s.parse().map_err(|_| "Некорректный индекс".to_string())?;
        let arr = self
            .json
            .pointer_mut(&pointer(group))
            .and_then(|v| v.as_array_mut())
            .ok_or_else(|| "Группа не найдена".to_string())?;
        let cloned = arr.get(idx).cloned().ok_or_else(|| "Предмет не найден".to_string())?;
        arr.push(cloned);
        Ok(())
    }

    /// Run the CLI to repack the edited JSON into a valid `.sav` and return its bytes.
    pub fn to_save_bytes(&self) -> Result<Vec<u8>, String> {
        let work = temp_work_dir();
        let id = SEQ.fetch_add(1, Ordering::SeqCst);
        let src_tmp = work.join(format!("out_{}_{}.sav", std::process::id(), id));
        let json_tmp = work.join(format!("out_{}_{}.json", std::process::id(), id));
        let out_tmp = work.join(format!("result_{}_{}.sav", std::process::id(), id));
        let src_bytes = fs::read(&self.source_path).map_err(|e| format!("Исходный сейв недоступен: {e}"))?;
        fs::write(&src_tmp, &src_bytes).map_err(|e| e.to_string())?;
        fs::write(&json_tmp, serde_json::to_string(&self.json).map_err(|e| e.to_string())?).map_err(|e| e.to_string())?;
        let args = vec![
            "update".to_string(),
            src_tmp.to_string_lossy().to_string(),
            format!("--patch={}", json_tmp.to_string_lossy()),
            format!("--output={}", out_tmp.to_string_lossy()),
        ];
        let res = run_helper(&self.helper, &args);
        let _ = fs::remove_file(&src_tmp);
        let _ = fs::remove_file(&json_tmp);
        res?;
        let bytes = fs::read(&out_tmp).map_err(|e| format!("Результат не создан: {e}"))?;
        let _ = fs::remove_file(&out_tmp);
        // sanity: gzip magic
        if bytes.len() < 4 || bytes[0] != 0x1f || bytes[1] != 0x8b {
            return Err("Результат не похож на gzip-сейв; запись отменена".into());
        }
        // Cosmetics are not exposed by the JSON helper: patch the two
        // appearance arrays inside section 102 of the helper output.
        if let Some(app) = &self.appearances {
            match dl1_cosmetics::patch_save_bytes(&bytes, app) {
                Ok(patched) => {
                    if patched.len() < 4 || patched[0] != 0x1f || patched[1] != 0x8b {
                        return Err("Патч косметики дал некорректный gzip; запись отменена".into());
                    }
                    return Ok(patched);
                }
                Err(e) => {
                    if self.cosmetics_dirty {
                        return Err(format!(
                            "Не удалось записать изменения косметики: {e}. Файл не изменён."
                        ));
                    }
                    // Nothing changed in cosmetics; keep helper output as-is.
                }
            }
        }
        Ok(bytes)
    }
}

fn cosmetic_view(kind: &str, def: &crate::dl1_loc::AppearanceDef, unlocked: bool) -> CosmeticView {
    CosmeticView {
        uid: format!("cos:{kind}:{}", def.id),
        kind: kind.to_string(),
        id: def.id,
        internal: def.internal.clone(),
        name_ru: def.name_ru.clone(),
        name_en: def.name_en.clone(),
        category: def.category.clone(),
        category_ru: def.category_ru.clone(),
        category_en: def.category_en.clone(),
        unlocked,
    }
}

fn pointer(group: &str) -> String {
    format!("/{}", group.replace('.', "/"))
}

/// Group and Russian display name for a DL1 skill (engine internal names are
/// English identifiers like `LegendSkill_OneHandedDamage`).
fn dl1_skill_info(name: &str) -> (&'static str, String) {
    if let Some(level) = name.strip_prefix("AutoSkill_LegendLevel") {
        return ("Легенда", format!("Порог легенды: {level} ур."));
    }
    if let Some(rest) = name.strip_prefix("LegendSkill_") {
        let label = match rest {
            "UnarmedDamage" => "Урон без оружия",
            "OneHandedDamage" => "Урон одноручным оружием",
            "TwoHandedDamage" => "Урон двуручным оружием",
            "FirearmsDamage" => "Урон огнестрелом",
            "BowDamage" => "Урон из лука",
            "ThrowingDamage" => "Урон метательным оружием",
            "MaxStamina" => "Макс. выносливость",
            "MaxHealth" => "Макс. здоровье",
            "HealthRegeneration" => "Регенерация здоровья",
            "HealingEfficiency" => "Эффективность лечения",
            other => other,
        };
        return ("Легенда", label.to_string());
    }
    if let Some(level) = name.strip_prefix("AutoSkill_ReputationLevel") {
        return ("Выживание", format!("Автонавык: репутация {level}"));
    }
    if name.starts_with("Car") {
        let label = match name {
            "CarParts1" => "Запчасти для багги I",
            "CarParts2" => "Запчасти для багги II",
            "CarParts3" => "Запчасти для багги III",
            "CarParts4" => "Запчасти для багги IV",
            "CarParts5" => "Запчасти для багги V",
            "CarNitro1" => "Нитро I",
            "CarNitro2" => "Нитро II",
            "CarAlarm" => "Сигнализация багги",
            "CarRemoteControl" => "Дистанционное управление",
            "CarCage1" => "Каркас багги I",
            "CarCage2" => "Каркас багги II",
            "CarCage3" => "Каркас багги III",
            "CarMineLauncher" => "Миномёт",
            "CarRammingBar1" => "Тараны I",
            "CarRammingBar2" => "Тараны II",
            "CarUVLights1" => "УФ-фары I",
            "CarUVLights2" => "УФ-фары II",
            "CarFuelTank1" => "Топливный бак I",
            "CarFuelTank2" => "Топливный бак II",
            "CarSuspension" => "Подвеска",
            "CarRepair1" => "Ремонт багги I",
            "CarElectricCage" => "Электрическая клетка",
            "CarFlamethrower" => "Огнемёт",
            other => other,
        };
        return ("Багги", label.to_string());
    }
    let (group, label) = match name {
        // Сила
        "StunAttacks" => ("Сила", "Оглушающие удары"),
        "Stunning" => ("Сила", "Оглушение"),
        "Multithrow" => ("Сила", "Мультиброс"),
        "WeaponThrow" => ("Сила", "Бросок оружия"),
        "Health1" => ("Сила", "Здоровье I"),
        "ThrowableDamage" => ("Сила", "Урон метательного оружия"),
        "Finisher" => ("Сила", "Добивание"),
        "combatprof1" => ("Сила", "Боевое мастерство I"),
        "WeaponProficiency" => ("Сила", "Владение оружием"),
        "ChargeAttack" => ("Сила", "Атака с разбега"),
        "GroundPound" => ("Сила", "Удар по земле"),
        "DeathFromAbove" => ("Сила", "Смерть свыше"),
        "GroundPound2" => ("Сила", "Удар по земле II"),
        "Health2" => ("Сила", "Здоровье II"),
        "Overpowered2b" => ("Сила", "Сокрушающий удар"),
        "SpinAttack" => ("Сила", "Круговая атака"),
        "Stomp" => ("Сила", "Топот"),
        "SpinAttack2" => ("Сила", "Круговая атака II"),
        "KillFrenzy" => ("Сила", "Жажда убийства"),
        "combatprof2" => ("Сила", "Боевое мастерство II"),
        "Health3" => ("Сила", "Здоровье III"),
        "SilentKill" => ("Сила", "Бесшумное убийство"),
        "UltimateFighter" => ("Сила", "Идеальный боец"),
        // Ловкость
        "Dodge" => ("Ловкость", "Уклонение"),
        "NageWaza" => ("Ловкость", "Броски"),
        "NageWaza2" => ("Ловкость", "Броски II"),
        "Slide" => ("Ловкость", "Подкат"),
        "DropKick" => ("Ловкость", "Удар с ноги в прыжке"),
        "JumpOverZombie" => ("Ловкость", "Прыжок через зомби"),
        "HealthRegen1" => ("Ловкость", "Регенерация здоровья I"),
        "LegBreaker" => ("Ловкость", "Перелом ног"),
        "DropKick2" => ("Ловкость", "Удар с ноги в прыжке II"),
        "JumpOverZombie2" => ("Ловкость", "Прыжок через зомби II"),
        "runningprof1" => ("Ловкость", "Бегун I"),
        "FastBreak" => ("Ловкость", "Быстрый рывок"),
        "SafeLanding" => ("Ловкость", "Безопасное приземление"),
        "Lookback" => ("Ловкость", "Взгляд назад"),
        "FastBreak2" => ("Ловкость", "Быстрый рывок II"),
        "SafeLanding2" => ("Ловкость", "Безопасное приземление II"),
        "Tackle" => ("Ловкость", "Толчок"),
        "Tackle2" => ("Ловкость", "Толчок II"),
        "FastBreak3" => ("Ловкость", "Быстрый рывок III"),
        "runningprof2" => ("Ловкость", "Бегун II"),
        "WallRun" => ("Ловкость", "Бег по стенам"),
        "HealthRegen2" => ("Ловкость", "Регенерация здоровья II"),
        "UltimateRunner" => ("Ловкость", "Идеальный бегун"),
        // Выживание
        "Survival101" => ("Выживание", "Выживание 101"),
        "BackpackUpgrade2" => ("Выживание", "Улучшение рюкзака II"),
        "BackpackUpgrade3" => ("Выживание", "Улучшение рюкзака III"),
        "BlueprintsKnives" => ("Выживание", "Чертежи ножей"),
        "BlueprintsGrenades" => ("Выживание", "Чертежи гранат"),
        "BlueprintsFirecrackers" => ("Выживание", "Чертежи петард"),
        "Potions" => ("Выживание", "Зелья"),
        "ShopDiscount1" => ("Выживание", "Скидка у торговцев I"),
        "ShopDiscount2" => ("Выживание", "Скидка у торговцев II"),
        "ShopDiscount3" => ("Выживание", "Скидка у торговцев III"),
        "BoostsExtender" => ("Выживание", "Продление усилителей"),
        "craftingexpertise" => ("Выживание", "Мастерство крафта"),
        "StatusTraps1" => ("Выживание", "Ловушки I"),
        "StatusTraps2" => ("Выживание", "Ловушки II"),
        "RepairLuck" => ("Выживание", "Удача при ремонте"),
        "NimbleHands" => ("Выживание", "Ловкие руки"),
        "StatusCamouflage" => ("Выживание", "Маскировка"),
        "StatusCamouflage2" => ("Выживание", "Маскировка II"),
        "StatusShield" => ("Выживание", "Щит"),
        "StatusShieldCrafting" => ("Выживание", "Крафт щита"),
        "StatusHook" => ("Выживание", "Крюк"),
        "ElementalCrit" => ("Выживание", "Стихийный крит"),
        "CraftingMaster" => ("Выживание", "Мастер крафта"),
        "UltimateSurvivor" => ("Выживание", "Идеальный выживший"),
        _ => ("Прочее", ""),
    };
    let display = if label.is_empty() { prettify_identifier(name) } else { label.to_string() };
    (group, display)
}

fn parse_num(s: &str) -> Result<f64, String> {
    let v: f64 = s.trim().replace(',', ".").parse().map_err(|_| format!("Ожидается число, получено «{s}»"))?;
    if !v.is_finite() {
        return Err("Число должно быть конечным".into());
    }
    Ok(v)
}

fn fmt_json_num(v: Option<&Value>) -> String {
    match v {
        Some(Value::Number(n)) => {
            if let Some(f) = n.as_f64() {
                if f.fract() == 0.0 && f.abs() < 9e15 {
                    format!("{}", f as i64)
                } else {
                    format!("{:.2}", f).trim_end_matches('0').trim_end_matches('.').to_string()
                }
            } else {
                n.to_string()
            }
        }
        Some(Value::String(s)) => s.clone(),
        _ => "—".into(),
    }
}

fn g_field(key: &str, label: &str, val: Option<&Value>, soft: f64, hard: f64) -> GlobalField {
    GlobalField {
        key: key.into(),
        label: label.into(),
        kind: "number".into(),
        value: fmt_json_num(val),
        soft_max: Some(soft),
        hard_max: Some(hard),
    }
}

fn item_view(it: &Value, group: &str, label: &str, index: usize, loc: Option<&Dl1Loc>) -> Option<ItemView> {
    let obj = it.as_object()?;
    let name = obj.get("name").and_then(|v| v.as_str()).unwrap_or("").to_string();
    if name.is_empty() {
        return None;
    }
    let (category, category_ru, category_en, type_ru, type_en) = classify_item(&name, None);
    let fallback = prettify_identifier(&name);
    let display_ru = loc
        .and_then(|l| l.item_name(&name, "ru"))
        .filter(|s| !s.trim().is_empty())
        .unwrap_or_else(|| fallback.clone());
    let display_en = loc
        .and_then(|l| l.item_name(&name, "en"))
        .filter(|s| !s.trim().is_empty())
        .unwrap_or_else(|| fallback.clone());
    let display = display_ru.clone();
    let id = obj.get("id").and_then(|v| v.as_i64()).unwrap_or(0);
    let quantity = obj.get("quantity").and_then(|v| v.as_i64());
    let condition = obj.get("condition").and_then(|v| v.as_f64());
    let repairs = obj.get("repairs").and_then(|v| v.as_i64());
    let color = obj
        .get("attributes")
        .and_then(|a| a.get("color"))
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .to_string();
    let sockets: Vec<String> = obj
        .get("upgradeSockets")
        .and_then(|v| v.as_array())
        .map(|a| a.iter().filter_map(|x| x.as_str().map(|s| s.to_string())).collect())
        .unwrap_or_default();

    let rarity_ru = match color.as_str() {
        "common" => "Обычный",
        "uncommon" => "Необычный",
        "rare" => "Редкий",
        "epic" => "Эпический",
        "legendary" => "Легендарный",
        "platinum" => "Платиновый",
        "gold" => "Золотой",
        "" => "",
        other => other,
    };
    let rarity_en = match color.as_str() {
        "common" => "Common",
        "uncommon" => "Uncommon",
        "rare" => "Rare",
        "epic" => "Epic",
        "legendary" => "Legendary",
        "platinum" => "Platinum",
        "gold" => "Gold",
        "" => "",
        other => other,
    };

    let mut ru = BTreeMap::new();
    let mut en = BTreeMap::new();
    ru.insert("name".to_string(), display_ru);
    en.insert("name".to_string(), display_en);
    ru.insert("type".to_string(), type_ru.clone());
    en.insert("type".to_string(), type_en.clone());
    if !color.is_empty() {
        ru.insert("rarity".to_string(), rarity_ru.to_string());
        en.insert("rarity".to_string(), rarity_en.to_string());
    }
    if let Some(c) = condition {
        let s = format!("{c:.2}").trim_end_matches('0').trim_end_matches('.').to_string();
        ru.insert("durability".to_string(), s.clone());
        en.insert("durability".to_string(), s);
    }
    if let Some(q) = quantity {
        ru.insert("quantity".to_string(), q.to_string());
        en.insert("quantity".to_string(), q.to_string());
    }
    if let Some(r) = repairs {
        ru.insert("repairs".to_string(), r.to_string());
        en.insert("repairs".to_string(), r.to_string());
    }
    if !sockets.is_empty() {
        let s = sockets.iter().map(|x| prettify_identifier(x)).collect::<Vec<_>>().join(", ");
        ru.insert("sockets".to_string(), s.clone());
        en.insert("sockets".to_string(), s);
    }
    ru.insert("id".to_string(), id.to_string());
    en.insert("id".to_string(), id.to_string());

    let mut stats = vec![];
    if let Some(q) = quantity {
        stats.push(("Количество".to_string(), q.to_string()));
    }
    if let Some(c) = condition {
        stats.push(("Прочность (condition)".to_string(), format!("{c:.1}")));
    }
    if let Some(r) = repairs {
        stats.push(("Ремонты".to_string(), r.to_string()));
    }
    if !color.is_empty() {
        let rarity_show = if rarity_ru.is_empty() { color.clone() } else { rarity_ru.to_string() };
        stats.push(("Редкость".to_string(), rarity_show));
    }
    if !sockets.is_empty() {
        stats.push(("Сокеты".to_string(), sockets.iter().map(|s| prettify_identifier(s)).collect::<Vec<_>>().join(", ")));
    }

    let editable = vec![
        ItemField { key: "quantity".into(), label: "Количество".into(), kind: "int".into(), value: quantity.map(|v| v.to_string()).unwrap_or_default(), soft_max: Some(9999.0), hard_max: Some(2_147_483_647.0), hint: Some("В обычном режиме игра ждёт небольшое число; режим «за рамками» разрешает вплоть до int32.".into()) },
        ItemField { key: "condition".into(), label: "Прочность (condition)".into(), kind: "float".into(), value: condition.map(|v| format!("{v}")).unwrap_or_default(), soft_max: Some(100.0), hard_max: Some(1e12), hint: None },
        ItemField { key: "repairs".into(), label: "Ремонты".into(), kind: "int".into(), value: repairs.map(|v| v.to_string()).unwrap_or_default(), soft_max: Some(99.0), hard_max: Some(2_147_483_647.0), hint: None },
        ItemField { key: "id".into(), label: "Числовой ID".into(), kind: "int".into(), value: id.to_string(), soft_max: None, hard_max: Some(2_147_483_647.0), hint: None },
        ItemField { key: "name".into(), label: "Внутреннее имя (ID предмета)".into(), kind: "text".into(), value: name.clone(), soft_max: None, hard_max: None, hint: Some("Меняйте только на существующее внутреннее имя предмета DL1, иначе игра может его не понять.".into()) },
    ];

    Some(ItemView {
        uid: format!("{group}:{index}"),
        group: group.into(),
        group_label: label.into(),
        index,
        name,
        display_name: display,
        category,
        category_ru,
        category_en,
        type_ru,
        type_en,
        icon: None,
        stats,
        list_fields_ru: ru,
        list_fields_en: en,
        editable,
        can_delete: true,
        can_duplicate: true,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample() -> Dl1Save {
        Dl1Save {
            json: json!({
                "daytime": { "daysElapsed": 1, "timeOfDay": 0.5 },
                "player": {
                    "health": 100.0,
                    "fury": 1.0,
                    "skills": [
                        { "name": "Dodge", "unknown": { "unknown001": 1, "unknown002": 0, "unknown003": 0 } },
                        { "name": "LegendSkill_OneHandedDamage", "unknown": { "unknown001": 100, "unknown002": 0, "unknown003": 0 } },
                        { "name": "AutoSkill_LegendLevel25", "unknown": { "unknown001": 1, "unknown002": 0, "unknown003": 0 } },
                        { "name": "CarNitro1", "unknown": { "unknown001": 1, "unknown002": 1, "unknown003": 0 } }
                    ],
                    "buffs": [
                        { "name": "Dodge_skill", "stacks": 1 },
                        { "name": "LegendSkill_OneHandedDamage_skill", "stacks": 100 }
                    ]
                }
            }),
            source_path: PathBuf::from("sample.sav"),
            helper: PathBuf::from("editor.exe"),
            loc: None,
            appearances: None,
            cosmetics_dirty: false,
        }
    }

    #[test]
    fn skill_view_localizes_groups_and_reads_level() {
        let save = sample();
        let view = save.view(&profile(GameId::Dl1));
        assert_eq!(view.skills.len(), 4);
        let dodge = view.skills.iter().find(|s| s.name == "Dodge").unwrap();
        assert_eq!(dodge.points, 1);
        assert_eq!(dodge.display_name, "Уклонение");
        assert_eq!(dodge.group_label, "Ловкость");
        assert!(dodge.editable);
        let legend = view.skills.iter().find(|s| s.name == "LegendSkill_OneHandedDamage").unwrap();
        assert_eq!(legend.points, 100);
        assert_eq!(legend.display_name, "Урон одноручным оружием");
        assert_eq!(legend.group_label, "Легенда");
        let threshold = view.skills.iter().find(|s| s.name == "AutoSkill_LegendLevel25").unwrap();
        assert_eq!(threshold.display_name, "Порог легенды: 25 ур.");
        let car = view.skills.iter().find(|s| s.name == "CarNitro1").unwrap();
        assert_eq!(car.group_label, "Багги");
        assert_eq!(car.display_name, "Нитро I");
    }

    #[test]
    fn apply_skill_edits_updates_level_and_buff() {
        let mut save = sample();
        save.apply_skill_edits(&[SkillEdit { uid: "skill:1".into(), points: 77 }]).unwrap();
        assert_eq!(save.json.pointer("/player/skills/1/unknown/unknown001").and_then(|v| v.as_u64()), Some(77));
        let buff = save.json.pointer("/player/buffs/1").unwrap();
        assert_eq!(buff.get("name").and_then(|v| v.as_str()), Some("LegendSkill_OneHandedDamage_skill"));
        assert_eq!(buff.get("stacks").and_then(|v| v.as_u64()), Some(77));
        assert!(save.apply_skill_edits(&[SkillEdit { uid: "skill:1".into(), points: 70000 }]).is_err());
        assert!(save.apply_skill_edits(&[SkillEdit { uid: "skill:99".into(), points: 1 }]).is_err());
        assert!(save.apply_skill_edits(&[SkillEdit { uid: "bad:1".into(), points: 1 }]).is_err());
        // Failed edits must not change anything.
        assert_eq!(save.json.pointer("/player/skills/1/unknown/unknown001").and_then(|v| v.as_u64()), Some(77));
    }
}
