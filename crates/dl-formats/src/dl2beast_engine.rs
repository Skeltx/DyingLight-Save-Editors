//! Adapter around the MIT-licensed DL2 save parser for DL2 and The Beast.
//! Editing is in-place (fixed-size slots); adding brand-new items is not
//! supported by that parser, so `can_add_item` is false for these games.

use crate::dl2beast::file_analyser::{
    edit_inventory_item_chunk, edit_skill, export_save_for_pc, load_save_file, load_save_file_pc,
    InventoryItemEdit,
};
use crate::dl2beast::logger::ConsoleLogger;
use crate::dl2beast::struct_data::{IdData, InventoryItem, SaveFile};
use crate::dl_ids;
use dl_core::*;
use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

pub struct Dl2Save {
    pub save: SaveFile,
    pub game: GameId,
    pub source_path: PathBuf,
    pub ids: Vec<IdData>,
}

fn logger() -> ConsoleLogger {
    ConsoleLogger { log_histroy: vec![] }
}

fn normalized_version(v: &str) -> &str {
    v.trim().trim_start_matches("EVersion::")
}

fn tab_label(tab: &str) -> String {
    match tab {
        "Melee" | "Weapons" => "Оружие",
        "Firearm" => "Огнестрельное",
        "OutfitPart" | "Equipment" | "Экипировка" => "Экипировка",
        "Accessory" | "Accessories" => "Аксессуары",
        "Consumable" | "Consumables" => "Расходники",
        "Ammo" | "Ammunition" => "Боеприпасы",
        "CraftPart" | "CraftComponent" | "Craftplan" | "CraftPlans" => "Материалы и чертежи",
        "Collectable" | "Collectables" => "Коллекции",
        "Tokens/Tickets" | "Tokens" | "Tickets" => "Жетоны и пропуска",
        "Outfits/Craftresources" => "Ресурсы и растения",
        "Items" | "Other" => "Прочее",
        "Valuables" | "Valuable" => "Ценности",
        "Throwable" | "Throwables" => "Метательное",
        "Mods" | "Mod" => "Моды",
        other => other,
    }
    .to_string()
}

impl Dl2Save {
    pub fn load(path: &Path, game: GameId) -> Result<Self, String> {
        let bytes = fs::read(path).map_err(|e| format!("Не удалось открыть сейв: {e}"))?;
        let ids = dl_ids();
        let mut log = logger();
        let save = load_save_file_pc(&path.to_string_lossy(), bytes, ids.clone(), &mut log, false, true)
            .map_err(|e| format!("Не удалось разобрать сейв: {e}"))?;
        // The DL2 and Beast parsers share the same structure, so a save of the
        // sibling game would otherwise open fine in the wrong editor. The
        // version marker ("Patch…" for DL2, "DLTB_Patch…" for The Beast) tells
        // them apart; an unknown marker is still allowed and opens read-only.
        let ver = normalized_version(&save.game_version);
        if ver != "Unknown" && !ver.is_empty() {
            let looks_beast = ver.to_ascii_uppercase().starts_with("DLTB");
            match game {
                GameId::Dl2 if looks_beast => {
                    return Err("Это сейв Dying Light: The Beast. Откройте его в редакторе Dying Light: The Beast.".into());
                }
                GameId::Beast if !looks_beast => {
                    return Err("Это сейв Dying Light 2. Откройте его в редакторе Dying Light 2.".into());
                }
                _ => {}
            }
        }
        Ok(Self { save, game, source_path: path.to_path_buf(), ids })
    }

    fn reload_from_content(&mut self, content: Vec<u8>) -> Result<(), String> {
        let mut log = logger();
        let save = load_save_file(
            &self.source_path.to_string_lossy(),
            content,
            self.ids.clone(),
            &mut log,
            false,
            true,
        )
        .map_err(|e| format!("Сейв не прошёл повторную проверку: {e}"))?;
        self.save = save;
        Ok(())
    }

