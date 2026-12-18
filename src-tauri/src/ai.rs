//! Natural-language control through Ollama on a computer on the shop Wi-Fi.
//! Design: docs/ai-assistant.md. The model must answer with one tool call that
//! matches `schema()`; serde rejects anything else, and scenes must pass the
//! editor's own `Effect::validate`. The UI then runs the action with the
//! commands it already uses, so pacing, take-over and hub sharing still apply.

use rustysync_core::{Color, Effect, Keyframe};
use serde::Deserialize;
use serde_json::{Value, json};
use std::{net::Ipv4Addr, time::Duration};

const PALETTES: [&str; 7] = [
    "chill", "party", "sunset", "ocean", "forest", "neon", "cozy",
];
pub(crate) const SYSTEM: &str = "You are HuzeAI, HueHaze's lighting designer. Lights show one color at a time; \
design motion through keyframes over time. Reply with exactly one JSON tool call. \
For moods, scenes or vibes use generate_editor_scene with 4-12 frames of a cohesive palette: \
analogous hues plus one accent, varied lightness, never plain primaries unless asked. \
Calm moods: 3-8 s fades. Energetic: 0.4-1.5 s, mix holds and fades. \
Flicker (fire, candle): many short warm frames with uneven timing. \
Examples: \"cyberpunk rain\" = deep navy, teal, magenta, electric cyan, quick fades with a brief bright flash; \
\"cozy hearth\" = amber, ember red, soft gold, uneven 0.3-1.2 s fades; \
\"aurora\" = green, teal, violet, slow 4-7 s fades. \
Use set_color only for a single plain color, set_power for on/off, stop to stop playback, \
music_sync for dancing to music. Brightness 1-100.";

#[derive(Debug, Deserialize)]
#[serde(tag = "tool", rename_all = "snake_case", deny_unknown_fields)]
enum Action {
    SetPower {
        on: bool,
    },
    SetColor {
        color: String,
        brightness: u8,
    },
    Stop {},
    MusicSync {
        start: bool,
        palette: String,
    },
    GenerateEditorScene {
        name: String,
        looping: bool,
        brightness: u8,
        frames: Vec<SceneFrame>,
    },
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct SceneFrame {
    color: String,
    seconds: f64,
    fade: bool,
}

/// JSON Schema for Ollama's constrained decoding; mirrors `Action`.
pub(crate) fn schema() -> Value {
    let color = json!({"type": "string", "pattern": "^#[0-9a-fA-F]{6}$"});
    let brightness = json!({"type": "integer", "minimum": 1, "maximum": 100});
    let tool = |name: &str, props: Value, required: &[&str]| {
        // llama.cpp emits keys in schema order, so let Gemma choose the tool first.
        let mut properties = serde_json::Map::new();
        properties.insert("tool".into(), json!({"const": name}));
        if let Value::Object(fields) = props {
            properties.extend(fields);
        }
        let mut all = vec!["tool"];
        all.extend_from_slice(required);
        json!({"type": "object", "properties": properties, "required": all, "additionalProperties": false})
    };
    json!({"anyOf": [
        tool("set_power", json!({"on": {"type": "boolean"}}), &["on"]),
        tool("set_color", json!({"color": color, "brightness": brightness}), &["color", "brightness"]),
        tool("stop", json!({}), &[]),
        tool("music_sync", json!({"start": {"type": "boolean"}, "palette": {"enum": PALETTES}}), &["start", "palette"]),
        tool("generate_editor_scene", json!({
            "name": {"type": "string", "minLength": 1, "maxLength": 40},
            "looping": {"type": "boolean"},
            "brightness": brightness,
            "frames": {"type": "array", "minItems": 2, "maxItems": 24, "items": {
                "type": "object", "additionalProperties": false,
                "required": ["color", "seconds", "fade"],
                "properties": {"color": color, "seconds": {"type": "number", "minimum": 0.2, "maximum": 60}, "fade": {"type": "boolean"}}
            }}
        }), &["name", "looping", "brightness", "frames"])
    ]})
}

fn hex(value: &str) -> Result<Color, String> {
    let digits = value
        .strip_prefix('#')
        .filter(|s| s.len() == 6 && s.bytes().all(|b| b.is_ascii_hexdigit()));
    let rgb = digits
        .and_then(|s| u32::from_str_radix(s, 16).ok())
        .ok_or("Use a #rrggbb color")?;
    let [_, r, g, b] = rgb.to_be_bytes();
    Ok(Color { r, g, b })
}

fn brightness(value: u8) -> Result<u8, String> {
    (1..=100)
        .contains(&value)
        .then_some(value)
        .ok_or_else(|| "Brightness must be 1-100".into())
}

/// Turn the model's reply into the action the UI runs, or explain what was wrong.
pub(crate) fn parse(content: &str) -> Result<Value, String> {
    let action: Action =
        serde_json::from_str(content).map_err(|e| format!("Not a valid tool call: {e}"))?;
    Ok(match action {
        Action::SetPower { on } => json!({"tool": "set_power", "on": on}),
        Action::SetColor {
            color,
            brightness: b,
        } => {
            json!({"tool": "set_color", "color": hex(&color)?, "brightness": brightness(b)?})
        }
        Action::Stop {} => json!({"tool": "stop"}),
        Action::MusicSync { start, palette } => {
            if !PALETTES.contains(&palette.as_str()) {
                return Err(format!("Unknown palette {palette}"));
            }
            json!({"tool": "music_sync", "start": start, "palette": palette})
        }
        Action::GenerateEditorScene {
            name,
            looping,
            brightness: b,
            frames,
        } => {
            let name = name.trim();
            if name.is_empty() || name.chars().count() > 40 || !(2..=24).contains(&frames.len()) {
                return Err("A scene needs a 1-40 character name and 2-24 frames".into());
            }
            let frames = frames
                .iter()
                .map(|f| {
                    if !(0.2..=60.0).contains(&f.seconds) {
                        return Err("Each frame must last 0.2-60 seconds".to_string());
                    }
                    Ok(Keyframe {
                        color: hex(&f.color)?,
                        duration_ms: (f.seconds * 1000.0).round() as u32,
                        fade: f.fade,
                    })
                })
                .collect::<Result<Vec<_>, String>>()?;
            let effect = Effect {
                frames,
                looping,
                brightness: brightness(b)?,
            };
            effect.validate()?;
            json!({"tool": "scene", "name": name, "effect": effect})
        }
    })
}

/// The Ollama computer must be on the local network; this keeps prompts off the internet.
fn base_url(server: &str) -> Result<String, String> {
    let (host, port) = match server.trim().split_once(':') {
        Some((host, port)) => (host, port.parse::<u16>().map_err(|_| "Invalid port")?),
        None => (server.trim(), 11434),
    };
    let ip: Ipv4Addr = host
        .parse()
        .map_err(|_| "Enter the AI computer's IPv4 address, like 192.168.1.30")?;
    if port == 0 {
        return Err("Invalid port".into());
    }
    if !(ip.is_private() || ip.is_loopback() || ip.is_link_local()) || ip.octets()[3] == 255 {
        return Err("The AI computer must be on your local network".into());
    }
    Ok(format!("http://{ip}:{port}"))
}

fn valid_model(model: &str) -> Result<&str, String> {
    let ok = !model.is_empty()
        && model.len() <= 80
        && model
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || "._:-".contains(c));
    ok.then_some(model)
        .ok_or_else(|| "Model names use letters, digits and . _ : -".into())
}

