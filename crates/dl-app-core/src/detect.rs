//! Detection of the locally installed game, its version, save folders and
//! cover art. Nothing here is bundled: covers and save slots are read from the
//! user's own machine at runtime.

use base64::Engine;
use dl_core::{GameId, GameProfile};
use std::fs;
use std::path::{Path, PathBuf};

#[derive(Clone, Debug, Default)]
pub struct InstallInfo {
    pub game_dir: Option<PathBuf>,
    pub exe: Option<PathBuf>,
    pub exe_version: Option<String>,
    pub build_id: Option<String>,
    pub library: Option<PathBuf>,
    pub found: bool,
}

pub fn exe_candidates(game: GameId) -> &'static [&'static str] {
    match game {
        GameId::Dl1 => &["DyingLightGame.exe"],
        GameId::Dl2 => &[
            "ph/work/bin/x64/DyingLightGame_x64_rwdi.exe",
            "DyingLightGame_x64_rwdi.exe",
            "DyingLightGame.exe",
        ],
        GameId::Beast => &[
            "ph_ft/work/bin/x64/DyingLightGame_TheBeast_x64_rwdi.exe",
            "ph/work/bin/x64/DyingLightGame_x64_rwdi.exe",
            "DyingLightGame_x64_rwdi.exe",
        ],
    }
}

pub fn normalize_exe_version(v: &str) -> String {
    let parts: Vec<&str> = v.split('.').collect();
    if parts.len() == 4 && parts[3] == "0" {
        parts[..3].join(".")
    } else {
        v.to_string()
    }
}

fn parse_kv_line(line: &str) -> Option<(String, String)> {
    // e.g.   "installdir"    "Dying Light"
    let line = line.trim();
    if !line.starts_with('"') {
        return None;
    }
    let mut parts = line.split('"');
    parts.next()?; // empty before first quote
    let key = parts.next()?.to_string();
    parts.next()?; // between key and value
    let val = parts.next()?.to_string();
    Some((key, val))
}

fn steam_library_folders(root: &Path) -> Vec<PathBuf> {
    let mut out = Vec::new();
    for rel in ["steamapps/libraryfolders.vdf", "config/libraryfolders.vdf"] {
        let p = root.join(rel);
        let Ok(text) = fs::read_to_string(&p) else { continue };
        for line in text.lines() {
            if let Some((k, v)) = parse_kv_line(line) {
                if k == "path" || k.parse::<u32>().is_ok() {
                    let pb = PathBuf::from(v.replace("\\\\", "\\"));
                    if pb.is_dir() {
                        out.push(pb);
                    }
                }
            }
        }
    }
    out
}

fn push_dir_unique(v: &mut Vec<PathBuf>, p: PathBuf) {
    if p.is_dir() && !v.iter().any(|x| x == &p) {
        v.push(p);
    }
}

pub fn steam_roots() -> Vec<PathBuf> {
    let mut roots: Vec<PathBuf> = Vec::new();
    if let Ok(pf86) = std::env::var("ProgramFiles(x86)") {
        push_dir_unique(&mut roots, PathBuf::from(&pf86).join("Steam"));
    }
    if let Ok(pf) = std::env::var("ProgramFiles") {
        push_dir_unique(&mut roots, PathBuf::from(&pf).join("Steam"));
    }
    for drive in ["C", "D", "E", "F", "G", "H"] {
        let base = format!("{drive}:\\");
        push_dir_unique(&mut roots, PathBuf::from(format!("{base}Steam")));
        push_dir_unique(&mut roots, PathBuf::from(format!("{base}SteamLibrary")));
        push_dir_unique(&mut roots, PathBuf::from(format!("{base}Games\\Steam")));
        push_dir_unique(&mut roots, PathBuf::from(format!("{base}Games\\SteamLibrary")));
    }
    // Expand library folders of every root we know (one extra level).
    let initial = roots.clone();
    let mut extra: Vec<PathBuf> = Vec::new();
    for r in &initial {
        for lib in steam_library_folders(r) {
            if !extra.iter().any(|x| x == &lib) && !initial.iter().any(|x| x == &lib) {
                extra.push(lib);
            }
        }
    }
    for e in extra {
        push_dir_unique(&mut roots, e);
    }
    roots
}

