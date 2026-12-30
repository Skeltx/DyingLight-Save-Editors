//! Native reader/patcher for the DL1 appearance lists (`SgAppearances` /
//! `SgVehicleAppearances`) stored inside section 102 of the decompressed save.
//! The SteffenL JSON helper does not expose these fields, so edited saves are
//! post-processed here: the helper re-packs all supported fields, and this
//! module swaps only the two integer arrays (player outfits and buggy paint
//! jobs) while preserving every other byte and section untouched.

use flate2::read::GzDecoder;
use flate2::write::GzEncoder;
use flate2::Compression;
use std::io::{Read, Write};

/// Current unlock lists read from a save.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Appearances {
    pub player: Vec<i32>,
    pub player_u1: i32,
    pub player_u2: i32,
    pub vehicles: Vec<i32>,
}

impl Appearances {
    pub fn player_has(&self, id: i32) -> bool {
        self.player.contains(&id)
    }
    pub fn vehicle_has(&self, id: i32) -> bool {
        self.vehicles.contains(&id)
    }
    pub fn set_player(&mut self, id: i32, unlocked: bool) -> bool {
        set_member(&mut self.player, id, unlocked)
    }
    pub fn set_vehicle(&mut self, id: i32, unlocked: bool) -> bool {
        set_member(&mut self.vehicles, id, unlocked)
    }
    pub fn unlock_all_player(&mut self, ids: &[i32]) -> usize {
        union_into(&mut self.player, ids)
    }
    pub fn unlock_all_vehicles(&mut self, ids: &[i32]) -> usize {
        union_into(&mut self.vehicles, ids)
    }
}

fn set_member(list: &mut Vec<i32>, id: i32, unlocked: bool) -> bool {
    let has = list.contains(&id);
    if unlocked && !has {
        list.push(id);
        true
    } else if !unlocked && has {
        list.retain(|x| *x != id);
        true
    } else {
        false
    }
}

fn union_into(list: &mut Vec<i32>, ids: &[i32]) -> usize {
    let mut added = 0;
    for &id in ids {
        if !list.contains(&id) {
            list.push(id);
            added += 1;
        }
    }
    added
}

/// Byte ranges (relative to the start of the section payload) needed to patch
/// the two appearance arrays: `[count_off .. end)` is count + all values.
#[derive(Clone, Debug)]
pub struct ChunkRanges {
    pub appearances: Appearances,
    pub player_count_off: usize,
    pub player_end: usize,
    pub vehicle_count_off: usize,
    pub vehicle_end: usize,
}

struct Cur<'a> {
    b: &'a [u8],
    o: usize,
}