    pub fn view(&self, prof: &GameProfile, installed_version: &str) -> SaveView {
        let current = normalized_version(&self.save.game_version).to_string();
        let supported = prof.supported_version.clone();
        let matches = current.eq_ignore_ascii_case(&supported);
        let mut warnings = vec![
            "Редактор DL2/Beast работает с фиксированными слотами предметов: менять статы и ID (в пределах длины) можно; добавлять новые предметы нельзя. Удаление поддерживается не для каждого слота: перед удалением сейв перепроверяется, и если соседние предметы изменились бы, операция отменяется без записи файла.".into(),
            "Steam Cloud может перезаписать изменённый сейв — проверяйте копию офлайн и держите бэкап.".into(),
        ];
        if !installed_version.is_empty() && installed_version != supported {
            warnings.push(format!(
                "Установленная игра: {installed_version}; поддерживаемая редактором: {supported}. Запись будет недоступна, если версия сейва не совпадает."
            ));
        }
        let mut items = Vec::new();
        for (ri, row) in self.save.items.iter().enumerate() {
            for (ii, item) in row.inventory_items.iter().enumerate() {
                if let Some(v) = self.item_view(row, ri, ii, item) {
                    items.push(v);
                }
            }
        }
        let mut skills = Vec::new();
        for (i, s) in self.save.skills.base_skills.iter().enumerate() {
            skills.push(SkillView {
                uid: format!("skill:base:{i}"),
                display_name: prettify_identifier(&s.name),
                name: s.name.clone(),
                points: s.points_value as u32,
                group_label: "Базовые навыки".into(),
                editable: true,
            });
        }
        for (i, s) in self.save.skills.legend_skills.iter().enumerate() {
            skills.push(SkillView {
                uid: format!("skill:legend:{i}"),
                display_name: prettify_identifier(&s.name),
                name: s.name.clone(),
                points: s.points_value as u32,
                group_label: "Легендарные навыки".into(),
                editable: true,
            });
        }
        SaveView {
            game: self.game,
            path: self.source_path.to_string_lossy().to_string(),
            file_name: self.source_path.file_name().and_then(|s| s.to_str()).unwrap_or("save").to_string(),
            game_version: current.clone(),
            supported_version: supported,
            version_status: if matches { "supported".into() } else { "read_only_newer".into() },
            read_only: !matches,
            status_note: if matches {
                format!("Сейв разобран: {} предмет(ов), {} навык(ов), {} разблокировок.", items.len(), skills.len(), self.save.unlockable_items.len())
            } else {
                format!("Версия сейва {current} не совпадает с поддерживаемой — только чтение и экспорт Item List.")
            },
            warnings,
            globals: vec![],
            items,
            skills,
            cosmetics: Vec::new(),
            can_add_item: false,
            label: SaveLabel::default(),
            label_embedded: false,
            steam_id: None,
            steam_name: None,
        }
    }

