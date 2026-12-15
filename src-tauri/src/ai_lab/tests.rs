use super::*;
use tempfile::tempdir;

fn fixture() -> String {
    format!("model='sample'\nmodel_provider='custom'\nweb_search='cached'\n[model_providers.custom]\nbase_url='{BASE}/'\nexperimental_bearer_token='plk_fixture'\nwire_api='responses'\n[features]\nother=true\n[mcp_servers.node_repl]\ncommand='existing'\n")
}

#[test]
fn native_search_preserves_current_mode_and_other_tools() {
    let next = setup::configure(&fixture(), "keep").unwrap();
    let doc: toml::Value = toml::from_str(&next).unwrap();
    assert_eq!(
        doc["model_providers"]["custom"]["supports_standalone_web_search"].as_bool(),
        Some(true)
    );
    assert_eq!(
        doc["features"]["standalone_web_search"].as_bool(),
        Some(true)
    );
    assert_eq!(doc["features"]["other"].as_bool(), Some(true));
    assert_eq!(
        doc["mcp_servers"]["node_repl"]["command"].as_str(),
        Some("existing")
    );
    assert_eq!(doc["web_search"].as_str(), Some("cached"));
    assert!(setup::configure(&next, "live")
        .unwrap()
        .contains("web_search = \"live\""));
    assert!(setup::configure(&next, "other").is_err());
    assert!(setup::configure(&next.replace(BASE, "https://unrelated.invalid"), "live").is_err());
}

#[test]
fn reapply_only_to_this_provider_after_a_switch() {
    let mut input = fixture() + &format!("[mcp_servers.{ID}]\nargs=['{ARG}']\n");
    for ok in [true, false] {
        let mut doc = input.parse::<toml_edit::DocumentMut>().unwrap();
        setup::project(&mut doc);
        assert_eq!(
            doc.to_string().contains("supports_standalone_web_search"),
            ok
        );
        input = input.replace(BASE, "https://elsewhere.invalid")
    }
}

#[tokio::test]
async fn no_login_credentials_or_cross_provider_tools() {
    let tmp = tempdir().unwrap();
    let path = tmp.path().join("config.toml");
    let request = json!({"id":1,"method":"tools/list"});
    for config in [
        fixture().replace(BASE, "https://other.invalid"),
        fixture().replace("plk_fixture", "not-a-platform-key"),
        fixture().replace("wire_api=", "requires_openai_auth=true\nwire_api="),
    ] {
        std::fs::write(&path, config).unwrap();
        assert_eq!(
            dispatch(tmp.path(), &request).await["result"]["tools"],
            json!([])
        );
    }
    std::fs::write(&path, fixture()).unwrap();
    let hello = dispatch(tmp.path(), &json!({"id":0,"method":"initialize"})).await;
    assert!(!hello.to_string().contains("plk_fixture"));
    for name in [
        "generate_image",
        "get_image_result",
        "web_search",
        "get_search_result",
    ] {
        assert!(hello.to_string().contains(name));
    }
    let rejected=dispatch(tmp.path(),&json!({"id":3,"method":"tools/call","params":{"name":"get_image_result","arguments":{"request_id":"../bad"}}})).await;
    assert_eq!(rejected["result"]["isError"], true);
    std::fs::write(
        &path,
        setup::configure(&fixture(), "live").unwrap()
            + "\n[mcp_servers.ai_lab_images]\ncommand='existing'\n",
    )
    .unwrap();
    let names = dispatch(tmp.path(), &request).await;
    let names = names["result"]["tools"].as_array().unwrap();
    assert_eq!(names.len(), 1);
    assert_eq!(names[0]["name"], "get_search_result");
}

#[test]
fn images_are_scoped_and_cannot_overwrite_a_result() {
    let tmp = tempdir().unwrap();
    let mut data =
        json!({"request_id":"first","data":[{"b64_json":"iVBORw0KGgo=","mime_type":"image/png"}]});
    assert!(images::render(&data, tmp.path(), "second").is_err());
    let output = images::render(&data, tmp.path(), "first").unwrap();
    assert_eq!(output["content"][0]["type"], "image");
    data["data"][0]["b64_json"] = json!("iVBORw0KGgoB");
    assert!(images::render(&data, tmp.path(), "first").is_err());
}

#[test]
#[serial_test::serial]
fn install_twice_uses_real_mcp_sync_and_preserves_key_and_plugins() {
    use crate::{services::McpService, AppState, Database};
    use std::sync::Arc;
    let tmp = tempdir().unwrap();
    let _env = crate::test_support::EnvVars::new()
        .set("CC_SWITCH_TEST_HOME", tmp.path())
        .set("HOME", tmp.path());
    crate::settings::reload_settings().unwrap();
    let d = tmp.path().join(".codex");
    std::fs::create_dir(&d).unwrap();
    let path = d.join("config.toml");
    std::fs::write(&path, fixture() + "\n[plugins.example]\nenabled=true\n").unwrap();
    let state = AppState::new(Arc::new(Database::memory().unwrap()));
    for _ in 0..2 {
        assert!(!setup::enable(&state, "keep").unwrap());
        let config: toml::Value = std::fs::read_to_string(&path).unwrap().parse().unwrap();
        assert_eq!(config["mcp_servers"][ID]["args"][0].as_str(), Some(ARG));
        assert_eq!(
            config["plugins"]["example"]["enabled"].as_bool(),
            Some(true)
        );
        assert_eq!(
            config["mcp_servers"]["node_repl"]["command"].as_str(),
            Some("existing")
        );
        assert_eq!(read_active(&d).unwrap().key, "plk_fixture");
        assert!(!read_active(&d).unwrap().search);
        let entries = McpService::get_all_servers(&state).unwrap();
        assert_eq!(entries.len(), 1);
        assert!(!entries[ID].server.to_string().contains("plk_fixture"));
    }
}