impl<'a> Cur<'a> {
    fn new(b: &'a [u8]) -> Self {
        Self { b, o: 0 }
    }
    fn need(&self, n: usize) -> Result<(), String> {
        if self.o.checked_add(n).map(|e| e <= self.b.len()).unwrap_or(false) {
            Ok(())
        } else {
            Err(format!("DL1: неожиданный конец секции 102 на смещении {}", self.o))
        }
    }
    fn u8(&mut self) -> Result<u8, String> {
        self.need(1)?;
        let v = self.b[self.o];
        self.o += 1;
        Ok(v)
    }
    fn i8(&mut self) -> Result<i8, String> {
        Ok(self.u8()? as i8)
    }
    fn i16(&mut self) -> Result<i16, String> {
        self.need(2)?;
        let v = i16::from_le_bytes([self.b[self.o], self.b[self.o + 1]]);
        self.o += 2;
        Ok(v)
    }
    fn u16(&mut self) -> Result<u16, String> {
        Ok(self.i16()? as u16)
    }
    fn i32(&mut self) -> Result<i32, String> {
        self.need(4)?;
        let v = i32::from_le_bytes([self.b[self.o], self.b[self.o + 1], self.b[self.o + 2], self.b[self.o + 3]]);
        self.o += 4;
        Ok(v)
    }
    fn u32(&mut self) -> Result<u32, String> {
        Ok(self.i32()? as u32)
    }
    fn f32(&mut self) -> Result<f32, String> {
        Ok(f32::from_bits(self.u32()?))
    }
    fn i64(&mut self) -> Result<i64, String> {
        self.need(8)?;
        let mut a = [0u8; 8];
        a.copy_from_slice(&self.b[self.o..self.o + 8]);
        self.o += 8;
        Ok(i64::from_le_bytes(a))
    }
    fn u64(&mut self) -> Result<u64, String> {
        Ok(self.i64()? as u64)
    }
    fn raw(&mut self, n: usize) -> Result<(), String> {
        self.need(n)?;
        self.o += n;
        Ok(())
    }
    fn str(&mut self) -> Result<String, String> {
        let n = self.u16()? as usize;
        self.need(n)?;
        let s: String = self.b[self.o..self.o + n].iter().map(|&c| c as char).collect();
        self.o += n;
        Ok(s)
    }
    fn expect(&mut self, id: i32, label: &str) -> Result<(), String> {
        let pos = self.o;
        let v = self.i32()?;
        if v != id {
            return Err(format!("DL1: секция 102, ожидался тег {id} ({label}), получен {v} на смещении {pos}"));
        }
        Ok(())
    }
    fn count(&mut self, limit: usize) -> Result<usize, String> {
        let n = self.i32()?;
        if n < 0 || n as usize > limit {
            return Err(format!("DL1: секция 102, некорректный счётчик {n} на смещении {}", self.o - 4));
        }
        Ok(n as usize)
    }
    /// Returns values and `(count_offset, end_offset)`.
    fn vec_i32(&mut self) -> Result<(Vec<i32>, usize, usize), String> {
        let count_off = self.o;
        let n = self.count(1_000_000)?;
        let mut vals = Vec::with_capacity(n);
        for _ in 0..n {
            vals.push(self.i32()?);
        }
        Ok((vals, count_off, self.o))
    }
}

fn inv_group(r: &mut Cur, tag: &str) -> Result<(), String> {
    for nm in ["items1", "items2", "items3"] {
        r.expect(83, &format!("{tag}{nm}"))?;
        let n = r.count(100_000)?;
        for _ in 0..n {
            r.i32()?; // item definition id
            r.str()?;
            r.str()?;
            r.i64()?;
            r.u32()?;
            r.i32()?;
            r.f32()?;
            r.i32()?;
            r.i32()?;
            r.i32()?;
            let sc = r.count(64)?;
            for _ in 0..sc {
                r.str()?;
            }
            r.u8()?;
            r.u8()?;
            r.i32()?;
            r.u8()?;
        }
    }
    r.expect(2, &format!("{tag}ammo"))?;
    let n = r.count(10_000)?;
    for _ in 0..n {
        r.i32()?;
        r.i32()?;
    }
    r.expect(9, &format!("{tag}collectables"))?;
    let _ = r.vec_i32()?;
    r.i32()?;
    r.i32()?;
    r.i32()?;
    r.expect(40, &format!("{tag}invslots"))?;
    let n = r.count(10_000)?;
    r.raw(n * 2)?;
    r.expect(82, &format!("{tag}wallet"))?;
    r.i32()?;
    Ok(())
}

fn hands(r: &mut Cur) -> Result<(), String> {
    for _ in 0..2 {
        let n = r.count(1000)?;
        r.raw(n * 2)?;
    }
    Ok(())
}

