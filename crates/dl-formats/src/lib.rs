//! Save-file engines: DL1 (via the SteffenL JSON CLI as a temporary backend)
//! and DL2 / The Beast (based on the MIT-licensed Marcel-TO/DL2_Save_Editor).

pub mod dl1;
pub mod dl1_cosmetics;
pub mod dl1_loc;
pub mod dl2beast;
pub mod dl2beast_engine;

use dl2beast::struct_data::IdData;

include!(concat!(env!("OUT_DIR"), "/ids_generated.rs"));

/// ID tables shipped for DL2 (and used as a superset for Beast where names match).
pub fn dl_ids() -> Vec<IdData> {
    ID_FILES
        .iter()
        .map(|(name, content)| IdData {
            filename: name.to_string(),
            ids: content.lines().map(|l| l.trim().to_string()).filter(|l| !l.is_empty()).collect(),
        })
        .collect()
}
