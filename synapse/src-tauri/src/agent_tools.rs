//! The assistant's tool vocabulary: the typed calls a model may make, their
//! JSON schemas, and the Rust-enforced review policy for on-screen actions.
//! Pure — nothing here touches the OS.
use serde::Deserialize;
use serde_json::{json, Value};

#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(tag = "tool", rename_all = "snake_case", deny_unknown_fields)]
pub enum Tool {
    BrowserOpen {
        url: String,
        #[serde(default)]
        new_tab: bool,
    },
    BrowserSearch {
        query: String,
        engine: String,
    },
    BrowserObserve,
    BrowserClick {
        element: String,
        snapshot: u64,
    },
    BrowserFill {
        element: String,
        snapshot: u64,
        text: String,
    },
    BrowserSelect {
        element: String,
        snapshot: u64,
        value: String,
    },
    BrowserKey {
        element: String,
        snapshot: u64,
        key: String,
    },
    BrowserScroll {
        amount: i32,
    },
    BrowserMedia {
        operation: String,
    },
    BrowserNavigate {
        operation: String,
    },
    BrowserTabs,
    BrowserActivateTab {
        tab: u64,
    },
    BrowserCloseTab {
        tab: u64,
    },
    BrowserDuplicateTab,
    OpenApp {
        name: String,
    },
    SwitchApp {
        name: String,
    },
    ListWindows,
    FindPath {
        name: String,
        #[serde(default)]
        kind: Option<String>,
        #[serde(default)]
        location: Option<String>,
        /// Open the match when exactly one file or folder has this name.
        #[serde(default)]
        open: bool,
    },
    OpenPath {
        path: String,
    },
    CreateFolder {
        path: String,
    },
    WriteFile {
        path: String,
        content: String,
    },
    ReadTextFile {
        path: String,
    },
    OpenSettings {
        page: String,
    },
    SetTextSize {
        #[serde(default)]
        percent: Option<u32>,
        #[serde(default)]
        delta: Option<i32>,
    },
    Look,
    Click {
        element: usize,
    },
    TypeText {
        element: usize,
        text: String,
    },
    Key {
        key: String,
    },
    Scroll {
        amount: i32,
    },
    SetValue {
        element: usize,
        value: String,
    },
    Screenshot,
    ClickPoint {
        x: f64,
        y: f64,
        target: String,
    },
    Ask {
        message: String,
    },
}

impl Tool {
    pub fn name(&self) -> &'static str {
        match self {
            Tool::BrowserOpen { .. } => "browser_open",
            Tool::BrowserSearch { .. } => "browser_search",
            Tool::BrowserObserve => "browser_observe",
            Tool::BrowserClick { .. } => "browser_click",
            Tool::BrowserFill { .. } => "browser_fill",
            Tool::BrowserSelect { .. } => "browser_select",
            Tool::BrowserKey { .. } => "browser_key",
            Tool::BrowserScroll { .. } => "browser_scroll",
            Tool::BrowserMedia { .. } => "browser_media",
            Tool::BrowserNavigate { .. } => "browser_navigate",
            Tool::BrowserTabs => "browser_tabs",
            Tool::BrowserActivateTab { .. } => "browser_activate_tab",
            Tool::BrowserCloseTab { .. } => "browser_close_tab",
            Tool::BrowserDuplicateTab => "browser_duplicate_tab",
            Tool::OpenApp { .. } => "open_app",
            Tool::SwitchApp { .. } => "switch_app",
            Tool::ListWindows => "list_windows",
            Tool::FindPath { .. } => "find_path",
            Tool::OpenPath { .. } => "open_path",
            Tool::CreateFolder { .. } => "create_folder",
            Tool::WriteFile { .. } => "write_file",
            Tool::ReadTextFile { .. } => "read_text_file",
            Tool::OpenSettings { .. } => "open_settings",
            Tool::SetTextSize { .. } => "set_text_size",
            Tool::Look => "look",
            Tool::Click { .. } => "click",
            Tool::TypeText { .. } => "type_text",
            Tool::Key { .. } => "key",
            Tool::Scroll { .. } => "scroll",
            Tool::SetValue { .. } => "set_value",
            Tool::Screenshot => "screenshot",
            Tool::ClickPoint { .. } => "click_point",
            Tool::Ask { .. } => "ask",
        }
    }
    pub fn is_browser(&self) -> bool {
        self.name().starts_with("browser_")
    }
    /// Tools that read or drive whatever window is in front.
    pub fn is_screen(&self) -> bool {
        matches!(
            self,
            Tool::Look
                | Tool::Click { .. }
                | Tool::TypeText { .. }
                | Tool::Key { .. }
                | Tool::Scroll { .. }
                | Tool::SetValue { .. }
                | Tool::Screenshot
                | Tool::ClickPoint { .. }
        )
    }
    pub fn is_read_only(&self) -> bool {
        matches!(
            self,
            Tool::BrowserObserve
                | Tool::BrowserTabs
                | Tool::ListWindows
                | Tool::FindPath { open: false, .. }
                | Tool::ReadTextFile { .. }
                | Tool::Look
                | Tool::Screenshot
        )
    }
}

