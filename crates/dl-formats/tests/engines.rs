//! Integration checks against copies of real saves.
//! Set DL_TEST_SAVE_DL1 / DL_TEST_SAVE_DL2 / DL_TEST_SAVE_BEAST to the path of
//! a real .sav file to enable a test; otherwise the test is skipped.

use dl_core::*;
use dl_formats::dl1::{find_helper, Dl1Save};
use dl_formats::dl2beast_engine::Dl2Save;
use std::fs;
use std::path::PathBuf;

fn temp_copy(env_key: &str, name: &str) -> Option<PathBuf> {
    let src = std::env::var(env_key).ok()?;
    let src = PathBuf::from(src);
    if !src.is_file() {
        eprintln!("skip: {env_key} points to a missing file");
        return None;
    }
    let dir = std::env::temp_dir().join("dlfamily-tests");
    fs::create_dir_all(&dir).unwrap();
    let dst = dir.join(format!("{}_{}", std::process::id(), name));
    fs::copy(&src, &dst).unwrap();
    Some(dst)
}

#[test]
fn dl1_edit_roundtrip() {
    let Some(path) = temp_copy("DL_TEST_SAVE_DL1", "dl1.sav") else {
        eprintln!("skip dl1_edit_roundtrip: DL_TEST_SAVE_DL1 is not set");
        return;
    };
    let helper = find_helper(None).expect("editor.exe helper must be available");
    let prof = profile(GameId::Dl1);
    let mut save = Dl1Save::load(&path, &helper).expect("dl1 load");
    let view = save.view(&prof);
    assert!(view.items.len() > 5, "expected items in dl1 test save, got {}", view.items.len());
    assert!(view.globals.iter().any(|g| g.key == "health"));

    save.apply_global_edits(&[GlobalEdit { key: "health".into(), value: "777".into() }]).unwrap();
    let first = view.items.iter().find(|i| i.editable.iter().any(|f| f.key == "quantity")).expect("item with quantity");
    let orig_q = first.editable.iter().find(|f| f.key == "quantity").unwrap().value.clone();
    let new_q = (orig_q.parse::<i64>().unwrap_or(1) + 3).to_string();
    save.apply_item_edits(&[FieldEdit { uid: first.uid.clone(), key: "quantity".into(), value: new_q.clone() }]).unwrap();

    // DL1 extended item editing: rarity, blueprint, upgrade sockets, ammo type
    // and prototype swap (name + numeric id).
    let weapon = view
        .items
        .iter()
        .find(|i| i.editable.iter().any(|f| f.key == "ammoId"))
        .expect("dl1 weapon item with ammoId");
    save.apply_item_edits(&[
        FieldEdit { uid: weapon.uid.clone(), key: "color".into(), value: "orange".into() },
        FieldEdit { uid: weapon.uid.clone(), key: "craftPlan".into(), value: "Craftplan_PoisonBomb".into() },
        FieldEdit { uid: weapon.uid.clone(), key: "upgradeSockets".into(), value: "Craft_Upgrade_DamL2DurL2BalL2,None".into() },
        FieldEdit { uid: weapon.uid.clone(), key: "ammoId".into(), value: "44".into() },
        FieldEdit { uid: weapon.uid.clone(), key: "name".into(), value: "Firearm_Rifle_Retro".into() },
        FieldEdit { uid: weapon.uid.clone(), key: "id".into(), value: "3211269".into() },
    ])
    .expect("dl1 extended item edit");

    let skill = view.skills.iter().find(|s| s.editable).expect("dl1 editable skill");
    assert!(view.skills.iter().any(|s| s.points > 0), "dl1 skill levels must be read from unknown001");
    assert!(view.skills.iter().any(|s| s.group_label == "Легенда" && s.name.starts_with("LegendSkill_")), "legend skills must be grouped");
    let new_points = if skill.points > 5 { skill.points - 2 } else { skill.points + 2 };
    save.apply_skill_edits(&[SkillEdit { uid: skill.uid.clone(), points: new_points }]).expect("dl1 skill edit");

    let bytes = save.to_save_bytes().expect("dl1 repack");
    assert_eq!(&bytes[..2], &[0x1f, 0x8b]);
    fs::write(&path, &bytes).unwrap();

    let reloaded = Dl1Save::load(&path, &helper).expect("dl1 reload");
    let v2 = reloaded.view(&prof);
    let health = v2.globals.iter().find(|g| g.key == "health").unwrap();
    assert_eq!(health.value, "777", "health edit must survive round-trip");
    let it2 = v2.items.iter().find(|i| i.uid == first.uid).expect("same item index after round-trip");
    let q2 = it2.editable.iter().find(|f| f.key == "quantity").unwrap();
    assert_eq!(q2.value, new_q, "quantity edit must survive round-trip");
    let s2 = v2.skills.iter().find(|s| s.uid == skill.uid).expect("same skill after round-trip");
    assert_eq!(s2.points, new_points, "skill edit must survive round-trip");
    let w2 = v2.items.iter().find(|i| i.uid == weapon.uid).expect("same weapon index after round-trip");
    let field_val = |key: &str| w2.editable.iter().find(|f| f.key == key).map(|f| f.value.clone()).unwrap_or_default();
    assert_eq!(field_val("color"), "orange", "rarity edit must survive round-trip");
    assert_eq!(field_val("craftPlan"), "Craftplan_PoisonBomb", "blueprint edit must survive round-trip");
    assert_eq!(field_val("upgradeSockets"), "Craft_Upgrade_DamL2DurL2BalL2,None", "socket edit must survive round-trip");
    assert_eq!(field_val("ammoId"), "44", "ammo edit must survive round-trip");
    assert_eq!(w2.name, "Firearm_Rifle_Retro", "prototype swap name must survive round-trip");
    assert_eq!(field_val("id"), "3211269", "prototype swap id must survive round-trip");
    let _ = fs::remove_file(&path);
}

