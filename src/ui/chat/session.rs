//! Per-song omp session state for the Chat tab: the session id every
//! enabled run resumes, and whether resume is disabled (stateless runs).
//!
//! The app owns the id: it generates a fresh lowercase UUID (v4 layout)
//! per song conversation and passes it to `omp` with `--session-id` on
//! every enabled run. The id and disabled flag persist as optional
//! top-level fields of the version-1 `.bgmrat-chat` sidecar (see
//! [`super::sidecar`]); a conversation with no sidecar yet keeps them in
//! memory until the first history save.

/// One song conversation's committed omp session state.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SessionState {
    /// Canonical lowercase UUID handed to `omp --session-id` while enabled.
    pub id: String,
    /// When true, runs stay stateless (`--no-session`) and no id is passed.
    pub disabled: bool,
}

impl SessionState {
    /// Enabled state with a freshly generated UUID.
    pub fn fresh() -> Self {
        Self {
            id: generate_id(),
            disabled: false,
        }
    }

    /// The id to hand the runner while enabled; `None` (stateless) while
    /// disabled. The state's owner decides, so callers never re-derive it.
    pub fn argv_id(&self) -> Option<&str> {
        if self.disabled { None } else { Some(&self.id) }
    }
}

/// Generate a lowercase canonical UUID with v4 layout (version nibble 4,
/// variant bits set) from the existing random support; no new crate.
pub fn generate_id() -> String {
    let mut bytes = rand::random::<[u8; 16]>();
    bytes[6] = (bytes[6] & 0x0f) | 0x40;
    bytes[8] = (bytes[8] & 0x3f) | 0x80;
    let hex: String = bytes.iter().map(|byte| format!("{byte:02x}")).collect();
    format!(
        "{}-{}-{}-{}-{}",
        &hex[0..8],
        &hex[8..12],
        &hex[12..16],
        &hex[16..20],
        &hex[20..32]
    )
}

/// True when `value` is a canonical lowercase UUID: hyphenated
/// `8-4-4-4-12` hex only. Version/variant nibbles are format, not
/// validity, so any canonical lowercase UUID passes.
pub fn is_canonical_uuid(value: &str) -> bool {
    let bytes = value.as_bytes();
    bytes.len() == 36
        && bytes.iter().enumerate().all(|(index, byte)| {
            if matches!(index, 8 | 13 | 18 | 23) {
                *byte == b'-'
            } else {
                byte.is_ascii_digit() || (b'a'..=b'f').contains(byte)
            }
        })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn generated_ids_are_canonical_v4_layout_and_fresh() {
        let first = generate_id();
        assert!(is_canonical_uuid(&first), "{first}");
        assert_eq!(&first[14..15], "4", "{first}");
        assert!(["8", "9", "a", "b"].contains(&&first[19..20]), "{first}");
        assert_ne!(generate_id(), first, "each generation is fresh");
    }

    #[test]
    fn canonical_check_is_lowercase_hyphenated_hex_only() {
        assert!(is_canonical_uuid("123e4567-e89b-42d3-a456-426614174000"));
        assert!(is_canonical_uuid("00000000-0000-0000-0000-000000000000"));
        for bad in [
            "123E4567-E89B-42D3-A456-426614174000",
            "123e4567e89b42d3a456426614174000",
            "123e4567-e89b-42d3-a456-42661417400",
            "123e4567-e89b-42d3-a456-4266141740000",
            "123e4567-e89b-42d3-a456-42661417400g",
            "not-a-uuid",
            "",
        ] {
            assert!(!is_canonical_uuid(bad), "must reject: {bad}");
        }
    }
}
