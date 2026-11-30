//! Media tools share the CLI request layer and use an opt-in local staging directory.

use std::fs;
use std::path::{Path, PathBuf};

use anyhow::{bail, Context, Result};
use serde_json::{json, Value};

use crate::media;

const MEDIA_DIR: &str = "DS_MCP_MEDIA_DIR";
// Same context budget as the existing MCP fetch tool.
const DEFAULT_MAX_CHARS: usize = 20_000;

pub fn definitions() -> Vec<Value> {
    vec![
        json!({
            "name": "deepseek_asr",
            "description": "Transcribe an explicitly staged local WAV or Ogg Opus file (8 MiB, 120 seconds). Requires DS_MCP_MEDIA_DIR on the MCP host. No remote paths; paid request.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "file": {"type": "string", "description": "Filename in the local media directory, not a path"}
                },
                "required": ["file"],
                "additionalProperties": false
            },
            "annotations": {"readOnlyHint": false, "destructiveHint": false, "idempotentHint": false, "openWorldHint": true}
        }),
        json!({
            "name": "deepseek_ocr",
            "description": "Recognize a staged local document or image (100 MiB, 1000 pages). Returns text with partial/truncated flags. Optionally saves all recognized text to a new local file. Paid request.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "file": {"type": "string", "description": "Filename in DS_MCP_MEDIA_DIR, not an SSH path"},
                    "purpose": {"type": "string", "enum": ["text_recognition", "rich_layout_recognition"], "default": "text_recognition"},
                    "max_chars": {"type": "integer", "minimum": 1, "default": DEFAULT_MAX_CHARS, "description": "Maximum characters returned to the agent; does not limit saved output"},
                    "output": {"type": "string", "description": "Optional new .md or .txt filename in the same local directory"}
                },
                "required": ["file"],
                "additionalProperties": false
            },
            "annotations": {"readOnlyHint": false, "destructiveHint": false, "idempotentHint": false, "openWorldHint": true}
        }),
        json!({
            "name": "deepseek_tts",
            "description": "Synthesize text and save WAV or raw PCM audio to a new file in local DS_MCP_MEDIA_DIR. Returns local file information, not an SSH path. Paid request.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "text": {"type": "string"},
                    "voice": {"type": "string", "enum": ["stella", "tide"], "default": "stella"},
                    "format": {"type": "string", "enum": ["wav", "pcm"], "default": "wav"},
                    "keep_markdown": {"type": "boolean", "default": false},
                    "output": {"type": "string", "description": "New output filename with extension matching format"}
                },
                "required": ["text", "output"],
                "additionalProperties": false
            },
            "annotations": {"readOnlyHint": false, "destructiveHint": false, "idempotentHint": false, "openWorldHint": true}
        }),
    ]
}

fn root() -> Result<PathBuf> {
    let path = std::env::var_os(MEDIA_DIR)
        .map(PathBuf::from)
        .context("media tools require a locally configured DS_MCP_MEDIA_DIR")?;
    if !path.is_absolute() {
        bail!("DS_MCP_MEDIA_DIR must be an absolute local directory");
    }
    let path = path.canonicalize().context("cannot open media directory")?;
    if !path.is_dir() || path.parent().is_none() {
        bail!("DS_MCP_MEDIA_DIR must be an existing dedicated directory");
    }
    Ok(path)
}

fn filename(name: &str) -> Result<&str> {
    // Flat staging files only. Reject separators, ADS, hidden files and Windows aliases.
    if name.is_empty()
        || name.starts_with('.')
        || name.ends_with(['.', ' '])
        || name
            .chars()
            .any(|c| c.is_control() || "\\/:*?\"<>|".contains(c))
        || matches!(
            name.split('.')
                .next()
                .unwrap_or("")
                .to_ascii_uppercase()
                .as_str(),
            "CON"
                | "PRN"
                | "AUX"
                | "NUL"
                | "COM1"
                | "COM2"
                | "COM3"
                | "COM4"
                | "COM5"
                | "COM6"
                | "COM7"
                | "COM8"
                | "COM9"
                | "LPT1"
                | "LPT2"
                | "LPT3"
                | "LPT4"
                | "LPT5"
                | "LPT6"
                | "LPT7"
                | "LPT8"
                | "LPT9"
        )
    {
        bail!("use a simple filename in the local media directory, not a path");
    }
    Ok(name)
}

