//! AI Lab edition. A stdio process reads the currently selected **business**
//! provider for each call. No login tokens, proxy listener or key in MCP config.
use serde_json::{json, Value};
use std::io::{self, BufRead, Read, Write};
use std::path::{Path, PathBuf};
use std::time::Duration;

pub(crate) mod defaults;
mod images;
pub(crate) mod setup;
#[cfg(test)]
mod tests;

pub const BASE: &str = "https://ai-lab.yanclex.com/api/v1";
pub const ID: &str = "ai_lab_tools";
pub const ARG: &str = "--ai-lab-tools";
type Result<T> = std::result::Result<T, String>;
const NOT_ACTIVE: &str =
    "请在 CC Switch 中选择 AI Lab 的 Codex 直连供应商，使用业务 Key 后再启用。";

struct Active {
    key: String,
    model: String,
    home: PathBuf,
    images: bool,
    search: bool,
    live: bool,
}

fn read_active(home: &Path) -> Result<Active> {
    let text = std::fs::read_to_string(home.join("config.toml")).map_err(|_| NOT_ACTIVE)?;
    let cfg: toml::Value = toml::from_str(&text).map_err(|_| NOT_ACTIVE)?;
    from_config(home, &cfg)
}

fn from_config(home: &Path, cfg: &toml::Value) -> Result<Active> {
    let id = cfg
        .get("model_provider")
        .and_then(|v| v.as_str())
        .ok_or(NOT_ACTIVE)?;
    let p = cfg
        .get("model_providers")
        .and_then(|v| v.get(id))
        .ok_or(NOT_ACTIVE)?;
    if p.get("base_url")
        .and_then(|v| v.as_str())
        .map(|s| s.trim_end_matches('/'))
        != Some(BASE)
        || p.get("requires_openai_auth")
            .is_some_and(|v| v.as_bool() != Some(false))
        || p.get("wire_api")
            .is_some_and(|v| v.as_str() != Some("responses"))
        || p.get("env_key").is_some()
        || p.get("auth").is_some()
    {
        return Err(NOT_ACTIVE.into());
    }
    // This edition uses the selected CC Switch direct route exclusively.
    // A stale auth file or another provider must never supply a fallback.
    if cfg.get("profile").is_some() {
        return Err(NOT_ACTIVE.into());
    }
    let key = p
        .get("experimental_bearer_token")
        .and_then(|v| v.as_str())
        .ok_or(NOT_ACTIVE)?
        .to_owned();
    if !key.starts_with("plk_") || key.len() <= 4 || !key.bytes().all(|b| b.is_ascii_graphic()) {
        return Err(NOT_ACTIVE.into());
    }
    let model = cfg
        .get("model")
        .and_then(|v| v.as_str())
        .filter(|s| !s.is_empty())
        .ok_or(NOT_ACTIVE)?
        .to_owned();
    let servers = cfg.get("mcp_servers");
    let images = servers
        .and_then(|s| s.get("ai_lab_images"))
        .is_none_or(|s| s.get("enabled").and_then(|v| v.as_bool()) == Some(false));
    let mode = cfg
        .get("web_search")
        .and_then(|v| v.as_str())
        .unwrap_or("cached");
    let standalone = p
        .get("supports_standalone_web_search")
        .and_then(|x| x.as_bool())
        == Some(true)
        && cfg
            .get("features")
            .and_then(|f| f.get("standalone_web_search"))
            .and_then(|x| x.as_bool())
            == Some(true);
    // Never replace a disabled, domain-restricted or indexed search with unrestricted live search.
    let search = !standalone
        && matches!(mode, "live" | "cached")
        && cfg.get("tools").and_then(|s| s.get("web_search")).is_none();
    Ok(Active {
        key,
        model,
        home: home.to_owned(),
        images,
        search,
        live: mode == "live",
    })
}

fn tools(active: &Active) -> Vec<Value> {
    let mut list = vec![];
    if active.images {
        list.push(json!({"name":"generate_image","description":"Generate a PNG from text using AI Lab. Use a unique request_id for each new image. On interruption, retrieve the original result with get_image_result.",
        "inputSchema":{"type":"object","properties":{"prompt":{"type":"string","minLength":1},"request_id":{"type":"string","pattern":"^[A-Za-z0-9_-]{1,120}$"}},"required":["request_id","prompt"],"additionalProperties":false}}));
        list.push(json!({"name":"get_image_result","description":"Read the original image by request_id. Never submits a generation.",
        "inputSchema":{"type":"object","properties":{"request_id":{"type":"string","pattern":"^[A-Za-z0-9_-]{1,120}$"}},"required":["request_id"],"additionalProperties":false},
        "annotations":{"readOnlyHint":true,"idempotentHint":true}}));
    }
    list.push(json!({"name":"get_search_result","description":"Read a previous AI Lab native search by its full gateway request_id. No additional searches are submitted.",
        "inputSchema":{"type":"object","properties":{"request_id":{"type":"string","pattern":"^[A-Za-z0-9_-]{1,120}$"}},"required":["request_id"],"additionalProperties":false},
        "annotations":{"readOnlyHint":true,"idempotentHint":true}}));
    if active.search {
        list.push(json!({"name":"web_search","description":if active.live{"Search the web using AI Lab. Returns text and source links."}else{"Search indexed web pages using AI Lab in cached mode. Returns text and source links."},
        "inputSchema":{"type":"object","properties":{"query":{"type":"string","minLength":1,"maxLength":2000},"request_id":{"type":"string","pattern":"^[A-Za-z0-9_-]{1,120}$"}},"required":["query","request_id"],"additionalProperties":false}}));
    }
    list
}

