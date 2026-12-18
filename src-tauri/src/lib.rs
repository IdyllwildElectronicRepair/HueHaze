use futures::future::join_all;
use rustysync_core::*;
use serde::Serialize;
use std::{
    collections::{BTreeMap, HashSet},
    net::Ipv4Addr,
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, AtomicU8, Ordering},
    },
    time::Duration,
};
use tauri::{AppHandle, Emitter, State};
use tauri_plugin_blec::{
    self as ble, Connection, OnDisconnectHandler,
    models::{CharProps, ScanFilter, Service, WriteType},
};
use tokio::{net::UdpSocket, sync::mpsc};
use uuid::{Uuid, uuid};

mod ai;
mod hub;
mod on_device;

const LEGACY_SERVICE: Uuid = uuid!("0000ffe0-0000-1000-8000-00805f9b34fb");
const HEX_SERVICE: Uuid = uuid!("0000e0ff-0000-1000-8000-00805f9b34fb");
const BLE_WRITE: Uuid = uuid!("0000ffe1-0000-1000-8000-00805f9b34fb");

#[derive(Default)]
struct AppState(Mutex<Option<Arc<AtomicBool>>>);

struct Run<'a> {
    state: &'a AppState,
    stopped: Arc<AtomicBool>,
}
impl AppState {
    fn start(&self) -> Result<Run<'_>, String> {
        let mut active = self.0.lock().map_err(err)?;
        if active.is_some() {
            return Err("Another operation is running".into());
        }
        let stopped = Arc::new(AtomicBool::new(false));
        *active = Some(stopped.clone());
        Ok(Run {
            state: self,
            stopped,
        })
    }

    /// Last command wins: stop whatever is running, then wait up to 5 s for it to end.
    async fn take_over(&self) -> Result<Run<'_>, String> {
        for _ in 0..100 {
            if let Ok(run) = self.start() {
                return Ok(run);
            }
            if let Some(flag) = self.0.lock().map_err(err)?.as_ref() {
                flag.store(true, Ordering::Release);
            }
            tokio::time::sleep(Duration::from_millis(50)).await;
        }
        self.start()
    }
}
impl Drop for Run<'_> {
    fn drop(&mut self) {
        if let Ok(mut active) = self.state.0.lock() {
            *active = None;
        }
    }
}
fn err(e: impl std::fmt::Display) -> String {
    e.to_string()
}

#[tauri::command]
fn stop(state: State<'_, AppState>) -> Result<bool, String> {
    if let Some(flag) = state.0.lock().map_err(err)?.as_ref() {
        flag.store(true, Ordering::Release);
        Ok(true)
    } else {
        Ok(false)
    }
}

#[tauri::command]
async fn scan_wifi(state: State<'_, AppState>) -> Result<Vec<Device>, String> {
    let _run = state.start()?;
    if cfg!(target_os = "ios") {
        return Err("Wi-Fi discovery needs Apple’s multicast entitlement. Enter the light’s IP under Add by IP address.".into());
    }
    discover_govee().await.map_err(err)
}

#[tauri::command]
async fn scan_bluetooth(state: State<'_, AppState>) -> Result<Vec<Device>, String> {
    let run = state.start()?;
    if !ble::check_permissions(true).await.map_err(err)? {
        return Err("Bluetooth permission was denied".into());
    }
    let handler = ble::get_handler().map_err(err)?;
    let (tx, mut rx) = mpsc::channel(8);
    handler
        .discover(Some(tx), 3200, ScanFilter::None, false)
        .await
        .map_err(err)?;
    let deadline = tokio::time::Instant::now() + Duration::from_millis(3500);
    let mut found = BTreeMap::new();
    while let Ok(Some(devices)) = tokio::time::timeout_at(deadline, rx.recv()).await {
        for device in devices {
            let name = device.name.to_ascii_uppercase();
            let legacy = ["SP611E", "SP620E", "SP621E"]
                .iter()
                .any(|model| name.contains(model));
            let hex = name.contains("HEXAGON") || name.contains("SP668E");
            let candidate = if hex {
                Device::Sp668e {
                    address: device.address,
                    name: device.name,
                }
            } else if legacy {
                Device::Banlanx {
                    address: device.address,
                    name: device.name,
                }
            } else {
                continue;
            };
            if candidate.validate().is_ok()
                && (found.len() < 64 || found.contains_key(&candidate.id()))
            {
                found.insert(candidate.id(), candidate);
            }
        }
        if run.stopped.load(Ordering::Acquire) {
            break;
        }
    }
    handler.stop_scan().await.map_err(err)?;
    Ok(found.into_values().collect())
}

