//! Library bass patterns: two 16-cell rows of holds, rests and scale degrees.

use serde::{Deserialize, Serialize};

use super::ids::BassId;

/// Number of cells in a bass row.
pub const PATTERN_CELLS: usize = 16;
/// Highest bass degree (fifth, root+octave, fifth+octave, root+2 octaves).
pub const BASS_DEGREE_MAX: u8 = 4;

/// One bass row: `None` = hold, `Some(0)` = rest, `Some(1..=4)` = degree.
pub type BassRow = [Option<u8>; PATTERN_CELLS];

/// A library bass pattern, with `basic` and `final` rows the generator chooses between.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BassPattern {
    pub id: BassId,
    pub name: String,
    pub basic: BassRow,
    /// `final` is a Rust keyword, so the field is named for its role in the model.
    #[serde(rename = "final")]
    pub final_row: BassRow,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bass_row_round_trips_as_null_and_numbers() {
        let mut basic = [None; PATTERN_CELLS];
        basic[0] = Some(4);
        basic[5] = Some(0);
        basic[15] = Some(2);
        let pattern = BassPattern {
            id: 0,
            name: "Bass 1".into(),
            basic,
            final_row: [None; PATTERN_CELLS],
        };
        let json = serde_json::to_string(&pattern).unwrap();
        assert_eq!(
            json,
            "{\"id\":0,\"name\":\"Bass 1\",\"basic\":[4,null,null,null,null,0,null,null,null,\
             null,null,null,null,null,null,2],\"final\":[null,null,null,null,null,null,null,\
             null,null,null,null,null,null,null,null,null]}"
        );
        assert_eq!(serde_json::from_str::<BassPattern>(&json).unwrap(), pattern);
    }
}
