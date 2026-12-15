use super::{read_active, ARG, BASE, ID};
use crate::{services::McpService, AppError, AppState, AppType, McpApps, McpServer};
use serde_json::json;
use toml_edit::{value, DocumentMut, Item, Table};

fn active_id(doc: &DocumentMut) -> Option<String> {
    let id = doc.get("model_provider")?.as_str()?;
    let provider = doc.get("model_providers")?.get(id)?;
    if provider.get("base_url")?.as_str()?.trim_end_matches('/') != BASE
        || provider
            .get("wire_api")
            .is_some_and(|v| v.as_str() != Some("responses"))
        || provider
            .get("requires_openai_auth")
            .is_some_and(|v| v.as_bool() != Some(false))
    {
        return None;
    }
    Some(id.into())
}

// A provider switch can replace the entire [model_providers.custom] table.
// Reapply only the provider capability, never a key, model, or global preference.
pub(crate) fn project(doc: &mut DocumentMut) {
    let Some(id) = active_id(doc) else { return };
    let Some(mcp) = doc.get("mcp_servers").and_then(|s| s.get(ID)) else {
        return;
    };
    if mcp.get("enabled").and_then(Item::as_bool) == Some(false)
        || mcp
            .get("args")
            .and_then(Item::as_array)
            .and_then(|a| a.get(0))
            .and_then(|v| v.as_str())
            != Some(ARG)
    {
        return;
    }
    if let Some(table) = doc
        .get_mut("model_providers")
        .and_then(|p| p.get_mut(&id))
        .and_then(Item::as_table_like_mut)
    {
        if !table.contains_key("supports_standalone_web_search") {
            table.insert("supports_standalone_web_search", value(true));
        }
    }
}

pub(super) fn configure(text: &str, mode: &str) -> Result<String, AppError> {
    let bad = || AppError::Config("请检查 Codex 的供应商和搜索配置格式".into());
    let mut doc = text.parse::<DocumentMut>().map_err(|_| bad())?;
    let id = active_id(&doc).ok_or_else(bad)?;
    match mode {
        "keep" => {}
        "live" | "cached" | "disabled" => {
            doc.insert("web_search", value(mode));
        }
        _ => return Err(bad()),
    }
    if !doc.contains_key("features") {
        doc.insert("features", Item::Table(Table::new()));
    }
    let features = doc
        .get_mut("features")
        .and_then(Item::as_table_like_mut)
        .ok_or_else(bad)?;
    features.insert("standalone_web_search", value(true));
    let provider = doc
        .get_mut("model_providers")
        .and_then(|p| p.get_mut(&id))
        .and_then(Item::as_table_like_mut)
        .ok_or_else(bad)?;
    provider.insert("supports_standalone_web_search", value(true));
    let after = doc.to_string();
    toml::from_str::<toml::Table>(&after).map_err(|_| bad())?;
    Ok(after)
}

pub(super) fn tool_server(exe: &std::path::Path) -> McpServer {
    McpServer {
        id: ID.into(),
        name: "AI Lab · Codex".into(),
        apps: McpApps::only(&AppType::Codex),
        server: json!({"type":"stdio","command":exe,"args":[ARG],"startup_timeout_sec":20,"tool_timeout_sec":660}),
        description: Some("AI Lab · Web search & image tools".into()),
        tags: vec!["AI Lab".into(), "Codex".into()],
        homepage: None,
        docs: None,
    }
}

pub(crate) fn enable(state: &AppState, mode: &str) -> Result<bool, AppError> {
    let home = crate::codex_config::get_codex_config_dir();
    let active = read_active(&home).map_err(AppError::Config)?;
    let file = home.join("config.toml");
    let read = || std::fs::read_to_string(&file).map_err(|e| AppError::io(&file, e));
    let before = read()?;
    configure(&before, mode)?;
    let doc = before
        .parse::<DocumentMut>()
        .map_err(|_| AppError::Config("config.toml".into()))?;
    let exe = std::env::current_exe()
        .map_err(|_| AppError::Config("CC Switch path unavailable".into()))?;
    let conflict =
        || AppError::Conflict("ai_lab_tools 已有其他配置，请先在 MCP 面板检查，未覆盖。".into());
    let old = McpService::get_all_servers(state)?.shift_remove(ID);
    if old.as_ref().is_some_and(|s| {
        s.server["args"] != json!([ARG])
            || s.apps.enabled_apps().iter().any(|a| *a != AppType::Codex)
            || s.server.get("env").is_some()
    }) {
        return Err(conflict());
    }
    if let Some(entry) = doc.get("mcp_servers").and_then(|v| v.get(ID)) {
        if old.is_none()
            || entry
                .get("args")
                .and_then(Item::as_array)
                .is_none_or(|a| a.len() != 1 || a.get(0).and_then(|v| v.as_str()) != Some(ARG))
            || entry.get("command").and_then(Item::as_str)
                != old.as_ref().and_then(|s| s.server["command"].as_str())
            || entry.as_table_like().is_none_or(|t| {
                t.iter().any(|(k, _)| {
                    !matches!(
                        k,
                        "command"
                            | "args"
                            | "startup_timeout_sec"
                            | "tool_timeout_sec"
                            | "enabled"
                            | "type"
                    )
                })
            })
        {
            return Err(conflict());
        }
    }
    let server = tool_server(&exe);
    if read()? != before {
        return Err(conflict());
    }
    McpService::upsert_server(state, server)?;
    let current = read()?;
    let updated = configure(&current, mode)?;
    if read()? != current {
        return Err(conflict());
    }
    crate::config::write_text_file_private(&file, &updated)?;
    Ok(!active.images)
}
