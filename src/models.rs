//! The models each harness offers.
//!
//! A harness's list comes from the person's config if it names one, else from
//! the vendor entry: the model dial's cycle, or a listing printed by the
//! vendor's own program (plain rows or JSON). Nothing here names a vendor.

use crate::config::Config;
use crate::paths;
use crate::vendor::{DEFAULT, Models, Vendor};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, SystemTime};

/// How long a listing read from a vendor is reused.
///
/// Reading one runs the vendor's program, which costs about a second of a
/// spawn. Provider model lists change over days, so an hour is fresh enough.
const FRESH_FOR: Duration = Duration::from_secs(3600);

/// Every model `vendor` offers.
///
/// A listing of ids names one id per model and effort, so its models are
/// named without their effort ([`named`]), which the effort dial sets.
pub fn models_of(vendor: &Vendor, config: &Config) -> Vec<String> {
    let written = config.harness(vendor.name).models;
    if !written.is_empty() {
        return written;
    }
    match vendor.models {
        Models::Ids(_) => named(vendor, listing(vendor)),
        _ => listing(vendor),
    }
}

/// Whether `vendor` takes `model` by name: a model [`models_of`] offers, or an
/// id its listing prints whole, effort and all.
pub fn offers(vendor: &Vendor, config: &Config, model: &str) -> bool {
    lists_model(&models_of(vendor, config), model)
        || (matches!(vendor.models, Models::Ids(_))
            && config.harness(vendor.name).models.is_empty()
            && lists_model(&listing(vendor), model))
}

/// The refusal for a model and effort a vendor listing ids would not run, or
/// `Ok` when it would, or there is nothing to check them against.
///
/// Only a listing of ids says which efforts each model runs at; a config's
/// own list and every other listing say nothing of efforts.
pub fn checked(vendor: &Vendor, config: &Config, model: &str, effort: &str) -> Result<(), String> {
    if model == DEFAULT
        || !matches!(vendor.models, Models::Ids(_))
        || !config.harness(vendor.name).models.is_empty()
    {
        return Ok(());
    }
    refusal(vendor, &listing(vendor), model, effort).map_or(Ok(()), Err)
}

/// The listing as the vendor's program prints it, or its dial's cycle.
fn listing(vendor: &Vendor) -> Vec<String> {
    match vendor.models {
        Models::Cycle => cycle(vendor),
        Models::Printed(argv) => printed(
            vendor.name,
            argv,
            rows,
            kept_at(vendor.name).as_deref(),
            SystemTime::now(),
        ),
        Models::Json(argv) => printed(
            vendor.name,
            argv,
            slugs,
            kept_at(vendor.name).as_deref(),
            SystemTime::now(),
        ),
        Models::Ids(argv) => printed(
            vendor.name,
            argv,
            ids,
            kept_at(vendor.name).as_deref(),
            SystemTime::now(),
        ),
    }
}

/// The models in a listing of `ids`, each once and in order: an id ending in
/// `-<effort>`, for an effort `vendor`'s dial offers, is that model at that
/// effort. agy 1.5.29 prints `gemini-4-neon-high` and takes it as
/// `--model gemini-4-neon --effort high`.
fn named(vendor: &Vendor, ids: Vec<String>) -> Vec<String> {
    let mut models: Vec<String> = Vec::new();
    for id in ids {
        let model = without_effort(vendor, &id).map_or(id.clone(), |(model, _)| model.to_string());
        if !models.contains(&model) {
            models.push(model);
        }
    }
    models
}

/// `id` split into its model and its effort, when it ends in `-<effort>` for
/// an effort `vendor`'s dial offers.
fn without_effort<'a>(vendor: &Vendor, id: &'a str) -> Option<(&'a str, &'a str)> {
    let (model, effort) = id.rsplit_once('-')?;
    let offered = vendor.effort.is_some_and(|dial| {
        dial.cycle
            .iter()
            .any(|word| *word != DEFAULT && *word == effort)
    });
    (offered && !model.is_empty()).then_some((model, effort))
}