fn short_uuid(uuid: Uuid) -> String {
    let full = uuid.to_string();
    match full
        .strip_suffix("-0000-1000-8000-00805f9b34fb")
        .and_then(|head| head.strip_prefix("0000"))
    {
        Some(short) => short.to_uppercase(),
        None => full,
    }
}

fn lighting_write_mode(services: &[Service], hex: bool) -> Result<(Uuid, WriteType), String> {
    let expected: &[Uuid] = if hex {
        &[HEX_SERVICE, LEGACY_SERVICE]
    } else {
        &[LEGACY_SERVICE]
    };
    for &uuid in expected {
        let Some(characteristic) = services
            .iter()
            .filter(|service| service.uuid == uuid)
            .flat_map(|service| &service.characteristics)
            .find(|c| {
                c.uuid == BLE_WRITE
                    && (c.properties.contains(CharProps::WriteWithoutResponse)
                        || c.properties.contains(CharProps::Write))
            })
        else {
            continue;
        };
        if characteristic
            .properties
            .contains(CharProps::WriteWithoutResponse)
        {
            return Ok((uuid, WriteType::WithoutResponse));
        }
        return Ok((uuid, WriteType::WithResponse));
    }

    let observed = services
        .iter()
        .take(8)
        .map(|service| {
            let ids = service
                .characteristics
                .iter()
                .take(8)
                .map(|c| short_uuid(c.uuid))
                .collect::<Vec<_>>()
                .join(", ");
            format!("{} [{}]", short_uuid(service.uuid), ids)
        })
        .collect::<Vec<_>>()
        .join(", ");
    let observed = if observed.is_empty() {
        "none"
    } else {
        &observed
    };
    Err(format!(
        "Expected {} / FFE1 with write support. Found: {observed}. No command sent. Close BanLanX on nearby devices and try Check selected again.",
        if hex { "E0FF or FFE0" } else { "FFE0" },
    ))
}

#[derive(Serialize)]
struct LightCheck {
    name: String,
    ok: bool,
    detail: String,
}

#[tauri::command]
async fn diagnose_lights(
    state: State<'_, AppState>,
    devices: Vec<Device>,
) -> Result<Vec<LightCheck>, String> {
    let _run = state.start()?;
    if !(1..=12).contains(&devices.len()) {
        return Err("Select 1–12 lights to check".into());
    }
    for device in &devices {
        device.validate()?;
    }
    let mut checks = Vec::new();
    for device in &devices {
        let (name, result) = match device {
            Device::Govee { ip, name } => (
                name,
                probe_govee(*ip)
                    .await
                    .map(|()| "Received a Govee LAN status reply.".into())
                    .map_err(err),
            ),
            Device::Wled { name, .. } => {
                checks.push(LightCheck {
                    name: name.clone(),
                    ok: true,
                    detail: "WLED is skipped by this check.".into(),
                });
                continue;
            }
            Device::Sp668e { name, .. } | Device::Banlanx { name, .. } => {
                let result = match Target::prepare(device).await {
                    Ok(target @ Target::Ble { service, .. }) => target.close().await.map(|()| {
                        format!(
                            "Found writable {} / FFE1. No light command sent.",
                            short_uuid(service)
                        )
                    }),
                    Ok(_) => Err("Expected a Bluetooth device".into()),
                    Err(e) => Err(e),
                };
                (name, result)
            }
        };
        let ok = result.is_ok();
        let detail = result.unwrap_or_else(|e| e);
        checks.push(LightCheck {
            name: name.clone(),
            ok,
            detail,
        });
    }
    Ok(checks)
}

