//! agy's entry in the vendor table: Google's Antigravity CLI.
//!
//! Every value is agy's own spelling, checked against agy 1.5.29: its
//! `--help`, its bundled customization docs, and live runs with a hook that
//! logged each payload. Re-check on every vendor bump: a renamed flag turns a
//! dial into a spawn that fails.

use serde_json::{Value, json};

use super::{
    Capability, Catalog, DEFAULT, DialSpec, Hooks, Models, Moment, Place, Resume, SessionSpec,
    Transcript, Unasked, Vendor, Wire, Wiring,
};

/// agy's entry in the table.
pub const VENDOR: Vendor = Vendor {
    name: "agy",
    // Open: `--model` takes any id `agy models` lists, and agy names no
    // aliases.
    model: Some(DialSpec::open("--model", &[DEFAULT])),
    // `agy models` prints one `id<TAB>name` row per model on stdout; its
    // spinner goes to stderr.
    models: Models::Ids(&["models"]),
    // Closed: `--mode` takes exactly these. `auto` is agy's default.
    permission: Some(DialSpec::closed(
        "--mode",
        &[DEFAULT, "accept-edits", "auto", "plan"],
    )),
    // Closed: `--effort` documents exactly these levels.
    effort: Some(DialSpec::closed(
        "--effort",
        &[DEFAULT, "none", "low", "medium", "high", "xhigh", "max"],
    )),
    // agy mints its own ids and has no flag to take one, so the first
    // prompt's SessionStart names the session. `--conversation <id>` resumes
    // one; `-r` and `--resume` are its aliases and `-c, --continue` opens the
    // newest. A resume fires no SessionStart. No fork flag.
    session: Some(SessionSpec {
        start: None,
        resume: Resume::Flag {
            flag: "--conversation",
            joined: false,
        },
        conflicts: &["-c", "--continue", "-r", "--resume"],
        fork: None,
    }),
    // Set on every command `run_command` starts, to the conversation's id.
    session_env: Some("ANTIGRAVITY_CONVERSATION_ID"),
    // Everything agy sets on a command it runs. Inherited, they would make a
    // new agy think it is that conversation's step.
    not_inherited: &[
        "ANTIGRAVITY_CONVERSATION_ID",
        "ANTIGRAVITY_ROOT_CONVERSATION_ID",
        "ANTIGRAVITY_TRAJECTORY_ID",
        "ANTIGRAVITY_SOURCE_METADATA",
        "ANTIGRAVITY_AGENT",
        "ANTIGRAVITY_PROJECT_ID",
        "ANTIGRAVITY_APP_DATA_DIR",
        "ANTIGRAVITY_LS_VERSION",
    ],
    // Hook payloads name the transcript. No Fork: agy has no fork flag.
    // Trust is a `--settings` object naming the pane's folder, which lasts
    // one run and writes nothing; see `crate::trust`.
    capabilities: &[
        Capability::Hooks,
        Capability::Transcript,
        Capability::Resume,
        Capability::Adopt,
        Capability::Trust,
    ],
    hooks: Some(HOOKS),
    // Read off live panes at three widths.
    screens: Some(include_str!("../../assets/screen-rules-agy.toml")),
    transcript: Some(Transcript::Agy),
    // Skills from the project's `.agents/skills`, then the person's
    // `~/.gemini/config/skills` and `~/.agents/skills`, each run as `/name`.
    // agy reads the project places from the cwd up to the repository root;
    // amx reads them only where the agent runs.
    //
    // The built-ins are what agy's `/` list offers ahead of the person's
    // skills, in its order, then the skills agy ships. `/plan` is agy's own
    // and hides a skill of that name.
    catalog: Some(Catalog {
        skills: &[
            Place::Project(".agents/skills"),
            Place::Person(".gemini/config/skills"),
            Place::Person(".agents/skills"),
        ],
        commands: &[],
        agents: &[],
        agent_flag: None,
        builtins: &[
            "add-dir",
            "agents",
            "artifact",
            "btw",
            "changelog",
            "clear",
            "config",
            "context",
            "copy",
            "credits",
            "diff",
            "effort",
            "exit",
            "feedback",
            "fork",
            "help",
            "hooks",
            "keybindings",
            "logout",
            "mcp",
            "model",
            "open",
            "permissions",
            "plugin",
            "projects",
            "record",
            "remote-control",
            "rename",
            "resume",
            "rewind",
            "skills",
            "statusline",
            "tasks",
            "theme",
            "thinking",
            "title",
            "usage",
            "voice",
            "goal",
            "compact",
            "schedule",
            "browser",
            "plan",
            "grill-me",
            "teamwork",
            "learn",
            "boost",
            "agy-customizations",
            "antigravity-guide",
            "run-workflow",
            "swarm",
        ],
        sigil: '/',
        skill_prefix: "",
        runs_unlisted: false,
    }),
    // agy refuses a positional prompt, so the task goes on
    // `--prompt-interactive=`, which reads a word starting with `-` as text.
    ends_options: None,
    names: &[],
    remote_flag: None,
    // `!` at the start of the composer switches it to bash mode.
    shell_sigil: Some('!'),
    attaches_at: false,
    // Esc with a message queued puts it back in the composer, unsent.
    restores_queued_on_cancel: true,
    menus_take_letters: false,
    prompt_flag: Some("--prompt-interactive"),
    // `/` opens the command list and `@` the file and conversation picker.
    popups: &['/', '@'],
    cancel_presses: 1,
    interrupt_signal: None,
    launch: &[],
    // `--mode` is the permission dial's own flag. `--settings` can grant
    // permissions and trust folders; it takes the next word.
    unasked: &[
        Unasked::bare("--dangerously-skip-permissions"),
        Unasked::valued("--settings"),
    ],
    images: None,
};

