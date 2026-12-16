//! agy support, driven through mock agy.
//!
//! agy mints its conversation id at launch, resumes by `--conversation`,
//! takes its first prompt by `--prompt-interactive`, and loads amx's hooks
//! from a plugin under `~/.gemini/config`. It fires no hook while a
//! permission box is open or when Esc ends a turn, so those are read off the
//! pane. These tests cover the record moving on agy's camelCase payloads,
//! the answer read from its transcript, the trust screen answered on the
//! argv, and the states only the pane shows.
//!
//! `tests/mock_agy/agy` is found on PATH and replays scenarios over the
//! screens captured from agy 1.5.29 in `tests/agy/screens`. It runs
//! `amx _hook` through a shell with the payload on stdin, as agy does, so
//! this build of amx is put on PATH too. It exits if a handler prints
//! anything, because agy reads `{}` from a PreToolUse handler as a denial.

mod common;

use common::{AMX, Harness, said_in, status, until_read};
use serde_json::json;
use std::path::{Path, PathBuf};

const TASK: &str = "fix the login bug";

/// The last response in `takes-a-turn`'s transcript. agy's Stop carries no
/// answer.
const ANSWERED: &str = "I moved the timeout into the config, and the tests pass.";

/// The mock agy directory: the stand-in and its scenarios.
fn fixtures() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/mock_agy")
}

fn scenario(name: &str) -> PathBuf {
    fixtures()
        .join("scenarios")
        .join(format!("{name}.scenario"))
}

/// PATH with mock agy and this build of amx (as `amx`, the name the plugin's
/// hooks.json runs) in front.
fn path_to_agy(amx: &Harness) -> String {
    let bin = amx.home().join("bin");
    if !bin.join("amx").exists() {
        std::fs::create_dir_all(&bin).expect("a directory for amx");
        std::os::unix::fs::symlink(AMX, bin.join("amx")).expect("amx on the PATH");
    }
    let ours = format!("{}:{}", bin.display(), fixtures().display());
    // The suite's quiet notify-send before the rest, so no question raises
    // a real notice.
    format!("{ours}:{}", common::quiet_path())
}

/// Run amx with mock agy on PATH, playing `scenario_name`.
///
/// Both go in the environment, which a spawn passes on to its pane.
fn amx_with_agy(amx: &Harness, scenario_name: &str, args: &[&str]) -> std::process::Output {
    amx.amx_command(args)
        .env("PATH", path_to_agy(amx))
        .env("MOCK_AGY_SCENARIO", scenario(scenario_name))
        .env_remove("ANTIGRAVITY_CONVERSATION_ID")
        .output()
        .expect("running amx")
}

/// Start an agent on agy with `amx new`, with or without a task.
fn start(amx: &Harness, id: &str, scenario_name: &str, task: Option<&str>) {
    let dir = amx.home().to_string_lossy().into_owned();
    let mut args = vec!["new", "--name", id, "--dir", &dir, "--agent", "agy"];
    args.extend(task);
    let out = amx_with_agy(amx, scenario_name, &args);
    assert!(
        out.status.success(),
        "amx new: {}",
        String::from_utf8_lossy(&out.stderr)
    );
}

/// The rest of the latest pane line that starts with `opening`, once there
/// is one.
fn said(amx: &Harness, id: &str, opening: &str) -> String {
    let pane = amx.pane_of(id);
    amx.until(&format!("the vendor to say {opening}"), || {
        said_in(amx, &pane)
            .lines()
            .rev()
            .find_map(|line| line.strip_prefix(opening))
            .map(str::to_string)
    })
}

/// The conversation id the stand-in printed.
fn minted(amx: &Harness, id: &str) -> String {
    let session = said(amx, id, "session: started ");
    assert_eq!(session.len(), 36, "a uuid: {session}");
    session
}

/// The transcript agy keeps for `session` under this harness's home.
fn transcript(amx: &Harness, session: &str) -> PathBuf {
    amx.home()
        .join(".gemini/antigravity-cli/brain")
        .join(session)
        .join(".system_generated/logs/transcript_full.jsonl")
}

/// Assert the stand-in reported no error and is still running.
fn heard_nothing_back(amx: &Harness, id: &str) {
    let pane = amx.pane_of(id);
    let history = said_in(amx, &pane);
    assert!(
        !history.contains("mock agy:"),
        "the stand-in said something went wrong:\n{history}"
    );
    assert!(amx.pane_alive(&pane), "the stand-in is still running");
}