/// What is wrong with `model` at `effort` for a vendor that printed `ids`, or
/// `None`. agy 1.5.29 runs its default model, saying nothing, for a model it
/// does not list, an effort it does not list for the model, or an id that
/// names its effort beside an `--effort`, so amx refuses each before it
/// starts anything. With no listing, or no model asked for, nothing is known.
fn refusal(vendor: &Vendor, ids: &[String], model: &str, effort: &str) -> Option<String> {
    if ids.is_empty() || model == DEFAULT {
        return None;
    }
    let program = vendor.name;
    let models = named(vendor, ids.to_vec());
    let listed = |word: &str| ids.iter().any(|id| id == word);
    let a_model = models.iter().any(|named| named == model);
    let unknown = || format!("--model {model:?}: {program} lists {}", models.join(", "));
    if effort == DEFAULT {
        return (!a_model && !listed(model)).then(unknown);
    }
    if listed(&format!("{model}-{effort}")) {
        return None;
    }
    if a_model {
        let efforts: Vec<&str> = ids
            .iter()
            .filter_map(|id| without_effort(vendor, id))
            .filter(|(named, _)| *named == model)
            .map(|(_, effort)| effort)
            .collect();
        return Some(match efforts.is_empty() {
            true => format!(
                "--effort {effort:?}: {program} runs {model} at no effort of its own; leave --effort out"
            ),
            false => format!(
                "--effort {effort:?}: {program} runs {model} at {}",
                efforts.join(", ")
            ),
        });
    }
    if listed(model)
        && let Some((named, _)) = without_effort(vendor, model)
    {
        return Some(format!(
            "--model {model:?} names its effort; pass --model {named} --effort {effort}"
        ));
    }
    Some(unknown())
}

/// Whether `word` names one of `list`.
///
/// Matches the whole name or the part after the slash, since multi-provider
/// vendors write `provider/id` and people type the id. Substrings never match.
pub fn lists_model(list: &[String], word: &str) -> bool {
    list.iter()
        .any(|model| model == word || model.rsplit_once('/').is_some_and(|(_, id)| id == word))
}

/// The model dial's cycle without the default sentinel. A vendor with no model
/// dial offers nothing.
fn cycle(vendor: &Vendor) -> Vec<String> {
    let Some(dial) = vendor.model else {
        return Vec::new();
    };
    dial.cycle
        .iter()
        .filter(|word| **word != DEFAULT)
        .map(|word| word.to_string())
        .collect()
}

/// Where a harness's listing is cached, or `None` if there is nowhere to keep
/// one.
fn kept_at(name: &str) -> Option<PathBuf> {
    Some(paths::models_dir().ok()?.join(format!("{name}.txt")))
}

/// The listing `program` prints, from `cache` while it is fresh, otherwise by
/// running the program and parsing its output with `read`.
///
/// Empty when the program cannot run, fails, or prints nothing parseable. An
/// empty listing is not cached, so a vendor installed a minute later is found.
fn printed(
    program: &str,
    argv: &[&str],
    read: fn(&str) -> Vec<String>,
    cache: Option<&Path>,
    now: SystemTime,
) -> Vec<String> {
    if let Some(kept) = cache.and_then(|cache| fresh(cache, now)) {
        return kept;
    }
    let read = read_from(program, argv, read);
    if let Some(cache) = cache
        && !read.is_empty()
    {
        let _ = keep(cache, &read);
    }
    read
}

/// The cached listing, if written within [`FRESH_FOR`]. A file dated in the
/// future is treated as stale.
fn fresh(cache: &Path, now: SystemTime) -> Option<Vec<String>> {
    let written = std::fs::metadata(cache).ok()?.modified().ok()?;
    if now.duration_since(written).ok()? > FRESH_FOR {
        return None;
    }
    let kept: Vec<String> = std::fs::read_to_string(cache)
        .ok()?
        .lines()
        .filter(|line| !line.is_empty())
        .map(str::to_string)
        .collect();
    (!kept.is_empty()).then_some(kept)
}

