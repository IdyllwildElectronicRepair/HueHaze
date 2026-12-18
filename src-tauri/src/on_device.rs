use crate::{ai, err};
use llama_cpp_2::{
    context::params::LlamaContextParams,
    json_schema_to_grammar,
    llama_backend::LlamaBackend,
    llama_batch::LlamaBatch,
    model::{LlamaModel, params::LlamaModelParams},
    sampling::LlamaSampler,
};
use serde_json::Value;
use sha2::{Digest, Sha256};
use std::{
    num::NonZeroU32,
    path::{Path, PathBuf},
    sync::Arc,
    time::Duration,
};
use tauri::{AppHandle, Emitter, Manager, State};
use tokio::{
    fs,
    io::AsyncWriteExt,
    sync::{Mutex, OwnedMutexGuard},
};

const WEIGHTS: &str = "gemma-4-E4B-it-Q4_0.gguf";
const MODEL_URL: &str = "https://huggingface.co/ggml-org/gemma-4-E4B-it-GGUF/resolve/8903cb408c7df39cde2ed15fac397e6d7be92951/gemma-4-E4B-it-Q4_0.gguf";
const MODEL_SIZE: u64 = 4_590_807_392;
const MODEL_SHA256: [u8; 32] = [
    0xa5, 0x55, 0xb9, 0x00, 0x21, 0x4b, 0x47, 0x7d, 0x88, 0x80, 0xe7, 0x83, 0x2e, 0x0b, 0x89, 0x25,
    0xe1, 0x39, 0xb0, 0x15, 0x96, 0x40, 0x03, 0x6b, 0x09, 0xfe, 0x47, 0x2b, 0x6f, 0x20, 0x97, 0xf2,
];
const CONTEXT: u32 = 2048;
const OUTPUT_TOKENS: i32 = 768;
const TOOL_EXAMPLES: &str = r##"Examples:
Turn off all lights: {"tool":"set_power","on":false}
Stop playback: {"tool":"stop"}
Set red to 35%: {"tool":"set_color","color":"#ff0000","brightness":35}
Dance to the music: {"tool":"music_sync","start":true,"palette":"party"}
Make a slow aurora: {"tool":"generate_editor_scene","name":"Aurora","looping":true,"brightness":60,"frames":[{"color":"#197365","seconds":5,"fade":true},{"color":"#8054ce","seconds":6,"fade":true}]}"##;

#[derive(Default)]
pub struct ModelAccess(Arc<Mutex<()>>);

impl ModelAccess {
    fn acquire(&self) -> Result<OwnedMutexGuard<()>, String> {
        self.0
            .clone()
            .try_lock_owned()
            .map_err(|_| "Gemma is busy. Try again when it finishes.".into())
    }
}

fn model_path(app: &AppHandle) -> Result<PathBuf, String> {
    Ok(app.path().app_local_data_dir().map_err(err)?.join(WEIGHTS))
}

async fn has_model(path: &Path) -> bool {
    fs::metadata(path)
        .await
        .is_ok_and(|meta| meta.is_file() && meta.len() == MODEL_SIZE)
}

#[tauri::command]
pub async fn ai_local_ready(app: AppHandle) -> Result<bool, String> {
    Ok(has_model(&model_path(&app)?).await)
}

#[tauri::command]
pub async fn ai_download_model(
    app: AppHandle,
    access: State<'_, ModelAccess>,
) -> Result<(), String> {
    let _guard = access.acquire()?;
    let path = model_path(&app)?;
    if has_model(&path).await {
        return Ok(());
    }
    let partial = path.with_extension("part");
    let result = download_model(&app, &path, &partial).await;
    if result.is_err() {
        let _ = fs::remove_file(&partial).await;
    }
    result
}

async fn download_model(app: &AppHandle, path: &Path, partial: &Path) -> Result<(), String> {
    let client = reqwest::Client::builder()
        .https_only(true)
        .no_proxy()
        .connect_timeout(Duration::from_secs(20))
        .read_timeout(Duration::from_secs(45))
        .build()
        .map_err(err)?;
    let mut response = client
        .get(MODEL_URL)
        .send()
        .await
        .and_then(reqwest::Response::error_for_status)
        .map_err(|e| format!("Couldn't download Gemma: {e}"))?;
    fs::create_dir_all(path.parent().ok_or("No model folder")?)
        .await
        .map_err(err)?;
    let mut file = fs::File::create(partial).await.map_err(err)?;
    let mut hash = Sha256::new();
    let mut bytes = 0;
    let mut progress = 0;
    while let Some(chunk) = response
        .chunk()
        .await
        .map_err(|e| format!("Gemma download stopped: {e}"))?
    {
        bytes += chunk.len() as u64;
        if bytes > MODEL_SIZE {
            return Err("Gemma download exceeded the expected file size.".into());
        }
        file.write_all(&chunk)
            .await
            .map_err(|e| format!("Couldn't save Gemma: {e}"))?;
        hash.update(&chunk);
        let percent = bytes * 99 / MODEL_SIZE;
        if percent != progress {
            progress = percent;
            let _ = app.emit("model-progress", progress);
        }
    }
    if bytes != MODEL_SIZE || hash.finalize().as_slice() != MODEL_SHA256 {
        return Err("The Gemma download did not pass verification. Download it again.".into());
    }
    file.sync_all().await.map_err(err)?;
    drop(file);
    fs::rename(partial, path).await.map_err(err)
}

