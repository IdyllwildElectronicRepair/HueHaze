//! Shared control: one "hub" phone keeps the lights; paired phones send it commands over the shop Wi-Fi.
//! Protocol: one JSON line per TCP connection, answered by one JSON line.
// shortcut: the pairing code travels unencrypted on the LAN (the Govee LAN API is unauthenticated anyway); add TLS or an HMAC challenge if the hub ever leaves a trusted shop network.

use crate::{AppState, err, off_on, play_on};
use futures::future::BoxFuture;
use rustysync_core::{Device, Effect};
use serde::{Deserialize, Serialize};
use std::{
    net::{IpAddr, Ipv4Addr, SocketAddr},
    sync::{Arc, Mutex},
    time::{Duration, Instant},
};
use tauri::{AppHandle, Emitter, Manager, State};
use tokio::{
    io::{AsyncBufReadExt, AsyncReadExt, AsyncWriteExt, BufReader},
    net::{TcpListener, TcpStream, UdpSocket},
    task::JoinHandle,
    time::timeout,
};

pub const HUB_PORT: u16 = 47_710;
const MAX_LINE: u64 = 64 * 1024;
const ALPHABET: &[u8] = b"ABCDEFGHJKLMNPQRSTUVWXYZ23456789";
const MAX_FAILURES: u32 = 5;
const LOCKOUT: Duration = Duration::from_secs(30);
/// How long a paired phone waits for a result before the hub answers "still playing".
const RESULT_WAIT: Duration = Duration::from_secs(8);

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(tag = "cmd", rename_all = "snake_case")]
pub enum Command {
    Status,
    Play { effect: Effect },
    Off,
    Stop,
}

#[derive(Serialize, Deserialize)]
struct Request {
    code: String,
    command: Command,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct Reply {
    pub ok: bool,
    pub message: String,
    pub lights: Vec<String>,
}
impl Reply {
    fn error(message: impl Into<String>) -> Self {
        Self {
            ok: false,
            message: message.into(),
            lights: Vec::new(),
        }
    }
}

/// Runs a light command on the hub and returns the message for the paired phone.
type Exec =
    Arc<dyn Fn(Command, Vec<Device>) -> BoxFuture<'static, Result<String, String>> + Send + Sync>;

struct Shared {
    code: String,
    devices: Mutex<Vec<Device>>,
    failures: Mutex<(u32, Option<Instant>)>,
}

impl Shared {
    fn new(code: String, devices: Vec<Device>) -> Self {
        Self {
            code,
            devices: Mutex::new(devices),
            failures: Mutex::new((0, None)),
        }
    }

    fn check_code(&self, given: &str) -> Result<(), &'static str> {
        let mut failures = self.failures.lock().map_err(|_| "Hub error")?;
        let (count, until) = &mut *failures;
        if until.is_some_and(|t| Instant::now() < t) {
            return Err("Too many wrong codes. Try again in 30 seconds.");
        }
        let matches = normalize_code(given).is_some_and(|given| {
            given
                .bytes()
                .zip(self.code.bytes())
                .fold(0, |acc, (a, b)| acc | (a ^ b))
                == 0
        });
        if matches {
            *failures = (0, None);
            return Ok(());
        }
        *count += 1;
        if *count >= MAX_FAILURES {
            *failures = (0, Some(Instant::now() + LOCKOUT));
        }
        Err("Wrong pairing code. Check the code on the hub phone.")
    }
}

/// Uppercase 8 characters from the unambiguous alphabet; spaces and dashes are ignored.
pub fn normalize_code(code: &str) -> Option<String> {
    let code: String = code
        .chars()
        .filter(|c| !matches!(c, ' ' | '-'))
        .map(|c| c.to_ascii_uppercase())
        .collect();
    (code.len() == 8 && code.bytes().all(|b| ALPHABET.contains(&b))).then_some(code)
}

fn lan(ip: IpAddr) -> bool {
    matches!(ip, IpAddr::V4(ip) if ip.is_private() || ip.is_link_local() || ip.is_loopback())
}

fn names(devices: &[Device]) -> Vec<String> {
    devices
        .iter()
        .map(|d| match d {
            Device::Govee { name, .. }
            | Device::Wled { name, .. }
            | Device::Banlanx { name, .. }
            | Device::Sp668e { name, .. } => name.clone(),
        })
        .collect()
}

