//! Library drum patterns: two 16-cell rows of holds and instrument keys.

use serde::{Deserialize, Serialize};

use super::ids::DrumId;

/// Number of cells in a drum row.
pub const DRUM_CELLS: usize = 16;

/// One drum row: `None` = hold, `Some(key)` = instrument key. There is no rest cell.
pub type DrumRow = [Option<u8>; DRUM_CELLS];

/// A library drum pattern, with `basic` and `final` rows the generator chooses between.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DrumPattern {
    pub id: DrumId,
    pub name: String,
    pub basic: DrumRow,
    /// `final` is a Rust keyword, so the field is named for its role in the model.
    #[serde(rename = "final")]
    pub final_row: DrumRow,
}

impl DrumPattern {
    /// The non-hold cells of both rows.
    pub fn keys(&self) -> impl Iterator<Item = u8> + '_ {
        self.basic
            .iter()
            .chain(self.final_row.iter())
            .flatten()
            .copied()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn drum_row_round_trips_as_null_and_numbers() {
        let mut basic = [None; DRUM_CELLS];
        basic[0] = Some(1);
        basic[15] = Some(7);
        let pattern = DrumPattern {
            id: 0,
            name: "Drums 1".into(),
            basic,
            final_row: [None; DRUM_CELLS],
        };
        let json = serde_json::to_string(&pattern).unwrap();
        assert_eq!(
            json,
            "{\"id\":0,\"name\":\"Drums 1\",\"basic\":[1,null,null,null,null,null,null,null,\
             null,null,null,null,null,null,null,7],\"final\":[null,null,null,null,null,null,\
             null,null,null,null,null,null,null,null,null,null]}"
        );
        assert_eq!(serde_json::from_str::<DrumPattern>(&json).unwrap(), pattern);
    }

    #[test]
    fn keys_are_enumerated_for_validation() {
        let mut basic = [None; DRUM_CELLS];
        basic[0] = Some(16);
        let pattern = DrumPattern {
            id: 0,
            name: "Drums 1".into(),
            basic,
            final_row: [None; DRUM_CELLS],
        };
        assert_eq!(pattern.keys().collect::<Vec<_>>(), vec![16]);
    }
}