fn game_dir_for(profile: &GameProfile, lib: &Path) -> Option<(PathBuf, Option<String>)> {
    let acf = lib.join("steamapps").join(format!("appmanifest_{}.acf", profile.steam_app_id));
    if let Ok(text) = fs::read_to_string(&acf) {
        let mut install_dir: Option<String> = None;
        let mut build_id: Option<String> = None;
        for line in text.lines() {
            if let Some((k, v)) = parse_kv_line(line) {
                if k == "installdir" {
                    install_dir = Some(v);
                } else if k == "buildid" {
                    build_id = Some(v);
                }
            }
        }
        if let Some(dir) = install_dir {
            let p = lib.join("steamapps").join("common").join(dir);
            if p.is_dir() {
                return Some((p, build_id));
            }
        }
    }
    let fallback = lib.join("steamapps").join("common").join(&profile.game_install_dir);
    if fallback.is_dir() {
        return Some((fallback, None));
    }
    None
}

fn pick_exe(game: GameId, dir: &Path) -> Option<PathBuf> {
    for rel in exe_candidates(game) {
        let p = dir.join(rel);
        if p.is_file() {
            return Some(p);
        }
    }
    None
}

fn fill_from_dir(game: GameId, dir: &Path, build_id: Option<String>, library: Option<PathBuf>) -> InstallInfo {
    let exe = pick_exe(game, dir);
    let exe_version = exe.as_ref().and_then(|e| file_version(e)).map(|v| normalize_exe_version(&v));
    InstallInfo {
        game_dir: Some(dir.to_path_buf()),
        found: exe.is_some() || dir.is_dir(),
        exe,
        exe_version,
        build_id,
        library,
    }
}

pub fn detect_install(profile: &GameProfile, custom: Option<&str>) -> InstallInfo {
    if let Some(custom) = custom {
        let c = custom.trim();
        if !c.is_empty() {
            let p = PathBuf::from(c);
            if p.is_file() {
                let dir = p.parent().map(|d| d.to_path_buf());
                let mut info = InstallInfo {
                    game_dir: dir.clone(),
                    found: true,
                    exe: Some(p.clone()),
                    exe_version: file_version(&p).map(|v| normalize_exe_version(&v)),
                    build_id: None,
                    library: None,
                };
                if let Some(d) = dir {
                    if info.exe.is_none() {
                        info.exe = pick_exe(profile.game, &d);
                    }
                }
                return info;
            }
            if p.is_dir() {
                let mut info = fill_from_dir(profile.game, &p, None, None);
                info.found = true;
                return info;
            }
        }
    }
    for root in steam_roots() {
        let libs = {
            let mut v = vec![root.clone()];
            for l in steam_library_folders(&root) {
                if !v.contains(&l) {
                    v.push(l);
                }
            }
            v
        };
        for lib in libs {
            if let Some((dir, build)) = game_dir_for(profile, &lib) {
                return fill_from_dir(profile.game, &dir, build, Some(lib));
            }
        }
    }
    InstallInfo::default()
}

/// Ordered candidate cover images: user's own pick → Steam cache/grid → the
/// wallpaper extras shipped inside the installed game (if any).
fn push_image_unique(out: &mut Vec<PathBuf>, p: PathBuf) {
    if !p.is_file() || out.iter().any(|x| x == &p) {
        return;
    }
    if let Some(ext) = p.extension().and_then(|e| e.to_str()) {
        let e = ext.to_lowercase();
        if matches!(e.as_str(), "jpg" | "jpeg" | "png" | "webp" | "bmp" | "gif") {
            out.push(p);
        }
    }
}