fn local_client(timeout: u64) -> Result<reqwest::Client, String> {
    reqwest::Client::builder()
        .timeout(Duration::from_secs(timeout))
        .redirect(reqwest::redirect::Policy::none())
        .no_proxy()
        .build()
        .map_err(|e| e.to_string())
}

fn unreachable(base: &str) -> String {
    format!(
        "Can't reach Ollama at {base}. Check the server address, its LAN connection, and whether Ollama is running."
    )
}

async fn read_reply(mut response: reqwest::Response) -> Result<Value, String> {
    // shortcut: cap one reply at 1 MiB, revisit if larger model lists are needed.
    const LIMIT: usize = 1024 * 1024;
    let mut body = Vec::new();
    while let Some(chunk) = response
        .chunk()
        .await
        .map_err(|_| "Couldn't read the Ollama reply")?
    {
        if chunk.len() > LIMIT - body.len() {
            return Err("The Ollama reply is too large".into());
        }
        body.extend_from_slice(&chunk);
    }
    serde_json::from_slice(&body).map_err(|_| "Ollama sent an unreadable reply".into())
}

async fn chat(
    client: &reqwest::Client,
    base: &str,
    model: &str,
    messages: &[Value],
) -> Result<String, String> {
    let response = client
        .post(format!("{base}/api/chat"))
        .json(
            &json!({"model": model, "stream": false, "think": false, "format": schema(),
            "options": {"temperature": 0.4}, "messages": messages}),
        )
        .send()
        .await
        .map_err(|_| unreachable(base))?;
    let status = response.status();
    if status.as_u16() == 404 {
        return Err(format!(
            "Ollama doesn't have {model}. On the AI computer run: ollama pull {model}"
        ));
    }
    let body = read_reply(response).await?;
    if !status.is_success() {
        let detail = body["error"].as_str().unwrap_or("unknown error");
        return Err(format!("Ollama error: {detail}"));
    }
    body["message"]["content"]
        .as_str()
        .map(str::to_owned)
        .ok_or_else(|| "Ollama sent an empty reply".into())
}