#[tauri::command]
pub async fn ai_remove_model(app: AppHandle, access: State<'_, ModelAccess>) -> Result<(), String> {
    let _guard = access.acquire()?;
    let path = model_path(&app)?;
    for path in [&path, &path.with_extension("part")] {
        if let Err(e) = fs::remove_file(path).await
            && e.kind() != std::io::ErrorKind::NotFound
        {
            return Err(format!("Couldn't remove Gemma: {e}"));
        }
    }
    Ok(())
}

#[tauri::command]
pub async fn ai_ask_local(
    app: AppHandle,
    access: State<'_, ModelAccess>,
    prompt: String,
) -> Result<Value, String> {
    let guard = access.acquire()?;
    let prompt = ai::validate_prompt(&prompt)?.to_owned();
    let path = model_path(&app)?;
    if !has_model(&path).await {
        return Err("Download Gemma in Settings to ask HuzeAI on this phone.".into());
    }
    tokio::task::spawn_blocking(move || {
        let _guard = guard;
        predict(&path, &prompt)
    })
    .await
    .map_err(err)?
}

fn predict(path: &Path, prompt: &str) -> Result<Value, String> {
    let backend = LlamaBackend::init().map_err(err)?;
    let model = LlamaModel::load_from_file(
        &backend,
        path,
        &LlamaModelParams::default().with_n_gpu_layers(0),
    )
    .map_err(|e| format!("Couldn't load Gemma: {e}"))?;
    let params = LlamaContextParams::default()
        .with_n_ctx(NonZeroU32::new(CONTEXT))
        .with_n_batch(CONTEXT)
        .with_n_ubatch(128)
        .with_op_offload(false)
        .with_offload_kqv(false)
        .with_n_threads(4)
        .with_n_threads_batch(4);
    let mut context = model.new_context(&backend, params).map_err(err)?;
    let grammar = json_schema_to_grammar(&ai::schema().to_string()).map_err(err)?;
    let vocab = model.vocab();
    let instructions = format!(
        "<|turn>system\n{}\n{TOOL_EXAMPLES}\n<turn|>\n<|turn>user\n",
        ai::SYSTEM,
    );
    let mut tokens = vocab.tokenize(instructions.as_bytes(), true, true);
    tokens.extend(vocab.tokenize(prompt.as_bytes(), false, false));
    tokens.extend(vocab.tokenize(b"<turn|>\n<|turn>model\n", false, true));
    let start = tokens.len() as i32;
    if start + OUTPUT_TOKENS >= CONTEXT as i32 {
        return Err("This prompt is too long for Gemma on the phone.".into());
    }
    let mut batch = LlamaBatch::new(CONTEXT as usize, 1);
    batch.add_sequence(&tokens, 0, false).map_err(err)?;
    context.decode(&mut batch).map_err(err)?;
    let constraint = LlamaSampler::grammar(&model, &grammar, "root").map_err(err)?;
    let mut sampler = LlamaSampler::chain_simple([constraint, LlamaSampler::greedy()]);
    let mut reply = Vec::new();
    for position in start..start + OUTPUT_TOKENS {
        let token = sampler.sample(&context, -1);
        if vocab.is_eog(token) {
            break;
        }
        reply.extend(vocab.token_to_piece(token, false, None));
        if reply.last() == Some(&b'}')
            && let Ok(text) = std::str::from_utf8(&reply)
            && let Ok(action) = ai::parse(text)
        {
            return Ok(action);
        }
        batch.clear();
        batch.add(token, position, &[0], true).map_err(err)?;
        context.decode(&mut batch).map_err(err)?;
    }
    let text = std::str::from_utf8(&reply).map_err(err)?;
    ai::parse(text).map_err(|_| {
        "Gemma couldn't turn that prompt into a light command. Try a shorter request.".into()
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lighting_schema_compiles_for_local_inference() {
        let grammar = json_schema_to_grammar(&ai::schema().to_string()).unwrap();
        assert!(grammar.contains("root ::=") && grammar.contains("set_power"));
    }

    #[test]
    #[ignore = "requires the verified Gemma 4 E4B weights"]
    fn gemma_generates_valid_lighting_actions_offline() {
        let path = PathBuf::from(std::env::var_os("HUEHAZE_GEMMA_TEST_MODEL").unwrap());
        let power = predict(&path, "Turn off the shop lights").unwrap();
        assert_eq!(power, serde_json::json!({"tool":"set_power", "on":false}));
        let color = predict(&path, "Set the lights to scarlet red at 35% brightness").unwrap();
        assert_eq!(color["tool"], "set_color", "{color}");
        assert_eq!(color["brightness"], 35, "{color}");
        let scene = predict(&path, "Design slow aurora fades with green and violet").unwrap();
        assert_eq!(scene["tool"], "scene", "{scene}");
    }
}