/// Parse section 102 (the player/inventory chunk) exactly as the game stores it
/// and return the appearance arrays with the byte ranges needed to patch them.
pub fn parse_chunk102(chunk: &[u8]) -> Result<ChunkRanges, String> {
    let mut r = Cur::new(chunk);
    let _inner = r.u32()?;
    r.expect(0, "start")?;
    inv_group(&mut r, "main")?;
    inv_group(&mut r, "storage")?;
    inv_group(&mut r, "locked")?;
    r.expect(84, "baseinv")?;
    inv_group(&mut r, "base")?;
    r.expect(85, "hellraid")?;
    inv_group(&mut r, "hellraid")?;
    r.expect(72, "playerLevel")?;
    let n = r.count(100_000)?;
    for _ in 0..n {
        r.str()?;
        r.i16()?;
        r.i16()?;
        r.i64()?;
        r.i32()?;
    }
    r.expect(26, "quickSlots")?;
    r.i16()?;
    r.i16()?;
    hands(&mut r)?;
    r.expect(86, "baseQuick")?;
    hands(&mut r)?;
    r.expect(87, "hellQuick")?;
    hands(&mut r)?;
    let n = r.count(100_000)?;
    r.raw(n)?;
    r.f32()?;
    r.expect(17, "tutorial")?;
    for _ in 0..26 {
        r.u8()?;
        r.u8()?;
        let n = r.count(10_000)?;
        for _ in 0..n {
            r.i16()?;
            r.i16()?;
            r.i32()?;
            r.u8()?;
        }
    }
    r.expect(57, "prestige")?;
    r.i16()?;
    r.expect(60, "platinum")?;
    r.i16()?;
    r.expect(3, "playerState")?;
    r.i16()?;
    r.i16()?;
    r.u8()?;
    r.u8()?;
    r.i16()?;
    r.raw(8)?;
    r.expect(4, "skills")?;
    let n = r.count(100_000)?;
    for _ in 0..n {
        r.str()?;
        r.i16()?;
        r.i32()?;
        r.u8()?;
    }
    r.expect(5, "buffs")?;
    let n = r.count(100_000)?;
    for _ in 0..n {
        r.str()?;
        r.i16()?;
    }
    r.expect(6, "timedBuffs")?;
    let n = r.count(100_000)?;
    for _ in 0..n {
        r.str()?;
        r.i16()?;
        r.f32()?;
    }
    r.expect(49, "stats")?;
    let n = r.count(1_000_000)?;
    for _ in 0..n {
        r.i32()?;
    }
    r.expect(32, "appearances")?;
    let player_u1 = r.i32()?;
    let player_u2 = r.i32()?;
    let (player, player_count_off, player_end) = r.vec_i32()?;
    r.expect(77, "rewards")?;
    let n = r.count(100_000)?;
    for _ in 0..n {
        r.u32()?;
        let n2 = r.count(100_000)?;
        for _ in 0..n2 {
            r.u32()?;
            let n3 = r.count(100_000)?;
            for _ in 0..n3 {
                r.str()?;
                let n4 = r.count(100_000)?;
                for _ in 0..n4 {
                    r.i32()?;
                    r.i32()?;
                    r.i32()?;
                    r.i32()?;
                }
            }
        }
    }
    r.expect(75, "quests")?;
    let n = r.count(100_000)?;
    for _ in 0..n {
        r.u32()?;
        r.i32()?;
        r.str()?;
        r.i32()?;
    }
    r.expect(11, "wallet")?;
    r.raw(64)?;
    r.expect(19, "fury")?;
    r.f32()?;
    r.expect(23, "health")?;
    r.f32()?;
    r.expect(20, "intox")?;
    r.i32()?;
    r.i32()?;
    r.expect(3, "playerState2")?;
    r.raw(11)?;
    r.str()?;
    r.u8()?;
    r.u8()?;
    r.i32()?;
    r.i32()?;
    r.raw(11)?;
    r.i32()?;
    r.raw(5)?;
    r.i32()?;
    r.i32()?;
    let n = r.count(100_000)?;
    for _ in 0..n {
        r.str()?;
    }
    r.str()?;
    r.u8()?;
    r.u8()?;
    r.i32()?;
    r.expect(12, "visited")?;
    let n = r.count(1_000_000)?;
    r.raw(n * 4)?;
    r.expect(13, "pinHashes")?;
    let n = r.count(1_000_000)?;
    r.raw(n * 4)?;
    r.expect(14, "pinPos")?;
    r.raw(n * 12)?;
    r.expect(22, "fog")?;
    let n = r.count(100_000)?;
    for _ in 0..n {
        r.i32()?;
        let m = r.count(1_000_000)?;
        r.raw(m * 4)?;
    }
    r.expect(24, "difficulty")?;
    r.i32()?;
    r.i32()?;
    r.expect(27, "daytime")?;
    r.i32()?;
    r.f32()?;
    r.i32()?;
    r.expect(28, "exploration")?;
    r.expect(29, "sessionId")?;
    r.u64()?;
    r.expect(30, "equip")?;
    let n = r.count(1000)?;
    r.raw(n * 2)?;
    r.expect(88, "baseEquip")?;
    let n = r.count(1000)?;
    r.raw(n * 2)?;
    r.expect(89, "hellEquip")?;
    let n = r.count(1000)?;
    r.raw(n * 2)?;
    r.expect(76, "bringItems")?;
    let n = r.count(100_000)?;
    for _ in 0..n {
        r.u32()?;
        let n2 = r.count(100_000)?;
        for _ in 0..n2 {
            r.u32()?;
            let n3 = r.count(100_000)?;
            for _ in 0..n3 {
                r.str()?;
                let n4 = r.count(100_000)?;
                for _ in 0..n4 {
                    r.u32()?;
                    r.i64()?;
                }
            }
        }
    }
    r.expect(34, "plsDeprecated")?;
    let n = r.count(1_000_000)?;
    r.raw(n * 4)?;
    r.expect(35, "infection")?;
    r.raw(20)?;
    r.expect(36, "challenges")?;
    let n = r.count(100_000)?;
    for _ in 0..n {
        r.i32()?;
        r.i32()?;
        r.i32()?;
        r.i32()?;
        r.raw(4)?;
    }
    r.i32()?;
    r.u8()?;
    r.expect(37, "attributes")?;
    let n = r.i16()? as usize;
    if n > 10_000 {
        return Err("DL1: слишком много атрибутов".into());
    }
    r.raw(n * 8)?;
    let n = r.i16()? as usize;
    if n > 10_000 {
        return Err("DL1: слишком много атрибутов".into());
    }
    r.raw(n)?;
    r.expect(38, "weather")?;
    r.f32()?;
    r.expect(39, "pursuit")?;
    let n = r.count(10_000)?;
    for _ in 0..n {
        r.str()?;
        let m = r.count(10_000_000)?;
        r.raw(m)?;
    }
    r.expect(42, "containers")?;
    let n = r.count(100_000)?;
    for _ in 0..n {
        r.i32()?;
        let m = r.count(1_000_000)?;
        r.raw(m * 20)?;
    }
    r.expect(41, "bought")?;
    let n = r.count(100_000)?;
    for _ in 0..n {
        r.str()?;
        r.i32()?;
        r.i32()?;
        r.i32()?;
        r.i32()?;
        r.i32()?;
    }
    r.expect(43, "portal")?;
    r.str()?;
    r.expect(44, "plsAwards")?;
    let n = r.count(100_000)?;
    for _ in 0..n {
        r.str()?;
    }
    r.expect(45, "dlcNotif")?;
    let n = r.count(100_000)?;
    r.raw(n * 4)?;
    r.expect(47, "tutSensor")?;
    let n = r.count(100_000)?;
    for _ in 0..n {
        r.i32()?;
        let m = r.count(100_000)?;
        for _ in 0..m {
            r.str()?;
            r.u8()?;
            r.u8()?;
        }
    }
    r.expect(48, "challEvents")?;
    for _ in 0..2 {
        for _ in 0..110 {
            let n = r.count(10_000_000)?;
            r.raw(n)?;
        }
    }
    r.expect(51, "redeemedPls")?;
    r.i32()?;
    r.expect(52, "grace")?;
    r.i32()?;
    r.expect(80, "reminder")?;
    r.f32()?;
    r.expect(69, "dockets")?;
    let n = r.count(100_000)?;
    for _ in 0..n {
        r.i32()?;
        r.i32()?;
    }
    if n == 0 {
        r.expect(53, "redeemedDockets")?;
        r.i32()?;
    }
    r.expect(54, "storedInv")?;
    let n = r.count(1_000_000)?;
    r.raw(n * 4)?;
    r.expect(55, "lootPlat")?;
    r.i32()?;
    r.expect(58, "bozak")?;
    r.i32()?;
    r.expect(59, "timeTrial")?;
    r.raw(2 * 110 * 8)?;
    r.expect(70, "bozakChall")?;
    r.raw(3)?;
    r.expect(74, "serverAch")?;
    let n = r.count(100_000)?;
    for _ in 0..n {
        r.i32()?;
        let m = r.count(10_000_000)?;
        r.raw(m)?;
    }
    r.expect(78, "vehicleUpgrades")?;
    let u = r.i32()?;
    if u > 1 {
        r.raw(36)?;
    }
    if u > 2 {
        r.raw(8)?;
    }
    if u > 3 {
        r.i32()?;
    }
    if u > 5 {
        r.i32()?;
    }
    if u > 4 {
        r.i32()?;
    }
    if u > 5 {
        r.i32()?;
    }
    r.i32()?;
    let n = r.count(100_000)?;
    for _ in 0..n {
        r.i32()?;
        let m = r.count(100_000)?;
        for _ in 0..m {
            let b = r.u8()?;
            if b == 0 {
                r.i32()?;
                r.str()?;
                r.str()?;
                r.i64()?;
                r.u32()?;
                r.i32()?;
                r.f32()?;
                r.i32()?;
                r.i32()?;
                r.i32()?;
                let sc = r.count(64)?;
                for _ in 0..sc {
                    r.str()?;
                }
                r.u8()?;
                r.u8()?;
                r.i32()?;
                r.u8()?;
            }
        }
    }
    r.expect(79, "vehicleAppearances")?;
    let (vehicles, vehicle_count_off, vehicle_end) = r.vec_i32()?;
    r.expect(81, "prison")?;
    let n = r.count(1_000_000)?;
    r.raw(n * 4)?;
    r.expect(90, "hellFlag")?;
    r.i8()?;
    r.expect(91, "bozakFlag")?;
    r.i8()?;
    r.expect(8, "stop")?;
    Ok(ChunkRanges {
        appearances: Appearances { player, player_u1, player_u2, vehicles },
        player_count_off,
        player_end,
        vehicle_count_off,
        vehicle_end,
    })
}