    fn item_view(&self, row: &crate::dl2beast::struct_data::InventoryItemRow, ri: usize, ii: usize, item: &InventoryItem) -> Option<ItemView> {
        if item.name.is_empty() {
            return None;
        }
        let tab = row.name.as_str();
        let (category, category_ru, category_en, type_ru, type_en) = classify_item(&item.name, Some(tab));
        let display = prettify_identifier(&item.name);
        let ch = &item.chunk_data;
        let dur_f = ch.durability_value.parse::<f32>().unwrap_or(0.0);
        let dur_s = format!("{:.1}", dur_f);
        let mods: Vec<String> = item.mod_data.iter().map(|m| prettify_identifier(&m.name)).collect();

        let mut ru = BTreeMap::new();
        let mut en = BTreeMap::new();
        ru.insert("name".into(), display.clone());
        en.insert("name".into(), display.clone());
        ru.insert("type".into(), type_ru.clone());
        en.insert("type".into(), type_en.clone());
        ru.insert("durability".into(), dur_s.clone());
        en.insert("durability".into(), dur_s.clone());
        ru.insert("quantity".into(), ch.amount_value.to_string());
        en.insert("quantity".into(), ch.amount_value.to_string());
        ru.insert("level".into(), ch.level_value.to_string());
        en.insert("level".into(), ch.level_value.to_string());
        ru.insert("seed".into(), ch.seed_value.to_string());
        en.insert("seed".into(), ch.seed_value.to_string());
        ru.insert("id".into(), item.name.clone());
        en.insert("id".into(), item.name.clone());
        if !mods.is_empty() {
            let s = mods.join(", ");
            ru.insert("sockets".into(), s.clone());
            en.insert("sockets".into(), s);
        }

        let stats = vec![
            ("Уровень".to_string(), ch.level_value.to_string()),
            ("Количество".to_string(), ch.amount_value.to_string()),
            ("Прочность".to_string(), dur_s.clone()),
            ("Сид".to_string(), ch.seed_value.to_string()),
            ("Слот".to_string(), format!("{} байт", item.size)),
            ("Моды".to_string(), if mods.is_empty() { "—".into() } else { mods.join(", ") }),
        ];

        let max_id_len = item.size.saturating_sub(4);
        let editable = vec![
            ItemField {
                key: "name".into(),
                label: "ID предмета (внутреннее имя)".into(),
                kind: "text".into(),
                value: item.name.clone(),
                soft_max: None,
                hard_max: None,
                hint: Some(format!("Новый ID должен быть не длиннее {max_id_len} байт (текущий слот {} байт). Список известных ID — в папке ids.", item.size)),
                choices: vec![],
            },
            ItemField { key: "level".into(), label: "Уровень (битовое поле)".into(), kind: "int".into(), value: ch.level_value.to_string(), soft_max: None, hard_max: Some(65535.0), hint: Some("Служебное битовое поле предмета; меняйте осознанно, значение 0…65535.".into()), choices: vec![] },
            ItemField { key: "seed".into(), label: "Сид".into(), kind: "int".into(), value: ch.seed_value.to_string(), soft_max: None, hard_max: Some(65535.0), hint: Some("Сид генерации статов, 0…65535.".into()), choices: vec![] },
            ItemField { key: "amount".into(), label: "Количество".into(), kind: "int".into(), value: ch.amount_value.to_string(), soft_max: None, hard_max: Some(4294967295.0), hint: Some("Количество (u32). У части предметов поле служебное — меняйте только у расходников и материалов.".into()), choices: vec![] },
            ItemField { key: "durability".into(), label: "Прочность".into(), kind: "float".into(), value: dur_s, soft_max: Some(1000.0), hard_max: Some(1e12), hint: Some("Текущая прочность (f32). Отрицательные и очень большие значения — служебные.".into()), choices: vec![] },
        ];

        Some(ItemView {
            uid: format!("row:{ri}:{ii}"),
            group: format!("row:{ri}"),
            group_label: tab_label(tab),
            index: ii,
            name: item.name.clone(),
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
            can_duplicate: false,
        })
    }

    fn find_item(&self, uid: &str) -> Result<(usize, usize, InventoryItem), String> {
        let parts: Vec<&str> = uid.split(':').collect();
        if parts.len() != 3 || parts[0] != "row" {
            return Err("Некорректный uid предмета".into());
        }
        let ri: usize = parts[1].parse().map_err(|_| "Некорректная строка".to_string())?;
        let ii: usize = parts[2].parse().map_err(|_| "Некорректный индекс".to_string())?;
        let row = self.save.items.get(ri).ok_or_else(|| "Группа предметов не найдена".to_string())?;
        let item = row.inventory_items.get(ii).cloned().ok_or_else(|| "Предмет не найден".to_string())?;
        Ok((ri, ii, item))
    }

