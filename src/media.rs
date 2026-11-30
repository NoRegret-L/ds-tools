//! Direct media API commands. No content cache or automatic paid-request retry.

use std::io::{IsTerminal, Read, Write};
use std::path::{Path, PathBuf};

use anyhow::{bail, Context, Result};
use reqwest::multipart::{Form, Part};
use serde_json::Value;

use crate::api::{media_transport_error, ApiError, DeepSeekClient, ErrorKind, MediaBody};
use crate::usage;

const ASR_MAX_BYTES: u64 = 8 * 1024 * 1024;
const OCR_MAX_BYTES: u64 = 100 * 1024 * 1024;
const TTS_MAX_BODY: usize = 64 * 1024;

fn file_part(path: &Path, limit: u64) -> Result<Part> {
    let file = std::fs::File::open(path).context("cannot open input file")?;
    if !file.metadata()?.is_file() {
        bail!("input must be a regular file");
    }
    let mut data = Vec::new();
    file.take(limit + 1).read_to_end(&mut data)?;
    if data.is_empty() || data.len() as u64 > limit {
        bail!(
            "input must be nonempty and at most {} MiB",
            limit / (1024 * 1024)
        );
    }
    let name = path
        .file_name()
        .context("input has no filename")?
        .to_string_lossy()
        .into_owned();
    Ok(Part::bytes(data).file_name(name))
}

pub(crate) fn check_output(path: Option<&Path>) -> Result<()> {
    if let Some(path) = path {
        if path.try_exists()? {
            bail!("output file already exists: {}", path.display());
        }
        if let Some(parent) = path.parent().filter(|p| !p.as_os_str().is_empty()) {
            if !parent.is_dir() {
                bail!("output directory does not exist");
            }
        }
    }
    Ok(())
}

pub(crate) fn write_new(path: &Path, data: &[u8]) -> Result<()> {
    let mut file = std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(path)
        .context("cannot create output file")?;
    if let Err(err) = file.write_all(data).and_then(|_| file.sync_all()) {
        drop(file);
        let _ = std::fs::remove_file(path);
        return Err(err.into());
    }
    eprintln!("wrote {}", path.display());
    Ok(())
}

fn emit(text: &str, path: Option<&Path>) -> Result<()> {
    match path {
        Some(path) => write_new(path, text.as_bytes()),
        None => {
            print!("{text}");
            Ok(())
        }
    }
}

fn invalid_response(message: &str) -> anyhow::Error {
    ApiError::new(ErrorKind::Api, message).into()
}

async fn receive_json(response: reqwest::Response) -> Result<Value> {
    response.json().await.map_err(|err| {
        if err.is_timeout() || err.is_body() {
            media_transport_error(err).into()
        } else {
            invalid_response("invalid media API JSON response")
        }
    })
}

pub(crate) fn asr_text(value: &Value) -> Result<&str> {
    let text = value["text"]
        .as_str()
        .ok_or_else(|| invalid_response("ASR response missing text"))?;
    if value["duration_ms"].as_u64().is_none() {
        return Err(invalid_response("ASR response missing duration_ms"));
    }
    Ok(text)
}

pub(crate) fn ocr_text(value: &Value) -> Result<(String, bool)> {
    let pages = value["pages"]
        .as_array()
        .ok_or_else(|| invalid_response("OCR response missing pages"))?;
    if value["page_count"].as_u64() != Some(pages.len() as u64) {
        return Err(invalid_response("OCR page count mismatch"));
    }
    let mut text = Vec::with_capacity(pages.len());
    let mut incomplete = false;
    for page in pages {
        text.push(
            page["text"]
                .as_str()
                .ok_or_else(|| invalid_response("OCR page missing text"))?,
        );
        match page["finish_reason"].as_str() {
            Some("stop") => {}
            Some("length") => incomplete = true,
            _ => return Err(invalid_response("unknown OCR page finish reason")),
        }
    }
    Ok((text.join("\n\n---\n\n"), incomplete))
}

pub(crate) async fn asr_result(file: &Path) -> Result<Value> {
    let form = Form::new().part("file", file_part(file, ASR_MAX_BYTES)?);
    let client = DeepSeekClient::from_config()?;
    let result = async {
        let response = client
            .media_request("/v1/tools/asr", MediaBody::Multipart(form), 600)
            .await?;
        let value = receive_json(response).await?;
        asr_text(&value)?;
        Ok::<Value, anyhow::Error>(value)
    }
    .await;
    usage::record(client.config(), usage::KIND_ASR, result.is_ok(), false);
    result
}

pub async fn asr(file: PathBuf, json: bool, output: Option<PathBuf>) -> Result<i32> {
    check_output(output.as_deref())?;
    let value = asr_result(&file).await?;
    let text = if json {
        serde_json::to_string_pretty(&value)?
    } else {
        asr_text(&value)?.to_string()
    };
    emit(&format!("{text}\n"), output.as_deref())?;
    Ok(0)
}

