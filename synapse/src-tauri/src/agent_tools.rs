//! The assistant's tool vocabulary: the typed calls a model may make, their
//! JSON schemas, and the Rust-enforced review policy for on-screen actions.
//! Pure — nothing here touches the OS.
use serde::Deserialize;
use serde_json::{json, Value};

#[derive(Debug, Clone, PartialEq)]
pub enum Tool {
    BrowserOpen { url: String, new_tab: bool },
    BrowserSearch { query: String, engine: String },
    BrowserObserve,
    BrowserClick { element: String, snapshot: u64 },
    BrowserFill { element: String, snapshot: u64, text: String },
    BrowserSelect { element: String, snapshot: u64, value: String },
    BrowserKey { element: String, snapshot: u64, key: String },
    BrowserScroll { amount: i32 },
    BrowserMedia { operation: String },
    BrowserNavigate { operation: String },
    BrowserTabs,
    BrowserActivateTab { tab: u64 },
    BrowserCloseTab { tab: u64 },
    BrowserDuplicateTab,
    OpenApp { name: String },
    SwitchApp { name: String },
    ListWindows,
    FindPath { name: String, kind: Option<String>, location: Option<String> },
    OpenPath { path: String },
    CreateFolder { path: String },
    WriteFile { path: String, content: String },
    ReadTextFile { path: String },
    OpenSettings { page: String },
    SetTextSize { percent: Option<u32>, delta: Option<i32> },
    Look,
    Click { element: usize },
    TypeText { element: usize, text: String },
    Key { key: String },
    Scroll { amount: i32 },
    SetValue { element: usize, value: String },
    Screenshot,
    ClickPoint { x: f64, y: f64, target: String },
    Ask { message: String },
}

impl Tool {
    pub fn name(&self) -> &'static str {
        todo!()
    }
    pub fn is_browser(&self) -> bool {
        todo!()
    }
    pub fn is_screen(&self) -> bool {
        todo!()
    }
    pub fn is_read_only(&self) -> bool {
        todo!()
    }
}

pub fn parse(name: &str, arguments: &str) -> Result<Tool, String> {
    let _ = (name, arguments);
    todo!()
}

pub fn schemas() -> Value {
    todo!()
}

pub struct ScreenState<'a> {
    pub app: &'a str,
    pub title: &'a str,
    pub is_chrome: bool,
    pub control_name: Option<&'a str>,
    pub focused_name: Option<&'a str>,
}

#[derive(Debug, PartialEq)]
pub enum Review {
    Allow,
    Confirm(String),
    Refuse(String),
}

pub const SETTINGS_GUARDED: [&str; 7] = [
    "accounts",
    "privacy & security",
    "windows security",
    "windows update",
    "recovery",
    "activation",
    "for developers",
];