    pub fn apply_item_edits(&mut self, edits: &[FieldEdit]) -> Result<(), String> {
        // Group edits by item uid, preserving first-seen order.
        let mut order: Vec<String> = Vec::new();
        let mut grouped: BTreeMap<String, Vec<&FieldEdit>> = BTreeMap::new();
        for e in edits {
            if !grouped.contains_key(&e.uid) {
                order.push(e.uid.clone());
            }
            grouped.entry(e.uid.clone()).or_default().push(e);
        }
        // Validate everything first, then mutate one item after another.
        let mut content = self.save.file_content.clone();
        for uid in order {
            let (_, _, item) = self.find_item(&uid)?;
            let mut new_id = item.name.clone();
            let mut level = item.chunk_data.level_value;
            let mut seed = item.chunk_data.seed_value;
            let mut amount = item.chunk_data.amount_value;
            let mut durability = item.chunk_data.durability_value.parse::<f32>().unwrap_or(0.0);
            for e in &grouped[&uid] {
                match e.key.as_str() {
                    "name" => {
                        let v = e.value.trim();
                        if v.is_empty() {
                            return Err("ID предмета не может быть пустым".into());
                        }
                        let max_len = item.size.saturating_sub(4);
                        if v.len() > max_len {
                            return Err(format!("ID «{v}» длиннее слота: {} байт при максимуме {max_len}", v.len()));
                        }
                        new_id = v.to_string();
                    }
                    "level" => level = parse_u16(&e.value, "Уровень")?,
                    "seed" => seed = parse_u16(&e.value, "Сид")?,
                    "amount" => amount = parse_u32(&e.value, "Количество")?,
                    "durability" => {
                        let v: f64 = e.value.trim().replace(',', ".").parse().map_err(|_| "Прочность должна быть числом".to_string())?;
                        if !v.is_finite() || v.abs() > 1e12 {
                            return Err("Прочность вне допустимого диапазона".into());
                        }
                        durability = v as f32;
                    }
                    other => return Err(format!("Поле {other} нельзя менять у предмета DL2/Beast")),
                }
            }
            let edit = InventoryItemEdit {
                current_item_index: item.index,
                new_id,
                current_item_chunk_index: item.chunk_data.index,
                current_item_size: item.size,
                new_level: level,
                new_seed: seed,
                new_amount: amount,
                new_durability: durability,
            };
            content = edit_inventory_item_chunk(edit, content);
        }
        self.reload_from_content(content)
    }

    pub fn apply_skill_edits(&mut self, edits: &[SkillEdit]) -> Result<(), String> {
        let mut content = self.save.file_content.clone();
        for e in edits {
            let parts: Vec<&str> = e.uid.split(':').collect();
            if parts.len() != 3 || parts[0] != "skill" {
                return Err("Некорректный uid навыка".into());
            }
            let idx: usize = parts[2].parse().map_err(|_| "Некорректный индекс навыка".to_string())?;
            let skill = match parts[1] {
                "base" => self.save.skills.base_skills.get(idx),
                "legend" => self.save.skills.legend_skills.get(idx),
                _ => None,
            }
            .ok_or_else(|| "Навык не найден".to_string())?;
            if e.points > u16::MAX as u32 {
                return Err("Очки навыка не помещаются в u16".into());
            }
            content = edit_skill(skill.size, skill.index, e.points as u16, content);
        }
        self.reload_from_content(content)
    }

    /// One serialized inventory value entry: "SGDs" + version(1) + size + payload.
    /// Returns the payload size when the header at `h` looks like an entry.
    fn entry_at(content: &[u8], h: usize) -> Option<usize> {
        if h + 12 > content.len() || &content[h..h + 4] != b"SGDs" {
            return None;
        }
        let ver = u32::from_le_bytes(content[h + 4..h + 8].try_into().ok()?);
        let size = u32::from_le_bytes(content[h + 8..h + 12].try_into().ok()?) as usize;
        if ver != 1 || size < 22 || h + 12 + size > content.len() {
            return None;
        }
        Some(size)
    }

    /// Entry layout: 20 bytes of meta, u16 name length, name (ASCII identifier).
    fn entry_name(content: &[u8], h: usize, size: usize) -> Option<String> {
        if size < 26 {
            return None;
        }
        let payload = h + 12;
        let len = u16::from_le_bytes(content[payload + 20..payload + 22].try_into().ok()?) as usize;
        if len == 0 || 22 + len != size {
            return None;
        }
        let bytes = &content[payload + 22..payload + 22 + len];
        if !bytes.iter().all(|b| b.is_ascii_alphanumeric() || *b == b'_') {
            return None;
        }
        Some(String::from_utf8_lossy(bytes).into_owned())
    }