async fn serve(listener: TcpListener, shared: Arc<Shared>, exec: Exec) {
    loop {
        let (stream, peer) = match listener.accept().await {
            Ok(accepted) => accepted,
            Err(_) => {
                tokio::time::sleep(Duration::from_millis(200)).await;
                continue;
            }
        };
        if !lan(peer.ip()) {
            continue;
        }
        let (shared, exec) = (shared.clone(), exec.clone());
        tokio::spawn(async move {
            let _ = handle(stream, &shared, &exec).await;
        });
    }
}

async fn handle(stream: TcpStream, shared: &Shared, exec: &Exec) -> std::io::Result<()> {
    let (read, mut write) = stream.into_split();
    let mut reader = BufReader::new(read.take(MAX_LINE));
    let mut line = String::new();
    let reply = match timeout(Duration::from_secs(5), reader.read_line(&mut line)).await {
        Ok(Ok(n)) if n > 0 && line.ends_with('\n') => respond(&line, shared, exec).await,
        _ => Reply::error("Request timed out or was too large"),
    };
    let mut out = serde_json::to_vec(&reply)?;
    out.push(b'\n');
    write.write_all(&out).await?;
    write.shutdown().await
}

async fn respond(line: &str, shared: &Shared, exec: &Exec) -> Reply {
    let Ok(request) = serde_json::from_str::<Request>(line) else {
        return Reply::error("Unreadable request. Update HueHaze on both phones.");
    };
    if let Err(e) = shared.check_code(&request.code) {
        return Reply::error(e);
    }
    let devices = shared.devices.lock().map(|d| d.clone()).unwrap_or_default();
    let lights = names(&devices);
    let result = match request.command {
        Command::Status => Ok("Connected to the hub phone.".into()),
        Command::Play { .. } | Command::Off if devices.is_empty() => {
            Err("No lights are selected on the hub phone.".into())
        }
        command => exec(command, devices).await,
    };
    match result {
        Ok(message) => Reply {
            ok: true,
            message,
            lights,
        },
        Err(message) => Reply {
            ok: false,
            message,
            lights,
        },
    }
}

#[derive(Clone, Serialize)]
struct Activity {
    message: String,
    playing: bool,
}

/// The real executor: runs the command like a local tap, tells the hub's screen, and waits briefly for the result.
fn app_exec(app: AppHandle) -> Exec {
    Arc::new(move |command, devices| {
        let app = app.clone();
        Box::pin(async move {
            if let Command::Stop = command {
                let running = app.state::<AppState>().0.lock().map_err(err)?.clone();
                if let Some(flag) = &running {
                    flag.store(true, std::sync::atomic::Ordering::Release);
                }
                let _ = app.emit(
                    "hub-activity",
                    Activity {
                        message: "A paired phone stopped playback.".into(),
                        playing: false,
                    },
                );
                return Ok(if running.is_some() {
                    "Stopping on the hub phone."
                } else {
                    "Nothing was playing."
                }
                .into());
            }
            let label = match &command {
                Command::Play { effect } if effect.frames.len() == 1 => "color",
                Command::Play { .. } => "effect",
                _ => "power off",
            };
            let _ = app.emit(
                "hub-activity",
                Activity {
                    message: format!("A paired phone sent {label}…"),
                    playing: true,
                },
            );
            let task_app = app.clone();
            let mut task: JoinHandle<Result<(), String>> = tokio::spawn(async move {
                let state = task_app.state::<AppState>();
                let result = match command {
                    Command::Play { effect } => play_on(&task_app, &state, &devices, &effect).await,
                    _ => off_on(&state, &devices).await,
                };
                let message = match &result {
                    Ok(()) => format!("A paired phone's {label} finished."),
                    Err(e) => format!("A paired phone's {label} failed: {e}"),
                };
                let _ = task_app.emit(
                    "hub-activity",
                    Activity {
                        message,
                        playing: false,
                    },
                );
                result
            });
            match timeout(RESULT_WAIT, &mut task).await {
                Ok(Ok(Ok(()))) => Ok("Done on the hub phone.".into()),
                Ok(Ok(Err(e))) => Err(e),
                Ok(Err(_)) => Err("The hub phone stopped the command.".into()),
                Err(_) => Ok("Playing on the hub phone.".into()),
            }
        })
    })
}