pub(crate) async fn ocr_result(file: &Path, purpose: &str) -> Result<Value> {
    if !matches!(purpose, "text_recognition" | "rich_layout_recognition") {
        bail!("invalid OCR purpose");
    }
    let form = Form::new()
        .part("file", file_part(file, OCR_MAX_BYTES)?)
        .text("purpose", purpose.to_owned());
    let client = DeepSeekClient::from_config()?;
    let result = async {
        let response = client
            .media_request("/v1/tools/ocr", MediaBody::Multipart(form), 180)
            .await?;
        let value = receive_json(response).await?;
        ocr_text(&value)?;
        Ok::<Value, anyhow::Error>(value)
    }
    .await;
    usage::record(client.config(), usage::KIND_OCR, result.is_ok(), false);
    result
}

pub async fn ocr(
    file: PathBuf,
    purpose: String,
    json: bool,
    output: Option<PathBuf>,
) -> Result<i32> {
    check_output(output.as_deref())?;
    let value = ocr_result(&file, &purpose).await?;
    let (text, incomplete) = ocr_text(&value)?;
    let text = if json {
        serde_json::to_string_pretty(&value)?
    } else {
        text
    };
    emit(&format!("{text}\n"), output.as_deref())?;
    if incomplete {
        eprintln!("warning: one or more OCR pages are incomplete");
        return Ok(crate::commands::EXIT_PARTIAL_FAILURE);
    }
    Ok(0)
}

fn read_tts_text(text: Option<String>, input: Option<PathBuf>) -> Result<String> {
    let text = match (text, input) {
        (Some(text), None) => text,
        (None, Some(path)) => {
            let mut text = String::new();
            std::fs::File::open(path)?
                .take(TTS_MAX_BODY as u64 + 1)
                .read_to_string(&mut text)?;
            text
        }
        (None, None) if !std::io::stdin().is_terminal() => {
            let mut text = String::new();
            std::io::stdin()
                .take(TTS_MAX_BODY as u64 + 1)
                .read_to_string(&mut text)?;
            text
        }
        _ => bail!("provide text, --input FILE, or piped UTF-8 stdin"),
    };
    if text.trim().is_empty() {
        bail!("TTS text cannot be empty");
    }
    Ok(text)
}

pub(crate) async fn tts_audio(
    text: &str,
    voice: &str,
    format: &str,
    keep_markdown: bool,
) -> Result<impl AsRef<[u8]>> {
    if text.trim().is_empty() {
        bail!("TTS text cannot be empty");
    }
    if !matches!(voice, "stella" | "tide") || !matches!(format, "wav" | "pcm") {
        bail!("invalid TTS voice or format");
    }
    let body = serde_json::json!({
        "text": text,
        "voice_id": voice,
        "format": format,
        "filter_markdown": !keep_markdown,
    });
    if serde_json::to_vec(&body)?.len() > TTS_MAX_BODY {
        bail!("TTS JSON request exceeds the 64 KiB API limit");
    }

    let client = DeepSeekClient::from_config()?;
    let result = async {
        let response = client
            .media_request("/v1/tools/tts", MediaBody::Json(body), 1800)
            .await?;
        let expected = if format == "wav" {
            "audio/wav"
        } else {
            "audio/pcm"
        };
        let content_type = response
            .headers()
            .get(reqwest::header::CONTENT_TYPE)
            .and_then(|value| value.to_str().ok())
            .unwrap_or("")
            .split(';')
            .next()
            .unwrap_or("");
        if content_type.trim() != expected {
            return Err(invalid_response("unexpected TTS response content type"));
        }
        let bytes = response.bytes().await.map_err(media_transport_error)?;
        if bytes.is_empty()
            || (format == "wav"
                && (bytes.len() < 12 || &bytes[..4] != b"RIFF" || &bytes[8..12] != b"WAVE"))
            || (format == "pcm" && bytes.len() % 2 != 0)
        {
            return Err(invalid_response("invalid TTS audio response"));
        }
        Ok(bytes)
    }
    .await;
    usage::record(client.config(), usage::KIND_TTS, result.is_ok(), false);
    result
}

pub async fn tts(
    text: Option<String>,
    input: Option<PathBuf>,
    voice: String,
    format: String,
    keep_markdown: bool,
    output: PathBuf,
) -> Result<i32> {
    check_output(Some(&output))?;
    let text = read_tts_text(text, input)?;
    let bytes = tts_audio(&text, &voice, &format, keep_markdown).await?;
    write_new(&output, bytes.as_ref())?;
    Ok(0)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn asr_requires_text_and_duration() {
        let value = json!({"text":"hello", "duration_ms":1000});
        assert_eq!(asr_text(&value).unwrap(), "hello");
        assert!(asr_text(&json!({"text":"hello"})).is_err());
    }

    #[test]
    fn ocr_reports_truncated_pages_and_preserves_layout() {
        let value = json!({
            "page_count":2,
            "pages":[
                {"text":"<layout>first", "finish_reason":"stop"},
                {"text":"second", "finish_reason":"length"}
            ]
        });
        assert_eq!(
            ocr_text(&value).unwrap(),
            ("<layout>first\n\n---\n\nsecond".to_string(), true)
        );
        assert!(ocr_text(&json!({"page_count":1,"pages":[]})).is_err());
    }

    #[test]
    fn tts_rejects_blank_text() {
        assert!(read_tts_text(Some(" ".into()), None).is_err());
    }
}