#[test]
fn dl2_edit_roundtrip() {
    let Some(path) = temp_copy("DL_TEST_SAVE_DL2", "dl2.sav") else {
        eprintln!("skip dl2_edit_roundtrip: DL_TEST_SAVE_DL2 is not set");
        return;
    };
    let prof = profile(GameId::Dl2);
    let mut save = Dl2Save::load(&path, GameId::Dl2).expect("dl2 load");
    let view = save.view(&prof, "");
    assert!(view.items.len() > 5, "expected items in dl2 test save, got {}", view.items.len());
    assert!(view.version_status == "supported" || view.read_only, "version must be detected");
    let version = view.game_version.clone();

    let target = view
        .items
        .iter()
        .find(|i| i.editable.iter().any(|f| f.key == "amount"))
        .expect("item with amount");
    let cur = target.editable.iter().find(|f| f.key == "amount").unwrap().value.parse::<u32>().unwrap_or(1);
    let new_amount = (cur + 5).to_string();
    if view.read_only {
        // Still exercise export path; editing is blocked by UI for foreign versions.
        assert!(save.to_save_bytes().is_ok());
        eprintln!("note: DL2 test save version {version} is not marked supported; edit assertions skipped");
        let _ = fs::remove_file(&path);
        return;
    }
    save.apply_item_edits(&[FieldEdit { uid: target.uid.clone(), key: "amount".into(), value: new_amount.clone() }])
        .expect("apply amount edit");
    if let Some(skill) = view.skills.iter().find(|s| s.editable) {
        let newp = if skill.points > 3 { skill.points - 2 } else { skill.points + 2 };
        save.apply_skill_edits(&[SkillEdit { uid: skill.uid.clone(), points: newp }]).expect("apply skill edit");
    }
    let bytes = save.to_save_bytes().expect("dl2 repack");
    assert_eq!(&bytes[..2], &[0x1f, 0x8b]);
    fs::write(&path, &bytes).unwrap();

    let reloaded = Dl2Save::load(&path, GameId::Dl2).expect("dl2 reload");
    let v2 = reloaded.view(&prof, "");
    let it2 = v2.items.iter().find(|i| i.uid == target.uid && i.name == target.name).expect("same item after round-trip");
    let a2 = it2.editable.iter().find(|f| f.key == "amount").unwrap();
    assert_eq!(a2.value, new_amount, "amount edit must survive round-trip");
    let _ = fs::remove_file(&path);
}

#[test]
fn beast_edit_roundtrip() {
    let Some(path) = temp_copy("DL_TEST_SAVE_BEAST", "beast.sav") else {
        eprintln!("skip beast_edit_roundtrip: DL_TEST_SAVE_BEAST is not set");
        return;
    };
    let prof = profile(GameId::Beast);
    let mut save = Dl2Save::load(&path, GameId::Beast).expect("beast load");
    let view = save.view(&prof, "");
    assert!(view.items.len() > 5, "expected items in beast test save, got {}", view.items.len());
    if view.read_only {
        assert!(save.to_save_bytes().is_ok());
        eprintln!("note: Beast test save version {} is not marked supported; edit assertions skipped", view.game_version);
        let _ = fs::remove_file(&path);
        return;
    }
    let target = view.items.iter().find(|i| i.editable.iter().any(|f| f.key == "durability")).expect("item with durability");
    let new_dur = "42.5".to_string();
    save.apply_item_edits(&[FieldEdit { uid: target.uid.clone(), key: "durability".into(), value: new_dur.clone() }])
        .expect("apply durability edit");
    let bytes = save.to_save_bytes().expect("beast repack");
    assert_eq!(&bytes[..2], &[0x1f, 0x8b]);
    fs::write(&path, &bytes).unwrap();
    let reloaded = Dl2Save::load(&path, GameId::Beast).expect("beast reload");
    let v2 = reloaded.view(&prof, "");
    let it2 = v2.items.iter().find(|i| i.uid == target.uid && i.name == target.name).expect("same item after round-trip");
    let d2 = it2.editable.iter().find(|f| f.key == "durability").unwrap();
    let parsed: f32 = d2.value.parse().unwrap_or(-1.0);
    assert!((parsed - 42.5).abs() < 0.05, "durability edit must survive round-trip, got {}", d2.value);
    let _ = fs::remove_file(&path);
}
