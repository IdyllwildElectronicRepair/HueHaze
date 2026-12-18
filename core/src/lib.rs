use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::{collections::BTreeMap, io, net::Ipv4Addr, time::Duration};
use tokio::net::UdpSocket;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Color {
    pub r: u8,
    pub g: u8,
    pub b: u8,
}

impl Color {
    fn blend(self, next: Self, elapsed: u32, duration: u32) -> Self {
        // Integer arithmetic keeps every frame deterministic across platforms.
        let mix = |a: u8, b: u8| {
            let n =
                u64::from(a) * u64::from(duration - elapsed) + u64::from(b) * u64::from(elapsed);
            ((n + u64::from(duration / 2)) / u64::from(duration)) as u8
        };
        Self {
            r: mix(self.r, next.r),
            g: mix(self.g, next.g),
            b: mix(self.b, next.b),
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Keyframe {
    pub color: Color,
    pub duration_ms: u32,
    pub fade: bool,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Effect {
    pub frames: Vec<Keyframe>,
    pub looping: bool,
    pub brightness: u8,
}

impl Effect {
    pub fn validate(&self) -> Result<u64, &'static str> {
        if !(1..=64).contains(&self.frames.len()) {
            return Err("Choose 1–64 keyframes");
        }
        if !(1..=100).contains(&self.brightness) {
            return Err("Brightness must be 1–100%");
        }
        if self
            .frames
            .iter()
            .any(|f| !(200..=60_000).contains(&f.duration_ms))
        {
            return Err("Each keyframe must last 200–60000 ms");
        }
        Ok(self.frames.iter().map(|f| u64::from(f.duration_ms)).sum())
    }

    pub fn color_at(&self, elapsed_ms: u64) -> Result<Color, &'static str> {
        let total = self.validate()?;
        let mut time = if self.looping {
            elapsed_ms % total
        } else {
            elapsed_ms
        };
        for (i, frame) in self.frames.iter().enumerate() {
            if time < u64::from(frame.duration_ms) {
                if !frame.fade {
                    return Ok(frame.color);
                }
                let next = self
                    .frames
                    .get(i + 1)
                    .or_else(|| self.looping.then(|| &self.frames[0]))
                    .unwrap_or(frame);
                return Ok(frame
                    .color
                    .blend(next.color, time as u32, frame.duration_ms));
            }
            time -= u64::from(frame.duration_ms);
        }
        Ok(self.frames[self.frames.len() - 1].color)
    }
}

/// Play a timeline against one monotonic clock, skipping late or unchanged frames.
pub async fn run_effect<F, Fut>(
    effect: &Effect,
    stopped: &std::sync::atomic::AtomicBool,
    send: F,
) -> Result<(), String>
where
    F: FnMut(Color, u64) -> Fut,
    Fut: std::future::Future<Output = Result<(), String>>,
{
    let total = effect.validate()?;
    run_frames(
        stopped,
        |elapsed| {
            Ok((
                effect.color_at(elapsed)?,
                !effect.looping && elapsed >= total,
            ))
        },
        send,
    )
    .await
}

/// Send the color `next` gives for each tick until it reports the last frame or `stopped` is set.
/// Live sources (music) use this too, so every mode shares the same pacing.
pub async fn run_frames<N, F, Fut>(
    stopped: &std::sync::atomic::AtomicBool,
    mut next: N,
    mut send: F,
) -> Result<(), String>
where
    N: FnMut(u64) -> Result<(Color, bool), &'static str>,
    F: FnMut(Color, u64) -> Fut,
    Fut: std::future::Future<Output = Result<(), String>>,
{
    use std::sync::atomic::Ordering;
    use tokio::time::{Instant, MissedTickBehavior, interval};
    let start = Instant::now();
    // shortcut: 5 Hz whole-light color updates; Bluetooth controllers stall when written
    // faster. Raise only after hardware latency tests.
    let mut ticks = interval(Duration::from_millis(200));
    ticks.set_missed_tick_behavior(MissedTickBehavior::Skip);
    let mut previous = None;
    loop {
        ticks.tick().await;
        if stopped.load(Ordering::Acquire) {
            return Ok(());
        }
        let elapsed = if previous.is_none() {
            0
        } else {
            start.elapsed().as_millis().min(u128::from(u64::MAX)) as u64
        };
        let (color, last) = next(elapsed)?;
        if previous != Some(color) {
            send(color, elapsed).await?;
            previous = Some(color);
        }
        if last {
            return Ok(());
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Device {
    Govee { ip: Ipv4Addr, name: String },
    Wled { ip: Ipv4Addr, name: String },
    Banlanx { address: String, name: String },
    Sp668e { address: String, name: String },
}

impl Device {
    pub fn id(&self) -> String {
        match self {
            Self::Govee { ip, .. } => format!("govee:{ip}"),
            Self::Wled { ip, .. } => format!("wled:{ip}"),
            Self::Banlanx { address, .. } | Self::Sp668e { address, .. } => {
                format!("ble:{address}")
            }
        }
    }

    pub fn validate(&self) -> Result<(), &'static str> {
        match self {
            Self::Govee { ip, .. } | Self::Wled { ip, .. } => {
                if !(ip.is_private() || ip.is_link_local()) || ip.octets()[3] == 255 {
                    return Err("Use a private or link-local IPv4 device address");
                }
            }
            Self::Banlanx { address, .. } | Self::Sp668e { address, .. } => {
                if address.is_empty() || address.len() > 80 {
                    return Err("Invalid Bluetooth address");
                }
            }
        }
        Ok(())
    }
}

pub fn govee_power(on: bool) -> Value {
    json!({"msg":{"cmd":"turn","data":{"value":u8::from(on)}}})
}
pub fn govee_brightness(value: u8) -> Value {
    json!({"msg":{"cmd":"brightness","data":{"value":value}}})
}
pub fn govee_color(color: Color) -> Value {
    json!({"msg":{"cmd":"colorwc","data":{"color":color,"colorTemInKelvin":0}}})
}
pub const BANLANX_ON: [u8; 4] = [0xA0, 0x62, 0x01, 0x01];
pub const BANLANX_OFF: [u8; 4] = [0xA0, 0x62, 0x01, 0x00];
pub const BANLANX_SINGLE: [u8; 4] = [0xA0, 0x6A, 0x01, 0x00];
pub const BANLANX_SOLID: [u8; 4] = [0xA0, 0x63, 0x01, 0xBE];

pub fn banlanx_color(color: Color, brightness: u8) -> [u8; 7] {
    [
        0xA0,
        0x69,
        0x04,
        color.r,
        color.g,
        color.b,
        scale_brightness(brightness),
    ]
}

// SP668E has a different frame format from the older BanlanX2 controllers.
// Derived from the public capture in UniLED issue #137, not tested on physical hardware.
fn sp668e_packet<const N: usize>(command: u8, key: u8, payload: [u8; N]) -> Vec<u8> {
    let key = key.max(1);
    let mut bytes = vec![0x53, command, key, 0x01, 0, N as u8];
    bytes.extend(payload.map(|byte| byte ^ key ^ 0x80));
    bytes
}

pub fn sp668e_power(on: bool, key: u8) -> Vec<u8> {
    sp668e_packet(0x50, key, [0, u8::from(on)])
}

pub fn sp668e_color(color: Color, brightness: u8, key: u8) -> Vec<u8> {
    // Match the RGB range observed in the app capture (1..=254).
    let channel = |v: u8| v.clamp(1, 254);
    sp668e_packet(
        0x52,
        key,
        [
            0,
            channel(color.r),
            channel(color.g),
            channel(color.b),
            channel(scale_brightness(brightness)),
        ],
    )
}

fn scale_brightness(brightness: u8) -> u8 {
    ((u16::from(brightness.min(100)) * 255 + 50) / 100) as u8
}

pub fn wled_state(color: Color, brightness: u8) -> Value {
    json!({"on":true,"bri":scale_brightness(brightness),"transition":0,
           "seg":{"fx":0,"col":[[color.r,color.g,color.b]]}})
}

pub async fn send_govee(socket: &UdpSocket, ip: Ipv4Addr, message: Value) -> io::Result<()> {
    socket
        .send_to(message.to_string().as_bytes(), (ip, 4003))
        .await?;
    Ok(())
}

/// Read-only unicast status check for LAN-enabled Govee lights.
pub async fn probe_govee(ip: Ipv4Addr) -> io::Result<()> {
    Device::Govee {
        ip,
        name: String::new(),
    }
    .validate()
    .map_err(|reason| io::Error::new(io::ErrorKind::InvalidInput, reason))?;
    let socket = govee_reply_socket().await?;
    probe_govee_on(&socket, ip).await
}

async fn govee_reply_socket() -> io::Result<UdpSocket> {
    UdpSocket::bind("0.0.0.0:4002").await.map_err(|e| {
        let message = if e.kind() == io::ErrorKind::AddrInUse {
            "Govee reply port UDP 4002 is in use. Close other lighting apps and try again".into()
        } else {
            format!("Couldn't open Govee reply port UDP 4002: {e}")
        };
        io::Error::new(e.kind(), message)
    })
}

async fn probe_govee_on(socket: &UdpSocket, ip: Ipv4Addr) -> io::Result<()> {
    send_govee(socket, ip, json!({"msg":{"cmd":"devStatus","data":{}}})).await?;
    let deadline = tokio::time::Instant::now() + Duration::from_secs(3);
    let mut buf = [0; 4096];
    loop {
        let (len, addr) = tokio::time::timeout_at(deadline, socket.recv_from(&mut buf))
            .await
            .map_err(|_| io::Error::new(io::ErrorKind::TimedOut, "No Govee LAN reply. Check LAN Control, Local Network permission and the light's Wi-Fi IP."))??;
        if addr.ip() == ip && is_govee_status(&buf[..len]) {
            return Ok(());
        }
    }
}

fn is_govee_status(packet: &[u8]) -> bool {
    serde_json::from_slice::<Value>(packet).is_ok_and(|value| {
        let msg = &value["msg"];
        msg["cmd"] == "devStatus" && matches!(msg["data"]["onOff"].as_u64(), Some(0 | 1))
    })
}

fn parse_scan(bytes: &[u8], source: Ipv4Addr) -> Option<Device> {
    let value: Value = serde_json::from_slice(bytes).ok()?;
    if value["msg"]["cmd"] != "scan" {
        return None;
    }
    let data = &value["msg"]["data"];
    let sku = data["sku"].as_str()?;
    let ip: Ipv4Addr = data["ip"].as_str()?.parse().ok()?;
    if ip != source || sku.is_empty() || sku.len() > 32 {
        return None;
    }
    let device = Device::Govee {
        ip,
        name: sku.to_owned(),
    };
    device.validate().ok()?;
    Some(device)
}

pub async fn discover_govee() -> io::Result<Vec<Device>> {
    let socket = govee_reply_socket().await?;
    socket
        .send_to(
            br#"{"msg":{"cmd":"scan","data":{"account_topic":"reserve"}}}"#,
            ("239.255.255.250", 4001),
        )
        .await
        .map_err(|e| io::Error::new(e.kind(), format!("Govee Wi-Fi multicast scan failed: {e}")))?;
    let deadline = tokio::time::Instant::now() + Duration::from_secs(3);
    let mut devices = BTreeMap::new();
    let mut buf = [0; 4096];
    while let Ok(result) = tokio::time::timeout_at(deadline, socket.recv_from(&mut buf)).await {
        let (len, addr) = result?;
        if let std::net::IpAddr::V4(ip) = addr.ip()
            && let Some(device) = parse_scan(&buf[..len], ip)
        {
            devices.insert(device.id(), device);
            if devices.len() >= 64 {
                break;
            }
        }
    }
    Ok(devices.into_values().collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    const RED: Color = Color { r: 255, g: 0, b: 0 };
    const BLUE: Color = Color { r: 0, g: 0, b: 255 };

    fn effect(looping: bool) -> Effect {
        Effect {
            frames: vec![
                Keyframe {
                    color: RED,
                    duration_ms: 1000,
                    fade: true,
                },
                Keyframe {
                    color: BLUE,
                    duration_ms: 1000,
                    fade: true,
                },
            ],
            looping,
            brightness: 50,
        }
    }

    #[test]
    fn fade_and_wrap_at_boundaries() {
        let e = effect(true);
        assert_eq!(e.color_at(0), Ok(RED));
        assert_eq!(
            e.color_at(500),
            Ok(Color {
                r: 128,
                g: 0,
                b: 128
            })
        );
        assert_eq!(e.color_at(999), Ok(BLUE));
        assert_eq!(e.color_at(1000), Ok(BLUE));
        assert_eq!(e.color_at(2000), Ok(RED));
        assert_eq!(e.color_at(u64::MAX), e.color_at(u64::MAX % 2000));
    }
    #[test]
    fn non_loop_holds_final_color_and_step_does_not_blend() {
        let mut e = effect(false);
        e.frames[0].fade = false;
        assert_eq!(e.color_at(999), Ok(RED));
        assert_eq!(e.color_at(1000), Ok(BLUE));
        assert_eq!(e.color_at(u64::MAX), Ok(BLUE));
    }
    #[test]
    fn govee_status_requires_a_status_reply_with_power_state() {
        assert!(is_govee_status(
            br#"{"msg":{"cmd":"devStatus","data":{"onOff":0}}}"#
        ));
        assert!(is_govee_status(
            br#"{"msg":{"cmd":"devStatus","data":{"onOff":1}}}"#
        ));
        assert!(!is_govee_status(
            br#"{"msg":{"cmd":"devStatus","data":{}}}"#
        ));
        assert!(!is_govee_status(
            br#"{"msg":{"cmd":"scan","data":{"onOff":1}}}"#
        ));
    }

    #[tokio::test]
    async fn govee_probe_ignores_unrelated_packets_and_accepts_status() {
        let controller = UdpSocket::bind((Ipv4Addr::LOCALHOST, 4003)).await.unwrap();
        let client = UdpSocket::bind((Ipv4Addr::LOCALHOST, 0)).await.unwrap();
        let mock = tokio::spawn(async move {
            let mut packet = [0; 256];
            let (len, origin) = controller.recv_from(&mut packet).await.unwrap();
            assert_eq!(&packet[..len], br#"{"msg":{"cmd":"devStatus","data":{}}}"#);
            controller
                .send_to(br#"{"msg":{"cmd":"scan"}}"#, origin)
                .await
                .unwrap();
            controller
                .send_to(br#"{"msg":{"cmd":"devStatus","data":{"onOff":1}}}"#, origin)
                .await
                .unwrap();
        });
        probe_govee_on(&client, Ipv4Addr::LOCALHOST).await.unwrap();
        mock.await.unwrap();
        assert_eq!(
            probe_govee(Ipv4Addr::LOCALHOST).await.unwrap_err().kind(),
            io::ErrorKind::InvalidInput
        );
    }

    #[test]
    fn validates_limits() {
        let mut e = effect(true);
        for duration in [0, 199, 60_001, u32::MAX] {
            e.frames[0].duration_ms = duration;
            assert!(e.color_at(0).is_err());
        }
        for duration in [200, 60_000] {
            e.frames[0].duration_ms = duration;
            assert!(e.validate().is_ok());
        }
        for brightness in [0, 101, 255] {
            e.brightness = brightness;
            assert!(e.validate().is_err());
        }
        e.brightness = 100;
        e.frames = vec![e.frames[0].clone(); 65];
        assert!(e.validate().is_err());
        e.frames.pop();
        assert!(e.validate().is_ok());
        e.frames.clear();
        assert!(e.validate().is_err());
    }
    #[test]
    fn protocol_frames_match_reference() {
        assert_eq!(govee_power(true)["msg"]["data"]["value"], 1);
        assert_eq!(govee_brightness(50)["msg"]["data"]["value"], 50);
        assert_eq!(
            govee_color(RED)["msg"]["data"],
            json!({"color":{"r":255,"g":0,"b":0},"colorTemInKelvin":0})
        );
        assert_eq!(banlanx_color(RED, 50), [160, 105, 4, 255, 0, 0, 128]);
        assert_eq!(BANLANX_SOLID, [160, 99, 1, 190]);
        assert_eq!(wled_state(BLUE, 100)["bri"], 255);
        assert_eq!(wled_state(BLUE, 100)["seg"]["col"], json!([[0, 0, 255]]));
    }
    #[test]
    fn sp668e_matches_captured_writes() {
        assert_eq!(
            sp668e_power(true, 0x3b),
            [0x53, 0x50, 0x3b, 1, 0, 2, 0xbb, 0xba]
        );
        assert_eq!(
            sp668e_power(false, 0x52),
            [0x53, 0x50, 0x52, 1, 0, 2, 0xd2, 0xd2]
        );
        assert_eq!(
            sp668e_color(RED, 100, 0x95),
            [0x53, 0x52, 0x95, 1, 0, 5, 0x15, 0xeb, 0x14, 0x14, 0xeb]
        );
        assert_eq!(
            sp668e_color(BLUE, 100, 0x55),
            [0x53, 0x52, 0x55, 1, 0, 5, 0xd5, 0xd4, 0xd4, 0x2b, 0x2b]
        );
        assert_eq!(sp668e_power(true, 0)[2], 1);
    }
    #[test]
    fn scan_rejects_bad_or_spoofed_packets() {
        let packet = br#"{"msg":{"cmd":"scan","data":{"sku":"H61BA","ip":"192.168.1.22"}}}"#;
        let ip = Ipv4Addr::new(192, 168, 1, 22);
        assert_eq!(parse_scan(packet, ip).unwrap().id(), "govee:192.168.1.22");
        assert!(parse_scan(packet, Ipv4Addr::new(192, 168, 1, 23)).is_none());
        assert!(parse_scan(b"invalid", ip).is_none());
        assert!(parse_scan(br#"{"msg":{"cmd":"other"}}"#, ip).is_none());
    }
    #[tokio::test]
    async fn playback_stops_after_first_send_when_cancelled() {
        use std::sync::atomic::{AtomicBool, Ordering};
        let stop = AtomicBool::new(false);
        let mut seen = Vec::new();
        run_effect(&effect(true), &stop, |color, _| {
            seen.push(color);
            stop.store(true, Ordering::Release);
            std::future::ready(Ok(()))
        })
        .await
        .unwrap();
        assert_eq!(seen, [RED]);
    }

    #[tokio::test]
    async fn playback_propagates_transport_failure() {
        use std::sync::atomic::AtomicBool;
        assert_eq!(
            run_effect(&effect(true), &AtomicBool::new(false), |_, _| {
                std::future::ready(Err("disconnected".into()))
            })
            .await,
            Err("disconnected".into())
        );
    }

    #[tokio::test]
    async fn one_shot_ends_and_does_not_resend_constant_frames() {
        use std::sync::atomic::AtomicBool;
        let mut e = effect(false);
        e.frames.truncate(1);
        e.frames[0].duration_ms = 200;
        let mut seen = Vec::new();
        run_effect(&e, &AtomicBool::new(false), |color, _| {
            seen.push(color);
            std::future::ready(Ok(()))
        })
        .await
        .unwrap();
        assert_eq!(seen, [RED]);
    }

    #[tokio::test]
    async fn invalid_effect_never_dispatches() {
        use std::sync::atomic::AtomicBool;
        let mut e = effect(true);
        e.frames.clear();
        let mut sent = 0;
        assert!(
            run_effect(&e, &AtomicBool::new(false), |_, _| {
                sent += 1;
                std::future::ready(Ok(()))
            })
            .await
            .is_err()
        );
        assert_eq!(sent, 0);
    }

    #[test]
    fn device_addresses_are_local() {
        for ip in ["8.8.8.8", "0.0.0.0", "224.0.0.1", "192.168.1.255"] {
            assert!(
                Device::Govee {
                    ip: ip.parse().unwrap(),
                    name: "".into()
                }
                .validate()
                .is_err()
            );
        }
        for ip in ["192.168.1.1", "10.0.0.2", "172.16.0.3"] {
            assert!(
                Device::Wled {
                    ip: ip.parse().unwrap(),
                    name: "".into()
                }
                .validate()
                .is_ok()
            );
        }
    }
}