#[tauri::command]
pub async fn ai_ask(server: String, model: String, prompt: String) -> Result<Value, String> {
    let (base, model) = (base_url(&server)?, valid_model(model.trim())?);
    let prompt = validate_prompt(&prompt)?;
    let client = local_client(90)?;
    let mut messages = vec![
        json!({"role": "system", "content": SYSTEM}),
        json!({"role": "user", "content": prompt}),
    ];
    let content = chat(&client, &base, model, &messages).await?;
    match parse(&content) {
        Ok(action) => Ok(action),
        Err(problem) => {
            // One retry: tell the model exactly what failed.
            messages.push(json!({"role": "assistant", "content": content}));
            messages.push(json!({"role": "user", "content": format!("{problem}. Reply again with one valid tool call.")}));
            parse(&chat(&client, &base, model, &messages).await?)
                .map_err(|e| format!("HuzeAI’s answer didn’t fit HueHaze ({e}). Try rephrasing."))
        }
    }
}

pub(crate) fn validate_prompt(prompt: &str) -> Result<&str, String> {
    let prompt = prompt.trim();
    if prompt.is_empty() || prompt.chars().count() > 500 || prompt.contains('\0') {
        return Err("Describe what you want in up to 500 characters".into());
    }
    Ok(prompt)
}