fn gunzip(bytes: &[u8]) -> Result<Vec<u8>, String> {
    let mut out = Vec::new();
    GzDecoder::new(bytes)
        .read_to_end(&mut out)
        .map_err(|e| format!("DL1: не удалось распаковать gzip: {e}"))?;
    Ok(out)
}

fn gzip(raw: &[u8]) -> Result<Vec<u8>, String> {
    let mut enc = GzEncoder::new(Vec::new(), Compression::default());
    enc.write_all(raw).map_err(|e| format!("DL1: ошибка gzip: {e}"))?;
    enc.finish().map_err(|e| format!("DL1: ошибка gzip: {e}"))
}

/// Find the payload range of a top-level save section (`sid`, `size`).
fn find_section(raw: &[u8], want: u32) -> Result<(usize, usize, usize), String> {
    if raw.len() < 28 {
        return Err("DL1: слишком короткий файл".into());
    }
    let mut off = 20usize;
    while off + 8 <= raw.len() {
        let sid = u32::from_le_bytes([raw[off], raw[off + 1], raw[off + 2], raw[off + 3]]);
        let size = u32::from_le_bytes([raw[off + 4], raw[off + 5], raw[off + 6], raw[off + 7]]) as usize;
        let start = off + 8;
        let end = start
            .checked_add(size)
            .filter(|e| *e <= raw.len())
            .ok_or_else(|| "DL1: повреждённая структура секций".to_string())?;
        if sid == want {
            return Ok((off, start, size));
        }
        off = end;
    }
    Err("DL1: секция 102 не найдена".into())
}