pub fn review_screen(tool: &Tool, state: &ScreenState) -> Review {
    let _ = (tool, state);
    todo!()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Minimal valid arguments for a schema: one value per required property.
    fn sample(parameters: &Value) -> Value {
        let mut args = serde_json::Map::new();
        for key in parameters["required"].as_array().into_iter().flatten() {
            let key = key.as_str().unwrap();
            let property = &parameters["properties"][key];
            let value = if let Some(first) = property["enum"].as_array().and_then(|e| e.first()) {
                first.clone()
            } else {
                match property["type"].as_str().unwrap() {
                    "string" => json!("x"),
                    "integer" => json!(1),
                    "number" => json!(0.5),
                    "boolean" => json!(false),
                    other => panic!("unexpected type {other}"),
                }
            };
            args.insert(key.into(), value);
        }
        Value::Object(args)
    }

    fn screen<'a>(app: &'a str, title: &'a str, control: Option<&'a str>) -> ScreenState<'a> {
        ScreenState {
            app,
            title,
            is_chrome: false,
            control_name: control,
            focused_name: None,
        }
    }

    #[test]
    fn parses_every_schema_name() {
        let schemas = schemas();
        let list = schemas.as_array().unwrap();
        assert_eq!(list.len(), 33);
        for entry in list {
            let name = entry["function"]["name"].as_str().unwrap();
            let args = sample(&entry["function"]["parameters"]).to_string();
            let tool = parse(name, &args).unwrap_or_else(|e| panic!("{name} {args}: {e}"));
            assert_eq!(tool.name(), name);
        }
    }

    #[test]
    fn parse_fills_optional_arguments() {
        assert_eq!(
            parse("browser_open", r#"{"url":"https://youtube.com"}"#),
            Ok(Tool::BrowserOpen {
                url: "https://youtube.com".into(),
                new_tab: false
            })
        );
        assert_eq!(
            parse("set_text_size", r#"{"delta":20}"#),
            Ok(Tool::SetTextSize {
                percent: None,
                delta: Some(20)
            })
        );
        assert_eq!(
            parse("browser_search", r#"{"query":"samay raina new video","engine":"youtube"}"#),
            Ok(Tool::BrowserSearch {
                query: "samay raina new video".into(),
                engine: "youtube".into()
            })
        );
        // Models send "" or "{}" for tools without arguments.
        assert_eq!(parse("look", ""), Ok(Tool::Look));
        assert_eq!(parse("look", "{}"), Ok(Tool::Look));
    }

    #[test]
    fn parse_rejects_unknown_and_malformed() {
        assert!(parse("run_shell", "{}").is_err());
        assert!(parse("write_file", r#"{"path":1}"#).is_err());
        assert!(parse("click", "not json").is_err());
        assert!(parse("click", r#"{"element":1,"code":"x"}"#).is_err());
        assert!(parse("click", "{}").is_err());
    }

    #[test]
    fn schemas_are_wellformed() {
        for entry in schemas().as_array().unwrap() {
            assert_eq!(entry["type"], "function");
            assert!(entry["function"]["name"].is_string());
            assert!(entry["function"]["description"].as_str().is_some_and(|d| !d.is_empty()));
            assert_eq!(entry["function"]["parameters"]["type"], "object");
            assert_eq!(entry["function"]["parameters"]["additionalProperties"], false);
        }
        let schemas = schemas();
        let settings = schemas
            .as_array()
            .unwrap()
            .iter()
            .find(|e| e["function"]["name"] == "open_settings")
            .unwrap();
        assert_eq!(
            settings["function"]["parameters"]["properties"]["page"]["enum"],
            json!(crate::agent_settings::pages())
        );
    }

    #[test]
    fn classifies_tools() {
        assert!(Tool::BrowserObserve.is_browser() && Tool::BrowserObserve.is_read_only());
        assert!(Tool::Look.is_screen() && Tool::Look.is_read_only());
        assert!(Tool::Screenshot.is_screen() && Tool::Screenshot.is_read_only());
        let write = Tool::WriteFile {
            path: "Desktop/a.txt".into(),
            content: String::new(),
        };
        assert!(!write.is_read_only() && !write.is_screen() && !write.is_browser());
        assert!(!Tool::Click { element: 0 }.is_read_only());
        assert!(Tool::ReadTextFile { path: "x".into() }.is_read_only());
        assert!(Tool::ListWindows.is_read_only() && Tool::BrowserTabs.is_read_only());
        assert!(!Tool::OpenSettings { page: "display".into() }.is_screen());
    }

    #[test]
    fn screen_tools_refuse_chrome() {
        let mut state = screen("Google Chrome", "YouTube - Google Chrome", Some("Search"));
        state.is_chrome = true;
        assert!(matches!(review_screen(&Tool::Click { element: 0 }, &state), Review::Refuse(m) if m.contains("browser tools")));
        assert!(matches!(review_screen(&Tool::Look, &state), Review::Refuse(_)));
        assert!(matches!(review_screen(&Tool::Screenshot, &state), Review::Refuse(_)));
    }

    #[test]
    fn guarded_settings_sections_confirm() {
        let click = Tool::Click { element: 0 };
        for guarded in ["Windows Update", "Accounts", "Privacy & security", "Recovery"] {
            let state = screen("Settings", "Settings", Some(guarded));
            assert!(matches!(review_screen(&click, &state), Review::Confirm(m) if m.contains(guarded)), "{guarded}");
        }
        assert_eq!(review_screen(&click, &screen("Settings", "Settings", Some("Display"))), Review::Allow);
        let slider = Tool::SetValue {
            element: 0,
            value: "120".into(),
        };
        assert_eq!(review_screen(&slider, &screen("Settings", "Settings", Some("Text size"))), Review::Allow);
        assert_eq!(review_screen(&click, &screen("Settings", "Settings", Some("Apply"))), Review::Allow);
    }

    #[test]
    fn consequential_and_protected_contexts_confirm() {
        let click = Tool::Click { element: 0 };
        let notepad = |control| screen("Notepad", "Untitled - Notepad", control);
        assert!(matches!(review_screen(&click, &notepad(Some("Delete"))), Review::Confirm(_)));
        assert!(matches!(review_screen(&click, &notepad(Some(""))), Review::Confirm(_)));
        assert!(matches!(review_screen(&click, &notepad(None)), Review::Confirm(_)));
        assert_eq!(review_screen(&click, &notepad(Some("File"))), Review::Allow);

        let mut sending = notepad(None);
        sending.focused_name = Some("Send");
        let enter = Tool::Key { key: "enter".into() };
        assert!(matches!(review_screen(&enter, &sending), Review::Confirm(_)));
        assert_eq!(review_screen(&enter, &notepad(None)), Review::Allow);

        let shell = screen("Windows PowerShell", "Windows PowerShell", Some("OK"));
        assert!(matches!(review_screen(&click, &shell), Review::Confirm(_)));
        assert_eq!(review_screen(&Tool::Scroll { amount: 3 }, &shell), Review::Allow);
        assert_eq!(review_screen(&Tool::Look, &shell), Review::Allow);

        let point = Tool::ClickPoint {
            x: 0.5,
            y: 0.5,
            target: "Save button".into(),
        };
        assert!(matches!(review_screen(&point, &notepad(None)), Review::Confirm(m) if m.contains("Save button")));

        let script = Tool::TypeText {
            element: 0,
            text: "javascript:alert(1)".into(),
        };
        assert!(matches!(review_screen(&script, &notepad(Some("Address"))), Review::Confirm(_)));
        let plain = Tool::TypeText {
            element: 0,
            text: "hello".into(),
        };
        assert_eq!(review_screen(&plain, &notepad(Some("Text editor"))), Review::Allow);
    }
}