async fn send(active: &Active, path: &str, body: Option<&Value>, id: &str) -> Result<Value> {
    let client = reqwest::Client::builder()
        .redirect(reqwest::redirect::Policy::none())
        .retry(reqwest::retry::never())
        .timeout(Duration::from_secs(600))
        .connect_timeout(Duration::from_secs(15))
        .user_agent("CC-Switch-AI-Lab/1.0")
        .build()
        .map_err(|_| "HTTP client unavailable")?;
    let url = format!("{BASE}{path}");
    let request = match body {
        Some(b) => client.post(url).header("Idempotency-Key", id).json(b),
        None => client.get(url),
    };
    let error = || {
        format!("No confirmed result. Keep request_id {id} and check the original request. Do not submit a new ID.")
    };
    let mut response = request
        .bearer_auth(&active.key)
        .send()
        .await
        .map_err(|_| error())?;
    if !response.status().is_success() {
        return Err(format!("HTTP {}. {}", response.status().as_u16(), error()));
    }
    let mut buf = Vec::new();
    while let Some(chunk) = response.chunk().await.map_err(|_| error())? {
        if buf.len() + chunk.len() > 64 * 1024 * 1024 {
            return Err(error());
        }
        buf.extend_from_slice(&chunk);
    }
    serde_json::from_slice(&buf).map_err(|_| error())
}

async fn call(active: &Active, name: &str, args: &Value) -> Result<Value> {
    let id = args["request_id"]
        .as_str()
        .filter(|s| {
            !s.is_empty()
                && s.len() <= 120
                && s.bytes()
                    .all(|c| c.is_ascii_alphanumeric() || matches!(c, b'_' | b'-'))
        })
        .ok_or("Invalid request_id")?;
    match name {
        "generate_image" | "get_image_result" if active.images => {
            images::execute(active, name, args, id).await
        }
        "get_search_result" => {
            let result = send(active, &format!("/alpha/search/requests/{id}"), None, id).await?;
            let text = result["output"]
                .as_str()
                .filter(|s| !s.is_empty())
                .ok_or("No search result")?;
            Ok(json!({"content":[{"type":"text","text":text}]}))
        }
        "web_search" if active.search => {
            let query = args["query"]
                .as_str()
                .filter(|s| !s.trim().is_empty() && s.chars().count() <= 2000)
                .ok_or("Invalid query")?;
            let request = json!({"id":id,"model":active.model,"commands":{"search_query":[{"q":query}]},"settings":{"external_web_access":active.live}});
            let result = send(active, "/alpha/search", Some(&request), id).await?;
            let text = result["output"]
                .as_str()
                .filter(|s| !s.is_empty())
                .ok_or("No search result")?;
            Ok(json!({"content":[{"type":"text","text":text}]}))
        }
        _ => Err("Tool inactive for this provider. Reload Codex tools.".into()),
    }
}

async fn dispatch(home: &Path, msg: &Value) -> Value {
    let id = &msg["id"];
    let reply = |v: Value| json!({"jsonrpc":"2.0","id":id,"result":v});
    let err = |s: &str| reply(json!({"isError":true,"content":[{"type":"text","text":s}]}));
    let current = read_active(home);
    let list = current.as_ref().map(tools).unwrap_or_default();
    match msg["method"].as_str().unwrap_or_default() {
        "initialize" => {
            let names = list
                .iter()
                .filter_map(|t| t["name"].as_str())
                .collect::<Vec<_>>()
                .join(", ");
            let info = if names.is_empty() {
                "AI Lab tools are inactive for this provider.".to_string()
            } else {
                format!("AI Lab subscription tools using your business key: {names}.")
            };
            reply(
                json!({"protocolVersion":"2024-11-05","capabilities":{"tools":{}},"serverInfo":{"name":"cc-switch-ai-lab","version":"1.0.0"},"instructions":info}),
            )
        }
        "ping" => reply(json!({})),
        "tools/list" => reply(json!({"tools":list})),
        "tools/call" => match current {
            Ok(active) => match call(
                &active,
                msg["params"]["name"].as_str().unwrap_or_default(),
                &msg["params"]["arguments"],
            )
            .await
            {
                Ok(result) => reply(result),
                Err(e) => err(&e),
            },
            Err(e) => err(&e),
        },
        _ => json!({"jsonrpc":"2.0","id":id,"error":{"code":-32601,"message":"Method not found"}}),
    }
}

pub fn serve() -> io::Result<()> {
    let _ = rustls::crypto::ring::default_provider().install_default();
    let home = crate::codex_config::get_codex_config_dir();
    let rt = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()?;
    let mut reader = io::stdin().lock();
    let mut writer = io::stdout().lock();
    loop {
        let mut line = String::new();
        let n = (&mut reader).take(262145).read_line(&mut line)?;
        if n == 0 {
            return Ok(());
        }
        if n > 262144 {
            return Err(io::ErrorKind::InvalidData.into());
        }
        let response = match serde_json::from_str::<Value>(&line) {
            Ok(m) if m.get("id").is_some() => rt.block_on(dispatch(&home, &m)),
            Ok(_) => continue,
            Err(_) => {
                json!({"jsonrpc":"2.0","id":null,"error":{"code":-32700,"message":"Parse error"}})
            }
        };
        writeln!(writer, "{response}")?;
        writer.flush()?;
    }
}
