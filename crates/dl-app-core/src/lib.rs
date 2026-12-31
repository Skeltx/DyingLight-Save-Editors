//! Shared Tauri backend for the three separate editors.
//! Each app crate only calls [`builder`] with its own [`GameId`] and runs the
//! context; every command below is available in all three apps.

pub mod detect;

use detect::{cover_candidates, detect_install, find_cover, InstallInfo};
use dl_core::*;
use dl_core::{create_backup as core_create_backup, list_backups as core_list_backups};
use dl_formats::dl1::{find_helper, Dl1Save};
use dl_formats::dl1_loc::Dl1Loc;
use dl_formats::dl2beast_engine::Dl2Save;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashSet};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::SystemTime;
use tauri::State;

pub enum OpenDoc {
    Dl1(Dl1Save),
    Dl2(Dl2Save),
}

impl OpenDoc {
    pub fn source_path(&self) -> &Path {
        match self {
            OpenDoc::Dl1(s) => &s.source_path,
            OpenDoc::Dl2(s) => &s.source_path,
        }
    }
    pub fn set_source_path(&mut self, p: PathBuf) {
        match self {
            OpenDoc::Dl1(s) => s.source_path = p,
            OpenDoc::Dl2(s) => s.source_path = p,
        }
    }
    pub fn to_save_bytes(&self) -> Result<Vec<u8>, String> {
        match self {
            OpenDoc::Dl1(s) => s.to_save_bytes(),
            OpenDoc::Dl2(s) => s.to_save_bytes(),
        }
    }
}

pub struct AppState {
    pub game: GameId,
    pub profile: GameProfile,
    pub data_dir: PathBuf,
    pub settings_path: PathBuf,
    pub settings: Settings,
    pub install: InstallInfo,
    pub doc: Option<OpenDoc>,
    pub view: Option<SaveView>,
    pub labels_path: PathBuf,
    pub labels: BTreeMap<String, SaveLabel>,
    pub label: SaveLabel,
    pub profiles_path: PathBuf,
    pub profiles: ProfilesFile,
    /// DL1 runtime localization / appearance definitions from the local game.
    pub dl1_loc: Option<Arc<Dl1Loc>>,
}

fn load_dl1_loc(game: GameId, install: &InstallInfo) -> Option<Arc<Dl1Loc>> {
    if game != GameId::Dl1 {
        return None;
    }
    let dir = install.game_dir.as_ref()?;
    Dl1Loc::load(dir).map(Arc::new)
}

/// Ensure at least one usable profile exists. On first launch the default
/// profile is filled from the local Steam account when one is detected.
pub fn ensure_default_profile(profiles: &mut ProfilesFile, detected: Option<(String, String)>) -> bool {
    let mut changed = false;
    if profiles.profiles.is_empty() {
        let (steam_id, name) = match detected {
            Some((sid, name)) => (sid, if name.trim().is_empty() { "Игрок".to_string() } else { name }),
            None => (String::new(), "Игрок".to_string()),
        };
        profiles.profiles.push(UserProfile {
            id: "default".into(),
            name,
            steam_id,
            github: String::new(),
        });
        profiles.active = "default".into();
        changed = true;
    }
    changed |= profiles.ensure_valid();
    changed
}

impl AppState {
    pub fn new(game: GameId) -> Self {
        let profile = profile(game);
        let local = std::env::var("LOCALAPPDATA").unwrap_or_else(|_| std::env::temp_dir().to_string_lossy().to_string());
        let data_dir = PathBuf::from(local).join("DLFamilyEditors").join(game.folder());
        let settings_path = data_dir.join("settings.json");
        let settings = load_settings(&settings_path);
        let install = detect_install(&profile, settings.game_path.as_deref());
        let dl1_loc = load_dl1_loc(game, &install);
        let labels_path = data_dir.join("labels.json");
        let labels = load_labels(&labels_path);
        let _ = fs::create_dir_all(data_dir.join("presets"));
        let profiles_path = data_dir
            .parent()
            .map(|p| p.join("profiles.json"))
            .unwrap_or_else(|| data_dir.join("profiles.json"));
        let mut profiles = load_profiles(&profiles_path);
        if ensure_default_profile(&mut profiles, detect::steam_primary_profile()) {
            let _ = save_profiles(&profiles_path, &profiles);
        }
        Self {
            game,
            profile,
            data_dir,
            settings_path,
            settings,
            install,
            doc: None,
            view: None,
            labels_path,
            labels,
            label: SaveLabel::default(),
            profiles_path,
            profiles,
            dl1_loc,
        }
    }

    pub fn persist_labels(&self) -> Result<(), String> {
        save_labels(&self.labels_path, &self.labels)
    }

    pub fn persist_profiles(&self) -> Result<(), String> {
        save_profiles(&self.profiles_path, &self.profiles)
    }

    pub fn active_user(&self) -> UserProfile {
        self.profiles
            .active_profile()
            .cloned()
            .unwrap_or_else(|| UserProfile { id: "default".into(), name: "Игрок".into(), ..Default::default() })
            .normalized()
    }

    /// Normalize a label and stamp the active profile as its author.
    /// `force` replaces an existing author (editing a label), otherwise the
    /// author is only filled when missing (saving an already labelled file).
    pub fn stamp_label(&self, label: &SaveLabel, force: bool) -> SaveLabel {
        let mut l = label.normalized();
        if l.has_content() && (force || l.author.is_empty()) {
            let u = self.active_user();
            let author_id = u.author_id();
            l.author = u.name;
            l.author_id = author_id;
        }
        l
    }

    pub fn set_label_for_path(&mut self, path: &Path, label: &SaveLabel, keep_empty_override: bool) -> Result<(), String> {
        let key = label_key(path);
        if label.is_empty() && !keep_empty_override {
            self.labels.remove(&key);
        } else {
            self.labels.insert(key, label.clone());
        }
        self.persist_labels()
    }

    pub fn backups_dir(&self) -> PathBuf {
        backups_dir(&self.data_dir, &self.settings)
    }
    pub fn presets_dir(&self) -> PathBuf {
        self.data_dir.join("presets")
    }
}

// ---------------------------------------------------------------------------
// Version display
// ---------------------------------------------------------------------------

pub fn supported_display(game: GameId) -> String {
    match game {
        GameId::Dl1 => "1.55.0 · Steam build 24076292".to_string(),
        GameId::Dl2 => "1.31.0 · Patch31_v142 · Steam build 27228168".to_string(),
        GameId::Beast => "1.8.1 · DLTB_Patch07_v220 · Steam build 26402545".to_string(),
    }
}

fn detect_installed_display(game: GameId, install: &InstallInfo) -> String {
    let exe = install.exe_version.clone().unwrap_or_default();
    match game {
        GameId::Dl1 => {
            if exe.is_empty() {
                "не определена".into()
            } else {
                exe
            }
        }
        GameId::Dl2 => {
            let build = install.build_id.clone().unwrap_or_default();
            match (exe.is_empty(), build.is_empty()) {
                (true, true) => "не определена".into(),
                (false, true) => format!("{exe} (exe игры)"),
                (true, false) => format!("Steam build {build}"),
                (false, false) => format!("{exe} · Steam build {build}"),
            }
        }
        GameId::Beast => {
            let build = install.build_id.clone().unwrap_or_default();
            match (exe.is_empty(), build.is_empty()) {
                (true, true) => "не определена".into(),
                (false, true) => format!("{exe} (exe игры)"),
                (true, false) => format!("Steam build {build}"),
                (false, false) => format!("{exe} · Steam build {build}"),
            }
        }
    }
}

fn build_view(state: &AppState, doc: &OpenDoc) -> SaveView {
    let mut v = match doc {
        OpenDoc::Dl1(s) => {
            let mut v = s.view(&state.profile);
            v.supported_version = supported_display(GameId::Dl1);
            let installed = state.install.exe_version.clone().unwrap_or_default();
            if installed.is_empty() {
                v.game_version = "не определена".into();
                v.version_status = "unknown".into();
                v.read_only = false;
                v.warnings.push(
                    "Установленная игра не найдена — версию DL1 проверить нельзя. Запись разрешена на ваш риск; сделайте бэкап."
                        .into(),
                );
            } else {
                v.game_version = installed.clone();
                if "1.55.0".starts_with(installed.as_str()) || installed == "1.55.0" {
                    v.version_status = "supported".into();
                    v.read_only = false;
                    v.status_note = format!("DL1 {installed}: версия совпадает с проверенной.");
                } else {
                    v.version_status = "read_only_newer".into();
                    v.read_only = true;
                    v.status_note = format!(
                        "Установлена DL1 {installed}, а редактор проверен на 1.55.0. Запись заблокирована, чтобы не испортить сейв."
                    );
                    v.warnings.push(
                        "Версия игры отличается от проверенной — сейв открыт только для чтения (Item List и пресеты доступны).".into(),
                    );
                }
            }
            v.warnings.push("Редактирование DL1 идёт через проверенный MIT-конвертер SteffenL (tools/editor.exe).".into());
            v
        }
        OpenDoc::Dl2(s) => {
            let installed = state.install.exe_version.clone().unwrap_or_default();
            let mut v = s.view(&state.profile, &installed);
            v.supported_version = supported_display(state.game);
            if installed.is_empty() {
                v.warnings.push("Установленная игра не найдена — версия сейва проверена по заголовку, но версию exe сверить нельзя.".into());
            }
            v
        }
    };
    v.label = state.label.clone();
    let embedded = dl_core::gzip_meta::read_meta_file(doc.source_path()).unwrap_or_default();
    v.label_embedded = !v.label.is_empty() && embedded == v.label;
    if let Some((id, name)) = detect::steam_owner_for_path(doc.source_path()) {
        v.steam_id = Some(id);
        v.steam_name = name;
    }
    v
}

fn refresh_view(state: &mut AppState) -> Result<SaveView, String> {
    let doc = state.doc.as_ref().ok_or_else(|| "Сейв не открыт".to_string())?;
    let view = build_view(state, doc);
    state.view = Some(view.clone());
    Ok(view)
}

fn open_path(state: &mut AppState, path: &Path) -> Result<SaveView, String> {
    if !path.is_file() {
        return Err(format!("Файл не найден: {}", path.display()));
    }
    let doc = match state.game {
        GameId::Dl1 => {
            let helper = find_helper(None).ok_or_else(|| {
                "Не найден помощник DL1 (tools/editor.exe). Переустановите редактор или укажите путь в переменной DLFAMILY_EDITOR_EXE."
                    .to_string()
            })?;
            let mut s = Dl1Save::load(path, &helper)?;
            s.set_loc(state.dl1_loc.clone());
            OpenDoc::Dl1(s)
        }
        _ => OpenDoc::Dl2(Dl2Save::load(path, state.game)?),
    };
    // Resolve the label: a local entry (including an explicit empty override)
    // wins; otherwise import a label embedded in the save header.
    let key = label_key(path);
    let embedded = dl_core::gzip_meta::read_meta_file(path).unwrap_or_default();
    let label = match state.labels.get(&key) {
        Some(local) => local.normalized(),
        None => {
            if !embedded.is_empty() {
                state.labels.insert(key, embedded.normalized());
                let _ = state.persist_labels();
            }
            embedded
        }
    };
    state.label = label;
    let view = build_view(state, &doc);
    state.doc = Some(doc);
    state.view = Some(view.clone());
    Ok(view)
}

// ---------------------------------------------------------------------------
// Payloads
// ---------------------------------------------------------------------------

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct AppBootstrap {
    pub info: BootstrapInfo,
    pub game: GameId,
    pub supported_display: String,
    pub installed_display: String,
    pub game_dir: Option<String>,
    pub game_exe: Option<String>,
    pub helper_available: bool,
    pub cover_available: bool,
    pub presets_dir: String,
    pub backups_dir: String,
    pub profiles: ProfilesFile,
}

#[derive(Clone, Debug, Serialize)]
pub struct SaveSlot {
    pub path: String,
    pub file_name: String,
    pub size: u64,
    pub modified: String,
    pub modified_ts: u64,
    pub source: String,
    pub steam_id: Option<String>,
    pub steam_name: Option<String>,
    pub label_name: String,
    pub label_tags: Vec<String>,
    pub label_author: String,
    pub label_author_id: String,
    pub label_embedded: bool,
}

#[derive(Clone, Debug, Serialize)]
pub struct PresetInfo {
    pub path: String,
    pub file_name: String,
    pub title: String,
    pub game: String,
    pub created_at: String,
    pub items_count: usize,
    pub valid: bool,
}

#[derive(Clone, Debug, Serialize)]
pub struct WriteResult {
    pub view: Option<SaveView>,
    pub backup: Option<BackupEntry>,
    pub path: String,
    pub message: String,
}

#[derive(Clone, Debug, Serialize)]
pub struct LabelResult {
    pub label: SaveLabel,
    pub embedded: bool,
    pub view: Option<SaveView>,
    pub backup: Option<BackupEntry>,
    pub message: String,
}

#[derive(Clone, Debug, Serialize)]
pub struct ExportResult {
    pub path: String,
    pub text: String,
    pub bytes: usize,
}

#[derive(Clone, Debug, Serialize)]
pub struct PresetApplyResult {
    pub view: SaveView,
    pub applied: usize,
    pub skipped: Vec<String>,
    pub message: String,
}