pub fn cover_candidates(profile: &GameProfile, custom: Option<&str>, game_dir: Option<&Path>) -> Vec<PathBuf> {
    let mut out: Vec<PathBuf> = Vec::new();
    if let Some(c) = custom {
        let c = c.trim();
        if !c.is_empty() {
            push_image_unique(&mut out, PathBuf::from(c));
        }
    }
    let appid = profile.steam_app_id.to_string();
    for root in steam_roots() {
        for dir in [root.join("appcache").join("librarycache"), root.join("config").join("librarycache")] {
            if let Ok(rd) = fs::read_dir(&dir) {
                for ent in rd.flatten() {
                    let name = ent.file_name().to_string_lossy().to_lowercase();
                    if name.starts_with(&format!("{appid}_")) {
                        let p = ent.path();
                        let preferable = name.contains("library_hero") || name.contains("library_600x900") || name.contains("header");
                        if preferable {
                            push_image_unique(&mut out, p);
                        }
                    }
                }
            }
        }
        // Custom Steam grid art uploaded by the user.
        let userdata = root.join("userdata");
        if let Ok(rd) = fs::read_dir(&userdata) {
            for ent in rd.flatten() {
                let grid = ent.path().join("config").join("grid");
                if let Ok(g) = fs::read_dir(&grid) {
                    for f in g.flatten() {
                        let name = f.file_name().to_string_lossy().to_string();
                        if name.starts_with(&appid) {
                            push_image_unique(&mut out, f.path());
                        }
                    }
                }
            }
        }
    }
    if let Some(dir) = game_dir {
        let mut wallpapers: Vec<PathBuf> = Vec::new();
        collect_wallpapers(profile.game, dir, 0, &mut wallpapers);
        wallpapers.sort_by_key(|p| wallpaper_score(p));
        wallpapers.reverse();
        let mut added = 0;
        for p in wallpapers {
            let before = out.len();
            push_image_unique(&mut out, p);
            if out.len() > before {
                added += 1;
                if added >= 3 {
                    break;
                }
            }
        }
    }
    out
}

fn wallpaper_score(p: &Path) -> i64 {
    let s = p.to_string_lossy().to_lowercase();
    let mut score = 0i64;
    let ext = p.extension().and_then(|e| e.to_str()).unwrap_or("").to_lowercase();
    if matches!(ext.as_str(), "jpg" | "jpeg") {
        score += 40;
    }
    if s.contains("16x9") || s.contains("1920x1080") {
        score += 30;
    }
    if s.contains("9x16") {
        score -= 100;
    }
    if s.contains("wallpaper") {
        score += 20;
    }
    if s.contains("spotify") || s.contains("cover") {
        score -= 10;
    }
    score
}

fn collect_wallpapers(game: GameId, dir: &Path, depth: usize, out: &mut Vec<PathBuf>) {
    if depth > 4 || out.len() > 200 {
        return;
    }
    let Ok(rd) = fs::read_dir(dir) else { return };
    for ent in rd.flatten() {
        let p = ent.path();
        let name = ent.file_name().to_string_lossy().to_lowercase();
        if p.is_dir() {
            let skip = matches!(
                name.as_str(),
                "engine" | "games" | "ph" | "ph_ft" | "data" | "data0" | "data1" | "cache" | "dumps" | "third_party_licenses" | "custompaks" | "devtools"
            );
            if !skip {
                collect_wallpapers(game, &p, depth + 1, out);
            }
        } else {
            let ext = p.extension().and_then(|e| e.to_str()).unwrap_or("").to_lowercase();
            if !matches!(ext.as_str(), "jpg" | "jpeg" | "png") {
                continue;
            }
            let size = ent.metadata().map(|m| m.len()).unwrap_or(0);
            if size < 80_000 || size > 9_000_000 {
                continue;
            }
            let parent = p.parent().map(|d| d.to_string_lossy().to_lowercase()).unwrap_or_default();
            let is_wallpaper = name.contains("wallpaper") || parent.contains("wallpaper");
            let right_orientation = name.contains("16x9") || name.contains("1920x1080") || parent.contains("1920x1080") || parent.contains("1920x1200") || parent.contains("1280x720");
            let game_ok = match game {
                GameId::Dl1 => parent.contains("wallpaper"),
                GameId::Dl2 => is_wallpaper && right_orientation,
                GameId::Beast => is_wallpaper,
            };
            if game_ok && (is_wallpaper || right_orientation) {
                out.push(p);
            }
        }
    }
}