/// agy's lifecycle hooks and the words amx reads its payloads in.
///
/// agy loads every plugin under `~/.gemini/config/plugins/` that has a
/// `plugin.json`, with no install step, and runs the `hooks.json` at its
/// root. No variable moves that directory. A running agy reads its hooks at
/// start.
///
/// Payloads are camelCase and name the event `hookEventName`; [`translated`]
/// rewrites them into the keys `crate::hook` reads, under agy's own event
/// names. Measured on 1.5.29:
///
/// - SessionStart fires at the first prompt, not at launch, and not on a
///   resume.
/// - PreInvocation fires before every model call; only the first of a turn
///   starts one. A queued message arrives as a new turn after Stop.
/// - Nothing fires while a permission box is open, and nothing when Esc ends
///   a turn.
///
/// PostToolUse is not wired: it can arrive after Stop.
pub const HOOKS: Hooks = Hooks {
    wire: Wire::Plugin {
        dir_env: None,
        dir: ".gemini/config/plugins/amx",
        path: "plugins/amx",
        files: &[
            ("plugin.json", include_str!("../../assets/agy/plugin.json")),
            ("hooks.json", include_str!("../../assets/agy/hooks.json")),
        ],
    },
    opt_in: &[],
    events: &[
        Wiring::new(Moment::Started, "SessionStart"),
        Wiring::new(Moment::Prompted, "PreInvocation"),
        Wiring::with_matcher(Moment::Calling, "PreToolUse"),
        Wiring::new(Moment::Ended, "Stop"),
    ],
    matcher: "*",
    // Its questions come as `{question, options: [<label>...]}`.
    question_tool: "ask_question",
    // agy sends no notices and writes no permission sentence a payload
    // carries.
    idle_notice: "",
    permission_notice: "",
    question_notices: &[],
    permission_sentence: "",
    injected: &[],
    // SessionStart carries no source.
    fresh_start: None,
    question_kinds: &[],
    agent_tools: &[],
    shell_tool: "",
    limit_error: "",
    resume_notice: "",
};