enum Target {
    Govee(Ipv4Addr, UdpSocket),
    Wled(Ipv4Addr, reqwest::Client),
    Ble {
        connection: Connection,
        hex: bool,
        service: Uuid,
        write: WriteType,
        key: AtomicU8,
    },
}

impl Target {
    async fn prepare(device: &Device) -> Result<Self, String> {
        match device {
            Device::Govee { ip, .. } => Ok(Self::Govee(
                *ip,
                UdpSocket::bind("0.0.0.0:0").await.map_err(err)?,
            )),
            Device::Wled { ip, .. } => {
                let client = reqwest::Client::builder()
                    .timeout(Duration::from_secs(3))
                    .redirect(reqwest::redirect::Policy::none())
                    .no_proxy()
                    .build()
                    .map_err(err)?;
                Ok(Self::Wled(*ip, client))
            }
            Device::Banlanx { address, .. } | Device::Sp668e { address, .. } => {
                let hex = matches!(device, Device::Sp668e { .. });
                if !ble::check_permissions(true).await.map_err(err)? {
                    return Err("Bluetooth permission was denied".into());
                }
                let handler = ble::get_handler().map_err(err)?;
                let connection = handler
                    .connect(address, OnDisconnectHandler::None, false)
                    .await
                    .map_err(err)?;
                let result = match connection.services().await {
                    Ok(services) => lighting_write_mode(&services, hex),
                    Err(e) => Err(format!("Couldn't list Bluetooth services: {e}")),
                };
                match result {
                    Ok((service, write)) => Ok(Self::Ble {
                        connection,
                        hex,
                        service,
                        write,
                        key: AtomicU8::new(0x59),
                    }),
                    Err(e) => {
                        let cleanup = connection.disconnect().await.map_err(err);
                        finish(Err(e), cleanup)
                    }
                }
            }
        }
    }

    async fn write_ble(&self, data: &[u8]) -> Result<(), String> {
        if let Self::Ble {
            connection,
            service,
            write,
            ..
        } = self
        {
            let mode = match write {
                WriteType::WithResponse => WriteType::WithResponse,
                WriteType::WithoutResponse => WriteType::WithoutResponse,
            };
            connection
                .send_data(BLE_WRITE, Some(*service), data, mode)
                .await
                .map_err(err)
        } else {
            Err("Not a Bluetooth device".into())
        }
    }
    fn next_key(&self) -> u8 {
        match self {
            Self::Ble { key, .. } => key.fetch_add(1, Ordering::Relaxed).max(1),
            _ => 1,
        }
    }
    async fn initialize(&self, brightness: u8) -> Result<(), String> {
        match self {
            Self::Govee(ip, socket) => {
                send_govee(socket, *ip, govee_power(true))
                    .await
                    .map_err(err)?;
                tokio::time::sleep(Duration::from_millis(70)).await;
                send_govee(socket, *ip, govee_brightness(brightness))
                    .await
                    .map_err(err)
            }
            Self::Wled(..) => Ok(()),
            Self::Ble { hex, .. } => {
                if *hex {
                    self.write_ble(&sp668e_power(true, self.next_key())).await
                } else {
                    self.write_ble(&BANLANX_ON).await?;
                    self.write_ble(&BANLANX_SINGLE).await?;
                    self.write_ble(&BANLANX_SOLID).await
                }
            }
        }
    }
    async fn wled_post(&self, value: serde_json::Value) -> Result<(), String> {
        if let Self::Wled(ip, client) = self {
            let response = client
                .post(format!("http://{ip}/json/state"))
                .json(&value)
                .send()
                .await
                .map_err(err)?;
            if !response.status().is_success() {
                return Err(format!("WLED returned HTTP {}", response.status()));
            }
            Ok(())
        } else {
            Err("Not a WLED device".into())
        }
    }
    async fn color(&self, color: Color, brightness: u8) -> Result<(), String> {
        match self {
            Self::Govee(ip, socket) => send_govee(socket, *ip, govee_color(color))
                .await
                .map_err(err),
            Self::Wled(..) => self.wled_post(wled_state(color, brightness)).await,
            Self::Ble { hex, .. } => {
                if *hex {
                    self.write_ble(&sp668e_color(color, brightness, self.next_key()))
                        .await
                } else {
                    self.write_ble(&banlanx_color(color, brightness)).await
                }
            }
        }
    }
    async fn off(&self) -> Result<(), String> {
        match self {
            Self::Govee(ip, socket) => send_govee(socket, *ip, govee_power(false))
                .await
                .map_err(err),
            Self::Wled(..) => self.wled_post(serde_json::json!({"on":false})).await,
            Self::Ble { hex, .. } => {
                if *hex {
                    self.write_ble(&sp668e_power(false, self.next_key())).await
                } else {
                    self.write_ble(&BANLANX_OFF).await
                }
            }
        }
    }
    async fn close(&self) -> Result<(), String> {
        if let Self::Ble { connection, .. } = self {
            connection.disconnect().await.map_err(err)?;
        }
        Ok(())
    }
}