/// Parses one model tool call. Unknown tools, unknown fields and wrong types
/// are all errors the loop feeds back to the model.
pub fn parse(name: &str, arguments: &str) -> Result<Tool, String> {
    let arguments = if arguments.trim().is_empty() { "{}" } else { arguments };
    let mut value: Value = serde_json::from_str(arguments).map_err(|e| format!("arguments are not JSON: {e}"))?;
    let object = value.as_object_mut().ok_or("arguments must be a JSON object")?;
    if object.contains_key("tool") {
        return Err("unknown field `tool`".into());
    }
    object.insert("tool".into(), json!(name));
    serde_json::from_value(value).map_err(|e| e.to_string())
}

fn tool(name: &str, description: &str, properties: Value, required: &[&str]) -> Value {
    json!({"type":"function","function":{"name":name,"description":description,
        "parameters":{"type":"object","properties":properties,"required":required,"additionalProperties":false}}})
}

/// The OpenAI-style `tools` array, one entry per `Tool` variant.
pub fn schemas() -> Value {
    let element =
        json!({"type":"string","description":"Element reference from the latest browser_observe, exactly as given."});
    let snapshot = json!({"type":"integer","description":"The snapshot number from that same browser_observe."});
    let control = json!({"type":"integer","description":"Control id from the latest look."});
    let path = json!({"type":"string","description":"Path starting with Desktop, Documents or Downloads, e.g. Desktop/testing/index.html."});
    json!([
        tool("browser_open", "Open a website in Chrome. Use a full https:// URL.",
            json!({"url":{"type":"string"},"new_tab":{"type":"boolean","description":"True to open in a new tab instead of the task tab."}}), &["url"]),
        tool("browser_search", "Search Google or YouTube directly and show the results page. Prefer this over typing into a site's search box.",
            json!({"query":{"type":"string"},"engine":{"type":"string","enum":["google","youtube"]}}), &["query","engine"]),
        tool("browser_observe", "Read the current web page: title, URL, visible text and the controls you can act on.", json!({}), &[]),
        tool("browser_click", "Click a control on the web page.", json!({"element":element,"snapshot":snapshot}), &["element","snapshot"]),
        tool("browser_fill", "Replace the text of an editable field on the web page.",
            json!({"element":element,"snapshot":snapshot,"text":{"type":"string"}}), &["element","snapshot","text"]),
        tool("browser_select", "Choose an option in a dropdown on the web page.",
            json!({"element":element,"snapshot":snapshot,"value":{"type":"string","description":"A listed option value."}}), &["element","snapshot","value"]),
        tool("browser_key", "Press a key on a web page control.",
            json!({"element":element,"snapshot":snapshot,"key":{"type":"string","enum":["enter","tab","escape","up","down","left","right","backspace"]}}), &["element","snapshot","key"]),
        tool("browser_scroll", "Scroll the web page. Positive is down, negative is up, at most 10.", json!({"amount":{"type":"integer"}}), &["amount"]),
        tool("browser_media", "Play or pause the video on the page. The result says whether playback was verified.",
            json!({"operation":{"type":"string","enum":["play","pause"]}}), &["operation"]),
        tool("browser_navigate", "Go back, forward, or reload the page.",
            json!({"operation":{"type":"string","enum":["back","forward","reload"]}}), &["operation"]),
        tool("browser_tabs", "List the open Chrome tabs.", json!({}), &[]),
        tool("browser_activate_tab", "Switch to a tab from browser_tabs.", json!({"tab":{"type":"integer"}}), &["tab"]),
        tool("browser_close_tab", "Close a tab from browser_tabs.", json!({"tab":{"type":"integer"}}), &["tab"]),
        tool("browser_duplicate_tab", "Duplicate the current tab.", json!({}), &[]),
        tool("open_app", "Open an installed Windows app, or bring it to the front if it is running. If several apps match, the user is shown a list to pick from.", json!({"name":{"type":"string"}}), &["name"]),
        tool("switch_app", "Bring an app that is already running to the front. Never launches.", json!({"name":{"type":"string"}}), &["name"]),
        tool("list_windows", "List the open windows.", json!({}), &[]),
        tool("find_path", "Find files or folders by name in Desktop, Documents and Downloads. Matches are shown to the user as a numbered list they can pick from, which ends your turn.",
            json!({"name":{"type":"string","description":"Words from the file or folder name."},
                "kind":{"type":"string","enum":["file","folder"]},
                "location":{"type":"string","description":"Optional folder to search: Desktop, Documents, Downloads, or current (the open Explorer folder)."},
                "open":{"type":"boolean","description":"True only when the user asked to open the match."}}), &["name"]),
        tool("open_path", "Open a file or folder with its default app.", json!({"path":path}), &["path"]),
        tool("create_folder", "Create a folder (and any missing parent folders).", json!({"path":path}), &["path"]),
        tool("write_file", "Create a text file with the given content, or replace a file you created earlier in this task.",
            json!({"path":path,"content":{"type":"string","description":"The complete file content."}}), &["path","content"]),
        tool("read_text_file", "Read a text file.", json!({"path":path}), &["path"]),
        tool("open_settings", "Open a Windows Settings page and read its controls.",
            json!({"page":{"type":"string","enum":crate::agent_settings::pages()}}), &["page"]),
        tool("set_text_size", "Change the Windows text size (100 to 225 percent). Give either percent (absolute) or delta (change in points). A request to change it 'by 20%' with no direction means bigger: use delta 20 and do not ask which way. Use a negative delta only when the user says smaller.",
            json!({"percent":{"type":"integer"},"delta":{"type":"integer"}}), &[]),
        tool("look", "Read the controls of the window in front (not for web pages).", json!({}), &[]),
        tool("click", "Click a control in the window in front.", json!({"element":control}), &["element"]),
        tool("type_text", "Replace the text of an editable control in the window in front.",
            json!({"element":control,"text":{"type":"string"}}), &["element","text"]),
        tool("key", "Press a key in the window in front.",
            json!({"key":{"type":"string","enum":["enter","tab","escape","up","down","left","right","backspace","f5","ctrl+l","ctrl+t","ctrl+w","ctrl+a","ctrl+s"]}}), &["key"]),
        tool("scroll", "Scroll the window in front. Positive is down, negative is up.", json!({"amount":{"type":"integer"}}), &["amount"]),
        tool("set_value", "Set a slider (number), switch (on/off) or value field in the window in front.",
            json!({"element":control,"value":{"type":"string"}}), &["element","value"]),
        tool("screenshot", "Take a picture of the window in front. Only when look does not show what you need.", json!({}), &[]),
        tool("click_point", "Click a point on the last screenshot, as fractions of its width and height.",
            json!({"x":{"type":"number"},"y":{"type":"number"},"target":{"type":"string","description":"What is at that point and what clicking it does."}}), &["x","y","target"]),
        tool("ask", "Ask the user a question, or hand a step over to them (passwords, payments, CAPTCHAs, security prompts). Ends your turn.",
            json!({"message":{"type":"string"}}), &["message"]),
    ])
}