pub fn read_cover_data_url(path: &Path) -> Option<String> {
    let meta = fs::metadata(path).ok()?;
    if meta.len() == 0 || meta.len() > 9_000_000 {
        return None;
    }
    let ext = path.extension().and_then(|e| e.to_str()).unwrap_or("").to_lowercase();
    let mime = match ext.as_str() {
        "png" => "image/png",
        "webp" => "image/webp",
        "bmp" => "image/bmp",
        "gif" => "image/gif",
        _ => "image/jpeg",
    };
    let bytes = fs::read(path).ok()?;
    let b64 = base64::engine::general_purpose::STANDARD.encode(bytes);
    Some(format!("data:{mime};base64,{b64}"))
}

pub fn find_cover(profile: &GameProfile, custom: Option<&str>) -> Option<String> {
    let install = detect_install(profile, None);
    for p in cover_candidates(profile, custom, install.game_dir.as_deref()) {
        if let Some(url) = read_cover_data_url(&p) {
            return Some(url);
        }
    }
    None
}

/// Default save folders (Documents / OneDrive) for a game, if they exist.
pub fn document_save_dirs(game: GameId) -> Vec<PathBuf> {
    let mut out = Vec::new();
    let mut bases: Vec<PathBuf> = Vec::new();
    if let Ok(profile) = std::env::var("USERPROFILE") {
        let home = PathBuf::from(profile);
        bases.push(home.join("Documents"));
        if let Ok(rd) = fs::read_dir(&home) {
            for ent in rd.flatten() {
                let n = ent.file_name().to_string_lossy().to_lowercase();
                if n.starts_with("onedrive") {
                    bases.push(ent.path().join("Documents"));
                }
            }
        }
    }
    let rels: &[&str] = match game {
        GameId::Dl1 => &["DyingLight/out/save", "Dying Light/out/save"],
        GameId::Dl2 => &["dying light 2/out/save", "Dying Light 2/out/save"],
        GameId::Beast => &["dying light the beast/out/save", "Dying Light The Beast/out/save"],
    };
    for b in bases {
        for rel in rels {
            let p = b.join(rel);
            if p.is_dir() && !out.contains(&p) {
                out.push(p);
            }
        }
    }
    out
}

// ---------------------------------------------------------------------------
// Windows file version
// ---------------------------------------------------------------------------

#[cfg(windows)]
pub fn file_version(path: &Path) -> Option<String> {
    use std::os::windows::ffi::OsStrExt;
    use windows_sys::Win32::Storage::FileSystem::{
        GetFileVersionInfoSizeW, GetFileVersionInfoW, VerQueryValueW, VS_FIXEDFILEINFO,
    };
    let wide: Vec<u16> = path.as_os_str().encode_wide().chain(std::iter::once(0)).collect();
    unsafe {
        let mut handle: u32 = 0;
        let size = GetFileVersionInfoSizeW(wide.as_ptr(), &mut handle);
        if size == 0 {
            return None;
        }
        let mut buf = vec![0u8; size as usize];
        if GetFileVersionInfoW(wide.as_ptr(), 0, size, buf.as_mut_ptr() as *mut core::ffi::c_void) == 0 {
            return None;
        }
        let mut ptr: *mut core::ffi::c_void = std::ptr::null_mut();
        let mut len: u32 = 0;
        let root: Vec<u16> = "\\\0".encode_utf16().collect();
        if VerQueryValueW(
            buf.as_ptr() as *const core::ffi::c_void,
            root.as_ptr(),
            &mut ptr,
            &mut len,
        ) == 0
            || ptr.is_null()
        {
            return None;
        }
        let info = &*(ptr as *const VS_FIXEDFILEINFO);
        if info.dwSignature != 0xFEEF04BD {
            return None;
        }
        let ms = info.dwFileVersionMS;
        let ls = info.dwFileVersionLS;
        let major = (ms >> 16) & 0xFFFF;
        let minor = ms & 0xFFFF;
        let patch = (ls >> 16) & 0xFFFF;
        let build = ls & 0xFFFF;
        Some(format!("{major}.{minor}.{patch}.{build}"))
    }
}

#[cfg(not(windows))]
pub fn file_version(_path: &Path) -> Option<String> {
    None
}