#[derive(Clone, Debug, Serialize)]
pub struct CatalogTab {
    pub tab: String,
    pub ids: Vec<String>,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct ChangeRequest {
    #[serde(default)]
    pub item_edits: Vec<FieldEdit>,
    #[serde(default)]
    pub global_edits: Vec<GlobalEdit>,
    #[serde(default)]
    pub skill_edits: Vec<SkillEdit>,
    #[serde(default)]
    pub delete_uids: Vec<String>,
    #[serde(default)]
    pub duplicate_uids: Vec<String>,
    #[serde(default)]
    pub cosmetic_edits: Vec<CosmeticEdit>,
}

// ---------------------------------------------------------------------------
// Commands: bootstrap / cover / files
// ---------------------------------------------------------------------------

#[tauri::command]
fn bootstrap(state: State<'_, Mutex<AppState>>) -> AppBootstrap {
    let st = state.lock().unwrap();
    let cover_available = find_cover(&st.profile, st.settings.cover_path.as_deref()).is_some();
    let supported = supported_display(st.game);
    let installed = detect_installed_display(st.game, &st.install);
    let info = BootstrapInfo {
        game: st.game,
        profile: st.profile.clone(),
        supported_version: supported.clone(),
        detected_game_version: installed.clone(),
        detected_save_version: None,
        save_version_status: if st.install.found { "supported".into() } else { "unknown".into() },
        covers_available: cover_available,
        settings: st.settings.clone(),
        data_dir: st.data_dir.to_string_lossy().to_string(),
        backups_dir: st.backups_dir().to_string_lossy().to_string(),
    };
    AppBootstrap {
        info,
        game: st.game,
        supported_display: supported,
        installed_display: installed,
        game_dir: st.install.game_dir.as_ref().map(|p| p.to_string_lossy().to_string()),
        game_exe: st.install.exe.as_ref().map(|p| p.to_string_lossy().to_string()),
        helper_available: st.game != GameId::Dl1 || find_helper(None).is_some(),
        cover_available,
        presets_dir: st.presets_dir().to_string_lossy().to_string(),
        backups_dir: st.backups_dir().to_string_lossy().to_string(),
        profiles: st.profiles.clone(),
    }
}

#[tauri::command]
fn get_cover(state: State<'_, Mutex<AppState>>) -> Option<String> {
    let st = state.lock().unwrap();
    if !st.settings.use_cover {
        return None;
    }
    find_cover(&st.profile, st.settings.cover_path.as_deref())
}

#[tauri::command]
fn cover_candidates_list(state: State<'_, Mutex<AppState>>) -> Vec<String> {
    let st = state.lock().unwrap();
    cover_candidates(&st.profile, st.settings.cover_path.as_deref(), st.install.game_dir.as_deref())
        .into_iter()
        .map(|p| p.to_string_lossy().to_string())
        .collect()
}

#[tauri::command]
fn pick_file(kind: String) -> Option<String> {
    let (title, filters): (&str, Vec<&str>) = match kind.as_str() {
        "save" => ("Выберите файл сохранения", vec!["sav"]),
        "preset" => ("Выберите файл пресета", vec!["json"]),
        "image" => ("Выберите изображение для фона", vec!["jpg", "jpeg", "png", "webp", "bmp"]),
        "exe" => ("Выберите exe игры", vec!["exe"]),
        "txt" => ("Текстовый файл", vec!["txt"]),
        _ => ("Выберите файл", vec!["*"]),
    };
    let mut dlg = rfd::FileDialog::new().set_title(title);
    for f in &filters {
        let label = match *f {
            "sav" => "Сохранения игры (*.sav)",
            "json" => "Пресеты (*.json)",
            "txt" => "Текст (*.txt)",
            _ => "Файлы",
        };
        dlg = dlg.add_filter(label, &[f]);
    }
    dlg.pick_file().map(|p| p.to_string_lossy().to_string())
}

#[tauri::command]
fn pick_save_path(default_name: String) -> Option<String> {
    let dlg = rfd::FileDialog::new()
        .set_title("Куда сохранить копию сейва")
        .add_filter("Сохранения игры (*.sav)", &["sav"])
        .set_file_name(&default_name);
    dlg.save_file().map(|p| p.to_string_lossy().to_string())
}

#[tauri::command]
fn pick_export_path(default_name: String) -> Option<String> {
    let dlg = rfd::FileDialog::new()
        .set_title("Куда сохранить список предметов")
        .add_filter("Текст (*.txt)", &["txt"])
        .set_file_name(&default_name);
    dlg.save_file().map(|p| p.to_string_lossy().to_string())
}

#[tauri::command]
fn pick_folder() -> Option<String> {
    rfd::FileDialog::new().set_title("Выберите папку").pick_folder().map(|p| p.to_string_lossy().to_string())
}

fn fmt_time(t: SystemTime) -> (String, u64) {
    let dt: chrono::DateTime<chrono::Local> = t.into();
    let ts = dt.timestamp().max(0) as u64;
    (dt.format("%d.%m.%Y %H:%M").to_string(), ts)
}

#[tauri::command]
fn list_slots(state: State<'_, Mutex<AppState>>) -> Vec<SaveSlot> {
    let st = state.lock().unwrap();
    let mut out: Vec<SaveSlot> = Vec::new();
    let mut seen: HashSet<String> = HashSet::new();
    let labels = &st.labels;
    let mut push_dir =
        |dir: &Path, source: &str, steam_id: Option<&str>, steam_name: Option<&str>, out: &mut Vec<SaveSlot>| {
            let Ok(rd) = fs::read_dir(dir) else { return };
            for ent in rd.flatten() {
                let p = ent.path();
                if !p.is_file() {
                    continue;
                }
                let name = ent.file_name().to_string_lossy().to_string();
                let lower = name.to_lowercase();
                if !lower.ends_with(".sav") {
                    continue;
                }
                if st.game == GameId::Dl1 {
                    if !lower.starts_with("save_coop_") {
                        continue; // save_btz_* и прочие режимы исключены из v1
                    }
                } else if !lower.starts_with(&st.profile.save_prefix) {
                    continue;
                }
                let key = label_key(&p);
                if !seen.insert(key.clone()) {
                    continue;
                }
                let local = labels.get(&key).map(|l| l.normalized());
                let embedded = dl_core::gzip_meta::read_meta_file(&p).unwrap_or_default();
                let effective = match &local {
                    Some(l) => l.clone(),
                    None => embedded.clone(),
                };
                let label_embedded = !effective.is_empty() && effective == embedded;
                let meta = ent.metadata().ok();
                let (modified, ts) = meta
                    .as_ref()
                    .and_then(|m| m.modified().ok())
                    .map(fmt_time)
                    .unwrap_or_else(|| ("—".into(), 0));
                out.push(SaveSlot {
                    path: p.to_string_lossy().to_string(),
                    file_name: name,
                    size: meta.as_ref().map(|m| m.len()).unwrap_or(0),
                    modified,
                    modified_ts: ts,
                    source: source.to_string(),
                    steam_id: steam_id.map(|s| s.to_string()),
                    steam_name: steam_name.map(|s| s.to_string()),
                    label_name: effective.name.clone(),
                    label_tags: effective.tags.clone(),
                    label_author: effective.author.clone(),
                    label_author_id: effective.author_id.clone(),
                    label_embedded,
                });
            }
        };
    let appid = st.profile.steam_app_id.to_string();
    for root in detect::steam_roots() {
        let names = detect::steam_account_names(&root);
        let userdata = root.join("userdata");
        if let Ok(rd) = fs::read_dir(&userdata) {
            for user in rd.flatten() {
                let id = user.file_name().to_string_lossy().to_string();
                let dir = user.path().join(&appid).join("remote").join("out").join("save");
                if dir.is_dir() {
                    let persona = names.get(&id).cloned();
                    push_dir(&dir, "Steam", Some(&id), persona.as_deref(), &mut out);
                }
            }
        }
    }
    for d in detect::document_save_dirs(st.game) {
        push_dir(&d, "Документы", None, None, &mut out);
    }
    if let Some(custom) = &st.settings.game_path {
        let p = PathBuf::from(custom);
        let dir = if p.is_file() { p.parent().map(|x| x.to_path_buf()) } else { Some(p) };
        if let Some(d) = dir {
            push_dir(&d, "Своя папка", None, None, &mut out);
        }
    }
    out.sort_by(|a, b| b.modified_ts.cmp(&a.modified_ts));
    out.truncate(200);
    out
}

#[derive(Clone, Debug, Serialize)]
pub struct SwapResult {
    pub message: String,
    pub view: Option<SaveView>,
    /// True when the previously open save had to be closed after a failed reload.
    pub closed: bool,
}

fn swap_slots_inner(st: &mut AppState, a: &Path, b: &Path) -> Result<SwapResult, String> {
    if !a.is_file() {
        return Err(format!("Файл не найден: {}", a.display()));
    }
    if !b.is_file() {
        return Err(format!("Файл не найден: {}", b.display()));
    }
    let is_sav = |p: &Path| {
        p.extension()
            .and_then(|e| e.to_str())
            .map(|e| e.eq_ignore_ascii_case("sav"))
            .unwrap_or(false)
    };
    if !is_sav(a) || !is_sav(b) {
        return Err("Свап доступен только для файлов .sav".into());
    }
    let ka = label_key(a);
    let kb = label_key(b);
    if ka == kb {
        return Err("Выберите два разных слота для свапа.".into());
    }
    let ba = fs::read(a).map_err(|e| format!("Не удалось прочитать {}: {e}", a.display()))?;
    let bb = fs::read(b).map_err(|e| format!("Не удалось прочитать {}: {e}", b.display()))?;
    let is_gz = |x: &[u8]| x.len() >= 2 && x[0] == 0x1f && x[1] == 0x8b;
    if !is_gz(&ba) || !is_gz(&bb) {
        return Err("Оба файла должны быть gzip-сейвами Dying Light.".into());
    }
    ensure_free_space(a, (bb.len() as u64).saturating_mul(3))?;
    ensure_free_space(b, (ba.len() as u64).saturating_mul(3))?;
    let mut backups = Vec::new();
    if st.settings.backup_before_install {
        backups.push(make_backup_for(st, a, "авто: перед свапом слотов")?);
        backups.push(make_backup_for(st, b, "авто: перед свапом слотов")?);
    }
    // Write the new contents; roll back both files if the second write fails.
    write_file_atomic(b, &ba)?;
    if let Err(e) = write_file_atomic(a, &bb) {
        let _ = write_file_atomic(a, &ba);
        let _ = write_file_atomic(b, &bb);
        return Err(format!(
            "Не удалось завершить свап: {e}. Исходные файлы восстановлены."
        ));
    }
    // Local labels follow the save contents to their new slots.
    let la = st.labels.get(&ka).cloned();
    let lb = st.labels.get(&kb).cloned();
    match lb {
        Some(l) => {
            st.labels.insert(ka.clone(), l);
        }
        None => {
            st.labels.remove(&ka);
        }
    }
    match la {
        Some(l) => {
            st.labels.insert(kb.clone(), l);
        }
        None => {
            st.labels.remove(&kb);
        }
    }
    st.persist_labels()?;
    // If the opened save is one of the swapped slots, reload it from disk so
    // the editor shows the content that now lives at that path.
    let open_path_now = st.doc.as_ref().map(|d| d.source_path().to_path_buf());
    let mut view = None;
    let mut reload_failed = false;
    if let Some(p) = open_path_now {
        let pk = label_key(&p);
        if pk == ka || pk == kb {
            match open_path(st, &p) {
                Ok(v) => view = Some(v),
                Err(_) => {
                    // Do not leave the editor showing the pre-swap content.
                    st.doc = None;
                    st.view = None;
                    st.label = SaveLabel::default();
                    reload_failed = true;
                }
            }
        }
    }
    let name_a = a.file_name().and_then(|s| s.to_str()).unwrap_or("A");
    let name_b = b.file_name().and_then(|s| s.to_str()).unwrap_or("B");
    let mut message = format!("Слоты {name_a} и {name_b} поменялись содержимым.");
    if !backups.is_empty() {
        message.push_str(" Копии обоих слотов сохранены в бэкапах.");
    }
    if view.is_some() {
        message.push_str(" Открытый сейв перезагружен из файла.");
    } else if reload_failed {
        message.push_str(" Открытый сейв закрыт: перезагрузить его не удалось, откройте слот заново.");
    }
    message.push_str(" Закройте игру, если она запущена.");
    Ok(SwapResult { message, view, closed: reload_failed })
}

#[tauri::command]
fn swap_slots(a: String, b: String, state: State<'_, Mutex<AppState>>) -> Result<SwapResult, String> {
    let mut st = state.lock().unwrap();
    swap_slots_inner(&mut st, Path::new(&a), Path::new(&b))
}

#[tauri::command]
fn open_save(path: String, state: State<'_, Mutex<AppState>>) -> Result<SaveView, String> {
    let mut st = state.lock().unwrap();
    open_path(&mut st, Path::new(&path))
}

#[tauri::command]
fn close_save(state: State<'_, Mutex<AppState>>) {
    let mut st = state.lock().unwrap();
    st.doc = None;
    st.view = None;
}

// ---------------------------------------------------------------------------
// Commands: editing
// ---------------------------------------------------------------------------

fn apply_changes_inner(st: &mut AppState, req: &ChangeRequest) -> Result<SaveView, String> {
    let view = st.view.as_ref().ok_or_else(|| "Сейв не открыт".to_string())?;
    let has_any = !req.item_edits.is_empty()
        || !req.global_edits.is_empty()
        || !req.skill_edits.is_empty()
        || !req.delete_uids.is_empty()
        || !req.duplicate_uids.is_empty()
        || !req.cosmetic_edits.is_empty();
    if !has_any {
        return Ok(view.clone());
    }
    if view.read_only {
        return Err("Сейв открыт только для чтения: версия не поддерживается. Изменения не применены.".into());
    }
    match st.game {
        GameId::Dl1 => {
            let Some(OpenDoc::Dl1(s)) = st.doc.as_mut() else {
                return Err("Сейв не открыт".into());
            };
            s.apply_item_edits(&req.item_edits)?;
            s.apply_global_edits(&req.global_edits)?;
            if !req.skill_edits.is_empty() {
                s.apply_skill_edits(&req.skill_edits)?;
            }
            if !req.cosmetic_edits.is_empty() {
                s.apply_cosmetic_edits(&req.cosmetic_edits)?;
            }
            // Deletions: descending index per group so shifted indexes stay valid.
            let mut per_group: BTreeMap<String, Vec<usize>> = BTreeMap::new();
            for uid in &req.delete_uids {
                let (group, idx) = uid.rsplit_once(':').ok_or_else(|| format!("Некорректный uid: {uid}"))?;
                let idx: usize = idx.parse().map_err(|_| "Некорректный индекс".to_string())?;
                per_group.entry(group.to_string()).or_default().push(idx);
            }
            for (group, mut idxs) in per_group {
                idxs.sort_unstable();
                idxs.dedup();
                idxs.reverse();
                for idx in idxs {
                    s.delete_item(&format!("{group}:{idx}"))?;
                }
            }
            for uid in &req.duplicate_uids {
                s.duplicate_item(uid)?;
            }
        }
        _ => {
            if !req.cosmetic_edits.is_empty() {
                return Err("Косметика доступна только для сейвов Dying Light 1".into());
            }
            if req.delete_uids.len() > 1 {
                return Err("Удаляйте предметы по одному за раз (индексы слотов пересчитываются после каждого удаления).".into());
            }
            if !req.duplicate_uids.is_empty() {
                return Err("Дублирование предметов недоступно для DL2/Beast: парсер работает с фиксированными слотами.".into());
            }
            let Some(OpenDoc::Dl2(s)) = st.doc.as_mut() else {
                return Err("Сейв не открыт".into());
            };
            if !req.global_edits.is_empty() {
                return Err("Ресурсы игрока в этой версии не редактируются".into());
            }
            if !req.item_edits.is_empty() {
                s.apply_item_edits(&req.item_edits)?;
            }
            if !req.skill_edits.is_empty() {
                s.apply_skill_edits(&req.skill_edits)?;
            }
            if let Some(uid) = req.delete_uids.first() {
                s.delete_item(uid)?;
            }
        }
    }
    refresh_view(st)
}

#[tauri::command]
fn apply_changes(req: ChangeRequest, state: State<'_, Mutex<AppState>>) -> Result<SaveView, String> {
    let mut st = state.lock().unwrap();
    apply_changes_inner(&mut st, &req)
}

// ---------------------------------------------------------------------------
// Commands: writing
// ---------------------------------------------------------------------------

/// Free space available on the volume that holds `dest` (walks up to the
/// nearest existing ancestor when the destination does not exist yet).
#[cfg(windows)]
fn free_space_bytes(dest: &Path) -> Option<u64> {
    use std::os::windows::ffi::OsStrExt;
    use windows_sys::Win32::Storage::FileSystem::GetDiskFreeSpaceExW;
    let mut d = dest.to_path_buf();
    if d.is_file() {
        d.pop();
    }
    while !d.exists() {
        if !d.pop() {
            return None;
        }
    }
    let wide: Vec<u16> = d.as_os_str().encode_wide().chain(std::iter::once(0)).collect();
    let mut avail: u64 = 0;
    let ok = unsafe {
        GetDiskFreeSpaceExW(wide.as_ptr(), &mut avail, std::ptr::null_mut(), std::ptr::null_mut())
    };
    if ok != 0 {
        Some(avail)
    } else {
        None
    }
}

/// Preflight check before writing a save/backup/export: refuses the write with
/// a readable Russian error when the target volume cannot fit the new data plus
/// a safety margin, so the existing file is never truncated or partially replaced.
fn ensure_free_space(dest: &Path, needed: u64) -> Result<(), String> {
    let margin: u64 = 16 * 1024 * 1024;
    let required = needed.saturating_add(margin);
    #[cfg(windows)]
    if let Some(free) = free_space_bytes(dest) {
        if free < required {
            return Err(format!(
                "Недостаточно свободного места на диске для записи: нужно около {} МБ, свободно {} МБ. Файл не изменён — освободите место и повторите.",
                required / (1024 * 1024),
                free / (1024 * 1024)
            ));
        }
    }
    #[cfg(not(windows))]
    let _ = (dest, required);
    Ok(())
}

fn make_backup_for(st: &AppState, source: &Path, note: &str) -> Result<BackupEntry, String> {
    let dir = st.backups_dir();
    let entry = core_create_backup(source, &dir, note)?;
    prune_backups(&dir, st.settings.max_backups);
    Ok(entry)
}

#[tauri::command]
fn save_overwrite(state: State<'_, Mutex<AppState>>) -> Result<WriteResult, String> {
    let mut st = state.lock().unwrap();
    let view = st.view.clone().ok_or_else(|| "Сейв не открыт".to_string())?;
    if view.read_only {
        return Err("Сейв открыт только для чтения — перезапись запрещена.".into());
    }
    let (raw_bytes, source) = {
        let doc = st.doc.as_ref().ok_or_else(|| "Сейв не открыт".to_string())?;
        (doc.to_save_bytes()?, doc.source_path().to_path_buf())
    };
    let current_label = st.stamp_label(&st.label.clone(), false);
    let bytes = dl_core::gzip_meta::write_meta(&raw_bytes, &current_label)?;
    ensure_free_space(&source, (bytes.len() as u64).saturating_mul(3))?;
    let mut backup = None;
    if st.settings.auto_backup && source.is_file() {
        backup = Some(make_backup_for(&st, &source, "авто: перед записью")?);
    }
    write_file_atomic(&source, &bytes)?;
    st.label = current_label.clone();
    st.set_label_for_path(&source, &current_label, false)?;
    let mut v = refresh_view(&mut st)?;
    v.status_note = format!("Сохранено в {} в {}", source.display(), chrono::Local::now().format("%H:%M:%S"));
    st.view = Some(v.clone());
    let message = if backup.is_some() {
        "Изменения записаны. Оригинал сохранён в бэкапе."
    } else {
        "Изменения записаны."
    };
    Ok(WriteResult {
        view: Some(v),
        backup,
        path: source.to_string_lossy().to_string(),
        message: message.into(),
    })
}

#[tauri::command]
fn save_as(path: String, state: State<'_, Mutex<AppState>>) -> Result<WriteResult, String> {
    let mut st = state.lock().unwrap();
    let view = st.view.clone().ok_or_else(|| "Сейв не открыт".to_string())?;
    if view.read_only {
        return Err("Сейв открыт только для чтения — сохранение копии запрещено.".into());
    }
    let dest = PathBuf::from(&path);
    let raw_bytes = {
        let doc = st.doc.as_ref().ok_or_else(|| "Сейв не открыт".to_string())?;
        doc.to_save_bytes()?
    };
    let current_label = st.stamp_label(&st.label.clone(), false);
    let bytes = dl_core::gzip_meta::write_meta(&raw_bytes, &current_label)?;
    ensure_free_space(&dest, (bytes.len() as u64).saturating_mul(3))?;
    let mut backup = None;
    if st.settings.auto_backup && dest.is_file() {
        backup = Some(make_backup_for(&st, &dest, "авто: перед перезаписью копии")?);
    }
    write_file_atomic(&dest, &bytes)?;
    st.label = current_label.clone();
    st.set_label_for_path(&dest, &current_label, false)?;
    {
        let doc = st.doc.as_mut().ok_or_else(|| "Сейв не открыт".to_string())?;
        doc.set_source_path(dest.clone());
    }
    let mut v = refresh_view(&mut st)?;
    v.path = dest.to_string_lossy().to_string();
    v.file_name = dest.file_name().and_then(|s| s.to_str()).unwrap_or("save.sav").to_string();
    v.status_note = format!("Сохранено как {} в {}", dest.display(), chrono::Local::now().format("%H:%M:%S"));
    st.view = Some(v.clone());
    Ok(WriteResult {
        view: Some(v),
        backup,
        path: dest.to_string_lossy().to_string(),
        message: "Копия сохранена; редактор теперь работает с ней.".into(),
    })
}

#[tauri::command]
fn install_slot(path: String, state: State<'_, Mutex<AppState>>) -> Result<WriteResult, String> {
    let mut st = state.lock().unwrap();
    let view = st.view.clone().ok_or_else(|| "Сейв не открыт".to_string())?;
    if view.read_only {
        return Err("Сейв открыт только для чтения — установка в слот запрещена.".into());
    }
    let dest = PathBuf::from(&path);
    let raw_bytes = {
        let doc = st.doc.as_ref().ok_or_else(|| "Сейв не открыт".to_string())?;
        doc.to_save_bytes()?
    };
    let current_label = st.stamp_label(&st.label.clone(), false);
    let bytes = dl_core::gzip_meta::write_meta(&raw_bytes, &current_label)?;
    ensure_free_space(&dest, (bytes.len() as u64).saturating_mul(3))?;
    let mut backup = None;
    if st.settings.backup_before_install && dest.is_file() {
        backup = Some(make_backup_for(&st, &dest, "авто: перед установкой в слот")?);
    }
    write_file_atomic(&dest, &bytes)?;
    st.label = current_label.clone();
    st.set_label_for_path(&dest, &current_label, false)?;
    Ok(WriteResult {
        view: None,
        backup,
        path: dest.to_string_lossy().to_string(),
        message: format!("Сейв установлен в слот {}. Закройте игру перед следующим запуском.", dest.display()),
    })
}

fn set_save_label_inner(
    st: &mut AppState,
    path: &Path,
    label: SaveLabel,
    embed: bool,
) -> Result<LabelResult, String> {
    let p = path.to_path_buf();
    if !p.is_file() {
        return Err(format!("Файл не найден: {}", p.display()));
    }
    let label = st.stamp_label(&label, true);
    let mut backup = None;
    if embed {
        let bytes = fs::read(&p).map_err(|e| format!("Не удалось прочитать сейв: {e}"))?;
        let new_bytes = dl_core::gzip_meta::write_meta(&bytes, &label)?;
        if new_bytes != bytes {
            ensure_free_space(&p, (new_bytes.len() as u64).saturating_mul(3))?;
            if st.settings.auto_backup {
                backup = Some(make_backup_for(st, &p, "авто: перед вшиванием метки")?);
            }
            write_file_atomic(&p, &new_bytes)?;
        }
    }
    st.set_label_for_path(&p, &label, !embed)?;
    let key = label_key(&p);
    let mut view = None;
    let open_this = st
        .doc
        .as_ref()
        .map(|d| label_key(d.source_path()) == key)
        .unwrap_or(false);
    if open_this {
        st.label = label.clone();
        view = Some(refresh_view(st)?);
    }
    let embedded_now = if label.is_empty() {
        false
    } else {
        dl_core::gzip_meta::read_meta_file(&p).map(|l| l == label).unwrap_or(false)
    };
    let message = if label.is_empty() {
        if embed {
            "Метка очищена и удалена из заголовка сейва."
        } else {
            "Метка очищена (локально)."
        }
    } else if embedded_now {
        "Метка сохранена локально и вшита в gzip-заголовок сейва."
    } else {
        "Метка сохранена локально (в файл не вшивалась)."
    };
    Ok(LabelResult {
        label,
        embedded: embedded_now,
        view,
        backup,
        message: message.to_string(),
    })
}

#[tauri::command]
fn set_save_label(
    path: String,
    label: SaveLabel,
    embed: bool,
    state: State<'_, Mutex<AppState>>,
) -> Result<LabelResult, String> {
    let mut st = state.lock().unwrap();
    set_save_label_inner(&mut st, Path::new(&path), label, embed)
}

// ---------------------------------------------------------------------------
// Commands: local profiles (author of labels)
// ---------------------------------------------------------------------------

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct DetectedSteam {
    pub steam_id: String,
    pub name: String,
}

fn save_profile_inner(st: &mut AppState, profile: UserProfile) -> Result<ProfilesFile, String> {
    let mut p = profile.normalized();
    if p.name.is_empty() {
        return Err("Укажите имя профиля.".into());
    }
    let was_new = p.id.is_empty() || !st.profiles.profiles.iter().any(|x| x.id == p.id);
    if p.id.is_empty() {
        let ts = SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_millis())
            .unwrap_or(0);
        p.id = format!("p{ts}");
    }
    if let Some(existing) = st.profiles.profiles.iter_mut().find(|x| x.id == p.id) {
        *existing = p.clone();
    } else {
        st.profiles.profiles.push(p.clone());
    }
    if was_new || st.profiles.active.is_empty() || !st.profiles.profiles.iter().any(|x| x.id == st.profiles.active) {
        st.profiles.active = p.id.clone();
    }
    st.profiles.ensure_valid();
    st.persist_profiles()?;
    Ok(st.profiles.clone())
}

