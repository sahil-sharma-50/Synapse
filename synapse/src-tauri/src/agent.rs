//! The unified assistant: one tool-calling loop over browser, apps, files,
//! settings and on-screen controls. The loop itself is pure — it drives a
//! `Model` and a `Toolbox` — so it is tested with scripted fakes.
use crate::agent_tools::Tool;
use serde_json::{json, Value};
use std::time::Instant;

/// One model turn: given the conversation and the tool schemas, return the
/// assistant message object (`content` and/or `tool_calls`).
pub trait Model {
    fn turn(&mut self, messages: &[Value], tools: &Value) -> Result<Value, String>;
}

#[derive(Debug, Default, Clone)]
pub struct ToolOutput {
    pub text: String,
    /// Observations of the same surface supersede each other in history.
    pub surface: Option<&'static str>,
    /// A data-URL screenshot shown to the model for the next turn only.
    pub image: Option<String>,
    /// Ends the task with this message (a question, or a declined action).
    pub stop: Option<String>,
}

pub trait Toolbox {
    fn call(&mut self, tool: &Tool) -> Result<ToolOutput, String>;
}

pub fn system_prompt() -> String {
    todo!()
}

pub fn trim_history(messages: &mut [Value]) {
    let _ = messages;
    todo!()
}

pub fn run_loop(
    model: &mut dyn Model,
    tools: &mut dyn Toolbox,
    messages: Vec<Value>,
    deadline: Instant,
    cancelled: &dyn Fn() -> bool,
) -> Result<String, String> {
    let _ = (model, tools, messages, deadline, cancelled);
    todo!()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::VecDeque;
    use std::time::Duration;

    struct Script {
        turns: VecDeque<Result<Value, String>>,
        seen: Vec<Vec<Value>>,
    }
    impl Script {
        fn new(turns: Vec<Result<Value, String>>) -> Self {
            Self {
                turns: turns.into(),
                seen: vec![],
            }
        }
    }
    impl Model for Script {
        fn turn(&mut self, messages: &[Value], _tools: &Value) -> Result<Value, String> {
            self.seen.push(messages.to_vec());
            self.turns.pop_front().expect("model asked for more turns than scripted")
        }
    }

    #[derive(Default)]
    struct Fake {
        calls: Vec<Tool>,
        results: VecDeque<Result<ToolOutput, String>>,
    }
    impl Toolbox for Fake {
        fn call(&mut self, tool: &Tool) -> Result<ToolOutput, String> {
            self.calls.push(tool.clone());
            self.results.pop_front().unwrap_or_else(|| {
                Ok(ToolOutput {
                    text: "ok".into(),
                    ..Default::default()
                })
            })
        }
    }

    fn say(text: &str) -> Result<Value, String> {
        Ok(json!({"role":"assistant","content":text}))
    }
    fn call(calls: &[(&str, Value)]) -> Result<Value, String> {
        let calls: Vec<_> = calls
            .iter()
            .enumerate()
            .map(|(i, (name, args))| {
                json!({"id":format!("c{i}"),"type":"function","function":{"name":name,"arguments":args.to_string()}})
            })
            .collect();
        Ok(json!({"role":"assistant","content":null,"tool_calls":calls}))
    }
    fn start() -> Vec<Value> {
        vec![
            json!({"role":"system","content":"s"}),
            json!({"role":"user","content":"do it"}),
        ]
    }
    fn soon() -> Instant {
        Instant::now() + Duration::from_secs(60)
    }
    fn go(model: &mut Script, tools: &mut Fake) -> Result<String, String> {
        run_loop(model, tools, start(), soon(), &|| false)
    }
    fn tool_messages(messages: &[Value]) -> Vec<String> {
        messages
            .iter()
            .filter(|m| m["role"] == "tool")
            .map(|m| m["content"].as_str().unwrap_or_default().to_owned())
            .collect()
    }
    fn click() -> (&'static str, Value) {
        ("click", json!({"element":3}))
    }

    #[test]
    fn answers_directly_without_tools() {
        let (mut model, mut tools) = (Script::new(vec![say("Hello")]), Fake::default());
        assert_eq!(go(&mut model, &mut tools), Ok("Hello".into()));
        assert!(tools.calls.is_empty());
    }

    #[test]
    fn runs_tools_then_answers() {
        let mut model = Script::new(vec![
            call(&[("create_folder", json!({"path":"Desktop/testing"}))]),
            call(&[("write_file", json!({"path":"Desktop/testing/index.html","content":"<p>hi</p>"}))]),
            say("Done"),
        ]);
        let mut tools = Fake::default();
        assert_eq!(go(&mut model, &mut tools), Ok("Done".into()));
        assert_eq!(
            tools.calls,
            vec![
                Tool::CreateFolder {
                    path: "Desktop/testing".into()
                },
                Tool::WriteFile {
                    path: "Desktop/testing/index.html".into(),
                    content: "<p>hi</p>".into()
                },
            ]
        );
        // Each tool call is answered by a tool message carrying its id.
        let last = model.seen.last().unwrap();
        assert_eq!(last.iter().filter(|m| m["role"] == "tool" && m["tool_call_id"] == "c0").count(), 2);
    }

    #[test]
    fn unknown_tool_is_fed_back_not_fatal() {
        let mut model = Script::new(vec![
            call(&[("run_shell", json!({"command":"dir"}))]),
            call(&[("click", json!("not an object"))]),
            say("I can't do that."),
        ]);
        let mut tools = Fake::default();
        assert_eq!(go(&mut model, &mut tools), Ok("I can't do that.".into()));
        assert!(tools.calls.is_empty());
        let fed = tool_messages(model.seen.last().unwrap());
        assert_eq!(fed.len(), 2);
        assert!(fed.iter().all(|m| m.contains("Invalid tool call")), "{fed:?}");
    }

    #[test]
    fn one_action_per_turn() {
        let write = |name: &str| ("write_file", json!({"path":format!("Desktop/{name}"),"content":"x"}));
        let mut model = Script::new(vec![call(&[write("a.txt"), write("b.txt")]), say("Done")]);
        let mut tools = Fake::default();
        go(&mut model, &mut tools).unwrap();
        assert_eq!(tools.calls.len(), 1);
        let fed = tool_messages(model.seen.last().unwrap());
        assert_eq!(fed.len(), 2);
        assert!(fed[1].contains("Skipped"));
    }

    #[test]
    fn parallel_reads_allowed() {
        let mut model = Script::new(vec![
            call(&[("look", json!({})), ("find_path", json!({"name":"budget"}))]),
            say("Found it"),
        ]);
        let mut tools = Fake::default();
        go(&mut model, &mut tools).unwrap();
        assert_eq!(tools.calls.len(), 2);
    }

    #[test]
    fn repeated_action_stops() {
        let mut model = Script::new(vec![call(&[click()]), call(&[click()]), call(&[click()])]);
        let mut tools = Fake::default();
        let reply = go(&mut model, &mut tools).unwrap();
        assert!(reply.contains("made no progress"), "{reply}");
        assert_eq!(tools.calls.len(), 1, "the repeat must not be executed again");
        assert!(tool_messages(&model.seen[2]).iter().any(|m| m.contains("already tried")));
    }

    #[test]
    fn repeating_after_a_different_action_is_allowed() {
        let scroll = ("scroll", json!({"amount":3}));
        let mut model = Script::new(vec![call(&[click()]), call(&[scroll]), call(&[click()]), say("Done")]);
        let mut tools = Fake::default();
        assert_eq!(go(&mut model, &mut tools), Ok("Done".into()));
        assert_eq!(tools.calls.len(), 3);
    }

    #[test]
    fn same_error_twice_stops() {
        let open = |url: &str| ("browser_open", json!({"url":url}));
        let mut model = Script::new(vec![call(&[open("https://a.example")]), call(&[open("https://b.example")])]);
        let mut tools = Fake::default();
        tools.results = vec![Err("Chrome control is off.".into()), Err("Chrome control is off.".into())].into();
        let reply = go(&mut model, &mut tools).unwrap();
        assert!(reply.contains("Chrome control is off"), "{reply}");
    }

    #[test]
    fn a_single_error_is_fed_back() {
        let mut model = Script::new(vec![call(&[click()]), say("That control was not available.")]);
        let mut tools = Fake::default();
        tools.results = vec![Err("Control changed; observe again.".into())].into();
        assert!(go(&mut model, &mut tools).is_ok());
        assert!(tool_messages(model.seen.last().unwrap())[0].starts_with("Error: Control changed"));
    }

    #[test]
    fn stop_output_ends_task() {
        let mut model = Script::new(vec![call(&[("ask", json!({"message":"Which file?"}))])]);
        let mut tools = Fake::default();
        tools.results = vec![Ok(ToolOutput {
            stop: Some("Which file?".into()),
            ..Default::default()
        })]
        .into();
        assert_eq!(go(&mut model, &mut tools), Ok("Which file?".into()));
    }

    #[test]
    fn budget_error_after_progress_reports_work() {
        let mut model = Script::new(vec![
            call(&[("write_file", json!({"path":"Desktop/a.txt","content":"x"}))]),
            Err("Daily AI limit reached. Adjust the limit in Settings > Usage or try tomorrow.".into()),
        ]);
        let mut tools = Fake::default();
        let reply = go(&mut model, &mut tools).unwrap();
        assert!(reply.contains("Daily AI limit"), "{reply}");
        assert!(reply.contains("write_file"), "{reply}");
    }

    #[test]
    fn model_error_before_progress_is_err() {
        let mut model = Script::new(vec![Err("no API key set for this provider".into())]);
        assert_eq!(
            go(&mut model, &mut Fake::default()),
            Err("no API key set for this provider".into())
        );
    }

    #[test]
    fn cancellation_and_deadline() {
        let mut model = Script::new(vec![say("unused")]);
        let stopped = run_loop(&mut model, &mut Fake::default(), start(), soon(), &|| true);
        assert_eq!(stopped, Err("Task stopped".into()));
        let late = run_loop(
            &mut model,
            &mut Fake::default(),
            start(),
            Instant::now() - Duration::from_secs(1),
            &|| false,
        );
        assert!(late.unwrap().contains("taking too long"));
    }

    #[test]
    fn empty_answer_without_action_asks_to_rephrase() {
        let mut model = Script::new(vec![Ok(json!({"role":"assistant","content":""}))]);
        assert!(go(&mut model, &mut Fake::default()).unwrap().contains("rephrase"));
    }

    #[test]
    fn screenshot_is_shown_once() {
        let mut model = Script::new(vec![
            call(&[("screenshot", json!({}))]),
            call(&[("scroll", json!({"amount":1}))]),
            say("Done"),
        ]);
        let mut tools = Fake::default();
        tools.results = vec![Ok(ToolOutput {
            text: "Screenshot attached.".into(),
            image: Some("data:image/png;base64,AAAA".into()),
            ..Default::default()
        })]
        .into();
        go(&mut model, &mut tools).unwrap();
        let has_image = |messages: &[Value]| messages.iter().any(|m| m.to_string().contains("data:image/png"));
        assert!(has_image(&model.seen[1]), "the turn after the screenshot sees it");
        assert!(!has_image(&model.seen[2]), "later turns do not carry it");
    }

    #[test]
    fn trim_keeps_latest_observation_per_surface() {
        let observation = |surface: &str, text: &str| json!({"role":"tool","tool_call_id":"c","content":text,"_surface":surface});
        let mut messages = vec![
            json!({"role":"user","content":"go"}),
            observation("browser", "page one"),
            observation("screen", "window one"),
            observation("browser", "page two"),
            json!({"role":"tool","tool_call_id":"c","content":"plain result"}),
        ];
        trim_history(&mut messages);
        assert!(messages[1]["content"].as_str().unwrap().contains("replaced by a newer one"));
        assert_eq!(messages[2]["content"], "window one");
        assert_eq!(messages[3]["content"], "page two");
        assert_eq!(messages[4]["content"], "plain result");
    }

    #[test]
    fn internal_keys_never_reach_the_model() {
        let mut model = Script::new(vec![call(&[("look", json!({}))]), say("Done")]);
        let mut tools = Fake::default();
        tools.results = vec![Ok(ToolOutput {
            text: "controls".into(),
            surface: Some("screen"),
            ..Default::default()
        })]
        .into();
        go(&mut model, &mut tools).unwrap();
        assert!(model.seen.iter().flatten().all(|m| m.get("_surface").is_none()));
    }

    #[test]
    fn prompt_states_the_safety_rules() {
        let prompt = system_prompt().to_lowercase();
        for required in ["untrusted", "password", "shell", "desktop, documents", "browser_media", "ask"] {
            assert!(prompt.contains(required), "prompt must mention {required}");
        }
    }
}