fn extension(path: &Path) -> String {
    path.extension()
        .and_then(|ext| ext.to_str())
        .unwrap_or("")
        .to_ascii_lowercase()
}

fn input(root: &Path, name: &str) -> Result<PathBuf> {
    let path = root.join(filename(name)?);
    if !fs::symlink_metadata(&path)
        .context("staged local file not found")?
        .is_file()
    {
        bail!("staged input must be a regular file, not a symlink");
    }
    let path = path.canonicalize().context("cannot resolve staged file")?;
    if path.parent() != Some(root) {
        bail!("staged file resolves outside the media directory");
    }
    Ok(path)
}

fn output(root: &Path, name: &str, extensions: &[&str]) -> Result<PathBuf> {
    let path = root.join(filename(name)?);
    if !extensions.contains(&extension(&path).as_str()) {
        bail!("output filename extension does not match requested format");
    }
    // Reject existing paths including dangling symlinks before the paid request.
    match fs::symlink_metadata(&path) {
        Ok(_) => bail!("output already exists"),
        Err(err) if err.kind() == std::io::ErrorKind::NotFound => {}
        Err(err) => return Err(err.into()),
    }
    media::check_output(Some(&path))?;
    Ok(path)
}

fn required_string<'a>(args: &'a Value, key: &str) -> Result<&'a str> {
    let value = args[key]
        .as_str()
        .with_context(|| format!("missing or invalid string: {key}"))?;
    if value.trim().is_empty() {
        bail!("{key} cannot be empty");
    }
    Ok(value)
}

fn option<'a>(args: &'a Value, key: &str, default: &'a str, allowed: &[&str]) -> Result<&'a str> {
    let value = match args.get(key) {
        None => default,
        Some(_) => required_string(args, key)?,
    };
    if !allowed.contains(&value) {
        bail!("invalid value for {key}");
    }
    Ok(value)
}

fn boolean(args: &Value, key: &str) -> Result<bool> {
    match args.get(key) {
        None => Ok(false),
        Some(value) => value
            .as_bool()
            .with_context(|| format!("{key} must be boolean")),
    }
}

fn max_chars(args: &Value) -> Result<usize> {
    match args.get("max_chars") {
        None => Ok(DEFAULT_MAX_CHARS),
        Some(value) => value
            .as_u64()
            .and_then(|n| usize::try_from(n).ok())
            .filter(|n| *n > 0)
            .context("max_chars must be a positive integer"),
    }
}

fn preview(text: &str, limit: usize) -> (String, bool) {
    match text.char_indices().nth(limit) {
        Some((index, _)) => (text[..index].to_owned(), true),
        None => (text.to_owned(), false),
    }
}

pub async fn call(name: &str, args: &Value) -> Result<Value> {
    if !args.is_object() {
        bail!("media tool arguments must be an object");
    }
    let root = root()?;
    call_in_dir(name, args, &root).await
}