    /// True when an entry after an item is one of its mod/attachment slots
    /// ("None" or a name the parser classifies as a mod for this item).
    fn looks_like_mod_slot(name: &str, item_name: &str) -> bool {
        if name == "None" {
            return true;
        }
        let c = format!("{name}SGDs").to_lowercase();
        let l = format!("{item_name}SGDs").to_lowercase();
        if c.contains("mod") || c.contains("charm") {
            return true;
        }
        let bullet_like = c.contains("bullet") || c.contains("craftplan");
        let firearm_like = l.contains("bow")
            || (l.contains("firearm") && !l.contains("bullet"))
            || l.contains("gun")
            || l.contains("harpoon");
        if bullet_like && firearm_like {
            return true;
        }
        let outfit = |s: &str| {
            ["outfit", "shoes", "torso", "jacket", "legs", "pants", "bracelets", "head", "pumpkin", "skin", "gloves", "mask", "helmet"]
                .iter()
                .any(|k| s.contains(k))
        };
        outfit(&c) && outfit(&l)
    }

    /// What must survive a delete untouched: every remaining item's name, position,
    /// level, seed, amount and durability (the internal chunk index may move when the
    /// chunk run is compacted).
    fn item_signature(row: &crate::dl2beast::struct_data::InventoryItemRow) -> Vec<(String, usize, u16, u16, u32, String)> {
        row.inventory_items
            .iter()
            .map(|i| {
                (
                    i.name.clone(),
                    i.index,
                    i.chunk_data.level_value,
                    i.chunk_data.seed_value,
                    i.chunk_data.amount_value,
                    i.chunk_data.durability_value.clone(),
                )
            })
            .collect()
    }