fn set_active_profile_inner(st: &mut AppState, id: &str) -> Result<ProfilesFile, String> {
    if !st.profiles.profiles.iter().any(|x| x.id == id) {
        return Err("Профиль не найден.".into());
    }
    st.profiles.active = id.to_string();
    st.persist_profiles()?;
    Ok(st.profiles.clone())
}

fn delete_profile_inner(st: &mut AppState, id: &str) -> Result<ProfilesFile, String> {
    if st.profiles.profiles.len() <= 1 {
        return Err("Нельзя удалить единственный профиль.".into());
    }
    let Some(pos) = st.profiles.profiles.iter().position(|x| x.id == id) else {
        return Err("Профиль не найден.".into());
    };
    st.profiles.profiles.remove(pos);
    st.profiles.ensure_valid();
    st.persist_profiles()?;
    Ok(st.profiles.clone())
}

#[tauri::command]
fn get_profiles(state: State<'_, Mutex<AppState>>) -> ProfilesFile {
    state.lock().unwrap().profiles.clone()
}

#[tauri::command]
fn save_profile(profile: UserProfile, state: State<'_, Mutex<AppState>>) -> Result<ProfilesFile, String> {
    let mut st = state.lock().unwrap();
    save_profile_inner(&mut st, profile)
}

#[tauri::command]
fn set_active_profile(id: String, state: State<'_, Mutex<AppState>>) -> Result<ProfilesFile, String> {
    let mut st = state.lock().unwrap();
    set_active_profile_inner(&mut st, &id)
}

