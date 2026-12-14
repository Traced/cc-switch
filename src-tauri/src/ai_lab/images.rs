use super::{send, Active, Result, BASE};
use base64::{engine::general_purpose::STANDARD, Engine};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::{
    fs,
    io::{ErrorKind, Write},
    path::Path,
};

fn create_once(path: &Path, bytes: &[u8]) -> Result<bool> {
    let mut opts = fs::OpenOptions::new();
    opts.write(true).create_new(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        opts.mode(0o600);
    }
    match opts.open(path) {
        Ok(mut file) => {
            file.write_all(bytes)
                .and_then(|_| file.sync_all())
                .map_err(|_| "Could not save image record")?;
            Ok(true)
        }
        Err(e) if e.kind() == ErrorKind::AlreadyExists => {
            if fs::read(path).ok().as_deref() != Some(bytes) {
                return Err(
                    "Conflicting saved image or request_id. Read the original result.".into(),
                );
            }
            Ok(false)
        }
        Err(_) => Err("Cannot create image record".into()),
    }
}

pub(super) async fn execute(active: &Active, name: &str, args: &Value, id: &str) -> Result<Value> {
    let scope = format!("{:x}", Sha256::digest(format!("{BASE}\0{}", active.key)));
    let dir = active
        .home
        .join("generated_images/cc-switch-ai-lab")
        .join(&scope[..32])
        .join(format!("img-{id}"));
    fs::create_dir_all(&dir).map_err(|_| "Could not create image directory")?;
    let mut new = None;
    if name == "generate_image" {
        let prompt = args["prompt"]
            .as_str()
            .filter(|s| !s.trim().is_empty() && s.len() <= 60000)
            .ok_or("Expected a non-empty prompt up to 60 KB")?;
        let body = json!({"request_id":id,"model":"gpt-6.2-astra","prompt":prompt});
        // Reserve before POST across processes. Interrupted submissions are only ever read.
        if create_once(
            &dir.join("request.sha256"),
            &Sha256::digest(body.to_string()),
        )? {
            new = Some(body)
        }
    }
    let result = if let Some(body) = new {
        send(active, "/images/generations", Some(&body), id).await?
    } else {
        send(active, &format!("/images/requests/{id}"), None, id).await?
    };
    render(&result, &dir, id)
}

pub(super) fn render(result: &Value, dir: &Path, id: &str) -> Result<Value> {
    if result["request_id"].as_str() != Some(id) {
        return Err("Unexpected image request_id".into());
    }
    let mut content = Vec::new();
    for (i, item) in result["data"]
        .as_array()
        .filter(|a| !a.is_empty())
        .ok_or("Missing image")?
        .iter()
        .enumerate()
    {
        let encoded = item["b64_json"].as_str().ok_or("Missing PNG")?;
        let bytes = STANDARD.decode(encoded).map_err(|_| "Invalid image data")?;
        if item["mime_type"] != "image/png" || !bytes.starts_with(b"\x89PNG\r\n\x1a\n") {
            return Err("Invalid PNG".into());
        }
        let path = dir.join(format!("image-{}.png", i + 1));
        create_once(&path, &bytes)?;
        let file = path.to_string_lossy().replace('\\', "/");
        content.push(json!({"type":"image","mimeType":"image/png","data":encoded}));
        content.push(
            json!({"type":"text","text":format!("Request {id}\n![Generated image](<{file}>)")}),
        );
    }
    Ok(json!({"content":content}))
}