/// Read current appearance lists from a gzip-compressed `.sav`.
pub fn read_appearances(gz_bytes: &[u8]) -> Result<Appearances, String> {
    let raw = gunzip(gz_bytes)?;
    read_appearances_raw(&raw)
}

pub fn read_appearances_raw(raw: &[u8]) -> Result<Appearances, String> {
    let (_, start, size) = find_section(raw, 102)?;
    let ranges = parse_chunk102(&raw[start..start + size])?;
    Ok(ranges.appearances)
}

/// Replace the two appearance arrays inside decompressed save bytes, updating
/// the section 102 size. Every other byte stays untouched.
pub fn patch_raw(raw: &mut Vec<u8>, app: &Appearances) -> Result<(), String> {
    let (sec_off, chunk_start, chunk_size) = find_section(raw, 102)?;
    let ranges = parse_chunk102(&raw[chunk_start..chunk_start + chunk_size])?;
    let encode = |vals: &[i32]| -> Vec<u8> {
        let mut buf = Vec::with_capacity(4 + vals.len() * 4);
        buf.extend_from_slice(&(vals.len() as i32).to_le_bytes());
        for v in vals {
            buf.extend_from_slice(&v.to_le_bytes());
        }
        buf
    };
    let prev_player = ranges.appearances.player.clone();
    let prev_vehicles = ranges.appearances.vehicles.clone();
    let mut edits: Vec<(usize, usize, Vec<u8>)> = vec![
        (
            chunk_start + ranges.player_count_off,
            chunk_start + ranges.player_end,
            encode(&app.player),
        ),
        (
            chunk_start + ranges.vehicle_count_off,
            chunk_start + ranges.vehicle_end,
            encode(&app.vehicles),
        ),
    ];
    edits.sort_by_key(|e| e.0);
    let mut delta: i64 = 0;
    for (start, end, buf) in edits.into_iter().rev() {
        delta += buf.len() as i64 - (end - start) as i64;
        raw.splice(start..end, buf);
    }
    let _ = (prev_player, prev_vehicles);
    let new_size = chunk_size as i64 + delta;
    if new_size < 0 || new_size > u32::MAX as i64 {
        return Err("DL1: недопустимый размер секции после патча".into());
    }
    raw[sec_off + 4..sec_off + 8].copy_from_slice(&(new_size as u32).to_le_bytes());
    Ok(())
}