#[tauri::command]
fn delete_profile(id: String, state: State<'_, Mutex<AppState>>) -> Result<ProfilesFile, String> {
    let mut st = state.lock().unwrap();
    delete_profile_inner(&mut st, &id)
}

#[tauri::command]
fn detect_steam_profile() -> Option<DetectedSteam> {
    detect::steam_primary_profile().map(|(steam_id, name)| DetectedSteam { steam_id, name })
}

// ---------------------------------------------------------------------------
// Commands: Item List export
// ---------------------------------------------------------------------------

fn selected_items<'a>(view: &'a SaveView, req: &ExportRequest) -> Vec<&'a ItemView> {
    let mut items: Vec<&ItemView> = view
        .items
        .iter()
        .filter(|it| req.item_uids.is_empty() || req.item_uids.iter().any(|u| u == &it.uid))
        .collect();
    if !req.item_uids.is_empty() {
        let order: BTreeMap<&str, usize> = req.item_uids.iter().enumerate().map(|(i, u)| (u.as_str(), i)).collect();
        items.sort_by_key(|it| order.get(it.uid.as_str()).copied().unwrap_or(usize::MAX));
    } else {
        items.sort_by(|a, b| a.display_name.to_lowercase().cmp(&b.display_name.to_lowercase()));
    }
    items
}

#[tauri::command]
fn render_export(req: ExportRequest, state: State<'_, Mutex<AppState>>) -> Result<String, String> {
    let st = state.lock().unwrap();
    let view = st.view.as_ref().ok_or_else(|| "Сейв не открыт".to_string())?;
    let items = selected_items(view, &req);
    if items.is_empty() {
        return Err("Не выбрано ни одного предмета".into());
    }
    Ok(render_item_list(&items, &req))
}

#[tauri::command]
fn export_list(req: ExportRequest, path: Option<String>, state: State<'_, Mutex<AppState>>) -> Result<ExportResult, String> {
    let text = {
        let st = state.lock().unwrap();
        let view = st.view.as_ref().ok_or_else(|| "Сейв не открыт".to_string())?;
        let items = selected_items(view, &req);
        if items.is_empty() {
            return Err("Не выбрано ни одного предмета".into());
        }
        render_item_list(&items, &req)
    };
    let dest = match path {
        Some(p) if !p.trim().is_empty() => PathBuf::from(p),
        _ => {
            let name = format!(
                "item_list_{}_{}.txt",
                if req.language == "en" { "en" } else { "ru" },
                chrono::Local::now().format("%Y%m%d-%H%M%S")
            );
            rfd::FileDialog::new()
                .set_title("Куда сохранить список предметов")
                .add_filter("Текст (*.txt)", &["txt"])
                .set_file_name(&name)
                .save_file()
                .ok_or_else(|| "Экспорт отменён".to_string())?
        }
    };
    let mut data = vec![0xEFu8, 0xBB, 0xBF];
    // Normalise line endings for Windows Notepad.
    let win_text = text.replace("\r\n", "\n").replace('\n', "\r\n");
    data.extend_from_slice(win_text.as_bytes());
    ensure_free_space(&dest, (data.len() as u64).saturating_mul(2))?;
    write_file_atomic(&dest, &data)?;
    Ok(ExportResult {
        path: dest.to_string_lossy().to_string(),
        bytes: data.len(),
        text,
    })
}

// ---------------------------------------------------------------------------
// Commands: presets
// ---------------------------------------------------------------------------

fn preset_info(st: &AppState, path: &Path) -> Option<PresetInfo> {
    let text = fs::read_to_string(path).ok()?;
    let preset: Preset = serde_json::from_str(&text).ok()?;
    let valid = validate_preset(&preset, st.game).is_ok();
    Some(PresetInfo {
        path: path.to_string_lossy().to_string(),
        file_name: path.file_name().and_then(|s| s.to_str()).unwrap_or("").to_string(),
        title: preset.title,
        game: preset.game,
        created_at: preset.created_at,
        items_count: preset.items.len(),
        valid,
    })
}

#[tauri::command]
fn list_presets(state: State<'_, Mutex<AppState>>) -> Vec<PresetInfo> {
    let st = state.lock().unwrap();
    let mut out: Vec<PresetInfo> = Vec::new();
    if let Ok(rd) = fs::read_dir(st.presets_dir()) {
        for ent in rd.flatten() {
            let p = ent.path();
            if p.extension().and_then(|e| e.to_str()) == Some("json") {
                if let Some(info) = preset_info(&st, &p) {
                    out.push(info);
                }
            }
        }
    }
    out.sort_by(|a, b| b.created_at.cmp(&a.created_at));
    out
}

fn build_preset(st: &AppState, title: &str, uids: &[String]) -> Result<Preset, String> {
    let view = st.view.as_ref().ok_or_else(|| "Сейв не открыт".to_string())?;
    let items: Vec<&ItemView> = if uids.is_empty() {
        view.items.iter().collect()
    } else {
        view.items.iter().filter(|it| uids.iter().any(|u| u == &it.uid)).collect()
    };
    if items.is_empty() {
        return Err("Не выбрано ни одного предмета для пресета".into());
    }
    let preset_items: Vec<PresetItem> = items
        .iter()
        .map(|it| {
            let mut fields: BTreeMap<String, String> = BTreeMap::new();
            for (k, v) in &it.list_fields_en {
                if matches!(k.as_str(), "type" | "rarity") {
                    // prefer RU for these two, EN fallback handled below
                    let ru = it.list_fields_ru.get(k).cloned().unwrap_or_else(|| v.clone());
                    fields.insert(k.clone(), ru);
                } else {
                    fields.insert(k.clone(), v.clone());
                }
            }
            for (k, v) in &it.list_fields_ru {
                fields.entry(k.clone()).or_insert_with(|| v.clone());
            }
            PresetItem {
                name: it.name.clone(),
                display_name: it.display_name.clone(),
                category: it.category.clone(),
                fields,
            }
        })
        .collect();
    let title = if title.trim().is_empty() { "Пресет" } else { title.trim() };
    Ok(make_preset(st.game, title, preset_items))
}

fn sanitize_file_name(s: &str) -> String {
    let mut out = String::new();
    for ch in s.chars() {
        if ch.is_alphanumeric() || matches!(ch, '-' | '_' | ' ') {
            out.push(ch);
        } else if ch.is_whitespace() {
            out.push('_');
        }
    }
    let out = out.trim().replace(' ', "_");
    if out.is_empty() {
        "preset".into()
    } else {
        out.chars().take(48).collect()
    }
}

fn store_preset(st: &AppState, preset: &Preset) -> Result<PathBuf, String> {
    let dir = st.presets_dir();
    fs::create_dir_all(&dir).map_err(|e| format!("Не удалось создать папку пресетов: {e}"))?;
    let ts = chrono::Local::now().format("%Y%m%d-%H%M%S").to_string();
    let mut name = format!("{}_{}_{}.dlpreset.json", st.game.key(), sanitize_file_name(&preset.title), ts);
    let mut n = 1;
    while dir.join(&name).exists() {
        name = format!("{}_{}_{}-{}.dlpreset.json", st.game.key(), sanitize_file_name(&preset.title), ts, n);
        n += 1;
    }
    let dest = dir.join(name);
    let json = serde_json::to_string_pretty(preset).map_err(|e| e.to_string())?;
    fs::write(&dest, json).map_err(|e| format!("Не удалось сохранить пресет: {e}"))?;
    Ok(dest)
}

#[tauri::command]
fn save_preset(title: String, uids: Vec<String>, state: State<'_, Mutex<AppState>>) -> Result<PresetInfo, String> {
    let st = state.lock().unwrap();
    let preset = build_preset(&st, &title, &uids)?;
    let dest = store_preset(&st, &preset)?;
    preset_info(&st, &dest).ok_or_else(|| "Пресет сохранён, но не читается обратно".to_string())
}

#[tauri::command]
fn export_preset(title: String, uids: Vec<String>, state: State<'_, Mutex<AppState>>) -> Result<Option<String>, String> {
    let st = state.lock().unwrap();
    let preset = build_preset(&st, &title, &uids)?;
    let default_name = format!("{}_{}.dlpreset.json", st.game.key(), sanitize_file_name(&preset.title));
    let Some(dest) = rfd::FileDialog::new()
        .set_title("Сохранить пресет в файл")
        .add_filter("Пресет (*.json)", &["json"])
        .set_file_name(&default_name)
        .save_file()
    else {
        return Ok(None);
    };
    let json = serde_json::to_string_pretty(&preset).map_err(|e| e.to_string())?;
    fs::write(&dest, json).map_err(|e| format!("Не удалось записать пресет: {e}"))?;
    Ok(Some(dest.to_string_lossy().to_string()))
}

#[tauri::command]
fn import_preset(path: String, state: State<'_, Mutex<AppState>>) -> Result<PresetInfo, String> {
    let st = state.lock().unwrap();
    let text = fs::read_to_string(&path).map_err(|e| format!("Не удалось прочитать файл пресета: {e}"))?;
    let preset: Preset = serde_json::from_str(&text).map_err(|e| format!("Файл не похож на пресет: {e}"))?;
    validate_preset(&preset, st.game)?;
    let dest = store_preset(&st, &preset)?;
    preset_info(&st, &dest).ok_or_else(|| "Пресет импортирован, но не читается обратно".to_string())
}

#[tauri::command]
fn delete_preset(path: String, state: State<'_, Mutex<AppState>>) -> Result<(), String> {
    let st = state.lock().unwrap();
    let p = PathBuf::from(&path);
    let dir = st.presets_dir();
    if p.parent() != Some(dir.as_path()) {
        return Err("Удалять можно только пресеты из папки редактора".into());
    }
    fs::remove_file(&p).map_err(|e| format!("Не удалось удалить пресет: {e}"))
}

fn apply_preset_inner(st: &mut AppState, preset: &Preset) -> Result<PresetApplyResult, String> {
    validate_preset(preset, st.game)?;
    let view = st.view.clone().ok_or_else(|| "Сначала откройте сейв".to_string())?;
    if view.read_only {
        return Err("Сейв открыт только для чтения — пресет нельзя применить.".into());
    }
    let mut edits: Vec<FieldEdit> = Vec::new();
    let mut applied = 0usize;
    let mut skipped: Vec<String> = Vec::new();
    let mut used: Vec<bool> = vec![false; view.items.len()];
    for pi in &preset.items {
        // Find a matching item by internal identifier.
        let found = view
            .items
            .iter()
            .enumerate()
            .find(|(i, it)| !used[*i] && it.name == pi.name)
            .or_else(|| view.items.iter().enumerate().find(|(i, it)| !used[*i] && it.display_name == pi.display_name));
        let Some((idx, target)) = found else {
            skipped.push(format!("{} ({}) — нет в этом сейве", pi.display_name, pi.name));
            continue;
        };
        used[idx] = true;
        let mut item_edits = 0usize;
        for (key, value) in &pi.fields {
            let candidates: &[&str] = match key.as_str() {
                "quantity" => &["quantity", "amount"],
                "durability" => &["durability", "condition"],
                "level" => &["level"],
                "seed" => &["seed"],
                "repairs" => &["repairs"],
                _ => continue,
            };
            let field = candidates.iter().find_map(|c| target.editable.iter().find(|f| f.key == *c));
            let Some(field) = field else { continue };
            let clean = value.trim();
            if clean.is_empty() || clean == "—" {
                continue;
            }
            // Numeric sanity: skip non-numeric values (e.g. formatted stats).
            let parsed = clean.replace(',', ".");
            if parsed.parse::<f64>().is_err() {
                continue;
            }
            if field.kind == "int" && parsed.parse::<i64>().is_err() {
                // allow "99.0" style integers
                let Ok(f) = parsed.parse::<f64>() else { continue };
                if f.fract() != 0.0 {
                    continue;
                }
                edits.push(FieldEdit { uid: target.uid.clone(), key: field.key.clone(), value: format!("{}", f as i64) });
            } else {
                edits.push(FieldEdit { uid: target.uid.clone(), key: field.key.clone(), value: parsed });
            }
            item_edits += 1;
        }
        if item_edits > 0 {
            applied += 1;
        } else {
            skipped.push(format!("{} ({}) — нет редактируемых полей в этом сейве", pi.display_name, pi.name));
        }
    }
    if edits.is_empty() {
        return Err(format!(
            "Ни один предмет пресета не удалось применить. Пропущено: {}",
            if skipped.is_empty() { "нет".to_string() } else { skipped.join("; ") }
        ));
    }
    let req = ChangeRequest { item_edits: edits, ..Default::default() };
    let new_view = apply_changes_inner(st, &req)?;
    Ok(PresetApplyResult {
        view: new_view,
        applied,
        skipped: skipped.clone(),
        message: format!(
            "Пресет «{}» применён: {} предмет(ов) изменено; пропущено: {}",
            preset.title,
            applied,
            if skipped.is_empty() { "нет".to_string() } else { skipped.join("; ") }
        ),
    })
}