async fn close_all(targets: &[Target]) -> Result<(), String> {
    let errors: Vec<_> = join_all(targets.iter().map(Target::close))
        .await
        .into_iter()
        .filter_map(Result::err)
        .collect();
    if errors.is_empty() {
        Ok(())
    } else {
        Err(errors.join("; "))
    }
}
fn finish<T>(result: Result<T, String>, cleanup: Result<(), String>) -> Result<T, String> {
    match (result, cleanup) {
        (result, Ok(())) => result,
        (Ok(_), Err(cleanup)) => Err(format!("Bluetooth cleanup failed: {cleanup}")),
        (Err(error), Err(cleanup)) => Err(format!("{error}; Bluetooth cleanup failed: {cleanup}")),
    }
}
async fn prepare_all(devices: &[Device], run: &Run<'_>) -> Result<Vec<Target>, String> {
    if !(1..=12).contains(&devices.len()) {
        return Err("Select 1–12 lights".into());
    }
    let mut seen = HashSet::new();
    for device in devices {
        device.validate()?;
        let endpoint = match device {
            Device::Govee { ip, .. } | Device::Wled { ip, .. } => format!("ip:{ip}"),
            _ => device.id(),
        };
        if !seen.insert(endpoint) {
            return Err("Duplicate device".into());
        }
    }
    let mut targets = Vec::new();
    for device in devices {
        if run.stopped.load(Ordering::Acquire) {
            return finish(
                Err("Stopped before playback".into()),
                close_all(&targets).await,
            );
        }
        match Target::prepare(device).await {
            Ok(target) => targets.push(target),
            Err(e) => {
                return finish(
                    Err(format!("{}: {e}", device.id())),
                    close_all(&targets).await,
                );
            }
        }
    }
    Ok(targets)
}

fn check_results(devices: &[Device], results: Vec<Result<(), String>>) -> Result<(), String> {
    let errors: Vec<_> = devices
        .iter()
        .zip(results)
        .filter_map(|(d, r)| r.err().map(|e| format!("{}: {e}", d.id())))
        .collect();
    if errors.is_empty() {
        Ok(())
    } else {
        Err(errors.join("; "))
    }
}

#[derive(Clone, Serialize)]
struct FrameEvent {
    color: Color,
    elapsed_ms: u64,
}

#[tauri::command]
async fn play_effect(
    app: AppHandle,
    state: State<'_, AppState>,
    devices: Vec<Device>,
    effect: Effect,
) -> Result<(), String> {
    play_on(&app, &state, &devices, &effect).await
}