/// Run the listing command and parse what it printed.
///
/// Retried once on `ETXTBSY`: the program may still be open for writing, by a
/// package manager installing it or by a child another thread forked before
/// exec. Without the retry, that moment would cache an empty list for an hour.
fn read_from(program: &str, argv: &[&str], read: fn(&str) -> Vec<String>) -> Vec<String> {
    let run = || {
        Command::new(program)
            .args(argv)
            // Never give the vendor the terminal; it could wait on input.
            .stdin(Stdio::null())
            .output()
    };
    let mut listing = run();
    if listing
        .as_ref()
        .is_err_and(|e| e.kind() == std::io::ErrorKind::ExecutableFileBusy)
    {
        std::thread::sleep(Duration::from_millis(20));
        listing = run();
    }
    match listing {
        Ok(listing) if listing.status.success() => read(&String::from_utf8_lossy(&listing.stdout)),
        _ => Vec::new(),
    }
}

/// Models from a plain listing, as `provider/id`: a header line, then one row
/// per model whose first two columns are provider and id.
fn rows(listing: &str) -> Vec<String> {
    listing
        .lines()
        .skip(1)
        .filter_map(|row| {
            let mut columns = row.split_whitespace();
            let provider = columns.next()?;
            let model = columns.next()?;
            Some(format!("{provider}/{model}"))
        })
        .collect()
}

/// Models from a listing with no header and one model per row: the first
/// tab-separated column, the id. What follows it is a name for people.
fn ids(listing: &str) -> Vec<String> {
    listing
        .lines()
        .filter_map(|row| row.split('\t').next())
        .map(str::trim)
        .filter(|id| !id.is_empty())
        .map(str::to_string)
        .collect()
}

/// Models from a JSON listing: the `slug` of each entry in `models` whose
/// `visibility` is `list`, in order. Hidden models are left out, and anything
/// that does not parse as that shape yields nothing.
fn slugs(listing: &str) -> Vec<String> {
    let Ok(listing) = serde_json::from_str::<serde_json::Value>(listing) else {
        return Vec::new();
    };
    listing["models"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|model| model["visibility"] == "list")
        .filter_map(|model| model["slug"].as_str())
        .map(str::to_string)
        .collect()
}