#[tauri::command]
fn apply_preset(path: String, state: State<'_, Mutex<AppState>>) -> Result<PresetApplyResult, String> {
    let mut st = state.lock().unwrap();
    let text = fs::read_to_string(&path).map_err(|e| format!("Не удалось прочитать пресет: {e}"))?;
    let preset: Preset = serde_json::from_str(&text).map_err(|e| format!("Некорректный пресет: {e}"))?;
    apply_preset_inner(&mut st, &preset)
}

// ---------------------------------------------------------------------------
// Commands: backups
// ---------------------------------------------------------------------------

#[tauri::command]
fn list_backups(state: State<'_, Mutex<AppState>>) -> Vec<BackupEntry> {
    let st = state.lock().unwrap();
    core_list_backups(&st.backups_dir())
}

#[tauri::command]
fn create_backup(note: String, state: State<'_, Mutex<AppState>>) -> Result<BackupEntry, String> {
    let st = state.lock().unwrap();
    let source = {
        let doc = st.doc.as_ref().ok_or_else(|| "Сначала откройте сейв".to_string())?;
        doc.source_path().to_path_buf()
    };
    let note = if note.trim().is_empty() { "ручной бэкап" } else { note.trim() };
    make_backup_for(&st, &source, note)
}

#[tauri::command]
fn restore_backup(path: String, state: State<'_, Mutex<AppState>>) -> Result<SaveView, String> {
    let mut st = state.lock().unwrap();
    let backup = PathBuf::from(&path);
    if !backup.is_file() {
        return Err("Файл бэкапа не найден".into());
    }
    let source = {
        let doc = st.doc.as_ref().ok_or_else(|| "Сначала откройте сейв, в который восстанавливаете бэкап".to_string())?;
        doc.source_path().to_path_buf()
    };
    let bytes = fs::read(&backup).map_err(|e| format!("Не удалось прочитать бэкап: {e}"))?;
    let mut safety = None;
    if source.is_file() && st.settings.auto_backup {
        safety = Some(make_backup_for(&st, &source, "авто: перед восстановлением бэкапа")?);
    }
    write_file_atomic(&source, &bytes)?;
    let mut view = open_path(&mut st, &source)?;
    view.status_note = format!(
        "Восстановлен бэкап {}.{}",
        backup.file_name().and_then(|s| s.to_str()).unwrap_or(""),
        match &safety {
            Some(b) => format!(" Текущий файл сохранён в бэкап {}.", b.file_name),
            None => String::new(),
        }
    );
    st.view = Some(view.clone());
    Ok(view)
}

#[tauri::command]
fn delete_backup(path: String, state: State<'_, Mutex<AppState>>) -> Result<(), String> {
    let st = state.lock().unwrap();
    let p = PathBuf::from(&path);
    let dir = st.backups_dir();
    if p.parent() != Some(dir.as_path()) {
        return Err("Удалять можно только бэкапы из папки редактора".into());
    }
    fs::remove_file(&p).map_err(|e| format!("Не удалось удалить бэкап: {e}"))?;
    let name = p.file_name().and_then(|s| s.to_str()).unwrap_or("").to_string();
    let _ = fs::remove_file(p.with_file_name(format!("{name}.note.txt")));
    Ok(())
}

#[tauri::command]
fn export_backup(path: String, state: State<'_, Mutex<AppState>>) -> Result<Option<String>, String> {
    let st = state.lock().unwrap();
    let src = PathBuf::from(&path);
    if !src.is_file() {
        return Err("Файл бэкапа не найден".into());
    }
    let default_name = src
        .file_name()
        .and_then(|s| s.to_str())
        .unwrap_or("backup.sav")
        .trim_end_matches(".bak")
        .to_string();
    let Some(dest) = rfd::FileDialog::new()
        .set_title("Сохранить бэкап как…")
        .add_filter("Сохранение (*.sav)", &["sav"])
        .set_file_name(&default_name)
        .save_file()
    else {
        return Ok(None);
    };
    let bytes = fs::read(&src).map_err(|e| e.to_string())?;
    write_file_atomic(&dest, &bytes)?;
    let _ = &st;
    Ok(Some(dest.to_string_lossy().to_string()))
}

// ---------------------------------------------------------------------------
// Commands: settings
// ---------------------------------------------------------------------------

#[tauri::command]
fn update_settings(settings: Settings, state: State<'_, Mutex<AppState>>) -> Result<Settings, String> {
    let mut st = state.lock().unwrap();
    let mut s = settings;
    if s.max_backups < 1 {
        s.max_backups = 1;
    }
    if s.max_backups > 500 {
        s.max_backups = 500;
    }
    if s.backup_dir.as_ref().map(|d| d.trim().is_empty()).unwrap_or(false) {
        s.backup_dir = None;
    }
    if s.cover_path.as_ref().map(|d| d.trim().is_empty()).unwrap_or(false) {
        s.cover_path = None;
    }
    save_settings(&st.settings_path, &s)?;
    st.settings = s.clone();
    st.install = detect_install(&st.profile, st.settings.game_path.as_deref());
    st.dl1_loc = load_dl1_loc(st.game, &st.install);
    Ok(s)
}

#[tauri::command]
fn item_catalog(state: State<'_, Mutex<AppState>>) -> Vec<CatalogTab> {
    let st = state.lock().unwrap();
    if st.game == GameId::Dl1 {
        return Vec::new();
    }
    dl_formats::dl_ids()
        .into_iter()
        .map(|t| CatalogTab { tab: t.filename, ids: t.ids })
        .collect()
}

#[tauri::command]
fn dl1_item_options(state: State<'_, Mutex<AppState>>) -> Dl1ItemOptions {
    let st = state.lock().unwrap();
    let Some(loc) = st.dl1_loc.as_ref() else {
        return Dl1ItemOptions::default();
    };
    let catalog = loc
        .item_catalog
        .iter()
        .map(|p| Dl1CatalogItem {
            id: p.id,
            internal: p.internal.clone(),
            name_ru: p.name_ru.clone(),
            name_en: p.name_en.clone(),
            category: p.category.clone(),
        })
        .collect();
    let ammo = loc
        .ammo
        .iter()
        .map(|p| Dl1CatalogItem {
            id: p.id,
            internal: p.internal.clone(),
            name_ru: p.name_ru.clone(),
            name_en: p.name_en.clone(),
            category: p.category.clone(),
        })
        .collect();
    let craftplans = loc
        .craftplans
        .iter()
        .map(|c| Dl1NamedOption {
            internal: c.internal.clone(),
            name_ru: c.name_ru.clone(),
            name_en: c.name_en.clone(),
        })
        .collect();
    let upgrades = loc
        .upgrades
        .iter()
        .map(|u| Dl1NamedOption {
            internal: u.internal.clone(),
            name_ru: u.name_ru.clone(),
            name_en: u.name_en.clone(),
        })
        .collect();
    Dl1ItemOptions { available: true, catalog, craftplans, upgrades, ammo }
}

// ---------------------------------------------------------------------------
// App builder
// ---------------------------------------------------------------------------

pub fn builder(game: GameId) -> tauri::Builder<tauri::Wry> {
    tauri::Builder::default()
        .manage(Mutex::new(AppState::new(game)))
        .invoke_handler(tauri::generate_handler![
            bootstrap,
            get_cover,
            cover_candidates_list,
            pick_file,
            pick_save_path,
            pick_export_path,
            pick_folder,
            list_slots,
            swap_slots,
            open_save,
            close_save,
            apply_changes,
            save_overwrite,
            save_as,
            install_slot,
            set_save_label,
            get_profiles,
            save_profile,
            set_active_profile,
            delete_profile,
            detect_steam_profile,
            render_export,
            export_list,
            list_presets,
            save_preset,
            export_preset,
            import_preset,
            delete_preset,
            apply_preset,
            list_backups,
            create_backup,
            restore_backup,
            delete_backup,
            export_backup,
            update_settings,
            item_catalog,
            dl1_item_options,
        ])
}