async fn play_on(
    app: &AppHandle,
    state: &AppState,
    devices: &[Device],
    effect: &Effect,
) -> Result<(), String> {
    effect.validate()?;
    let run = state.take_over().await?;
    let targets = prepare_all(devices, &run).await?;
    let result = async {
        if run.stopped.load(Ordering::Acquire) {
            return Ok(());
        }
        check_results(
            devices,
            join_all(targets.iter().map(|t| t.initialize(effect.brightness))).await,
        )?;
        run_effect(effect, &run.stopped, |color, elapsed_ms| {
            let (targets, app) = (&targets, app);
            let brightness = effect.brightness;
            async move {
                check_results(
                    devices,
                    join_all(targets.iter().map(|t| t.color(color, brightness))).await,
                )?;
                app.emit("sync-frame", FrameEvent { color, elapsed_ms })
                    .map_err(err)
            }
        })
        .await
    }
    .await;
    finish(result, close_all(&targets).await)
}

/// The color music sync wants on the lights now; `play_live` sends it at the shared 5 Hz pace.
#[derive(Default)]
struct LiveColor(Mutex<Option<Color>>);

#[tauri::command]
fn live_color(live: State<'_, LiveColor>, color: Color) -> Result<(), String> {
    *live.0.lock().map_err(err)? = Some(color);
    Ok(())
}

#[tauri::command]
async fn play_live(
    app: AppHandle,
    state: State<'_, AppState>,
    live: State<'_, LiveColor>,
    devices: Vec<Device>,
    brightness: u8,
    color: Color,
) -> Result<(), String> {
    if !(1..=100).contains(&brightness) {
        return Err("Brightness must be 1–100%".into());
    }
    *live.0.lock().map_err(err)? = Some(color);
    let run = state.take_over().await?;
    let targets = prepare_all(&devices, &run).await?;
    let result = async {
        if run.stopped.load(Ordering::Acquire) {
            return Ok(());
        }
        check_results(
            &devices,
            join_all(targets.iter().map(|t| t.initialize(brightness))).await,
        )?;
        let next = |_| {
            let color = live.0.lock().map_err(|_| "Live color unavailable")?;
            Ok((color.unwrap_or(Color { r: 0, g: 0, b: 0 }), false))
        };
        run_frames(&run.stopped, next, |color, elapsed_ms| {
            let (targets, devices, app) = (&targets, &devices, &app);
            async move {
                check_results(
                    devices,
                    join_all(targets.iter().map(|t| t.color(color, brightness))).await,
                )?;
                app.emit("sync-frame", FrameEvent { color, elapsed_ms })
                    .map_err(err)
            }
        })
        .await
    }
    .await;
    finish(result, close_all(&targets).await)
}

#[tauri::command]
async fn power_off(state: State<'_, AppState>, devices: Vec<Device>) -> Result<(), String> {
    off_on(&state, &devices).await
}

