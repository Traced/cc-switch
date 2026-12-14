"""Offline release smoke test. Never load a developer's home or submit a request."""
import json
import os
from pathlib import Path
import subprocess
import sys
import tempfile

with tempfile.TemporaryDirectory(prefix="ai-lab-check-") as folder:
    home = Path(folder) / ".codex"
    home.mkdir()
    config = home / "config.toml"
    fixture = """model = "test"
model_provider = "custom"
web_search = "cached"
[features]
standalone_web_search = true
[model_providers.custom]
base_url = "https://ai-lab.yanclex.com/api/v1"
experimental_bearer_token = "plk_fixture"
supports_standalone_web_search = true
"""
    messages = [
        {"jsonrpc":"2.0","id":1,"method":"initialize","params":{"protocolVersion":"2024-11-05"}},
        {"jsonrpc":"2.0","method":"notifications/initialized"},
        {"jsonrpc":"2.0","id":2,"method":"tools/list"},
        {"jsonrpc":"2.0","id":3,"method":"tools/call","params":{"name":"generate_image","arguments":{"request_id":"../bad"}}},
    ]
    for enabled in (True, False):
        config.write_text(fixture if enabled else fixture.replace("ai-lab.yanclex.com","example.invalid"),encoding="utf8")
        output = subprocess.run([sys.argv[1],"--ai-lab-tools"], env=dict(os.environ,CC_SWITCH_TEST_HOME=folder),
            input="".join(json.dumps(m)+"\n" for m in messages), capture_output=True, encoding="utf8",check=True,timeout=20)
        assert "plk_fixture" not in output.stdout+output.stderr
        hello, listing, rejected = [json.loads(line)["result"] for line in output.stdout.splitlines()]
        assert hello["serverInfo"]["name"]=="cc-switch-ai-lab"
        assert {t["name"] for t in listing["tools"]} == ({"generate_image","get_image_result","get_search_result"} if enabled else set())
        assert rejected["isError"]
print("AI Lab stdio and provider isolation passed")
