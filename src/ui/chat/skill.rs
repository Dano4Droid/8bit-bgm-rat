//! The installed external skill gate: the `bgmrat-api` skill the
//! operator copies from [`SKILL_SOURCE_PATH`] in the repo into the
//! song workspace at `.omp/skills/bgmrat-api/SKILL.md`, where omp
//! discovers it natively (cwd is the workspace). When it is missing
//! the Chat tab warns and refuses to send.

use std::path::{Path, PathBuf};

/// The repository-relative source the operator copies the skill from.
pub(crate) const SKILL_SOURCE_PATH: &str = "assets/omp-skills/bgmrat-api/SKILL.md";

/// Where the installed external skill must live in the workspace.
pub(crate) fn skill_path(directory: &Path) -> PathBuf {
    directory
        .join(".omp")
        .join("skills")
        .join("bgmrat-api")
        .join("SKILL.md")
}

/// Whether the installed `bgmrat-api` skill is present in `directory`.
pub(crate) fn skill_installed(directory: &Path) -> bool {
    skill_path(directory).is_file()
}

/// The warning/refusal wording for a missing installed skill. The
/// target is workspace-relative (the workspace is the child's cwd);
/// the absolute path is [`skill_path`].
pub(crate) fn skill_missing_message() -> String {
    format!("bgmrat-api skill missing: copy {SKILL_SOURCE_PATH} to .omp/skills/bgmrat-api/SKILL.md")
}