/// A hook payload in the keys `crate::hook` reads, or `None` for one amx
/// does not hear. A payload that is not agy's is returned as it came.
///
/// - A subagent reports under its own `conversationId` with the agent's as
///   `rootConversationId`. It keeps the agent's session and names itself in
///   `agent_id`, which marks it a subagent's.
/// - A PreInvocation after the first of a turn (`invocationNum` above 0) is
///   the model called again after a tool, not a prompt.
/// - A call's `toolCall` becomes `tool_name` and `tool_input`, with the
///   question tool's options as labels.
/// - Stop's `terminationReason` becomes `stop_reason`, `USER_CANCELED` as
///   `aborted` and `ERROR` as `error`, which keep a cut turn from answering.
pub fn translated(payload: Value) -> Option<Value> {
    let Some(event) = payload["hookEventName"].as_str() else {
        return Some(payload);
    };
    if event == "PreInvocation" && payload["invocationNum"].as_u64().unwrap_or(0) > 0 {
        return None;
    }
    let own = payload["conversationId"].as_str().unwrap_or_default();
    let root = payload["rootConversationId"]
        .as_str()
        .filter(|root| !root.is_empty())
        .unwrap_or(own);
    let mut read = json!({
        "hook_event_name": event,
        "session_id": root,
        "cwd": payload["cwd"],
    });
    if own != root {
        read["agent_id"] = json!(own);
    }
    if let Some(transcript) = payload["transcriptPath"].as_str() {
        read["transcript_path"] = json!(transcript);
    }
    if event == "PreInvocation" {
        read["prompt"] = payload["lastUserInput"].clone();
    }
    let call = &payload["toolCall"];
    if let Some(tool) = call["name"].as_str() {
        read["tool_name"] = json!(tool);
        read["tool_use_id"] = call["id"].clone();
        read["tool_input"] = match tool == HOOKS.question_tool {
            true => questions(&call["args"]),
            false => call["args"].clone(),
        };
    }
    if let Some(reason) = payload["terminationReason"].as_str() {
        read["stop_reason"] = json!(match reason {
            "USER_CANCELED" => "aborted",
            "ERROR" => "error",
            other => other,
        });
    }
    Some(read)
}