async fn off_on(state: &AppState, devices: &[Device]) -> Result<(), String> {
    let run = state.take_over().await?;
    let targets = prepare_all(devices, &run).await?;
    let result = check_results(devices, join_all(targets.iter().map(Target::off)).await);
    finish(result, close_all(&targets).await)
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(ble::init())
        .manage(AppState::default())
        .manage(hub::HubState::default())
        .manage(LiveColor::default())
        .manage(on_device::ModelAccess::default())
        .invoke_handler(tauri::generate_handler![
            scan_wifi,
            scan_bluetooth,
            diagnose_lights,
            play_effect,
            power_off,
            stop,
            play_live,
            live_color,
            ai::ai_ask,
            ai::ai_ping,
            on_device::ai_local_ready,
            on_device::ai_download_model,
            on_device::ai_remove_model,
            on_device::ai_ask_local,
            hub::hub_start,
            hub::hub_set_devices,
            hub::hub_stop,
            hub::remote_send
        ])
        .run(tauri::generate_context!())
        .expect("could not start HueHaze");
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn rejects_conflicting_targets_and_releases_run() {
        let state = AppState::default();
        let run = state.start().unwrap();
        assert!(state.start().is_err());
        let ip = Ipv4Addr::new(192, 168, 1, 2);
        let devices = [
            Device::Govee {
                ip,
                name: "H6176".into(),
            },
            Device::Wled {
                ip,
                name: "WLED".into(),
            },
        ];
        assert_eq!(
            prepare_all(&devices, &run).await.err().unwrap(),
            "Duplicate device"
        );
        assert!(prepare_all(&[], &run).await.is_err());
        run.stopped.store(true, Ordering::Release);
        assert!(prepare_all(&devices[..1], &run).await.is_err());
        drop(run);
        assert!(state.start().is_ok());
    }

    #[test]
    fn lighting_write_mode_requires_matching_service_characteristic_and_permissions() {
        use ble::models::Characteristic;
        let mut services = vec![Service {
            uuid: LEGACY_SERVICE,
            characteristics: vec![Characteristic {
                uuid: BLE_WRITE,
                descriptors: Vec::new(),
                properties: CharProps::Write.into(),
            }],
        }];
        assert!(matches!(
            lighting_write_mode(&services, true),
            Ok((LEGACY_SERVICE, WriteType::WithResponse))
        ));
        services.insert(
            0,
            Service {
                uuid: HEX_SERVICE,
                characteristics: vec![Characteristic {
                    uuid: BLE_WRITE,
                    descriptors: Vec::new(),
                    properties: CharProps::WriteWithoutResponse.into(),
                }],
            },
        );
        assert!(matches!(
            lighting_write_mode(&services, true),
            Ok((HEX_SERVICE, WriteType::WithoutResponse))
        ));
        services[0].characteristics[0].properties = CharProps::Read.into();
        assert!(matches!(
            lighting_write_mode(&services, true),
            Ok((LEGACY_SERVICE, WriteType::WithResponse))
        ));
        services[1].characteristics.clear();
        let error = lighting_write_mode(&services, true).err().unwrap();
        assert!(error.contains("Expected E0FF or FFE0 / FFE1"));
        assert!(error.contains("Found: E0FF [FFE1], FFE0 []"));
        services[0].characteristics[0].properties = CharProps::Write.into();
        assert!(lighting_write_mode(&services, false).is_err());
    }

    #[test]
    fn reports_both_dispatch_and_cleanup_failures() {
        let devices = [Device::Sp668e {
            address: "test".into(),
            name: "Hexagon".into(),
        }];
        let result = check_results(&devices, vec![Err("write".into())]);
        assert_eq!(
            finish(result, Err("disconnect".into())),
            Err("ble:test: write; Bluetooth cleanup failed: disconnect".into())
        );
    }

    #[tokio::test]
    async fn wled_redirect_is_not_a_successful_command() {
        use std::io::{Read, Write};
        let server = std::net::TcpListener::bind(("127.0.0.1", 0)).unwrap();
        let proxy =
            reqwest::Proxy::http(format!("http://{}", server.local_addr().unwrap())).unwrap();
        let client = reqwest::Client::builder()
            .proxy(proxy)
            .redirect(reqwest::redirect::Policy::none())
            .timeout(Duration::from_secs(3))
            .build()
            .unwrap();
        let reply = std::thread::spawn(move || {
            let (mut socket, _) = server.accept().unwrap();
            let mut buf = [0; 1024];
            assert!(socket.read(&mut buf).unwrap() > 0);
            socket
                .write_all(b"HTTP/1.1 302 Found\r\nLocation: /login\r\nContent-Length: 0\r\n\r\n")
                .unwrap();
        });
        let light = Target::Wled(Ipv4Addr::LOCALHOST, client);
        assert!(light.off().await.unwrap_err().contains("302"));
        reply.join().unwrap();
    }
}
