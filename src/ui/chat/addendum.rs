//! Per-run system addendum for a headless omp run: the dynamic facts
//! that change per launch/run (API env contract, song and history
//! paths) ahead of the generated operation reference. Pure text
//! building — the runner writes it to a temp file per run and passes
//! it via `--append-system-prompt`; secrets travel by environment
//! variable, never in this file or in argv.

use std::path::Path;

/// The dynamic facts one run's addendum is built from.
pub(crate) struct AddendumFacts<'a> {
    /// Environment variable names the child receives (name + value
    /// pairs from `ApiEndpoint::environment`); only names are printed.
    pub env_names: &'a [&'a str],
    /// The generated operation reference, embedded verbatim.
    pub operation_reference: &'a str,
    /// Absolute path of the song being edited.
    pub song_path: &'a Path,
    /// Absolute path of the song's `.bgmrat-chat` history sidecar.
    pub sidecar_path: &'a Path,
}

/// Build the addendum text for one run.
pub(crate) fn build_addendum(facts: &AddendumFacts<'_>) -> String {
    let env_list = facts
        .env_names
        .iter()
        .map(|name| format!("- `${name}`"))
        .collect::<Vec<_>>()
        .join("\n");
    format!(
        "# BGMrat chat run\n\n\
         Use the `bgmrat-api` skill (`.omp/skills/bgmrat-api/SKILL.md`) as your \
         primary workflow guide: read the history first, then work through the \
         API. The generated operation reference at the end of this addendum is \
         the authoritative list of operations, payloads and responses.\n\n\
         ## This run's facts\n\n\
         - Current song: `{song}`\n\
         - Chat history sidecar: `{sidecar}` — read the history sidecar first \
         (it is missing on a fresh song; that means no prior conversation). \
         The app is its only writer; never edit it yourself.\n\
         - Song files are gzip-compressed: never edit a song file directly. \
         Read and change the song only through the operation API below.\n\n\
         ## API access\n\n\
         These environment variables are set in your process environment \
         (values intentionally not repeated here):\n\n\
         {env_list}\n\n\
         Prefer the Python CLI materialized for this run: \
         `$BGMRAT_API_CLI` is its absolute path. Worked example:\n\n\
         ```sh\n\
         python \"$BGMRAT_API_CLI\" op get_song\n\
         ```\n\n\
         The CLI prints a result as compact JSON; failures print \
         `code: message` on stderr with exit 3 for `confirmation_needed`, \
         1 for other API rejections, and 2 when the call never reached \
         the app. Fallback only, when Python is \
         absent (`python` or `py -3` does not answer), use `curl.exe`:\n\n\
         ```sh\n\
         curl --cacert \"$BGMRAT_API_CACERT\" \\\n\
           -H \"Authorization: Bearer $BGMRAT_API_TOKEN\" \\\n\
           -H \"Content-Type: application/json\" \\\n\
           --data-binary '{{\"pattern_id\": 1, \"name\": \"Lead\"}}' \\\n\
           \"$BGMRAT_API_URL/op/rename_pattern\"\n\
         ```\n\n\
         With curl, always pass `--cacert \"$BGMRAT_API_CACERT\"` so the \
         self-signed loopback certificate is trusted; `-k` is only a \
         fallback. Present the bearer token on every call and check the \
         JSON envelope (`ok` / `result` or `error`) rather than curl's \
         exit code.\n\n\
         {reference}",
        song = facts.song_path.display(),
        sidecar = facts.sidecar_path.display(),
        reference = facts.operation_reference,
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn addendum_carries_env_facts_paths_warnings_and_the_reference_verbatim() {
        let reference = "SENTINEL-OPERATION-REFERENCE\n## rename_pattern\n";
        let facts = AddendumFacts {
            env_names: &[
                "BGMRAT_API_URL",
                "BGMRAT_API_TOKEN",
                "BGMRAT_API_CACERT",
                "BGMRAT_API_CLI",
            ],
            operation_reference: reference,
            song_path: Path::new("C:/songs/My Song.bgmrat"),
            sidecar_path: Path::new("C:/songs/My Song.bgmrat.bgmrat-chat"),
        };
        let text = build_addendum(&facts);
        for expected in [
            "BGMRAT_API_URL",
            "BGMRAT_API_TOKEN",
            "BGMRAT_API_CACERT",
            "BGMRAT_API_CLI",
            "python \"$BGMRAT_API_CLI\" op get_song",
            "--cacert \"$BGMRAT_API_CACERT\"",
            "Authorization: Bearer $BGMRAT_API_TOKEN",
            "C:/songs/My Song.bgmrat",
            "C:/songs/My Song.bgmrat.bgmrat-chat",
            "gzip-compressed",
            "never edit a song file directly",
            "read the history sidecar first",
            "bgmrat-api",
            "SKILL.md",
            "SENTINEL-OPERATION-REFERENCE",
        ] {
            assert!(text.contains(expected), "missing {expected:?}:\n{text}");
        }
        // The CLI is taught first; curl is the demoted fallback.
        let cli_at = text
            .find("python \"$BGMRAT_API_CLI\"")
            .expect("CLI example");
        let curl_at = text.find("curl --cacert").expect("curl fallback");
        assert!(cli_at < curl_at, "CLI must precede curl:\n{text}");
        // The reference is embedded verbatim, not paraphrased.
        assert!(text.ends_with(reference), "{text}");
    }
}