    /// Removes one item from a DL2/Beast save.
    ///
    /// The inventory is a chain of `SGDs` value entries (item, then its mod slots) with a
    /// run of stat chunks before each tab. The parser matches each entry name together
    /// with the `SGDs` header of the *next* entry, counts items until it has as many as
    /// chunks, and pairs item `j` with chunk `n-1-j`. So a clean delete:
    /// 1. zeroes the payload (meta + name) of the item's own entry, keeping its `SGDs`
    ///    header intact so the previous entry's name still matches;
    /// 2. zeroes the payloads of the item's following mod-slot entries, keeping headers;
    /// 3. zeroes the `SGDs` marker of the item's stat chunk so the run has n-1 records.
    /// The result is re-parsed and compared with the original: every other item must keep
    /// its name, chunk and stats; otherwise the save is left untouched (transactional).
    pub fn delete_item(&mut self, uid: &str) -> Result<(), String> {
        let (ri, ii, item) = self.find_item(uid)?;
        let original = self.save.clone();
        let row = &self.save.items[ri];
        let n = row.inventory_items.len();
        let mut chunks: Vec<usize> = row.inventory_items.iter().map(|it| it.chunk_data.index).collect();
        chunks.sort_unstable();
        let fail = "Этот слот нельзя удалить безопасно: структура сейва DL2/Beast изменилась бы у соседних предметов. Файл не изменён — выберите другой слот или отредактируйте предмет.";
        if n == 0 || chunks.len() != n || chunks.windows(2).any(|w| w[0] == w[1]) {
            return Err(fail.into());
        }
        let markers: Vec<usize> = chunks.iter().map(|c| c + 41).collect();
        if markers.iter().any(|&m| m + 4 > self.save.file_content.len() || &self.save.file_content[m..m + 4] != b"SGDs") {
            return Err(fail.into());
        }
        let mut base = self.save.file_content.clone();

        // 1. Item's own entry: header is 34 bytes before the name (12 header + 20 meta + 2 len).
        if item.index < 34 {
            return Err(fail.into());
        }
        let h_item = item.index - 34;
        let Some(size_item) = Self::entry_at(&base, h_item) else {
            return Err(fail.into());
        };
        if size_item != 22 + item.name.len()
            || base.get(item.index..item.index + item.name.len()) != Some(item.name.as_bytes())
        {
            return Err(fail.into());
        }
        base[h_item + 12..h_item + 12 + size_item].fill(0);

        // 2. Following mod-slot entries of this item (None / mods / ammo / transmogs).
        let mut cur = h_item + 12 + size_item;
        for _ in 0..16 {
            let Some(size) = Self::entry_at(&base, cur) else { break };
            let Some(name) = Self::entry_name(&base, cur, size) else { break };
            if !Self::looks_like_mod_slot(&name, &item.name) {
                break;
            }
            base[cur + 12..cur + 12 + size].fill(0);
            cur += 12 + size;
        }

        // 3. Drop this item's chunk from the parser's chunk run (item j <-> chunk[n-1-j]).
        let c = n - 1 - ii;
        let before_rows: Vec<_> = self.save.items.iter().map(Self::item_signature).collect();
        let mut expected = before_rows.clone();
        expected[ri].remove(ii);
        let mut attempts: Vec<Vec<u8>> = Vec::new();
        // Strategy A: zero only the removed chunk's "SGDs" marker; the run loses one record.
        {
            let mut content = base.clone();
            content[markers[c]..markers[c] + 4].fill(0);
            attempts.push(content);
        }
        // Strategy B (needed when the removed chunk starts the run, i.e. the last item of a
        // tab, and the parser would not start at the next marker because its preceding
        // bytes are zero): shift every remaining chunk block one slot down, clear the freed
        // trailing block and zero the trailing marker. The parser then sees n-1 chunks in
        // the same order as before, so every remaining item keeps its own stats.
        if c == 0 && n >= 2 && markers.windows(2).all(|w| w[1] >= w[0] + 41) {
            let mut content = base.clone();
            // The parser only starts a chunk run at an "SGDs" whose preceding bytes are
            // non-zero (`find_first_sgd_index`), so keep the first record's indicator bytes.
            let indicator = content[markers[0] - 5..markers[0] - 3].to_vec();
            for k in 0..n - 1 {
                let block = content[markers[k + 1] - 41..markers[k + 1]].to_vec();
                content[markers[k] - 41..markers[k]].copy_from_slice(&block);
            }
            if indicator != [0, 0] {
                content[markers[0] - 5..markers[0] - 3].copy_from_slice(&indicator);
            }
            content[markers[n - 1] - 41..markers[n - 1]].fill(0);
            content[markers[n - 1]..markers[n - 1] + 4].fill(0);
            attempts.push(content);
        }
        for content in attempts {
            if self.reload_from_content(content).is_err() {
                self.save = original.clone();
                continue;
            }
            let after_rows: Vec<_> = self.save.items.iter().map(Self::item_signature).collect();
            if after_rows == expected && after_rows.iter().all(|r| r.iter().all(|x| !x.0.is_empty())) {
                return Ok(());
            }
            self.save = original.clone();
        }
        // Transactional failure: keep the in-memory save identical to the file on disk.
        self.save = original;
        Err(fail.into())
    }

    pub fn to_save_bytes(&self) -> Result<Vec<u8>, String> {
        let bytes = export_save_for_pc(&self.save.file_content);
        if bytes.len() < 4 || bytes[0] != 0x1f || bytes[1] != 0x8b {
            return Err("Результат не похож на gzip-сейв; запись отменена".into());
        }
        Ok(bytes)
    }
}

fn parse_u16(s: &str, label: &str) -> Result<u16, String> {
    s.trim().parse::<u16>().map_err(|_| format!("{label}: ожидается целое 0..65535"))
}
fn parse_u32(s: &str, label: &str) -> Result<u32, String> {
    s.trim().parse::<u32>().map_err(|_| format!("{label}: ожидается целое 0..4294967295"))
}
