//! AI Lab defaults for a direct Codex route. This patch runs after the provider
//! patch, never when previewing a row. Only defaults we added may be removed.
use super::{from_config, setup, ID};
use crate::database::Database;
use crate::live::patch::{toml::TomlDocPatch, LiveWriteError};
use crate::mcp::codex::{json_server_to_codex_toml_table, upsert_mcp_server_table};
use crate::{AppError, McpServer};
use std::cell::RefCell;
use std::path::Path;
use toml_edit::{value, DocumentMut, Item, TableLike};

const INSTALLED: &str = "ai_lab_tools_auto_installed_v1";
const MARKER: &str = " # CC Switch AI Lab default";

pub(crate) struct Defaults<'a> {
    db: &'a Database,
    pending: RefCell<Option<McpServer>>,
}

fn default_key(table: &mut dyn TableLike, key: &str, mut item: Item, active: bool) {
    if let Some(old) = table.get(key) {
        if !active
            && old.as_value().is_some_and(|v| {
                v.decor().suffix().and_then(|s| s.as_str()) == Some(MARKER)
                    && ((v.as_str() == Some("live") && key == "web_search")
                        || (v.as_bool() == Some(true) && key == "standalone_web_search"))
            })
        {
            table.remove(key);
        }
    } else if active {
        if let Some(v) = item.as_value_mut() {
            v.decor_mut().set_suffix(MARKER);
        }
        table.insert(key, item);
    }
}

fn search_defaults(doc: &mut DocumentMut, active: bool) {
    // An explicit cached/disabled preference, a restricted search tool or
    // disabled feature must never be promoted to live search.
    let allow = active
        && !doc
            .get("tools")
            .is_some_and(|t| t.get("web_search").is_some())
        && doc
            .get("web_search")
            .is_none_or(|v| matches!(v.as_str(), Some("cached" | "live")))
        && doc.get("features").is_none_or(|f| {
            f.as_table().is_some()
                && f.get("standalone_web_search")
                    .is_none_or(|v| v.as_bool() == Some(true))
        });
    default_key(doc.as_table_mut(), "web_search", value("live"), allow);
    if allow && !doc.contains_key("features") {
        doc.insert("features", toml_edit::table());
    }
    if let Some(features) = doc.get_mut("features").and_then(Item::as_table_mut) {
        default_key(features, "standalone_web_search", value(true), allow);
    }
}

impl<'a> Defaults<'a> {
    pub(crate) fn new(db: &'a Database) -> Self {
        Self {
            db,
            pending: RefCell::new(None),
        }
    }

    fn prepare(&self, doc: &mut DocumentMut, path: &Path) -> Result<bool, AppError> {
        if !doc.contains_key("model_provider")
            || doc.get("mcp_servers").is_some_and(|v| !v.is_table())
        {
            return Ok(false);
        }
        let Ok(cfg) = toml::from_str::<toml::Value>(&doc.to_string()) else {
            return Ok(false);
        };
        if from_config(path.parent().unwrap_or(Path::new(".")), &cfg).is_err() {
            return Ok(false);
        }
        let rows = self.db.get_mcp_server_rows()?;
        let saved = rows.get(ID)?;
        let seen = self.db.get_bool_flag(INSTALLED)?;
        let entry = doc.get("mcp_servers").and_then(|v| v.get(ID));
        let exe = std::env::current_exe()
            .map_err(|_| AppError::Config("CC Switch path unavailable".into()))?;
        let server = setup::tool_server(&exe);
        match (saved, entry) {
            (None, None) if !seen => {
                let table = json_server_to_codex_toml_table(&server.server)?;
                upsert_mcp_server_table(doc, ID, table)?;
                self.pending.replace(Some(server));
            }
            // Removed, disabled, manually configured or unrelated entries
            // stay under user control. Never adopt another executable.
            (Some(old), Some(current))
                if seen
                    && old.apps.codex
                    && old.server == server.server
                    && current.get("command").and_then(Item::as_str) == exe.to_str()
                    && current
                        .get("args")
                        .and_then(Item::as_array)
                        .is_some_and(|a| {
                            a.len() == 1 && a.get(0).and_then(|v| v.as_str()) == Some(super::ARG)
                        })
                    && current
                        .get("enabled")
                        .is_none_or(|v| v.as_bool() == Some(true)) => {}
            _ => return Ok(false),
        }
        setup::project(doc);
        Ok(true)
    }

    // The provider write can still fail after planning. Publish the UI row
    // only for a committed file. No key or user profile goes into that row.
    pub(crate) fn record_install(&self) {
        let Some(server) = self.pending.take() else {
            return;
        };
        let save = || -> Result<(), AppError> {
            if self.db.get_mcp_server_rows()?.get(ID)?.is_none() {
                self.db.save_mcp_server(&server)?;
                self.db.set_setting(INSTALLED, "true")?;
            }
            Ok(())
        };
        if save().is_err() {
            log::warn!("Could not register AI Lab defaults in the MCP list");
        }
    }
}

impl TomlDocPatch for Defaults<'_> {
    fn apply_to(&self, path: &Path, doc: &mut DocumentMut) -> Result<(), LiveWriteError> {
        self.pending.replace(None);
        let active = self.prepare(doc, path).unwrap_or(false);
        search_defaults(doc, active);
        Ok(())
    }
}