/// What the Rust side knows about the window a screen tool is aimed at.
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
    /// Ask the user first; the string is the sentence shown to them.
    Confirm(String),
    Refuse(String),
}

/// Sections of the Settings app the assistant may only enter with the user's say-so.
pub const SETTINGS_GUARDED: [&str; 7] = [
    "accounts",
    "privacy & security",
    "windows security",
    "windows update",
    "recovery",
    "activation",
    "for developers",
];

const PROTECTED_CONTEXTS: [&str; 10] = [
    "terminal",
    "powershell",
    "command prompt",
    "registry",
    "security",
    "password",
    "payment",
    "administrator",
    "devtools",
    "developer tools",
];

/// The review policy for tools that act on the window in front. Enforced in
/// Rust so that it holds whatever the model decides.
pub fn review_screen(tool: &Tool, state: &ScreenState) -> Review {
    if !tool.is_screen() {
        return Review::Allow;
    }
    if state.is_chrome {
        return Review::Refuse("Web pages are controlled through the Chrome companion. Use the browser tools.".into());
    }
    let place = if state.title.is_empty() { state.app } else { state.title };
    let name = state.control_name.unwrap_or_default();
    let sentence = match tool {
        Tool::Click { .. } if name.is_empty() => format!("Click an unnamed control in {place}"),
        Tool::Click { .. } => format!("Click \"{name}\" in {place}"),
        Tool::SetValue { value, .. } => format!("Set \"{name}\" to {value} in {place}"),
        Tool::TypeText { .. } => format!("Type into \"{name}\" in {place}"),
        Tool::Key { key } => match state.focused_name {
            Some(focused) if !focused.is_empty() => format!("Press {key} on \"{focused}\" in {place}"),
            _ => format!("Press {key} in {place}"),
        },
        Tool::ClickPoint { target, .. } => format!("Click on the screen at: {target} in {place}"),
        _ => String::new(),
    };
    let context = format!("{} {}", state.app, state.title).to_lowercase();
    if PROTECTED_CONTEXTS.iter().any(|word| context.contains(word)) {
        return match tool {
            Tool::Look | Tool::Scroll { .. } | Tool::Screenshot => Review::Allow,
            _ => Review::Confirm(sentence),
        };
    }
    // File Explorer's address bar and the Run dialog (also hosted by explorer)
    // execute whatever is typed into them, so entering text there is never routine.
    if state.app.eq_ignore_ascii_case("explorer")
        && matches!(tool, Tool::TypeText { .. } | Tool::SetValue { .. } | Tool::Key { .. })
        && !matches!(tool, Tool::Key { key } if key != "enter")
    {
        return Review::Confirm(sentence);
    }
    let guarded = |label: &str| {
        let lower = label.to_lowercase();
        crate::hybrid::consequential_label(label) || SETTINGS_GUARDED.iter().any(|section| lower.contains(section))
    };
    let scripted = |text: &str| {
        let text = text.to_lowercase();
        text.contains("javascript:") || text.contains("data:")
    };
    let confirm = match tool {
        Tool::ClickPoint { .. } => true,
        Tool::Click { .. } => name.is_empty() || guarded(name),
        Tool::SetValue { value, .. } => name.is_empty() || guarded(name) || scripted(value),
        Tool::TypeText { text, .. } => guarded(name) || scripted(text),
        Tool::Key { key } => key == "enter" && state.focused_name.is_some_and(guarded),
        _ => false,
    };
    if confirm {
        Review::Confirm(sentence)
    } else {
        Review::Allow
    }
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
            parse(
                "browser_search",
                r#"{"query":"samay raina new video","engine":"youtube"}"#
            ),
            Ok(Tool::BrowserSearch {
                query: "samay raina new video".into(),
                engine: "youtube".into()
            })
        );
        assert_eq!(
            parse("find_path", r#"{"name":"budget","open":true}"#),
            Ok(Tool::FindPath {
                name: "budget".into(),
                kind: None,
                location: None,
                open: true
            })
        );
        assert!(matches!(
            parse("find_path", r#"{"name":"budget"}"#),
            Ok(Tool::FindPath { open: false, .. })
        ));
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
    fn text_size_change_without_direction_means_bigger() {
        let schemas = schemas();
        let tool = schemas
            .as_array()
            .unwrap()
            .iter()
            .find(|e| e["function"]["name"] == "set_text_size")
            .unwrap();
        let description = tool["function"]["description"].as_str().unwrap().to_lowercase();
        assert!(description.contains("no direction"), "{description}");
        assert!(description.contains("do not ask"), "{description}");
    }

    #[test]
    fn find_path_that_opens_is_an_action() {
        let find = |open| Tool::FindPath {
            name: "budget".into(),
            kind: None,
            location: None,
            open,
        };
        assert!(find(false).is_read_only());
        assert!(!find(true).is_read_only(), "opening a match is an action, not a read");
    }

    #[test]
    fn keyboard_entry_into_guarded_settings_confirms() {
        let mut state = screen("Settings", "Settings", None);
        state.focused_name = Some("Windows Update");
        let enter = Tool::Key { key: "enter".into() };
        assert!(matches!(review_screen(&enter, &state), Review::Confirm(_)));
        state.focused_name = Some("Display");
        assert_eq!(review_screen(&enter, &state), Review::Allow);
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
        assert!(
            matches!(review_screen(&Tool::Click { element: 0 }, &state), Review::Refuse(m) if m.contains("browser tools"))
        );
        assert!(matches!(review_screen(&Tool::Look, &state), Review::Refuse(_)));
        assert!(matches!(review_screen(&Tool::Screenshot, &state), Review::Refuse(_)));
    }

    #[test]
    fn guarded_settings_sections_confirm() {
        let click = Tool::Click { element: 0 };
        for guarded in ["Windows Update", "Accounts", "Privacy & security", "Recovery"] {
            let state = screen("Settings", "Settings", Some(guarded));
            assert!(
                matches!(review_screen(&click, &state), Review::Confirm(m) if m.contains(guarded)),
                "{guarded}"
            );
        }
        assert_eq!(
            review_screen(&click, &screen("Settings", "Settings", Some("Display"))),
            Review::Allow
        );
        let slider = Tool::SetValue {
            element: 0,
            value: "120".into(),
        };
        assert_eq!(
            review_screen(&slider, &screen("Settings", "Settings", Some("Text size"))),
            Review::Allow
        );
        assert_eq!(
            review_screen(&click, &screen("Settings", "Settings", Some("Apply"))),
            Review::Allow
        );
    }

    #[test]
    fn explorer_and_run_dialog_typing_confirms() {
        // File Explorer's address bar and the Run box both execute what is typed.
        let typing = Tool::TypeText {
            element: 0,
            text: "cmd /c whoami".into(),
        };
        let enter = Tool::Key { key: "enter".into() };
        let address = screen("explorer", "Downloads", Some("Address: Downloads"));
        assert!(matches!(review_screen(&typing, &address), Review::Confirm(_)));
        assert!(matches!(review_screen(&enter, &address), Review::Confirm(_)));
        let run = screen("explorer", "Run", Some("Open:"));
        assert!(matches!(review_screen(&typing, &run), Review::Confirm(_)));
        let set = Tool::SetValue {
            element: 0,
            value: "powershell".into(),
        };
        assert!(matches!(review_screen(&set, &run), Review::Confirm(_)));
        // Browsing folders stays routine.
        assert_eq!(
            review_screen(
                &Tool::Click { element: 0 },
                &screen("explorer", "Downloads", Some("Documents"))
            ),
            Review::Allow
        );
        assert_eq!(review_screen(&Tool::Scroll { amount: 3 }, &address), Review::Allow);
        // Setting a field's value is checked for script URLs like typing is.
        let script = Tool::SetValue {
            element: 0,
            value: "javascript:alert(1)".into(),
        };
        assert!(matches!(
            review_screen(&script, &screen("Notepad", "Notepad", Some("Find"))),
            Review::Confirm(_)
        ));
    }

    #[test]
    fn consequential_and_protected_contexts_confirm() {
        let click = Tool::Click { element: 0 };
        let notepad = |control| screen("Notepad", "Untitled - Notepad", control);
        assert!(matches!(
            review_screen(&click, &notepad(Some("Delete"))),
            Review::Confirm(_)
        ));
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
        assert!(matches!(
            review_screen(&script, &notepad(Some("Address"))),
            Review::Confirm(_)
        ));
        let plain = Tool::TypeText {
            element: 0,
            text: "hello".into(),
        };
        assert_eq!(review_screen(&plain, &notepad(Some("Text editor"))), Review::Allow);
        // Plain documents often expose an unnamed edit area; typing there is routine.
        assert_eq!(review_screen(&plain, &notepad(Some(""))), Review::Allow);
    }
}