/// The question tool's arguments as the menu `crate::hook` reads: each
/// option a `label`, and `multiSelect` for agy's `is_multi_select`.
fn questions(args: &Value) -> Value {
    let asked: Vec<Value> = args["questions"]
        .as_array()
        .into_iter()
        .flatten()
        .map(|question| {
            let options: Vec<Value> = question["options"]
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(|option| option.as_str())
                .map(|label| json!({ "label": label }))
                .collect();
            json!({
                "question": question["question"],
                "options": options,
                "multiSelect": question["is_multi_select"] == true,
            })
        })
        .collect();
    json!({ "questions": asked })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The fields every agy 1.5.29 payload carries, for a conversation run
    /// from `/srv/app`.
    fn sent(event: &str, more: Value) -> Value {
        let mut payload = json!({
            "artifactDirectoryPath": "/home/person/.gemini/antigravity-cli/brain/8b35cb69-66c6-41ad-87c4-ffee54314f6f",
            "conversationId": "8b35cb69-66c6-41ad-87c4-ffee54314f6f",
            "cwd": "/srv/app",
            "hookEventName": event,
            "lastUserInput": "Run the shell command 'echo hi' and then reply with just the word done.",
            "modelName": "gemini-4-neon-high",
            "rootConversationId": "8b35cb69-66c6-41ad-87c4-ffee54314f6f",
            "transcriptPath": "/home/person/.gemini/antigravity-cli/brain/8b35cb69-66c6-41ad-87c4-ffee54314f6f/.system_generated/logs/transcript_full.jsonl",
            "workspacePaths": ["/srv/app"]
        });
        for (key, value) in more.as_object().unwrap() {
            payload[key] = value.clone();
        }
        payload
    }

    const ID: &str = "8b35cb69-66c6-41ad-87c4-ffee54314f6f";
    const TRANSCRIPT: &str = "/home/person/.gemini/antigravity-cli/brain/8b35cb69-66c6-41ad-87c4-ffee54314f6f/.system_generated/logs/transcript_full.jsonl";

    #[test]
    fn agy_is_wired_through_a_plugin_under_its_global_config() {
        let Wire::Plugin {
            dir_env,
            dir,
            files,
            ..
        } = HOOKS.wire
        else {
            panic!("agy loads hooks from a plugin directory");
        };
        assert_eq!(dir, ".gemini/config/plugins/amx");
        assert_eq!(dir_env, None, "no variable moves agy's config dir");
        let file = |name: &str| -> Value {
            let (_, body) = files.iter().find(|(file, _)| *file == name).unwrap();
            serde_json::from_str(body).unwrap()
        };
        assert_eq!(file("plugin.json")["name"], "amx");

        // One hook named amx, each event's handler flat but PreToolUse's,
        // which agy reads grouped under a matcher.
        let hooks = file("hooks.json");
        let ours = hooks["amx"].as_object().expect("a hook named amx");
        assert_eq!(ours.len(), HOOKS.events.len());
        for wiring in HOOKS.events {
            let entry = &ours[wiring.event][0];
            let handler = match wiring.matched {
                true => {
                    assert_eq!(entry["matcher"], HOOKS.matcher);
                    &entry["hooks"][0]
                }
                false => entry,
            };
            assert_eq!(handler["command"], "amx _hook", "{}", wiring.event);
        }
    }

    #[test]
    fn agy_payloads_are_read_in_amxs_keys_under_agys_event_names() {
        assert_eq!(
            translated(sent("SessionStart", json!({}))),
            Some(json!({
                "hook_event_name": "SessionStart",
                "session_id": ID,
                "cwd": "/srv/app",
                "transcript_path": TRANSCRIPT,
            }))
        );
        assert_eq!(
            translated(sent(
                "PreInvocation",
                json!({ "invocationNum": 0, "initialNumSteps": 1 })
            )),
            Some(json!({
                "hook_event_name": "PreInvocation",
                "session_id": ID,
                "cwd": "/srv/app",
                "transcript_path": TRANSCRIPT,
                "prompt": "Run the shell command 'echo hi' and then reply with just the word done.",
            }))
        );
        assert_eq!(
            translated(sent(
                "PreToolUse",
                json!({
                    "stepIdx": 2,
                    "toolCall": {
                        "args": { "CommandLine": "echo hi", "WaitMsBeforeAsync": 5000, "toolSummary": "Echo hi" },
                        "id": "call_15900778777994488442",
                        "name": "run_command"
                    }
                })
            )),
            Some(json!({
                "hook_event_name": "PreToolUse",
                "session_id": ID,
                "cwd": "/srv/app",
                "transcript_path": TRANSCRIPT,
                "tool_name": "run_command",
                "tool_use_id": "call_15900778777994488442",
                "tool_input": { "CommandLine": "echo hi", "WaitMsBeforeAsync": 5000, "toolSummary": "Echo hi" },
            }))
        );
        assert_eq!(
            translated(sent(
                "Stop",
                json!({ "terminationReason": "NO_TOOL_CALL", "fullyIdle": true, "error": "" })
            ))
            .unwrap()["stop_reason"],
            "NO_TOOL_CALL"
        );
        assert_eq!(
            translated(sent(
                "Stop",
                json!({ "terminationReason": "USER_CANCELED" })
            ))
            .unwrap()["stop_reason"],
            "aborted"
        );
    }

    #[test]
    fn agy_calling_the_model_again_inside_a_turn_is_not_a_prompt() {
        assert_eq!(
            translated(sent(
                "PreInvocation",
                json!({ "invocationNum": 1, "initialNumSteps": 3 })
            )),
            None
        );
    }

    #[test]
    fn agy_a_subagent_keeps_the_agents_session_and_names_itself() {
        let child = "42d189fd-fde6-47c3-aa9e-49fa67319a14";
        let read = translated(sent(
            "SessionStart",
            json!({ "conversationId": child, "rootConversationId": ID }),
        ))
        .unwrap();
        assert_eq!(read["session_id"], ID);
        assert_eq!(read["agent_id"], child);
        assert!(translated(sent("Stop", json!({}))).unwrap()["agent_id"].is_null());
    }

    #[test]
    fn agy_the_question_tool_reads_as_a_menu_of_labels() {
        // Live from agy 1.5.29 asking "Tea or coffee?".
        let read = translated(sent(
            "PreToolUse",
            json!({ "toolCall": {
                "args": { "questions": [{
                    "is_multi_select": false,
                    "options": ["Tea", "Coffee"],
                    "question": "Tea or coffee?"
                }] },
                "id": "call_12306749270553186799",
                "name": "ask_question"
            } }),
        ))
        .unwrap();
        assert_eq!(read["tool_name"], HOOKS.question_tool);
        assert_eq!(
            read["tool_input"],
            json!({ "questions": [{
                "question": "Tea or coffee?",
                "options": [{ "label": "Tea" }, { "label": "Coffee" }],
                "multiSelect": false
            }] })
        );
    }

    #[test]
    fn agy_leaves_a_payload_that_is_not_its_own_alone() {
        let claudes = json!({ "hook_event_name": "Stop", "session_id": "s1" });
        assert_eq!(translated(claudes.clone()), Some(claudes));
    }
}
