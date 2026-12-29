//! Dying Light 1 engine.
//!
//! The DL1 binary property-tree is currently handled by the proven SteffenL
//! CLI (`editor.exe sample/update`), which converts it to/from JSON losslessly.
//! Shipping that helper is an explicit deviation from the approved plan and is
//! documented in the README; the rest of the app talks to this adapter only,
//! so a native Rust parser can replace it without touching the UI.

use dl_core::*;
use flate2::read::GzDecoder;
use serde_json::{json, Value};
use std::io::Read;
use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicU64, Ordering};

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
        Ok(Self { json, source_path: path.to_path_buf(), helper: helper.to_path_buf() })
    }

    pub fn view(&self, prof: &GameProfile) -> SaveView {
        let mut items = Vec::new();
        for (group, label) in DL1_GROUPS {
            if let Some(arr) = self.json.pointer(&pointer(group)).and_then(|v| v.as_array()) {
                for (i, it) in arr.iter().enumerate() {
                    if let Some(v) = item_view(it, group, label, i) {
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
                skills.push(SkillView {
                    uid: format!("skill:{i}"),
                    display_name: prettify_identifier(&name),
                    name,
                    points: s.get("unknown").and_then(|v| v.as_u64()).unwrap_or(0) as u32,
                    group_label: "Навыки".into(),
                    editable: false,
                });
            }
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
            warnings: vec![
                "DL1-сейвы не содержат версию в заголовке; поддержка определяется по формату.".into(),
                "После записи проверьте копию в игре; оригинал не перезаписывается без бэкапа.".into(),
            ],
            globals,
            items,
            skills,
            can_add_item: true,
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
        Ok(bytes)
    }
}

fn pointer(group: &str) -> String {
    format!("/{}", group.replace('.', "/"))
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

fn item_view(it: &Value, group: &str, label: &str, index: usize) -> Option<ItemView> {
    let obj = it.as_object()?;
    let name = obj.get("name").and_then(|v| v.as_str()).unwrap_or("").to_string();
    if name.is_empty() {
        return None;
    }
    let (category, category_ru, category_en, type_ru, type_en) = classify_item(&name, None);
    let display = prettify_identifier(&name);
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
    ru.insert("name".to_string(), display.clone());
    en.insert("name".to_string(), display.clone());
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