// ---------------------------------------------------------------------------
// Tests (run with DL_TEST_SAVE_* env vars pointing at real saves to enable)
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_dir(tag: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("dlfamily-apptest-{}-{}", std::process::id(), tag));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn test_state(game: GameId, tag: &str) -> AppState {
        let prof = profile(game);
        let data_dir = temp_dir(tag);
        let settings = Settings { auto_backup: true, max_backups: 3, ..Settings::default() };
        let settings_path = data_dir.join("settings.json");
        let install = detect_install(&prof, None);
        let labels_path = data_dir.join("labels.json");
        let labels = load_labels(&labels_path);
        let profiles_path = data_dir.join("profiles.json");
        let profiles = ProfilesFile {
            active: "tester".into(),
            profiles: vec![UserProfile {
                id: "tester".into(),
                name: "Тестер".into(),
                steam_id: "76561198000000001".into(),
                github: "tester".into(),
            }],
        };
        AppState {
            game,
            profile: prof,
            data_dir,
            settings_path,
            settings,
            install,
            doc: None,
            view: None,
            labels_path,
            labels,
            label: SaveLabel::default(),
            profiles_path,
            profiles,
            dl1_loc: None,
        }
    }

    fn copy_save(env_key: &str, dir: &Path, name: &str) -> Option<PathBuf> {
        let Ok(src) = std::env::var(env_key) else {
            eprintln!("skip: {env_key} is not set");
            return None;
        };
        let src = PathBuf::from(src);
        if !src.is_file() {
            eprintln!("skip: {env_key} points to a missing file");
            return None;
        }
        let dst = dir.join(name);
        fs::copy(&src, &dst).unwrap();
        Some(dst)
    }

    fn edit_field(view: &SaveView, key: &str) -> (String, String, String) {
        for it in &view.items {
            if let Some(f) = it.editable.iter().find(|f| f.key == key) {
                return (it.uid.clone(), key.to_string(), f.value.clone());
            }
        }
        panic!("no editable field {key} in save");
    }

    /// Re-gzip a real save with its version marker replaced (same byte length),
    /// producing a genuine save of an "unknown/newer build".
    fn rewrite_version_marker(src: &Path, dst: &Path, from: &str, to: &str) {
        use flate2::read::GzDecoder;
        use flate2::write::GzEncoder;
        use flate2::Compression;
        use std::io::{Read, Write};
        assert_eq!(from.len(), to.len(), "version markers must have equal length");
        let raw = fs::read(src).unwrap();
        let mut inner = Vec::new();
        GzDecoder::new(&raw[..]).read_to_end(&mut inner).expect("gunzip save");
        let pos = inner
            .windows(from.len())
            .position(|w| w == from.as_bytes())
            .unwrap_or_else(|| panic!("version marker {from} not found in {}", src.display()));
        inner[pos..pos + to.len()].copy_from_slice(to.as_bytes());
        let mut enc = GzEncoder::new(Vec::new(), Compression::default());
        enc.write_all(&inner).unwrap();
        fs::write(dst, enc.finish().unwrap()).unwrap();
    }

    fn check_exports(view: &SaveView) {
        let all_fields: Vec<String> = ["name", "type", "rarity", "damage", "durability", "armor", "quantity", "level", "repairs", "sockets", "seed", "id"]
            .iter().map(|s| s.to_string()).collect();
        for lang in ["ru", "en"] {
            for format in ["lines", "comma"] {
                let req = ExportRequest {
                    item_uids: view.items.iter().map(|i| i.uid.clone()).collect(),
                    fields: all_fields.clone(),
                    language: lang.into(),
                    format: format.into(),
                };
                let selected = selected_items(view, &req);
                assert_eq!(selected.len(), view.items.len());
                let text = render_item_list(&selected, &req);
                assert!(!text.trim().is_empty());
                if format == "lines" {
                    assert!(text.contains("\n\n"), "lines format must separate items with a blank line");
                    assert!(text.contains(": "), "lines format must contain 'Field: value'");
                } else {
                    // Every item is one line: the number of non-empty lines equals the number of items.
                    let non_empty = text.lines().filter(|l| !l.trim().is_empty()).count();
                    assert_eq!(non_empty, view.items.len(), "comma format must be one line per item");
                    let first_line = text.lines().next().unwrap();
                    assert!(first_line.contains(", "), "comma format must separate fields with ', '");
                }
                if lang == "ru" {
                    assert!(text.contains("Название") || text.contains("Тип"), "ru labels expected");
                } else {
                    assert!(text.contains("Name") || text.contains("Type"), "en labels expected");
                }
            }
        }
    }

    #[test]
    fn dl1_full_app_flow() {
        let dir = temp_dir("dl1-flow");
        let Some(save) = copy_save("DL_TEST_SAVE_DL1", &dir, "save_coop_0.sav") else { return; };
        let mut st = test_state(GameId::Dl1, "dl1-state");
        let view = open_path(&mut st, &save).expect("open dl1 save");
        assert!(view.version_status == "supported" && !view.read_only);
        assert!(view.can_add_item);
        assert!(view.items.len() > 20);
        check_exports(&view);

        let orig_health = view.globals.iter().find(|g| g.key == "health").expect("health global").value.clone();
        let new_health = (orig_health.parse::<i64>().unwrap_or(100) + 111).to_string();
        let (uid, key, orig_q) = edit_field(&view, "quantity");
        let new_q = (orig_q.parse::<i64>().unwrap_or(0) + 7).to_string();
        let before_count = view.items.len();
        let skill = view.skills.iter().find(|s| s.editable).expect("editable dl1 skill").clone();
        let new_points = if skill.points > 5 { skill.points - 2 } else { skill.points + 2 };

        // Apply edits: global + item + skill + duplicate + delete another item.
        let del_uid = view.items.iter().rev().find(|i| i.uid != uid).unwrap().uid.clone();
        let req = ChangeRequest {
            item_edits: vec![FieldEdit { uid: uid.clone(), key, value: new_q.clone() }],
            global_edits: vec![GlobalEdit { key: "health".into(), value: new_health.clone() }],
            skill_edits: vec![SkillEdit { uid: skill.uid.clone(), points: new_points }],
            delete_uids: vec![del_uid.clone()],
            duplicate_uids: vec![uid.clone()],
            ..Default::default()
        };
        let v2 = apply_changes_inner(&mut st, &req).expect("apply changes");
        assert_eq!(v2.items.len(), before_count); // +1 duplicate, -1 delete
        assert!(!v2.items.iter().any(|i| i.uid == del_uid));
        assert_eq!(v2.globals.iter().find(|g| g.key == "health").unwrap().value, new_health);
        assert_eq!(v2.skills.iter().find(|s| s.uid == skill.uid).unwrap().points, new_points);

        // Simulate save_overwrite: backup original, write new bytes.
        assert!(st.settings.auto_backup);
        let backup = make_backup_for(&st, &save, "авто: перед записью").expect("backup");
        assert!(Path::new(&backup.path).is_file());
        let bytes = st.doc.as_ref().unwrap().to_save_bytes().expect("dl1 repack");
        write_file_atomic(&save, &bytes).expect("write");
        let backups = core_list_backups(&st.backups_dir());
        assert_eq!(backups.len(), 1);

        // Reopen from disk: edits and structure survive.
        let v3 = open_path(&mut st, &save).expect("reopen after save");
        assert_eq!(v3.globals.iter().find(|g| g.key == "health").unwrap().value, new_health);
        assert_eq!(v3.items.len(), before_count);
        let q_after: Vec<&ItemView> = v3.items.iter().filter(|i| i.name == view.items.iter().find(|x| x.uid == uid).unwrap().name).collect();
        assert!(q_after.iter().any(|i| i.editable.iter().any(|f| f.key == "quantity" && f.value == new_q)), "quantity edit must survive");
        assert_eq!(v3.skills.iter().find(|s| s.uid == skill.uid).unwrap().points, new_points, "dl1 skill edit must survive");

        // Restore backup: original content comes back.
        let restore_backup_note = make_backup_for(&st, &save, "авто: перед восстановлением").expect("pre-restore backup");
        assert!(Path::new(&restore_backup_note.path).is_file());
        fs::copy(&backup.path, &save).unwrap();
        let v4 = open_path(&mut st, &save).expect("reopen restored");
        assert_eq!(v4.globals.iter().find(|g| g.key == "health").unwrap().value, orig_health);
        assert_eq!(core_list_backups(&st.backups_dir()).len(), 2);

        // Preset: build from the edited state, apply to a fresh copy of the same save.
        let v5 = apply_changes_inner(&mut st, &ChangeRequest { item_edits: vec![FieldEdit { uid: uid.clone(), key: "quantity".into(), value: new_q.clone() }], ..Default::default() }).unwrap();
        assert_eq!(v5.globals.iter().find(|g| g.key == "health").unwrap().value, orig_health);
        let preset = build_preset(&st, "Тест", &[]).expect("build preset");
        assert_eq!(preset.game, st.profile.game.key());
        assert_eq!(preset.items.len(), v5.items.len());
        assert!(validate_preset(&preset, GameId::Dl2).is_err(), "DL1 preset must be rejected for DL2");

        let save2 = dir.join("second.sav");
        fs::copy(std::env::var("DL_TEST_SAVE_DL1").unwrap(), &save2).unwrap();
        let mut st2 = test_state(GameId::Dl1, "dl1-state2");
        let fv = open_path(&mut st2, &save2).unwrap();
        let fcount = fv.items.len();
        let res = apply_preset_inner(&mut st2, &preset).expect("apply preset");
        assert!(res.applied > 0);
        assert_eq!(res.view.items.len(), fcount);
        let target_name = view.items.iter().find(|x| x.uid == uid).unwrap().name.clone();
        assert!(res.view.items.iter().filter(|i| i.name == target_name).any(|i| i.editable.iter().any(|f| f.key == "quantity" && f.value == new_q)));
        // The fresh save's health must be untouched by an item preset.
        assert_eq!(res.view.globals.iter().find(|g| g.key == "health").unwrap().value, orig_health);

        // Stored preset round-trip through disk.
        let path = store_preset(&st2, &preset).expect("store preset");
        let info = preset_info(&st2, &path).expect("preset info");
        assert!(info.valid);
        let raw = fs::read_to_string(&path).unwrap();
        let parsed: Preset = serde_json::from_str(&raw).unwrap();
        assert_eq!(parsed.title, "Тест");
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn dl2_full_app_flow() {
        let dir = temp_dir("dl2-flow");
        let Some(save) = copy_save("DL_TEST_SAVE_DL2", &dir, "save_main_2.sav") else { return; };
        let mut st = test_state(GameId::Dl2, "dl2-state");
        let view = open_path(&mut st, &save).expect("open dl2 save");
        assert!(view.version_status == "supported" && !view.read_only, "DL2 version must be supported: {} {}", view.game_version, view.version_status);
        assert!(!view.can_add_item);
        assert!(view.items.len() > 5);
        check_exports(&view);

        let (uid, key, orig_a) = edit_field(&view, "amount");
        let new_a = (orig_a.parse::<u32>().unwrap() + 3).to_string();
        let skill = view.skills.iter().find(|s| s.editable).expect("editable skill").clone();
        let new_points = if skill.points > 5 { skill.points - 3 } else { skill.points + 3 };

        let req = ChangeRequest {
            item_edits: vec![FieldEdit { uid: uid.clone(), key, value: new_a.clone() }],
            skill_edits: vec![SkillEdit { uid: skill.uid.clone(), points: new_points }],
            ..Default::default()
        };
        let v2 = apply_changes_inner(&mut st, &req).expect("apply dl2 changes");
        assert_eq!(v2.items.iter().find(|i| i.uid == uid).unwrap().editable.iter().find(|f| f.key == "amount").unwrap().value, new_a);
        assert_eq!(v2.skills.iter().find(|s| s.uid == skill.uid).unwrap().points, new_points);

        // Duplicate and multi-delete must be rejected for DL2.
        assert!(apply_changes_inner(&mut st, &ChangeRequest { duplicate_uids: vec![uid.clone()], ..Default::default() }).is_err());
        let two: Vec<String> = v2.items.iter().take(2).map(|i| i.uid.clone()).collect();
        assert!(apply_changes_inner(&mut st, &ChangeRequest { delete_uids: two, ..Default::default() }).is_err());

        // Save with backup, reopen, verify persistence.
        let backup = make_backup_for(&st, &save, "авто: перед записью").expect("backup");
        assert!(Path::new(&backup.path).is_file());
        write_file_atomic(&save, &st.doc.as_ref().unwrap().to_save_bytes().unwrap()).unwrap();
        let v3 = open_path(&mut st, &save).expect("reopen dl2");
        assert_eq!(v3.items.iter().find(|i| i.uid == uid).unwrap().editable.iter().find(|f| f.key == "amount").unwrap().value, new_a);
        assert_eq!(v3.skills.iter().find(|s| s.uid == skill.uid).unwrap().points, new_points);

        // Delete exactly one item (fixed slots), save, reopen.
        let before = v3.items.len();
        // Prefer row:0:0; if this save layout refuses it, try other slots until one is safe.
        let mut candidates = vec!["row:0:0".to_string()];
        candidates.extend(v3.items.iter().map(|i| i.uid.clone()));
        candidates.dedup();
        let mut deleted = None;
        let mut last_err = String::new();
        for cand in candidates {
            match apply_changes_inner(&mut st, &ChangeRequest { delete_uids: vec![cand], ..Default::default() }) {
                Ok(v) => {
                    deleted = Some(v);
                    break;
                }
                Err(e) => {
                    last_err = e;
                    assert!(st.view.is_some(), "failed DL2 delete must keep the view");
                }
            }
        }
        let v4 = deleted.unwrap_or_else(|| panic!("no safely deletable DL2 item (last error: {last_err})"));
        assert_eq!(v4.items.len(), before - 1);
        write_file_atomic(&save, &st.doc.as_ref().unwrap().to_save_bytes().unwrap()).unwrap();
        let v5 = open_path(&mut st, &save).expect("reopen after delete");
        assert_eq!(v5.items.len(), before - 1);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn beast_full_app_flow() {
        let dir = temp_dir("beast-flow");
        let Some(save) = copy_save("DL_TEST_SAVE_BEAST", &dir, "save_ft_0.sav") else { return; };
        let mut st = test_state(GameId::Beast, "beast-state");
        let view = open_path(&mut st, &save).expect("open beast save");
        assert!(view.version_status == "supported" && !view.read_only, "Beast version must be supported: {} {}", view.game_version, view.version_status);
        assert!(view.game_version.contains("DLTB_Patch"));
        check_exports(&view);

        let (uid, key, _orig) = edit_field(&view, "durability");
        let new_d = "37.5".to_string();
        let v2 = apply_changes_inner(&mut st, &ChangeRequest {
            item_edits: vec![FieldEdit { uid: uid.clone(), key, value: new_d.clone() }],
            ..Default::default()
        }).expect("apply beast edit");
        let got: f32 = v2.items.iter().find(|i| i.uid == uid).unwrap().editable.iter().find(|f| f.key == "durability").unwrap().value.parse().unwrap();
        assert!((got - 37.5).abs() < 0.05);

        let _backup = make_backup_for(&st, &save, "авто: перед записью").expect("backup");
        write_file_atomic(&save, &st.doc.as_ref().unwrap().to_save_bytes().unwrap()).unwrap();
        let v3 = open_path(&mut st, &save).expect("reopen beast");
        let got2: f32 = v3.items.iter().find(|i| i.uid == uid && !i.name.is_empty()).map(|i| i.editable.iter().find(|f| f.key == "durability").map(|f| f.value.parse::<f32>().unwrap_or(-1.0)).unwrap_or(-1.0)).unwrap_or(-1.0);
        // item uids may shift only on delete; here none happened, so same uid and value
        assert!((got2 - 37.5).abs() < 0.05, "durability must survive reopen, got {got2}");

        // Preset from Beast must be rejected for DL2 and accepted for Beast.
        let preset = build_preset(&st, "Beast", &[]).expect("beast preset");
        assert!(validate_preset(&preset, GameId::Dl2).is_err());
        assert!(validate_preset(&preset, GameId::Beast).is_ok());
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn robustness_broken_foreign_cyrillic_readonly() {
        let dir = temp_dir("robust");
        // Cyrillic directory and file name.
        let cyr_dir = dir.join("Папка с кириллицей");
        fs::create_dir_all(&cyr_dir).unwrap();

        // 1) Broken / garbage file must be rejected with a readable error, not a panic.
        let broken = cyr_dir.join("битый сейв.sav");
        fs::write(&broken, b"not a dying light save at all 1234567890").unwrap();
        for game in [GameId::Dl1, GameId::Dl2, GameId::Beast] {
            let mut st = test_state(game, &format!("broken-{:?}", game));
            let err = open_path(&mut st, &broken).expect_err("garbage must not open");
            eprintln!("garbage {}: {}", game.key(), err);
            assert!(!err.is_empty());
            assert!(st.view.is_none());
        }

        // 2) Foreign save: a real save of another game must be rejected by every other editor.
        let envs = [("DL_TEST_SAVE_DL1", GameId::Dl1), ("DL_TEST_SAVE_DL2", GameId::Dl2), ("DL_TEST_SAVE_BEAST", GameId::Beast)];
        let mut real: Vec<(GameId, std::path::PathBuf)> = Vec::new();
        for (k, g) in envs {
            if let Ok(v) = std::env::var(k) {
                if std::path::Path::new(&v).is_file() {
                    real.push((g, std::path::PathBuf::from(v)));
                }
            }
        }
        if real.is_empty() {
            eprintln!("skip foreign-save/read-only checks: DL_TEST_SAVE_* is not set");
            let _ = fs::remove_dir_all(&dir);
            return;
        }
        for (save_game, path) in &real {
            for (editor_game, _) in &real {
                if save_game == editor_game {
                    continue;
                }
                let mut st = test_state(*editor_game, &format!("foreign-{}-{}", save_game.key(), editor_game.key()));
                let res = open_path(&mut st, path);
                eprintln!("{} save in {} editor -> {:?}", save_game.key(), editor_game.key(), res.as_ref().map(|v| (v.game_version.clone(), v.version_status.clone())));
                assert!(res.is_err(), "{} save must not open in {} editor", save_game.key(), editor_game.key());
            }
        }

        // 3) Cyrillic path: full edit + save + reopen for each available game.
        for (game, src) in &real {
            let dst_dir = cyr_dir.join(game.key());
            fs::create_dir_all(&dst_dir).unwrap();
            let dst = dst_dir.join("сохранение — копия.sav");
            fs::copy(src, &dst).unwrap();
            let mut st = test_state(*game, &format!("cyr-{}", game.key()));
            let view = open_path(&mut st, &dst).unwrap_or_else(|e| panic!("open cyrillic {}: {e}", game.key()));
            assert!(!view.read_only || *game == GameId::Dl1 && view.version_status != "supported");
            let (uid, key, val) = if *game == GameId::Dl1 {
                edit_field(&view, "quantity")
            } else {
                edit_field(&view, "amount")
            };
            let new_val = (val.parse::<i64>().unwrap_or(0) + 5).max(1).to_string();
            let v2 = apply_changes_inner(&mut st, &ChangeRequest { item_edits: vec![FieldEdit { uid: uid.clone(), key: key.clone(), value: new_val.clone() }], ..Default::default() }).expect("apply cyr edit");
            assert!(v2.items.iter().find(|i| i.uid == uid).unwrap().editable.iter().any(|f| f.key == key && f.value == new_val));
            let backup = make_backup_for(&st, &dst, "авто: перед записью").unwrap();
            assert!(Path::new(&backup.path).is_file());
            write_file_atomic(&dst, &st.doc.as_ref().unwrap().to_save_bytes().unwrap()).unwrap();
            let v3 = open_path(&mut st, &dst).unwrap();
            assert!(v3.items.iter().any(|i| i.uid == uid && i.editable.iter().any(|f| f.key == key && f.value == new_val)), "cyrillic path edit must persist ({} save)", game.key());
        }

        // 4) Unknown/newer build: a real save with a different version marker opens read-only,
        //    blocks edits, writing and presets, but Item List export still works.
        let unknown_cases = [
            (GameId::Dl2, "EVersion::Patch31_v142", "EVersion::Patch99_v999", "Patch99_v999"),
            (GameId::Beast, "EVersion::DLTB_Patch07_v220", "EVersion::DLTB_Patch99_v999", "DLTB_Patch99_v999"),
        ];
        for (game, from, to, expected) in unknown_cases {
            let Some((_, src)) = real.iter().find(|(g, _)| *g == game) else { continue };
            let dst = dir.join(format!("unknown_build_{}.sav", game.key()));
            rewrite_version_marker(src, &dst, from, to);
            let mut st = test_state(game, &format!("ro-{}", game.key()));
            let view = open_path(&mut st, &dst).unwrap_or_else(|e| panic!("unknown build {} must open read-only: {e}", game.key()));
            eprintln!("unknown build {}: game_version={} status={} read_only={}", game.key(), view.game_version, view.version_status, view.read_only);
            assert_eq!(view.game_version, expected);
            assert!(view.read_only && view.version_status == "read_only_newer");
            assert!(!view.items.is_empty(), "read-only save must still list items for Item List");
            let (uid, key, val) = if game == GameId::Dl2 { edit_field(&view, "amount") } else { edit_field(&view, "durability") };
            let err = apply_changes_inner(&mut st, &ChangeRequest { item_edits: vec![FieldEdit { uid, key, value: val }], ..Default::default() }).unwrap_err();
            assert!(err.contains("только для чтения"), "unexpected error: {err}");
            let preset = Preset { schema: 1, game: game.key().into(), title: "t".into(), created_at: "now".into(), items: vec![] };
            assert!(apply_preset_inner(&mut st, &preset).is_err());
            let req = ExportRequest { item_uids: view.items.iter().map(|i| i.uid.clone()).collect(), fields: vec!["name".into(), "type".into()], language: "ru".into(), format: "lines".into() };
            let selected = selected_items(st.view.as_ref().unwrap(), &req);
            assert!(!render_item_list(&selected, &req).trim().is_empty(), "Item List export must work in read-only mode");
        }

        // 5) Missing game: version is undetermined, editing stays allowed with a warning.
        for game in [GameId::Dl1, GameId::Dl2, GameId::Beast] {
            let Some((_, src)) = real.iter().find(|(g, _)| *g == game) else { continue };
            let dst = dir.join(format!("no_game_{}.sav", game.key()));
            fs::copy(src, &dst).unwrap();
            let mut st = test_state(game, &format!("nogame-{}", game.key()));
            st.install = detect::InstallInfo::default();
            let view = open_path(&mut st, &dst).unwrap_or_else(|e| panic!("{} save must open without installed game: {e}", game.key()));
            assert_eq!(view.supported_version, supported_display(game));
            assert!(!view.read_only, "{}: without installed game editing must stay allowed with a warning", game.key());
            assert!(view.warnings.iter().any(|w| w.contains("не найдена")), "{}: missing-game warning expected: {:?}", game.key(), view.warnings);
            if game == GameId::Dl1 {
                assert_eq!(view.game_version, "не определена");
                assert_eq!(view.version_status, "unknown");
            }
            eprintln!("missing game {}: supported={} your={} warnings={:?}", game.key(), view.supported_version, view.game_version, view.warnings);
        }
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn equipped_item_delete_manual_backup_and_low_disk_space() {
        let dir = temp_dir("extra");
        // Deleting an equipped item must work (with confirmation in the UI), persist and reopen.
        let envs = [("DL_TEST_SAVE_DL1", GameId::Dl1), ("DL_TEST_SAVE_DL2", GameId::Dl2), ("DL_TEST_SAVE_BEAST", GameId::Beast)];
        for (key, game) in envs {
            let Some(save) = copy_save(key, &dir, &format!("eq_{}.sav", game.key())) else { continue };
            let mut st = test_state(game, &format!("eq-{}", game.key()));
            let view = open_path(&mut st, &save).unwrap();

            // Manual backup with a note (the "Создать бэкап" button path).
            let manual = make_backup_for(&st, &save, "ручной бэкап: тест").expect("manual backup");
            assert!(Path::new(&manual.path).is_file());
            let listed = core_list_backups(&st.backups_dir());
            assert!(
                listed.iter().any(|b| b.note.contains("ручной бэкап") && Path::new(&b.path).is_file()),
                "{}: manual backup must be listed with its note",
                game.key()
            );

            // Equipped item: DL1 equipment slots. DL2/Beast delete is only safe for some
            // fixed slots (the parser re-checks every neighbour), so pick the first slot
            // the engine accepts; the transactional refusal is covered by unit checks.
            let before = view.items.len();
            let mut candidates: Vec<(String, String, String)> = Vec::new();
            if game == GameId::Dl1 {
                let target = view
                    .items
                    .iter()
                    .find(|i| i.group_label.contains("Экипировка") && !i.name.is_empty())
                    .or_else(|| view.items.iter().find(|i| i.group_label.contains("Экипировка")))
                    .or_else(|| view.items.first())
                    .expect("target item");
                candidates.push((target.uid.clone(), target.display_name.clone(), target.group_label.clone()));
            } else {
                // Prefer a non-first item of a multi-item group (first/last slots of a tab use
                // the fused chunk records and are refused transactionally on some saves).
                let mut seen: Vec<&str> = Vec::new();
                let mut ordered: Vec<&ItemView> = Vec::new();
                for it in &view.items {
                    if seen.last() == Some(&it.group_label.as_str()) {
                        ordered.push(it);
                    } else {
                        seen.push(&it.group_label);
                    }
                }
                for it in ordered.into_iter().chain(view.items.iter()) {
                    let key = (it.uid.clone(), it.display_name.clone(), it.group_label.clone());
                    if !candidates.contains(&key) {
                        candidates.push(key);
                    }
                }
            }
            let mut deleted: Option<(String, SaveView)> = None;
            let mut last_err = String::new();
            for (cand_uid, cand_name, cand_group) in candidates {
                match apply_changes_inner(&mut st, &ChangeRequest { delete_uids: vec![cand_uid.clone()], ..Default::default() }) {
                    Ok(after) => {
                        eprintln!("{}: deleted item {:?} ({}), group={}", game.key(), cand_name, cand_uid, cand_group);
                        deleted = Some((cand_uid, after));
                        break;
                    }
                    Err(e) => {
                        last_err = e;
                        assert!(st.view.is_some(), "{}: failed delete must keep the view", game.key());
                    }
                }
            }
            let (deleted_uid, after) = deleted.unwrap_or_else(|| panic!("{}: no safely deletable item found (last error: {last_err})", game.key()));
            eprintln!("{}: deleted uid {}", game.key(), deleted_uid);
            assert_eq!(after.items.len(), before - 1, "{}: exactly one item must be deleted", game.key());
            // uids are positional (slot path / row:index), so after removal a neighbour may
            // take the deleted uid; the item count and the reopen below prove persistence.
            let bytes = st.doc.as_ref().unwrap().to_save_bytes().unwrap();
            ensure_free_space(&save, (bytes.len() as u64) * 3).unwrap();
            write_file_atomic(&save, &bytes).unwrap();
            let reopened = open_path(&mut st, &save).unwrap_or_else(|e| panic!("{}: save after deleting equipped item must reopen: {e}", game.key()));
            assert_eq!(reopened.items.len(), before - 1, "{}: deletion must persist after reopen", game.key());
        }

        // Low disk space: the preflight refuses the write with a readable error and leaves the file intact.
        let dest = dir.join("low_disk.sav");
        fs::write(&dest, b"original-bytes").unwrap();
        let err = ensure_free_space(&dest, u64::MAX).expect_err("impossible size must be rejected");
        eprintln!("low disk error: {err}");
        assert!(err.contains("Недостаточно свободного места"), "unexpected error: {err}");
        assert!(err.contains("Файл не изменён"), "error must say the file is untouched: {err}");
        assert_eq!(fs::read(&dest).unwrap(), b"original-bytes");
        #[cfg(windows)]
        assert!(free_space_bytes(&dest).unwrap_or(0) > 0, "free space must be detectable on Windows");
        assert!(ensure_free_space(&dest, 1024).is_ok());
        // Writing to an impossible destination fails cleanly and never touches the existing file.
        let bad_dest = dest.join("sub").join("out.sav");
        assert!(write_file_atomic(&bad_dest, b"new").is_err());
        assert_eq!(fs::read(&dest).unwrap(), b"original-bytes");
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn environment_detection_and_covers() {
        if std::env::var("DL_TEST_ENV").is_err() {
            eprintln!("skip: DL_TEST_ENV is not set");
            return;
        }
        for game in [GameId::Dl1, GameId::Dl2, GameId::Beast] {
            let prof = profile(game);
            let inst = detect_install(&prof, None);
            assert!(inst.found, "game {:?} must be installed for this test", game);
            let disp = detect_installed_display(game, &inst);
            eprintln!("{:?}: installed={} exe={:?}", game, disp, inst.exe_version);
            assert!(disp.contains('.'), "installed display must contain exe version: {disp}");
            match find_cover(&prof, None) {
                Some(url) => assert!(url.starts_with("data:image/"), "cover must be a data URL: {}", &url[..url.len().min(40)]),
                None => eprintln!("{:?}: no cover from local sources -> theme fallback", game),
            }
        }
        // A bogus custom cover must be ignored (falls back to local sources or theme, never fails/panics).
        let prof = profile(GameId::Beast);
        let _ = find_cover(&prof, Some("C:\\definitely\\missing\\image.jpg"));
        eprintln!("supported display DL1: {}", supported_display(GameId::Dl1));
        assert!(supported_display(GameId::Dl2).contains("Patch31_v142"));
        assert!(supported_display(GameId::Beast).contains("DLTB_Patch07_v220"));
    }

    fn gunzip_file(path: &Path) -> Vec<u8> {
        use flate2::read::GzDecoder;
        use std::io::Read;
        let raw = fs::read(path).unwrap();
        let mut out = Vec::new();
        GzDecoder::new(&raw[..]).read_to_end(&mut out).expect("gunzip save");
        out
    }

    #[test]
    fn labels_embed_and_survive_restart() {
        let cases = [
            ("DL_TEST_SAVE_DL1", GameId::Dl1, "save_coop_0.sav"),
            ("DL_TEST_SAVE_DL2", GameId::Dl2, "save_main_0.sav"),
            ("DL_TEST_SAVE_BEAST", GameId::Beast, "save_ft_0.sav"),
        ];
        let mut ran = false;
        for (env_key, game, name) in cases {
            let dir = temp_dir(&format!("labels-{game:?}"));
            let Some(save) = copy_save(env_key, &dir, name) else { continue; };
            ran = true;
            let original_inner = gunzip_file(&save);
            let mut st = test_state(game, &format!("labels-state-{game:?}"));
            let _v0 = open_path(&mut st, &save).expect("open for label");
            let label = SaveLabel {
                name: "Мой сейв".into(),
                tags: vec!["основной".into(), "тест".into()],
                ..Default::default()
            };
            let normalized = SaveLabel {
                author: "Тестер".into(),
                author_id: "steam:76561198000000001".into(),
                ..label.normalized()
            };

            // Embed header-only metadata: payload bytes must remain identical.
            let res = set_save_label_inner(&mut st, &save, label.clone(), true).expect("embed label");
            assert!(res.embedded);
            assert!(res.backup.is_some());
            assert!(res.view.is_some());
            assert_eq!(dl_core::gzip_meta::read_meta_file(&save), Some(normalized.clone()));
            assert_eq!(gunzip_file(&save), original_inner, "embedding must not change decompressed save");

            // Simulate restart with a fresh data dir: the label comes from the file.
            let mut fresh = test_state(game, &format!("labels-fresh-{game:?}"));
            let v1 = open_path(&mut fresh, &save).expect("reopen fresh");
            assert_eq!(v1.label, normalized);
            assert!(v1.label_embedded);
            assert!(!v1.items.is_empty());

            // Local-only rename: disk still carries the embedded label.
            let local = SaveLabel { name: "Локальная".into(), tags: vec!["черновик".into()], ..Default::default() };
            let local_norm = SaveLabel {
                author: "Тестер".into(),
                author_id: "steam:76561198000000001".into(),
                ..local.normalized()
            };
            let res2 = set_save_label_inner(&mut st, &save, local.clone(), false).expect("local label");
            assert!(!res2.embedded);
            assert_eq!(res2.label, local_norm);
            assert_eq!(dl_core::gzip_meta::read_meta_file(&save), Some(normalized.clone()));
            let mut fresh2 = test_state(game, &format!("labels-fresh2-{game:?}"));
            assert_eq!(open_path(&mut fresh2, &save).unwrap().label, normalized);
            assert_eq!(
                set_save_label_inner(&mut st, &save, local.clone(), false).unwrap().label,
                local_norm
            );

            // Saving regenerated save bytes with the current label embeds the new label.
            let raw = st.doc.as_ref().unwrap().to_save_bytes().expect("serialize");
            let with_meta = dl_core::gzip_meta::write_meta(&raw, &local_norm).expect("write meta");
            write_file_atomic(&save, &with_meta).expect("write");
            let mut fresh3 = test_state(game, &format!("labels-fresh3-{game:?}"));
            let v3 = open_path(&mut fresh3, &save).expect("reopen after save");
            assert_eq!(v3.label, local_norm);
            assert!(v3.label_embedded);
            assert!(!v3.items.is_empty());

            // Clearing with embed removes the subfield and keeps the save readable.
            let cleared = set_save_label_inner(&mut st, &save, SaveLabel::default(), true).expect("clear");
            assert!(!cleared.embedded);
            assert!(dl_core::gzip_meta::read_meta_file(&save).is_none());
            let mut fresh4 = test_state(game, &format!("labels-fresh4-{game:?}"));
            let v4 = open_path(&mut fresh4, &save).expect("reopen after clear");
            assert!(v4.label.is_empty() && !v4.label_embedded);
            assert!(!v4.items.is_empty());
            let _ = fs::remove_dir_all(&dir);
        }
        if !ran {
            eprintln!("skip: no DL_TEST_SAVE_* env vars set");
        }
    }

    #[test]
    fn profiles_normalize_upsert_and_delete() {
        // Normalization of pasted Steam links/account IDs and GitHub handles.
        let p = UserProfile {
            id: "".into(),
            name: "  Skeltx  ".into(),
            steam_id: "https://steamcommunity.com/profiles/76561198000000001/".into(),
            github: "@Skeltx".into(),
        }
        .normalized();
        assert_eq!(p.name, "Skeltx");
        assert_eq!(p.steam_id, "76561198000000001");
        assert_eq!(p.github, "Skeltx");
        assert_eq!(p.author_id(), "steam:76561198000000001");
        let by_account = UserProfile { steam_id: "39734273".into(), ..Default::default() }.normalized();
        assert_eq!(by_account.steam_id, "76561198000000001");
        let gh_only = UserProfile { name: "Gh".into(), github: "github.com/someone/".into(), ..Default::default() }.normalized();
        assert_eq!(gh_only.github, "someone");
        assert_eq!(gh_only.author_id(), "github:someone");

        // CRUD through inner helpers (temp store, not the user's real profiles).
        let mut st = test_state(GameId::Dl1, "profiles-state");
        assert_eq!(st.profiles.active, "tester");
        let saved = save_profile_inner(
            &mut st,
            UserProfile { id: "".into(), name: "Второй".into(), steam_id: "76561198000000002".into(), github: "".into() },
        )
        .expect("create profile");
        assert_eq!(saved.profiles.len(), 2);
        let new_id = saved.active.clone();
        assert_ne!(new_id, "tester", "newly created profile becomes active");
        assert!(load_profiles(&st.profiles_path).profiles.iter().any(|p| p.id == new_id));
        assert!(save_profile_inner(&mut st, UserProfile { id: new_id.clone(), name: "  ".into(), ..Default::default() }).is_err());
        // Editing keeps the profile active.
        let edited = save_profile_inner(&mut st, UserProfile { id: new_id.clone(), name: "Второй (изм.)".into(), ..Default::default() }).unwrap();
        assert_eq!(edited.active, new_id);
        assert_eq!(edited.profiles.iter().find(|p| p.id == new_id).unwrap().name, "Второй (изм.)");
        // Switching active and deleting.
        let switched = set_active_profile_inner(&mut st, "tester").unwrap();
        assert_eq!(switched.active, "tester");
        assert!(set_active_profile_inner(&mut st, "missing").is_err());
        let after_delete = delete_profile_inner(&mut st, &new_id).unwrap();
        assert_eq!(after_delete.profiles.len(), 1);
        assert!(delete_profile_inner(&mut st, "tester").is_err(), "last profile cannot be deleted");
        // ensure_default_profile seeds from a detected Steam account.
        let mut fresh = ProfilesFile::default();
        assert!(ensure_default_profile(
            &mut fresh,
            Some(("76561199490998992".into(), "Skeltx".into()))
        ));
        assert_eq!(fresh.active_profile().unwrap().name, "Skeltx");
        assert_eq!(fresh.active_profile().unwrap().steam_id, "76561199490998992");
        let mut no_steam = ProfilesFile::default();
        ensure_default_profile(&mut no_steam, None);
        assert_eq!(no_steam.active_profile().unwrap().name, "Игрок");
    }

    #[test]
    fn swap_slots_swaps_files_labels_and_makes_backups() {
        let dir = temp_dir("swap-slots");
        let a = dir.join("save_coop_0.sav");
        let b = dir.join("save_coop_1.sav");
        let mut bytes_a = vec![0x1f, 0x8b, 0x08, 0x00];
        bytes_a.extend_from_slice(b"slot-A");
        let mut bytes_b = vec![0x1f, 0x8b, 0x08, 0x00];
        bytes_b.extend_from_slice(b"slot-B");
        fs::write(&a, &bytes_a).unwrap();
        fs::write(&b, &bytes_b).unwrap();

        let mut st = test_state(GameId::Dl1, "swap-state");
        st.labels.insert(label_key(&a), SaveLabel { name: "A".into(), ..Default::default() });
        st.labels.insert(label_key(&b), SaveLabel { name: "B".into(), ..Default::default() });

        let res = swap_slots_inner(&mut st, &a, &b).expect("swap slots");
        assert!(res.view.is_none());
        assert_eq!(fs::read(&a).unwrap(), bytes_b, "slot A gets B's content");
        assert_eq!(fs::read(&b).unwrap(), bytes_a, "slot B gets A's content");
        assert_eq!(st.labels.get(&label_key(&a)).unwrap().name, "B", "label follows content");
        assert_eq!(st.labels.get(&label_key(&b)).unwrap().name, "A", "label follows content");
        assert_eq!(core_list_backups(&st.backups_dir()).len(), 2, "both slots backed up");
        let reloaded = load_labels(&st.labels_path);
        assert_eq!(reloaded.get(&label_key(&a)).unwrap().name, "B");

        // Same slot and non-sav files are rejected without touching data.
        assert!(swap_slots_inner(&mut st, &a, &a).is_err());
        let c = dir.join("note.txt");
        fs::write(&c, b"x").unwrap();
        assert!(swap_slots_inner(&mut st, &a, &c).is_err());
        let missing = dir.join("missing.sav");
        assert!(swap_slots_inner(&mut st, &a, &missing).is_err());
        assert_eq!(fs::read(&a).unwrap(), bytes_b, "failed swaps leave files intact");
    }

    #[test]
    fn dl1_cosmetics_apply_and_persist() {
        let dir = temp_dir("dl1-cosmetics");
        let Some(save) = copy_save("DL_TEST_SAVE_DL1", &dir, "save_coop_0.sav") else { return; };
        let Ok(game_dir) = std::env::var("DL1_GAME_DIR") else {
            eprintln!("skip: DL1_GAME_DIR is not set");
            return;
        };
        let loc = Dl1Loc::load(Path::new(&game_dir)).expect("load localization from game paks");
        let mut st = test_state(GameId::Dl1, "cosmetics-state");
        st.dl1_loc = Some(Arc::new(loc));

        let view = open_path(&mut st, &save).expect("open dl1 save");
        let player_count = view.cosmetics.iter().filter(|c| c.kind == "player").count();
        let vehicle_count = view.cosmetics.iter().filter(|c| c.kind == "vehicle").count();
        assert!(player_count >= 150, "player cosmetics: {player_count}");
        assert!(vehicle_count >= 95, "vehicle cosmetics: {vehicle_count}");

        let locked_player = view.cosmetics.iter().find(|c| c.kind == "player" && !c.unlocked).cloned();
        let unlocked_player = view.cosmetics.iter().find(|c| c.kind == "player" && c.unlocked).cloned();
        // Saves differ: some already unlock every buggy cosmetic. Toggle whatever state exists.
        let vehicle_target = view.cosmetics.iter().find(|c| c.kind == "vehicle").cloned().expect("a vehicle cosmetic");
        let vehicle_new = !vehicle_target.unlocked;

        let mut edits = Vec::new();
        if let Some(p) = &locked_player {
            edits.push(CosmeticEdit { uid: p.uid.clone(), unlocked: true });
        }
        if let Some(p) = &unlocked_player {
            edits.push(CosmeticEdit { uid: p.uid.clone(), unlocked: false });
        }
        edits.push(CosmeticEdit { uid: vehicle_target.uid.clone(), unlocked: vehicle_new });
        assert!(!edits.is_empty());
        let v2 = apply_changes_inner(&mut st, &ChangeRequest { cosmetic_edits: edits, ..Default::default() })
            .expect("apply cosmetic edits");
        if let Some(p) = &locked_player {
            assert!(v2.cosmetics.iter().find(|c| c.uid == p.uid).unwrap().unlocked, "locked player cosmetic unlocked");
        }
        if let Some(p) = &unlocked_player {
            assert!(!v2.cosmetics.iter().find(|c| c.uid == p.uid).unwrap().unlocked, "unlocked player cosmetic locked");
        }
        assert_eq!(v2.cosmetics.iter().find(|c| c.uid == vehicle_target.uid).unwrap().unlocked, vehicle_new);

        // Unknown uid is rejected.
        let bad = ChangeRequest {
            cosmetic_edits: vec![CosmeticEdit { uid: "cos:player:99999".into(), unlocked: true }],
            ..Default::default()
        };
        assert!(apply_changes_inner(&mut st, &bad).is_err());

        // Write the save and reopen: cosmetic changes must survive repacking.
        let bytes = st.doc.as_ref().unwrap().to_save_bytes().expect("dl1 repack");
        write_file_atomic(&save, &bytes).expect("write save");
        let v3 = open_path(&mut st, &save).expect("reopen after cosmetics save");
        if let Some(p) = &locked_player {
            assert!(v3.cosmetics.iter().find(|c| c.uid == p.uid).unwrap().unlocked, "unlock survived save");
        }
        if let Some(p) = &unlocked_player {
            assert!(!v3.cosmetics.iter().find(|c| c.uid == p.uid).unwrap().unlocked, "lock survived save");
        }
        assert_eq!(v3.cosmetics.iter().find(|c| c.uid == vehicle_target.uid).unwrap().unlocked, vehicle_new, "vehicle cosmetic change survived save");
        // Item/skill data still readable after the patch.
        assert!(v3.items.len() > 20);
    }
}