async fn call_in_dir(name: &str, args: &Value, root: &Path) -> Result<Value> {
    match name {
        "deepseek_asr" => {
            let file = input(root, required_string(args, "file")?)?;
            if !matches!(extension(&file).as_str(), "wav" | "ogg" | "opus") {
                bail!("ASR requires WAV or Ogg Opus");
            }
            let result = media::asr_result(&file).await?;
            Ok(json!({
                "text": media::asr_text(&result)?,
                "duration_ms": result["duration_ms"]
            }))
        }
        "deepseek_ocr" => {
            let file = input(root, required_string(args, "file")?)?;
            let purpose = option(
                args,
                "purpose",
                "text_recognition",
                &["text_recognition", "rich_layout_recognition"],
            )?;
            let limit = max_chars(args)?;
            let destination = match args.get("output") {
                None => None,
                Some(_) => Some(output(
                    root,
                    required_string(args, "output")?,
                    &["md", "txt"],
                )?),
            };
            let result = media::ocr_result(&file, purpose).await?;
            let (text, incomplete) = media::ocr_text(&result)?;
            if let Some(path) = &destination {
                media::write_new(path, text.as_bytes())?;
            }
            let (text, truncated) = preview(&text, limit);
            Ok(json!({
                "text": text,
                "page_count": result["page_count"],
                "incomplete": incomplete,
                "truncated": truncated,
                "local_output": destination,
                "warning": if incomplete { Some("One or more OCR pages are incomplete; saved output is also partial.") } else { None }
            }))
        }
        "deepseek_tts" => {
            let text = required_string(args, "text")?;
            let voice = option(args, "voice", "stella", &["stella", "tide"])?;
            let format = option(args, "format", "wav", &["wav", "pcm"])?;
            let keep_markdown = boolean(args, "keep_markdown")?;
            let destination = output(root, required_string(args, "output")?, &[format])?;
            let bytes = media::tts_audio(text, voice, format, keep_markdown).await?;
            let bytes = bytes.as_ref();
            media::write_new(&destination, bytes)?;
            Ok(json!({
                "local_output": destination,
                "format": format,
                "bytes": bytes.len()
            }))
        }
        _ => bail!("unknown media tool"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn filenames_cannot_escape_staging_directory() {
        for name in [
            "",
            ".",
            "..",
            "../key",
            "dir/file",
            "dir\\file",
            "/tmp/x",
            "C:\\key",
            "file:secret",
            "NUL.wav",
            "foo.",
            "foo ",
            ".hidden",
        ] {
            assert!(filename(name).is_err(), "{name}");
        }
        assert!(filename("论文 1.pdf").is_ok());
    }

    #[test]
    fn preview_respects_unicode_boundaries() {
        assert_eq!(preview("中文abc", 2), ("中文".to_owned(), true));
        assert_eq!(preview("中文", 2), ("中文".to_owned(), false));
        assert!(max_chars(&json!({"max_chars": 0})).is_err());
        assert!(max_chars(&json!({"max_chars": "2"})).is_err());
    }

    #[tokio::test]
    async fn invalid_inputs_fail_before_api_requests() {
        let dir =
            std::env::temp_dir().join(format!("ds-mcp-media-test-{:016x}", rand::random::<u64>()));
        fs::create_dir(&dir).unwrap();
        let dir = dir.canonicalize().unwrap();
        fs::write(dir.join("existing.wav"), b"keep").unwrap();
        assert!(call_in_dir(
            "deepseek_tts",
            &json!({"text":"test", "output":"existing.wav"}),
            &dir
        )
        .await
        .is_err());
        assert!(call_in_dir(
            "deepseek_tts",
            &json!({"text":"test", "output":"new.pcm"}),
            &dir
        )
        .await
        .is_err());
        assert!(call_in_dir("deepseek_ocr", &json!({"file":"../key"}), &dir)
            .await
            .is_err());
        assert_eq!(fs::read(dir.join("existing.wav")).unwrap(), b"keep");
        fs::remove_dir_all(dir).unwrap();
    }

    #[cfg(unix)]
    #[test]
    fn rejects_symlink_input_and_output() {
        let dir = std::env::temp_dir().join(format!(
            "ds-mcp-symlink-test-{:016x}",
            rand::random::<u64>()
        ));
        fs::create_dir(&dir).unwrap();
        let dir = dir.canonicalize().unwrap();
        std::os::unix::fs::symlink(dir.join("missing"), dir.join("link.wav")).unwrap();
        assert!(input(&dir, "link.wav").is_err());
        assert!(output(&dir, "link.wav", &["wav"]).is_err());
        fs::remove_dir_all(dir).unwrap();
    }
}