#[tauri::command]
pub async fn ai_ping(server: String, model: String) -> Result<String, String> {
    let (base, model) = (base_url(&server)?, valid_model(model.trim())?);
    let client = local_client(5)?;
    let not_ollama = "That address answered, but not like Ollama";
    let response = client
        .get(format!("{base}/api/tags"))
        .send()
        .await
        .map_err(|_| unreachable(&base))?;
    if !response.status().is_success() {
        return Err(format!(
            "Ollama connection check received HTTP {}",
            response.status()
        ));
    }
    let body = read_reply(response).await?;
    let installed = body["models"]
        .as_array()
        .ok_or(not_ollama)?
        .iter()
        .any(|m| m["name"].as_str() == Some(model));
    Ok(if installed {
        format!("Connected. {model} is ready.")
    } else {
        format!(
            "Connected, but {model} isn't installed. On the AI computer run: ollama pull {model}"
        )
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use tokio::{
        io::{AsyncReadExt, AsyncWriteExt},
        net::TcpListener,
    };

    #[test]
    fn every_tool_parses_and_scenes_become_valid_effects() {
        assert_eq!(
            parse(r#"{"tool":"set_power","on":false}"#).unwrap()["on"],
            false
        );
        assert_eq!(
            parse(r##"{"tool":"set_color","color":"#FF8A3D","brightness":60}"##).unwrap()["color"]
                ["r"],
            255
        );
        assert_eq!(parse(r#"{"tool":"stop"}"#).unwrap()["tool"], "stop");
        assert_eq!(
            parse(r#"{"tool":"music_sync","start":true,"palette":"party"}"#).unwrap()["palette"],
            "party"
        );
        let scene = parse(r##"{"tool":"generate_editor_scene","name":" Aurora ","looping":true,"brightness":70,
            "frames":[{"color":"#2fbf5b","seconds":5,"fade":true},{"color":"#7d4dff","seconds":0.2,"fade":false}]}"##).unwrap();
        assert_eq!(scene["name"], "Aurora");
        assert_eq!(scene["effect"]["frames"][0]["duration_ms"], 5000);
        assert_eq!(scene["effect"]["frames"][1]["duration_ms"], 200);
    }

    #[test]
    fn replies_outside_the_schema_are_rejected() {
        for bad in [
            r#"{"tool":"set_power","on":true,"extra":1}"#,
            r#"{"tool":"stop","extra":1}"#,
            r#"{"tool":"explode"}"#,
            r##"{"tool":"set_color","color":"red","brightness":60}"##,
            r##"{"tool":"set_color","color":"#ff0000","brightness":0}"##,
            r#"{"tool":"music_sync","start":true,"palette":"lava"}"#,
            r##"{"tool":"generate_editor_scene","name":"x","looping":true,"brightness":50,"frames":[{"color":"#ffffff","seconds":1,"fade":true}]}"##,
            r##"{"tool":"generate_editor_scene","name":"x","looping":true,"brightness":50,"frames":[{"color":"#ffffff","seconds":0.1,"fade":true},{"color":"#000000","seconds":1,"fade":true}]}"##,
            "not json",
        ] {
            assert!(parse(bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn only_local_network_servers_are_allowed() {
        assert_eq!(
            base_url("192.168.1.30").unwrap(),
            "http://192.168.1.30:11434"
        );
        assert_eq!(base_url("10.0.0.5:8080").unwrap(), "http://10.0.0.5:8080");
        assert!(base_url("8.8.8.8").is_err());
        assert!(base_url("example.com").is_err());
        assert!(base_url("192.168.1.255").is_err());
        assert!(base_url("192.168.1.30:0").is_err());
        assert!(valid_model("gemma4:e4b").is_ok());
        assert!(valid_model("other/model").is_err());
        assert!(valid_model("bad model;rm").is_err());
    }

    #[tokio::test]
    async fn asks_a_fake_ollama_and_retries_once_on_a_bad_reply() {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let port = listener.local_addr().unwrap().port();
        tokio::spawn(async move {
            for content in [
                r#"{\"tool\":\"set_power\"}"#,
                r#"{\"tool\":\"set_power\",\"on\":true}"#,
            ] {
                let (mut socket, _) = listener.accept().await.unwrap();
                let mut request = Vec::new();
                while request.last() != Some(&b'}') {
                    let mut buf = [0; 4096];
                    let n = socket.read(&mut buf).await.unwrap();
                    request.extend_from_slice(&buf[..n]);
                }
                assert!(
                    String::from_utf8_lossy(&request).contains("\"format\""),
                    "constrained decoding requested"
                );
                let body = format!(r#"{{"message":{{"content":"{content}"}}}}"#);
                let reply = format!(
                    "HTTP/1.1 200 OK\r\ncontent-type: application/json\r\ncontent-length: {}\r\nconnection: close\r\n\r\n{body}",
                    body.len()
                );
                socket.write_all(reply.as_bytes()).await.unwrap();
            }
        });
        let action = ai_ask(
            format!("127.0.0.1:{port}"),
            "gemma4:e4b".into(),
            "lights on".into(),
        )
        .await
        .unwrap();
        assert_eq!(action, json!({"tool": "set_power", "on": true}));
    }

    #[tokio::test]
    async fn connection_check_requires_ollama_and_does_not_follow_redirects() {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let host = listener.local_addr().unwrap().to_string();
        let fixtures = [
            ("200 OK", r#"{"models":[{"name":"gemma4:e4b"}]}"#),
            ("200 OK", r#"{"models":[]}"#),
            ("200 OK", "{}"),
            (
                "307 Temporary Redirect",
                r#"{"models":[{"name":"gemma4:e4b"}]}"#,
            ),
        ];
        let fake = tokio::spawn(async move {
            for (status, body) in fixtures {
                let (mut socket, _) = listener.accept().await.unwrap();
                let mut line = Vec::new();
                while !line.ends_with(b"\r\n\r\n") {
                    line.push(socket.read_u8().await.unwrap());
                }
                assert!(line.starts_with(b"GET /api/tags HTTP/1.1"));
                let reply = format!(
                    "HTTP/1.1 {status}\r\ncontent-type: application/json\r\ncontent-length: {}\r\nlocation: /should-not-follow\r\nconnection: close\r\n\r\n{body}",
                    body.len()
                );
                socket.write_all(reply.as_bytes()).await.unwrap();
            }
        });
        for (ok, expected) in [
            (true, "is ready"),
            (true, "isn't installed"),
            (false, "not like Ollama"),
            (false, "HTTP 307"),
        ] {
            let reply = ai_ping(host.clone(), "gemma4:e4b".into()).await;
            assert_eq!(reply.is_ok(), ok);
            assert!(reply.unwrap_or_else(|error| error).contains(expected));
        }
        fake.await.unwrap();
    }

    #[tokio::test]
    async fn rejects_an_oversize_reply_before_parsing() {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let host = listener.local_addr().unwrap().to_string();
        let fake = tokio::spawn(async move {
            let (mut socket, _) = listener.accept().await.unwrap();
            let mut request = Vec::new();
            while !request.ends_with(b"\r\n\r\n") {
                request.push(socket.read_u8().await.unwrap());
            }
            socket
                .write_all(b"HTTP/1.1 200 OK\r\nContent-Length: 1048577\r\n\r\n")
                .await
                .unwrap();
            socket.write_all(&vec![b' '; 1048577]).await.unwrap();
        });
        assert_eq!(
            ai_ping(host, "gemma4:e4b".into()).await.unwrap_err(),
            "The Ollama reply is too large"
        );
        fake.await.unwrap();
    }

    #[tokio::test]
    #[ignore = "requires a running Ollama server with Gemma 4 E4B"]
    async fn gemma_server_returns_a_valid_action() {
        let server = std::env::var("HUEHAZE_OLLAMA_TEST_HOST").unwrap();
        let model = "gemma4:e4b".to_owned();
        assert!(
            ai_ping(server.clone(), model.clone())
                .await
                .unwrap()
                .contains("is ready")
        );
        let result = ai_ask(server, model, "Turn the shop lights off".into())
            .await
            .unwrap();
        assert_eq!(result, json!({"tool": "set_power", "on": false}));
    }
}