#[test]
fn an_agy_turn_moves_the_record_by_its_hooks_and_answers_from_its_transcript() {
    let amx = Harness::new();
    amx.config("trust = true\n");
    let id = "fix-login-a1b";
    start(&amx, id, "takes-a-turn", Some(TASK));
    let session = minted(&amx, id);
    assert_eq!(said(&amx, id, "prompt: "), TASK);

    let agent = until_read(&amx, id, "idle");
    assert_eq!(agent["evidence"], "hooks", "agy's own word: {agent}");
    assert_eq!(agent["result"], ANSWERED, "{agent}");

    // SessionStart names the conversation and transcript at the first turn.
    let meta = amx.meta(id);
    assert_eq!(meta["session"], session, "{meta}");
    assert_eq!(
        meta["transcript"],
        json!(transcript(&amx, &session)),
        "{meta}"
    );
    let kinds = amx.event_kinds(id);
    for word in ["SessionStart", "PreInvocation", "PreToolUse", "Stop"] {
        assert!(kinds.iter().any(|kind| kind == word), "{word} in {kinds:?}");
    }
    assert_eq!(
        kinds.iter().filter(|kind| *kind == "PreInvocation").count(),
        1,
        "the model called again inside the turn opens no second one: {kinds:?}"
    );

    let out = amx.amx(&["result", id, "--timeout", "30"]);
    assert!(
        out.status.success(),
        "amx result: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    assert_eq!(String::from_utf8_lossy(&out.stdout).trim(), ANSWERED);

    // Five handlers ran and `amx _hook` printed nothing.
    heard_nothing_back(&amx, id);
}

#[test]
fn agys_trust_screen_is_answered_on_its_argv_for_the_folder_it_runs_in() {
    let amx = Harness::new();
    amx.config("trust = true\n");
    let id = "fix-login-a1b";
    start(&amx, id, "takes-a-turn", Some(TASK));

    let home = amx.home().to_string_lossy().into_owned();
    assert_eq!(
        said(&amx, id, "argv: "),
        format!(
            "--settings={{\"trustedWorkspaces\":[{}]}} --prompt-interactive={TASK}",
            json!(home)
        )
    );
    until_read(&amx, id, "idle");
    assert!(
        !amx.home()
            .join(".gemini/antigravity-cli/settings.json")
            .exists(),
        "nothing written to agy's own settings"
    );
}

#[test]
fn an_agy_without_the_trust_key_waits_on_its_trust_screen() {
    let amx = Harness::new();
    let id = "fix-login-a1b";
    start(&amx, id, "takes-a-turn", Some(TASK));
    assert_eq!(
        said(&amx, id, "argv: "),
        format!("--prompt-interactive={TASK}")
    );

    let agent = until_read(&amx, id, "waiting");
    assert_eq!(agent["evidence"], "screen", "{agent}");
    assert_eq!(agent["rule"], "folder_trust", "{agent}");
    let pane = amx.capture(&amx.pane_of(id));
    assert!(
        pane.contains("Do you trust the contents of this project?"),
        "{pane}"
    );
}

#[test]
fn an_agy_asking_a_question_is_waiting_on_it_and_the_card_shows_it() {
    let amx = Harness::new();
    amx.config("trust = true\n");
    let id = "fix-login-a1b";
    start(&amx, id, "asks-a-question", Some(TASK));

    let agent = amx.until("the question on the record", || {
        let agent = status(&amx, id);
        (agent["question"] == json!("Tea or coffee?")).then_some(agent)
    });
    assert_eq!(agent["state"], "waiting", "{agent}");
    assert_eq!(agent["evidence"], "hooks", "ask_question said so: {agent}");

    let view = amx.in_a_terminal(&[], &[]);
    let card = common::card_on(&amx, &view, id);
    for said in ["Tea or coffee?", "Tea", "Coffee"] {
        assert!(card.contains(said), "{said} on the card:\n{card}");
    }
    heard_nothing_back(&amx, id);
}

#[test]
fn an_agy_asking_leave_to_run_a_command_is_waiting_by_its_pane() {
    let amx = Harness::new();
    amx.config("trust = true\n");
    let id = "fix-login-a1b";
    start(&amx, id, "asks-permission", Some(TASK));
    amx.until_shown(id, "No, cancel");

    let agent = until_read(&amx, id, "waiting");
    assert_eq!(agent["evidence"], "screen", "agy fires no hook: {agent}");
    assert_eq!(agent["rule"], "permission_prompt", "{agent}");
    // The rows a `y` or `n` is turned into, since agy's menus take numbers.
    let agent = amx.until("the box's rows on the record", || {
        let agent = status(&amx, id);
        (agent["options"].as_array().map(Vec::len) == Some(4)).then_some(agent)
    });
    assert_eq!(agent["question"], "Run this command?", "{agent}");
    assert_eq!(agent["options"][0], "Yes, run command", "{agent}");
    assert_eq!(agent["options"][3], "No, cancel", "{agent}");
}

#[test]
fn an_esc_amx_types_ends_an_agy_turn_that_sends_no_stop() {
    let amx = Harness::new();
    amx.config("trust = true\n");
    let id = "fix-login-a1b";
    start(&amx, id, "is-interrupted", Some(TASK));
    amx.until(&format!("{id} to record its tool call"), || {
        amx.event_kinds(id)
            .iter()
            .any(|kind| kind == "PreToolUse")
            .then_some(())
    });

    let out = amx.amx(&["interrupt", id]);
    assert!(
        out.status.success(),
        "amx interrupt: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    amx.until_shown(id, "Interrupted");

    // amx typed the Esc, so it reads the pane at once.
    let agent = until_read(&amx, id, "idle");
    assert_eq!(agent["evidence"], "screen", "{agent}");
    assert_eq!(agent["rule"], "prompt", "{agent}");
    assert!(
        !amx.event_kinds(id).iter().any(|kind| kind == "Stop"),
        "agy said nothing: the pane did"
    );
}

#[test]
fn a_message_sent_to_agy_is_confirmed_by_its_turn_and_answered_by_its_stop() {
    let amx = Harness::new();
    amx.config("trust = true\n");
    let id = "fix-login-a1b";
    start(&amx, id, "takes-a-message", Some(TASK));
    until_read(&amx, id, "idle");

    let out = amx.amx(&["send", id, "and now the linter"]);
    assert!(
        out.status.success(),
        "amx send: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    assert_eq!(said(&amx, id, "typed: "), "and now the linter");

    let agent = amx.until("the second answer", || {
        let agent = status(&amx, id);
        (agent["result"] == json!("The linter is clean.")).then_some(agent)
    });
    assert_eq!(agent["state"], "idle", "{agent}");
    heard_nothing_back(&amx, id);
}

#[test]
fn resume_carries_agy_on_in_the_conversation_it_minted() {
    let amx = Harness::new();
    amx.config("trust = true\n");
    let id = "fix-login-a1b";
    start(&amx, id, "takes-a-turn", Some(TASK));
    let session = minted(&amx, id);
    until_read(&amx, id, "idle");
    amx.amx(&["stop", id, "--force"]);

    let out = amx_with_agy(&amx, "takes-a-turn", &["resume", id]);
    assert!(
        out.status.success(),
        "amx resume: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    let argv = said(&amx, id, "argv: ");
    assert!(
        argv.contains(&format!("--conversation {session}")),
        "the conversation agy minted: {argv}"
    );
    assert_eq!(said(&amx, id, "session: resumed "), session);
    until_read(&amx, id, "idle");
    assert_eq!(amx.meta(id)["session"], session, "the same conversation");
}

#[test]
fn a_model_only_agy_lists_starts_agy_and_one_it_does_not_is_refused() {
    let amx = Harness::new();
    amx.config("trust = true\n");
    let dir = amx.home().to_string_lossy().into_owned();
    let new = |id: &str, model: &str| {
        amx_with_agy(
            &amx,
            "takes-a-turn",
            &["new", "--name", id, "--dir", &dir, "--model", model, TASK],
        )
    };

    // agy's picker and amx's model key name the model; a full id from
    // `agy models` still picks agy.
    for (id, model) in [
        ("named-a1b", "gemini-4-neon"),
        ("whole-c3d", "gemini-4-neon-low"),
    ] {
        let out = new(id, model);
        assert!(
            out.status.success(),
            "amx new --model {model}: {}",
            String::from_utf8_lossy(&out.stderr)
        );
        assert_eq!(amx.meta(id)["agent"], "agy");
        let argv = said(&amx, id, "argv: ");
        assert!(argv.contains(&format!("--model {model} ")), "{argv}");
    }

    let out = new("unlisted-b2c", "gemini-0-ghost");
    assert!(!out.status.success(), "a model agy does not list");
    let why = String::from_utf8_lossy(&out.stderr);
    assert!(why.contains("agy models"), "{why}");
}

#[test]
fn an_agy_model_runs_at_an_effort_agy_lists_for_it_and_no_other() {
    // agy 1.5.29 runs its default model, saying nothing, for an effort it
    // does not list for the model, so amx refuses it before starting.
    let amx = Harness::new();
    amx.config("trust = true\n");
    let dir = amx.home().to_string_lossy().into_owned();
    let new = |id: &str, model: &str, effort: &str| {
        amx_with_agy(
            &amx,
            "takes-a-turn",
            &[
                "new", "--name", id, "--dir", &dir, "--agent", "agy", "--model", model, "--effort",
                effort, TASK,
            ],
        )
    };

    let out = new("low-a1b", "gemini-4-neon", "low");
    assert!(
        out.status.success(),
        "amx new: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    let argv = said(&amx, "low-a1b", "argv: ");
    assert!(
        argv.contains("--model gemini-4-neon --effort low"),
        "{argv}"
    );

    let out = new("max-b2c", "gemini-4-neon", "max");
    assert_eq!(out.status.code(), Some(64), "an effort agy does not list");
    let why = String::from_utf8_lossy(&out.stderr);
    assert!(why.contains("agy runs gemini-4-neon at high, low"), "{why}");

    let out = new("whole-c3d", "gemini-4-neon-high", "low");
    assert_eq!(out.status.code(), Some(64), "an id that names its effort");
    let why = String::from_utf8_lossy(&out.stderr);
    assert!(
        why.contains("pass --model gemini-4-neon --effort low"),
        "{why}"
    );
}

/// A mock agy started by hand in a tmux session of its own, as a person
/// would, returning its pane once its first turn is written.
///
/// tmux reports a pane's command by the name its process was started as, so
/// the shell running the stand-in is started through a symlink called
/// `agy`. The pane has amx on PATH and this harness's state and home, but
/// no agent id.
fn an_agy_started_by_hand(amx: &Harness, scenario_name: &str) -> (String, String) {
    let named = amx.home().join("agy");
    std::os::unix::fs::symlink("/bin/sh", &named).expect("a shell called agy");
    let state = amx.state_root();
    let state = state.parent().expect("the state directory");
    let pane = amx.tmux(&[
        "new-session",
        "-d",
        "-c",
        &amx.home().to_string_lossy(),
        "-P",
        "-F",
        "#{pane_id}",
        "--",
        "env",
        "-u",
        "AMX_ID",
        "-u",
        "AMX_DIR",
        &format!("MOCK_AGY_SCENARIO={}", scenario(scenario_name).display()),
        &format!("PATH={}", path_to_agy(amx)),
        &format!("AMX_STATE_DIR={}", state.display()),
        &format!("HOME={}", amx.home().display()),
        &named.to_string_lossy(),
        &fixtures().join("agy").to_string_lossy(),
        &format!(
            "--settings={{\"trustedWorkspaces\":[{}]}}",
            json!(amx.home().to_string_lossy())
        ),
        &format!("--prompt-interactive={TASK}"),
    ]);
    let session = amx.until("the conversation agy minted", || {
        said_in(amx, &pane)
            .lines()
            .find_map(|line| line.strip_prefix("session: started "))
            .map(str::to_string)
    });
    amx.until("the first turn's answer", || {
        std::fs::read_to_string(transcript(amx, &session))
            .ok()
            .filter(|lines| lines.contains("Fixed."))
            .map(|_| ())
    });
    (pane, session)
}

#[test]
fn adopt_takes_over_an_agy_by_the_conversation_its_tool_shell_names() {
    let amx = Harness::new();
    let (pane, session) = an_agy_started_by_hand(&amx, "takes-a-message");

    // Run `amx adopt` as agy's shell tool would: ANTIGRAVITY_CONVERSATION_ID
    // names the conversation.
    let id = "their-agy-a1b";
    let out = amx
        .amx_command(&["adopt", "--name", id, "--task", TASK])
        .env_remove("CLAUDE_CODE_SESSION_ID")
        .env_remove("PI_SESSION_ID")
        .env_remove("CODEX_SESSION_ID")
        .env("ANTIGRAVITY_CONVERSATION_ID", &session)
        .env("TMUX_PANE", &pane)
        .output()
        .expect("running amx adopt");
    assert!(
        out.status.success(),
        "amx adopt: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    assert_eq!(amx.meta(id)["agent"], "agy");
    assert_eq!(amx.meta(id)["session"], session);

    // The hooks carry no AMX_ID and reach the record by conversation id.
    let out = amx.amx(&["send", id, "and now the linter"]);
    assert_eq!(
        out.status.code(),
        Some(0),
        "agy took the message: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    let out = amx.amx(&["result", id, "--timeout", "30"]);
    assert!(
        out.status.success(),
        "amx result: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    assert_eq!(
        String::from_utf8_lossy(&out.stdout).trim(),
        "The linter is clean."
    );
}
