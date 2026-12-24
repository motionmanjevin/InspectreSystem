use std::path::Path;

use anyhow::{bail, Context, Result};
use base64::Engine;
use serde_json::json;

pub fn configured() -> bool {
    std::env::var("QWEN_API_KEY")
        .map(|v| !v.trim().is_empty())
        .unwrap_or(false)
}

pub async fn review_frames(frames: &[impl AsRef<Path>], prompt: &str) -> Result<String> {
    let key = std::env::var("QWEN_API_KEY").unwrap_or_default();
    if key.trim().is_empty() {
        bail!("Qwen is not configured");
    }
    let base = std::env::var("QWEN_BASE_URL")
        .unwrap_or_else(|_| "https://dashscope-intl.aliyuncs.com/compatible-mode/v1".into());
    let model = std::env::var("QWEN_VL_PLUS_MODEL").unwrap_or_else(|_| "qwen3-vl-plus".into());

    let mut content = Vec::new();
    for frame in frames {
        let bytes = std::fs::read(frame.as_ref())?;
        let b64 = base64::engine::general_purpose::STANDARD.encode(bytes);
        content.push(json!({
            "type": "image_url",
            "image_url": { "url": format!("data:image/jpeg;base64,{b64}") }
        }));
    }
    content.push(json!({ "type": "text", "text": prompt }));

    let client = reqwest::Client::new();
    let response = client
        .post(format!("{}/chat/completions", base.trim_end_matches('/')))
        .bearer_auth(key)
        .json(&json!({
            "model": model,
            "messages": [{ "role": "user", "content": content }]
        }))
        .send()
        .await
        .context("Qwen request")?;
    let status = response.status();
    let body: serde_json::Value = response.json().await.context("Qwen response")?;
    if !status.is_success() {
        bail!("Qwen returned {status}");
    }
    let text = body["choices"][0]["message"]["content"]
        .as_str()
        .unwrap_or("")
        .trim()
        .to_string();
    if text.is_empty() {
        bail!("Qwen returned an empty note");
    }
    Ok(text)
}
