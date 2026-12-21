//! Arrange the Processes work list: choose the details on each row, group ordinary work and set the first ordering.
//! Requests for review always stay at the top. Tenko draws every row from its own records, and approval, denial, cancellation and deletion stay in the Processes view.
use serde_json::{json, Value};
use tenko_layout_sdk::bindings;

// Action, short caption and public icon. An empty icon keeps Tenko's glyph.
// Edit the last two values or reorder the layout below. Actions stay local.
const BUTTONS: &[(&str, &str, &str)] = &[
    ("recent", "Recent work", "clock"),
    ("oldest", "Oldest work", "history"),
    ("source", "By plugin", "folder"),
    ("active", "Running", "play"),
    ("failed", "Failed", "alert"),
];

fn tools(layout: &str) -> &'static [&'static str] {
    match layout {
        "troubleshooting" => &["failed", "active", "oldest", "recent"],
        "origin" => &["source", "recent", "oldest"],
        _ => &["recent", "source", "failed", "active"],
    }
}

// One work list. Tenko fills every row from its own records and runs each action.
struct View {
    // Ordinary work, outermost first: "state" (failed, running, queued, paused, cancelled, completed),
    // "source" (the plugin) or "type" (the kind of work). At most three, each once.
    // Grouping orders the rows; requests for review stay on top. The outermost level also names the list's headers.
    groups: &'static [&'static str],
    // Details on each work row, in order: "source", "type", "operation", "phase", "progress", "elapsed".
    // At most six, each once. Each needs a header (up to 36 characters, starting with a letter or digit).
    // The list has no header row: Tenko shows each header in its column's tooltip ("Plugin: Art Studio").
    // Details apply to ordinary work rows; requests for review and change groups keep Tenko's caption.
    // "phase" and "progress" are blank once work has ended. "elapsed" always sits last, wherever it is declared.
    columns: &'static [(&'static str, &'static str)],
}

// Tenko's own row: plugin, operation, step and percent, then the time taken.
const REVIEW: View = View {
    groups: &[],
    columns: &[("source", "Plugin"), ("operation", "Operation"), ("phase", "Step"), ("progress", "Progress"), ("elapsed", "Time taken")],
};

// Grouped by status: failures first, then work under way, then ended work. The step leads each row.
const TROUBLESHOOTING: View = View {
    groups: &["state"],
    columns: &[("phase", "Step"), ("progress", "Progress"), ("source", "Plugin"), ("elapsed", "Time taken")],
};

// Each plugin's work together, by kind of work.
const ORIGIN: View = View {
    groups: &["source", "type"],
    columns: &[("source", "Plugin"), ("type", "Kind of work"), ("phase", "Step"), ("progress", "Progress")],
};

fn view(layout: &str) -> &'static View {
    match layout {
        "troubleshooting" => &TROUBLESHOOTING,
        "origin" => &ORIGIN,
        _ => &REVIEW,
    }
}

// The shortcut row above the list. Tenko binds each action to the matching
// local command and adds its description to the tooltip.
fn toolbar(settings: &Value) -> Result<Vec<Value>, String> {
    let layout = tools(settings["layout"].as_str().unwrap_or_default());
    let first = settings["first"].as_str().filter(|key| BUTTONS.iter().any(|b| b.0 == *key));
    let style = settings["toolbar"].as_str().unwrap_or_default();
    let count = if style == "compact" { 2 } else { BUTTONS.len() };
    let mut nodes = vec![json!({"id":"tools","kind":"row","parent":null,"props":{"wrap":true}})];
    let others = layout.iter().copied().filter(|key| Some(*key) != first);
    for id in first.into_iter().chain(others).take(count) {
        let &(_, caption, icon) = BUTTONS.iter().find(|b| b.0 == id).ok_or("Unknown shortcut")?;
        let mut button = json!({"action":id, "label":id, "size":"compact"});
        if style != "system" {
            button["iconOnly"] = json!(true);
            button["label"] = json!(caption);
            if !icon.is_empty() { button["icon"] = json!(icon); }
        }
        nodes.push(json!({"id":id, "kind":"button", "parent":"tools", "props":button}));
    }
    Ok(nodes)
}

// Declare the work list after the shortcuts: the details, then the grouping
// levels and the work row. No record, title, path or count is sent.
fn declare(nodes: &mut Vec<Value>, view: &View) -> Result<(), String> {
    // A misspelt name fails the render, so the list never changes without notice.
    let fields = ["source", "type", "operation", "phase", "progress", "elapsed"];
    if view.columns.iter().any(|column| !fields.contains(&column.0)) || view.groups.iter().any(|key| !["state", "source", "type"].contains(key)) {
        return Err("Unknown work list detail or grouping".into());
    }
    nodes.push(json!({"id":"view", "kind":"column", "parent":null, "props":{}}));
    nodes.push(json!({"id":"columns", "kind":"row", "parent":"view", "props":{}}));
    for &(field, header) in view.columns {
        nodes.push(json!({"id":format!("columns.{field}"), "kind":"text", "parent":"columns", "props":{"text":header}}));
    }
    nodes.push(json!({"id":"work", "kind":"column", "parent":"view", "props":{}}));
    for &key in view.groups {
        nodes.push(json!({"id":format!("work.by-{key}"), "kind":"row", "parent":"work", "props":{}}));
    }
    // The work row stays the last child. Process actions are Tenko's, so it holds no slots.
    nodes.push(json!({"id":"work.row", "kind":"row", "parent":"work", "props":{}}));
    Ok(())
}

struct Panel;

impl bindings::exports::nucleus::public_widget::widget::Guest for Panel {
    fn init(version: String) -> Result<(), String> {
        if version == "1.0.0" { Ok(()) } else { Err("Unsupported widget interface".into()) }
    }

    fn render(_id: String, props: String) -> Result<String, String> {
        let input: Value = serde_json::from_str(&props).map_err(|_| "Invalid panel settings")?;
        // Older desktops get the original buttons.
        if input["panelToolbarVersion"].as_u64() != Some(1) {
            return tenko_layout_sdk::render(&props, tools);
        }
        let settings = &input["settings"];
        let mut nodes = toolbar(settings)?;
        if input["panelViewVersion"].as_u64().is_some_and(|version| version >= 1) {
            declare(&mut nodes, view(settings["layout"].as_str().unwrap_or_default()))?;
        }
        Ok(json!({"version":4, "nodes":nodes}).to_string())
    }

    fn on_event(_id: String, _event: String) -> Result<Option<String>, String> { Ok(None) }
}

bindings::export!(Panel with_types_in bindings);