/// Best guess at this phone's Wi-Fi address; connecting a UDP socket sends nothing.
async fn local_ip() -> Option<Ipv4Addr> {
    let socket = UdpSocket::bind((Ipv4Addr::UNSPECIFIED, 0)).await.ok()?;
    socket
        .connect((Ipv4Addr::new(192, 0, 2, 1), 9))
        .await
        .ok()?;
    match socket.local_addr().ok()?.ip() {
        IpAddr::V4(ip) if !ip.is_unspecified() => Some(ip),
        _ => None,
    }
}

struct Hub {
    shared: Arc<Shared>,
    task: JoinHandle<()>,
}

#[derive(Default)]
pub struct HubState(Mutex<Option<Hub>>);

impl HubState {
    async fn stop(&self) -> Result<(), String> {
        let old = self.0.lock().map_err(err)?.take();
        if let Some(old) = old {
            old.task.abort();
            let _ = old.task.await;
        }
        Ok(())
    }
}

#[tauri::command]
pub async fn hub_start(
    app: AppHandle,
    hub: State<'_, HubState>,
    code: String,
    devices: Vec<Device>,
) -> Result<Option<String>, String> {
    let code = normalize_code(&code).ok_or("The pairing code must be 8 letters or digits")?;
    for device in &devices {
        device.validate()?;
    }
    hub.stop().await?;
    let listener = TcpListener::bind((Ipv4Addr::UNSPECIFIED, HUB_PORT))
        .await
        .map_err(|e| {
            if e.kind() == std::io::ErrorKind::AddrInUse {
                format!("Port {HUB_PORT} is in use. Close other copies of HueHaze and try again.")
            } else {
                format!("Couldn't start sharing: {e}")
            }
        })?;
    let shared = Arc::new(Shared::new(code, devices));
    let task = tokio::spawn(serve(listener, shared.clone(), app_exec(app)));
    *hub.0.lock().map_err(err)? = Some(Hub { shared, task });
    Ok(local_ip().await.map(|ip| ip.to_string()))
}

#[tauri::command]
pub fn hub_set_devices(hub: State<'_, HubState>, devices: Vec<Device>) -> Result<(), String> {
    if let Some(running) = hub.0.lock().map_err(err)?.as_ref() {
        *running.shared.devices.lock().map_err(err)? = devices;
    }
    Ok(())
}

#[tauri::command]
pub async fn hub_stop(hub: State<'_, HubState>) -> Result<(), String> {
    hub.stop().await
}

async fn send(addr: SocketAddr, code: &str, command: Command) -> Result<Reply, String> {
    let unreachable = "Can't reach the hub phone. Check that both phones are on the shop Wi-Fi and the hub has HueHaze open.";
    let mut stream = timeout(Duration::from_secs(4), TcpStream::connect(addr))
        .await
        .map_err(|_| unreachable)?
        .map_err(|_| unreachable)?;
    let mut line = serde_json::to_vec(&Request {
        code: code.into(),
        command,
    })
    .map_err(err)?;
    line.push(b'\n');
    stream.write_all(&line).await.map_err(err)?;
    let mut reader = BufReader::new(stream.take(MAX_LINE));
    let mut reply = String::new();
    timeout(
        RESULT_WAIT + Duration::from_secs(5),
        reader.read_line(&mut reply),
    )
    .await
    .map_err(|_| "The hub phone didn't answer in time.")?
    .map_err(err)?;
    serde_json::from_str(&reply).map_err(|_| "The hub phone sent an unreadable reply.".into())
}