/// Patch appearance lists in a gzip-compressed save, returning a fresh gzip.
pub fn patch_save_bytes(gz_bytes: &[u8], app: &Appearances) -> Result<Vec<u8>, String> {
    let mut raw = gunzip(gz_bytes)?;
    patch_raw(&mut raw, app)?;
    gzip(&raw)
}

/// Read-modify-write helper used by tests/tools.
pub fn update_save_bytes<F: FnOnce(&mut Appearances)>(gz_bytes: &[u8], f: F) -> Result<Vec<u8>, String> {
    let mut app = read_appearances(gz_bytes)?;
    f(&mut app);
    patch_save_bytes(gz_bytes, &app)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn env_save() -> Option<Vec<u8>> {
        let p = std::env::var("DL1_TEST_SAVE").ok()?;
        std::fs::read(p).ok()
    }

    #[test]
    fn patch_roundtrip_on_real_save() {
        let Some(bytes) = env_save() else {
            eprintln!("skip: DL1_TEST_SAVE is not set");
            return;
        };
        let mut app = read_appearances(&bytes).expect("parse appearances");
        let orig_player = app.player.clone();
        let orig_vehicles = app.vehicles.clone();
        assert!(!orig_player.is_empty(), "expected non-empty player appearance list");
        // Add a synthetic id, patch, read back, then restore.
        app.set_player(123456, true);
        app.set_vehicle(123457, true);
        let patched = patch_save_bytes(&bytes, &app).expect("patch save");
        let back = read_appearances(&patched).expect("re-read patched");
        assert!(back.player_has(123456));
        assert!(back.vehicle_has(123457));
        assert_eq!(back.player_u1, app.player_u1);
        assert_eq!(back.player_u2, app.player_u2);
        // Restoring the original lists must reproduce the original raw bytes
        // (modulo gzip container, so compare after decompression).
        let restored = patch_save_bytes(&patched, &Appearances {
            player: orig_player,
            player_u1: app.player_u1,
            player_u2: app.player_u2,
            vehicles: orig_vehicles,
        })
        .expect("restore");
        assert_eq!(gunzip(&restored).unwrap(), gunzip(&bytes).unwrap());
    }
}