/// Cache a listing for the next spawn.
///
/// Written atomically: a concurrent spawn reading a partial list would trust
/// it for [`FRESH_FOR`].
fn keep(cache: &Path, list: &[String]) -> anyhow::Result<()> {
    if let Some(dir) = cache.parent() {
        std::fs::create_dir_all(dir)?;
    }
    crate::store::write_atomic(cache, list.join("\n").as_bytes())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::HarnessConfig;
    use crate::registry;
    use std::collections::BTreeMap;
    use std::os::unix::fs::PermissionsExt;
    use tempfile::TempDir;

    /// A config naming one harness's models.
    fn told(harness: &str, models: &[&str]) -> Config {
        Config {
            harnesses: BTreeMap::from([(
                harness.to_string(),
                HarnessConfig {
                    models: models.iter().map(|model| model.to_string()).collect(),
                    args: Vec::new(),
                    env: BTreeMap::new(),
                    remote_control: false,
                },
            )]),
            ..Config::default()
        }
    }

    /// The registry entry for a harness.
    fn entry(name: &str) -> &'static Vendor {
        registry::entry(name).unwrap_or_else(|| panic!("an entry for {name}"))
    }

    /// A stand-in vendor that prints `listing` when called with
    /// `--list-models` and fails otherwise.
    fn a_vendor_printing(dir: &Path, name: &str, listing: &str) -> String {
        let path = dir.join(name);
        std::fs::write(
            &path,
            format!(
                "#!/bin/sh\n[ \"$1\" = \"--list-models\" ] || exit 3\ncat <<'LISTING'\n{listing}LISTING\n"
            ),
        )
        .unwrap();
        std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o755)).unwrap();
        path.to_string_lossy().into_owned()
    }

    /// Two models under a header, as a vendor prints them.
    const LISTING: &str = "provider  model          context\n\
                           openai     gpt-5          400K\n\
                           anthropic  claude-opus-5  1M\n";

    #[test]
    fn a_harness_runs_the_models_its_own_table_names() {
        // The config's list wins over whatever the vendor offers.
        let config = told("claude", &["only-this-one"]);
        assert_eq!(models_of(entry("claude"), &config), ["only-this-one"]);
    }

    #[test]
    fn a_harness_with_no_table_runs_the_models_its_dial_cycles() {
        // The sentinel means "no model flag", so it is never listed.
        let list = models_of(entry("claude"), &Config::default());
        assert!(list.contains(&"haiku".to_string()), "{list:?}");
        assert!(!list.iter().any(|model| model == DEFAULT), "{list:?}");
        assert_eq!(
            list.len(),
            entry("claude").model.unwrap().cycle.len() - 1,
            "the cycle less the sentinel and nothing else: {list:?}"
        );
    }

    #[test]
    fn a_word_matches_a_model_whole_or_after_its_providers_slash() {
        let list = vec!["openai/gpt-5".to_string(), "haiku".to_string()];
        assert!(lists_model(&list, "openai/gpt-5"));
        assert!(lists_model(&list, "gpt-5"), "the id a person types");
        assert!(lists_model(&list, "haiku"));
        assert!(!lists_model(&list, "openai"), "the provider is not a model");
        assert!(!lists_model(&list, "gpt"), "nor is part of a name");
        assert!(!lists_model(&list, "gpt-5-mini"));
        assert!(!lists_model(&[], "haiku"));
    }

    #[test]
    fn a_printed_listing_is_read_past_its_header_as_a_provider_and_an_id() {
        let dir = TempDir::new().unwrap();
        let vendor = a_vendor_printing(dir.path(), "prints-models", LISTING);
        let cache = dir.path().join("models/pi.txt");

        let list = printed(
            &vendor,
            &["--list-models"],
            rows,
            Some(&cache),
            SystemTime::now(),
        );

        assert_eq!(list, ["openai/gpt-5", "anthropic/claude-opus-5"]);
        assert!(cache.exists(), "and it is kept for the next spawn");
    }

    #[test]
    fn a_listing_of_ids_offers_each_rows_first_column() {
        // `agy models` (1.5.29) prints no header on stdout, then one id and
        // its display name per row, tab-separated.
        let listing = "gemini-4-neon-high\tGemini 4 Neon (High)\nclaude-opus-5-5-low\tClaude Opus 5.5 (Low)\n\n";

        assert_eq!(ids(listing), ["gemini-4-neon-high", "claude-opus-5-5-low"]);
    }

    /// `agy models` on agy 1.5.29, abridged: one id per model and effort,
    /// and three orchestrator ids whose last word is not an effort.
    fn agy_ids() -> Vec<String> {
        [
            "gemini-4-neon-high",
            "gemini-4-neon-xhigh",
            "gemini-4-neon-low",
            "gemini-pro-orchestrator-neon",
            "gemini-pro-orchestrator",
            "claude-opus-5-5-low",
            "claude-opus-5-5-high",
        ]
        .map(str::to_string)
        .to_vec()
    }

    #[test]
    fn an_id_listing_names_each_model_once_without_its_effort() {
        // agy takes `--model gemini-4-neon --effort low`, and its own picker
        // lists the model once, so the model key walks names, not efforts.
        assert_eq!(
            named(entry("agy"), agy_ids()),
            [
                "gemini-4-neon",
                "gemini-pro-orchestrator-neon",
                "gemini-pro-orchestrator",
                "claude-opus-5-5"
            ]
        );
    }

    #[test]
    fn a_model_or_effort_agy_would_swap_for_its_default_is_refused() {
        // agy 1.5.29 runs Gemini 4 Neon at high, saying nothing, for a model
        // it does not list, an effort it does not list for the model, or a
        // model id that already names its effort beside an `--effort`.
        let agy = entry("agy");
        let ids = agy_ids();
        let refused = |model: &str, effort: &str| refusal(agy, &ids, model, effort);

        for (model, effort) in [
            ("gemini-4-neon", DEFAULT),
            ("gemini-4-neon", "low"),
            ("gemini-4-neon-high", DEFAULT),
            (DEFAULT, "max"),
            (DEFAULT, DEFAULT),
        ] {
            assert_eq!(refused(model, effort), None, "{model} at {effort}");
        }
        assert_eq!(
            refused("gemini-4-neon", "max").as_deref(),
            Some("--effort \"max\": agy runs gemini-4-neon at high, xhigh, low")
        );
        assert_eq!(
            refused("gemini-pro-orchestrator", "low").as_deref(),
            Some(
                "--effort \"low\": agy runs gemini-pro-orchestrator at no effort of its own; leave --effort out"
            )
        );
        assert_eq!(
            refused("gemini-4-neon-high", "low").as_deref(),
            Some(
                "--model \"gemini-4-neon-high\" names its effort; pass --model gemini-4-neon --effort low"
            )
        );
        assert_eq!(
            refused("gemini-0-ghost", DEFAULT).as_deref(),
            Some(
                "--model \"gemini-0-ghost\": agy lists gemini-4-neon, gemini-pro-orchestrator-neon, gemini-pro-orchestrator, claude-opus-5-5"
            )
        );
        assert_eq!(
            refusal(agy, &[], "gemini-0-ghost", "max"),
            None,
            "with no listing read there is nothing to check against"
        );
    }

    #[test]
    fn a_listing_read_inside_the_hour_is_the_one_already_kept() {
        // The second call asks the wrong way, so only the cache can answer.
        let dir = TempDir::new().unwrap();
        let vendor = a_vendor_printing(dir.path(), "prints-models", LISTING);
        let cache = dir.path().join("models/pi.txt");
        printed(
            &vendor,
            &["--list-models"],
            rows,
            Some(&cache),
            SystemTime::now(),
        );

        let list = printed(&vendor, &["--wrong"], rows, Some(&cache), SystemTime::now());

        assert_eq!(list, ["openai/gpt-5", "anthropic/claude-opus-5"]);
    }

    #[test]
    fn a_listing_older_than_an_hour_is_read_again() {
        let dir = TempDir::new().unwrap();
        let vendor = a_vendor_printing(dir.path(), "prints-models", LISTING);
        let cache = dir.path().join("models/pi.txt");
        keep(&cache, &["openai/gpt-4".to_string()]).unwrap();

        let later = SystemTime::now() + FRESH_FOR + Duration::from_secs(1);
        let list = printed(&vendor, &["--list-models"], rows, Some(&cache), later);

        assert_eq!(list, ["openai/gpt-5", "anthropic/claude-opus-5"]);
        assert_eq!(
            fresh(&cache, SystemTime::now()),
            Some(vec![
                "openai/gpt-5".to_string(),
                "anthropic/claude-opus-5".to_string()
            ]),
            "and what was read stands in place of what was there"
        );
    }

    #[test]
    fn a_listing_is_replaced_whole_under_a_reader() {
        let dir = TempDir::new().unwrap();
        let cache = dir.path().join("models/pi.txt");
        keep(
            &cache,
            &["openai/gpt-4".to_string(), "openai/gpt-4o".to_string()],
        )
        .unwrap();
        let mut reading = std::fs::File::open(&cache).unwrap();

        keep(&cache, &["openai/gpt-5".to_string()]).unwrap();

        let mut read = String::new();
        std::io::Read::read_to_string(&mut reading, &mut read).unwrap();
        assert_eq!(
            read, "openai/gpt-4\nopenai/gpt-4o",
            "a reader that opened the old listing reads all of it"
        );
        assert_eq!(std::fs::read_to_string(&cache).unwrap(), "openai/gpt-5");
    }

    #[test]
    fn a_listing_nobody_could_read_is_no_models_and_nothing_kept() {
        // Every failure yields no models and caches nothing.
        let dir = TempDir::new().unwrap();
        let cache = dir.path().join("models/pi.txt");
        let now = SystemTime::now();

        let missing = dir.path().join("no-such-vendor");
        let vendor = a_vendor_printing(dir.path(), "prints-models", LISTING);
        let says_nothing = a_vendor_printing(dir.path(), "prints-nothing", "");

        for asked in [
            printed(
                &missing.to_string_lossy(),
                &["--list-models"],
                rows,
                Some(&cache),
                now,
            ),
            printed(&vendor, &["--every-model"], rows, Some(&cache), now),
            printed(&says_nothing, &["--list-models"], rows, Some(&cache), now),
        ] {
            assert!(asked.is_empty(), "{asked:?}");
        }
        assert!(!cache.exists(), "nothing worth keeping was read");
    }

    /// Models as codex 0.157.1's `debug models` prints them, trimmed: two
    /// listed, one hidden.
    const JSON: &str = r#"{"models":[{"slug":"gpt-6-astra","display_name":"GPT-6-Astra","visibility":"list","priority":1},{"slug":"gpt-5.5","display_name":"GPT-5.5","visibility":"list","priority":9},{"slug":"codex-auto-review","display_name":"Codex Auto Review","visibility":"hide","priority":30}]}"#;

    #[test]
    fn a_json_listing_offers_the_slugs_it_lists_and_not_the_ones_it_hides() {
        assert_eq!(slugs(JSON), ["gpt-6-astra", "gpt-5.5"]);
        for malformed in ["", "not json", "{}", r#"{"models":{}}"#, "[1,2]"] {
            assert!(slugs(malformed).is_empty(), "{malformed:?}");
        }
        assert_eq!(
            slugs(r#"{"models":[{"visibility":"list"},{"slug":"x","visibility":"list"}]}"#),
            ["x"],
            "a model with no slug is no model"
        );
    }

    #[test]
    fn a_json_listing_is_asked_for_by_its_words_and_kept_like_a_printed_one() {
        let dir = TempDir::new().unwrap();
        let path = dir.path().join("prints-json");
        std::fs::write(
            &path,
            format!(
                "#!/bin/sh\n[ \"$1 $2\" = \"debug models\" ] || exit 3\ncat <<'LISTING'\n{JSON}\nLISTING\n"
            ),
        )
        .unwrap();
        std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o755)).unwrap();
        let vendor = path.to_string_lossy().into_owned();
        let cache = dir.path().join("models/codex.txt");

        let list = printed(
            &vendor,
            &["debug", "models"],
            slugs,
            Some(&cache),
            SystemTime::now(),
        );

        assert_eq!(list, ["gpt-6-astra", "gpt-5.5"]);
        assert_eq!(
            printed(
                &vendor,
                &["--wrong"],
                slugs,
                Some(&cache),
                SystemTime::now()
            ),
            ["gpt-6-astra", "gpt-5.5"],
            "and read inside the hour out of what was kept"
        );
    }

    #[test]
    fn a_harness_with_nowhere_to_keep_a_listing_reads_it_every_time() {
        let dir = TempDir::new().unwrap();
        let vendor = a_vendor_printing(dir.path(), "prints-models", LISTING);

        let list = printed(&vendor, &["--list-models"], rows, None, SystemTime::now());

        assert_eq!(list, ["openai/gpt-5", "anthropic/claude-opus-5"]);
    }
}