#[tauri::command]
pub async fn remote_send(host: String, code: String, command: Command) -> Result<Reply, String> {
    let ip: Ipv4Addr = host
        .trim()
        .parse()
        .map_err(|_| "Enter the hub phone's IPv4 address")?;
    if !lan(IpAddr::V4(ip)) || ip.is_loopback() {
        return Err("Use the hub phone's private Wi-Fi address".into());
    }
    let code = normalize_code(&code).ok_or("The pairing code must be 8 letters or digits")?;
    let reply = send(SocketAddr::from((ip, HUB_PORT)), &code, command).await?;
    if reply.ok {
        Ok(reply)
    } else {
        Err(reply.message)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rustysync_core::{Color, Keyframe};

    fn lamp() -> Device {
        Device::Govee {
            ip: Ipv4Addr::new(192, 168, 1, 9),
            name: "Strip".into(),
        }
    }

    async fn hub(devices: Vec<Device>) -> (SocketAddr, Arc<Mutex<Vec<String>>>) {
        let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).await.unwrap();
        let addr = listener.local_addr().unwrap();
        let ran = Arc::new(Mutex::new(Vec::new()));
        let log = ran.clone();
        let exec: Exec = Arc::new(move |command, devices| {
            log.lock()
                .unwrap()
                .push(format!("{command:?} on {}", devices.len()));
            Box::pin(async { Ok("ran".into()) })
        });
        tokio::spawn(serve(
            listener,
            Arc::new(Shared::new("K7QM4XPA".into(), devices)),
            exec,
        ));
        (addr, ran)
    }

    #[test]
    fn codes_are_normalized_and_restricted() {
        assert_eq!(normalize_code("k7qm-4xpa").as_deref(), Some("K7QM4XPA"));
        assert_eq!(normalize_code(" K7QM 4XPA ").as_deref(), Some("K7QM4XPA"));
        assert!(normalize_code("K7QM4XP").is_none());
        assert!(
            normalize_code("K7QM4XP0").is_none(),
            "0 is excluded as ambiguous"
        );
        assert!(normalize_code("K7QM4XPAB").is_none());
    }

    #[tokio::test]
    async fn paired_phone_status_play_and_stop_reach_the_hub() {
        let (addr, ran) = hub(vec![lamp()]).await;
        let status = send(addr, "K7QM4XPA", Command::Status).await.unwrap();
        assert!(status.ok);
        assert_eq!(status.lights, ["Strip"]);
        let effect = Effect {
            frames: vec![Keyframe {
                color: Color { r: 1, g: 2, b: 3 },
                duration_ms: 200,
                fade: false,
            }],
            looping: false,
            brightness: 50,
        };
        assert!(
            send(addr, "k7qm-4xpa", Command::Play { effect })
                .await
                .unwrap()
                .ok
        );
        assert!(send(addr, "K7QM4XPA", Command::Stop).await.unwrap().ok);
        assert!(send(addr, "K7QM4XPA", Command::Off).await.unwrap().ok);
        let ran = ran.lock().unwrap();
        assert_eq!(ran.len(), 3);
        assert!(ran[0].starts_with("Play") && ran[0].ends_with("on 1"));
    }

    #[tokio::test]
    async fn wrong_codes_are_refused_and_locked_out() {
        let (addr, ran) = hub(vec![lamp()]).await;
        for _ in 0..MAX_FAILURES {
            let reply = send(addr, "AAAAAAAA", Command::Off).await.unwrap();
            assert!(!reply.ok && reply.message.contains("Wrong pairing code"));
            assert!(reply.lights.is_empty(), "no light names before pairing");
        }
        let locked = send(addr, "K7QM4XPA", Command::Status).await.unwrap();
        assert!(locked.message.contains("Too many wrong codes"));
        assert!(ran.lock().unwrap().is_empty());
    }

    #[tokio::test]
    async fn hub_without_lights_refuses_commands_and_bad_requests() {
        let (addr, ran) = hub(Vec::new()).await;
        let reply = send(addr, "K7QM4XPA", Command::Off).await.unwrap();
        assert!(!reply.ok && reply.message.contains("No lights"));
        assert!(send(addr, "K7QM4XPA", Command::Status).await.unwrap().ok);

        let mut raw = TcpStream::connect(addr).await.unwrap();
        raw.write_all(b"not json\n").await.unwrap();
        let mut reply = String::new();
        BufReader::new(raw).read_line(&mut reply).await.unwrap();
        assert!(reply.contains("Unreadable request"));

        let mut raw = TcpStream::connect(addr).await.unwrap();
        let _ = raw.write_all(&vec![b'x'; MAX_LINE as usize + 10]).await;
        let mut reply = String::new();
        BufReader::new(raw).read_line(&mut reply).await.unwrap();
        assert!(reply.contains("too large"));
        assert!(ran.lock().unwrap().is_empty());
    }
}