fn activate(db: &crate::database::Database, text: &str) -> String {
    use crate::live::patch::toml::TomlDocPatch;
    let mut doc = text.parse::<toml_edit::DocumentMut>().unwrap();
    let defaults = defaults::Defaults::new(db);
    defaults
        .apply_to(Path::new("config.toml"), &mut doc)
        .unwrap();
    defaults.record_install();
    let next = doc.to_string();
    toml::from_str::<toml::Table>(&next).unwrap();
    next
}

#[test]
fn ai_lab_first_activation_and_provider_switch_are_scoped() {
    let db = crate::database::Database::memory().unwrap();
    let fresh = fixture().replace("web_search='cached'\n", "");
    let full = activate(&db, &fresh);
    let doc: toml::Value = toml::from_str(&full).unwrap();
    assert_eq!(doc["web_search"].as_str(), Some("live"));
    assert_eq!(
        doc["features"]["standalone_web_search"].as_bool(),
        Some(true)
    );
    assert_eq!(doc["features"]["other"].as_bool(), Some(true));
    assert_eq!(
        doc["model_providers"]["custom"]["supports_standalone_web_search"].as_bool(),
        Some(true)
    );
    assert_eq!(doc["mcp_servers"][ID]["args"][0].as_str(), Some(ARG));
    assert!(doc["mcp_servers"][ID].get("type").is_none());
    assert_eq!(
        doc["mcp_servers"]["node_repl"]["command"].as_str(),
        Some("existing")
    );
    assert!(!db.get_all_mcp_servers().unwrap()[ID]
        .server
        .to_string()
        .contains("plk_"));
    assert_eq!(activate(&db, &full), full);
    let away = activate(&db, &full.replace(BASE, "https://elsewhere.invalid"));
    let doc: toml::Value = toml::from_str(&away).unwrap();
    assert!(doc.get("web_search").is_none());
    assert!(doc["features"].get("standalone_web_search").is_none());
    let back = activate(&db, &away.replace("https://elsewhere.invalid", BASE));
    assert_eq!(
        toml::from_str::<toml::Value>(&back).unwrap()["web_search"].as_str(),
        Some("live")
    );
}

#[test]
fn ai_lab_defaults_honor_search_settings_and_disabled_or_deleted_tools() {
    for mode in ["cached", "disabled"] {
        let db = crate::database::Database::memory().unwrap();
        let s = activate(&db, &fixture().replace("cached", mode));
        let doc: toml::Value = toml::from_str(&s).unwrap();
        assert_eq!(doc["web_search"].as_str(), Some(mode));
        assert_eq!(doc["mcp_servers"][ID]["args"][0].as_str(), Some(ARG));
        db.update_mcp_server_app_enabled(ID, &crate::AppType::Codex, false)
            .unwrap();
        assert_eq!(activate(&db, &fixture()), fixture());
        db.delete_mcp_server(ID).unwrap();
        assert_eq!(activate(&db, &fixture()), fixture());
    }
    for suffix in [
        "\n[tools.web_search]\ncontext_size='low'\n",
        "\n[features]\nstandalone_web_search=false\n",
    ] {
        let db = crate::database::Database::memory().unwrap();
        let s = fixture()
            .replace("web_search='cached'\n", "")
            .replace("[features]\nother=true\n", "")
            + suffix;
        let doc: toml::Value = toml::from_str(&activate(&db, &s)).unwrap();
        assert!(doc.get("web_search").is_none());
        assert!(doc["mcp_servers"].get(ID).is_some());
    }
}

#[test]
fn ai_lab_defaults_skip_ineligible_or_unmanaged_configurations() {
    for text in [
        fixture().replace(BASE, "https://other.invalid"),
        fixture().replace("plk_fixture", "not-a-business-key"),
        fixture().replace("responses", "chat"),
        fixture().replace("wire_api=", "requires_openai_auth=true\nwire_api="),
        fixture().replace("wire_api=", "env_key='SOME_VAR'\nwire_api="),
        format!("profile='other'\n{}", fixture()),
        fixture() + &format!("[mcp_servers.{ID}]\ncommand='keep-me'\n"),
    ] {
        let db = crate::database::Database::memory().unwrap();
        assert_eq!(activate(&db, &text), text);
        assert!(db.get_all_mcp_servers().unwrap().is_empty());
    }
}
