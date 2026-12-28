use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::fs;
use std::io::{Read, Write};
use std::net::{SocketAddr, TcpStream};
use std::path::PathBuf;
use std::time::Duration;

pub const PLUGIN_ID: &str = "interpolateit";
pub const PLUGIN_NAME: &str = "INTERPOLATEit";
pub const PLUGIN_ACCENT: &str = "#38BDF8";
pub const EXPORT_ACTIVITY_ID: &str = "interpolateit-export";
const RPC_TIMEOUT: Duration = Duration::from_millis(250);

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RpcEndpoint {
    pub port: u16,
    pub token: String,
    #[serde(default)]
    pub pid: Option<u32>,
}

#[derive(Debug, Clone, Serialize)]
pub struct PluginManifest {
    pub id: String,
    pub name: String,
    pub command: String,
    pub accent: String,
    pub enabled: bool,
}

fn isleit_data_dir() -> Option<PathBuf> {
    #[cfg(windows)]
    {
        std::env::var("LOCALAPPDATA")
            .ok()
            .map(|p| PathBuf::from(p).join("ISLEit"))
    }
    #[cfg(not(windows))]
    {
        std::env::var("XDG_CONFIG_HOME")
            .ok()
            .map(|p| PathBuf::from(p).join("isleit"))
            .or_else(|| {
                std::env::var("HOME")
                    .ok()
                    .map(|h| PathBuf::from(h).join(".config").join("isleit"))
            })
    }
}

pub fn load_rpc_endpoint() -> Option<RpcEndpoint> {
    let dir = isleit_data_dir()?;
    let rpc_path = dir.join("rpc.json");
    let raw = fs::read_to_string(rpc_path).ok()?;
    serde_json::from_str(&raw).ok()
}

pub fn write_plugin_manifest() -> Result<PathBuf, String> {
    let Some(dir) = isleit_data_dir() else {
        return Err("ISLEit data directory unavailable".into());
    };
    let plugins_dir = dir.join("plugins");
    fs::create_dir_all(&plugins_dir).map_err(|e| format!("create plugins dir: {e}"))?;
    let command = std::env::current_exe()
        .ok()
        .map(|p| p.to_string_lossy().to_string())
        .unwrap_or_else(|| "interpolateit.exe".into());
    let manifest = PluginManifest {
        id: PLUGIN_ID.into(),
        name: PLUGIN_NAME.into(),
        command,
        accent: PLUGIN_ACCENT.into(),
        enabled: true,
    };
    let path = plugins_dir.join("interpolateit.json");
    let json =
        serde_json::to_string_pretty(&manifest).map_err(|e| format!("serialize manifest: {e}"))?;
    fs::write(&path, json).map_err(|e| format!("write manifest: {e}"))?;
    Ok(path)
}

pub fn send_rpc_to(endpoint: &RpcEndpoint, method: &str, mut params: Value) -> Result<Value, String> {
    if let Some(obj) = params.as_object_mut() {
        obj.insert("token".into(), Value::String(endpoint.token.clone()));
    }
    let body = json!({
        "jsonrpc": "2.0",
        "id": 1,
        "method": method,
        "params": params
    });
    let payload = serde_json::to_string(&body).map_err(|e| format!("encode rpc: {e}"))?;
    let addr: SocketAddr = format!("127.0.0.1:{}", endpoint.port)
        .parse()
        .map_err(|e| format!("invalid rpc port: {e}"))?;

    let mut stream = TcpStream::connect_timeout(&addr, RPC_TIMEOUT)
        .map_err(|e| format!("connect ISLEit: {e}"))?;
    let _ = stream.set_read_timeout(Some(RPC_TIMEOUT));
    let _ = stream.set_write_timeout(Some(RPC_TIMEOUT));

    let req = format!(
        "POST / HTTP/1.1\r\nHost: 127.0.0.1:{}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
        endpoint.port,
        payload.len(),
        payload
    );
    stream
        .write_all(req.as_bytes())
        .map_err(|e| format!("write rpc: {e}"))?;
    let _ = stream.flush();

    let mut resp = Vec::new();
    let _ = stream.read_to_end(&mut resp);
    let text = String::from_utf8_lossy(&resp);
    if let Some((_, body_part)) = text.split_once("\r\n\r\n") {
        if let Ok(v) = serde_json::from_str::<Value>(body_part.trim()) {
            return Ok(v);
        }
    }
    Ok(Value::Null)
}

fn send_async(method: &'static str, params: Value) {
    std::thread::spawn(move || {
        if let Some(ep) = load_rpc_endpoint() {
            let _ = send_rpc_to(&ep, method, params);
        }
    });
}

pub fn register_startup() {
    let _ = write_plugin_manifest();
    let command = std::env::current_exe()
        .ok()
        .map(|p| p.to_string_lossy().to_string())
        .unwrap_or_else(|| "interpolateit.exe".into());
    send_async(
        "isleit.registerPlugin",
        json!({
            "id": PLUGIN_ID,
            "name": PLUGIN_NAME,
            "accent": PLUGIN_ACCENT,
            "command": command
        }),
    );
}

pub fn push_playback_card(value: &str, sub: &str, badge: &str, progress: Option<f64>) {
    let command = std::env::current_exe()
        .ok()
        .map(|p| p.to_string_lossy().to_string())
        .unwrap_or_else(|| "interpolateit.exe".into());
    let mut params = json!({
        "id": PLUGIN_ID,
        "title": PLUGIN_NAME,
        "value": value,
        "sub": sub,
        "badge": badge,
        "accent": PLUGIN_ACCENT,
        "pulse": true,
        "pid": std::process::id(),
        "ttl_secs": 300,
        "command": command
    });
    if let Some(p) = progress {
        if let Some(obj) = params.as_object_mut() {
            obj.insert("progress".into(), json!(p.clamp(0.0, 1.0)));
        }
    }
    send_async("isleit.pushWidget", params);
}

pub fn push_export_activity(label: &str, progress: f64, value: &str, sub: &str) {
    let clamped = progress.clamp(0.0, 1.0);
    send_async(
        "isleit.activityUpdate",
        json!({
            "id": EXPORT_ACTIVITY_ID,
            "label": label,
            "progress": clamped
        }),
    );
    push_playback_card(value, sub, "EXPORT", Some(clamped));
}

pub fn clear_export_activity() {
    send_async(
        "isleit.activityClear",
        json!({
            "id": EXPORT_ACTIVITY_ID
        }),
    );
}

pub fn toast(value: &str) {
    send_async(
        "isleit.toast",
        json!({
            "title": PLUGIN_NAME,
            "value": value,
            "accent": PLUGIN_ACCENT,
            "duration_ms": 2600
        }),
    );
}

pub fn shelf_add(paths: Vec<String>) -> Result<(), String> {
    let Some(ep) = load_rpc_endpoint() else {
        return Err("ISLEit is not running".into());
    };
    send_rpc_to(&ep, "isleit.shelfAdd", json!({ "paths": paths }))?;
    Ok(())
}

pub fn clear_playback_widget_sync() {
    if let Some(ep) = load_rpc_endpoint() {
        let _ = send_rpc_to(&ep, "isleit.removeWidget", json!({ "id": PLUGIN_ID }));
    }
}

pub fn clear_all_sync() {
    if let Some(ep) = load_rpc_endpoint() {
        let _ = send_rpc_to(&ep, "isleit.removeWidget", json!({ "id": PLUGIN_ID }));
        let _ = send_rpc_to(
            &ep,
            "isleit.activityClear",
            json!({ "id": EXPORT_ACTIVITY_ID }),
        );
    }
}

pub fn is_connected() -> bool {
    let Some(ep) = load_rpc_endpoint() else {
        return false;
    };
    send_rpc_to(&ep, "isleit.ping", json!({})).is_ok()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::net::TcpListener;

    #[test]
    fn sends_valid_json_rpc_requests_to_mock_server() {
        let listener = TcpListener::bind("127.0.0.1:0").expect("bind mock server");
        let port = listener.local_addr().unwrap().port();

        let server = std::thread::spawn(move || {
            let mut captured = Vec::new();
            for _ in 0..4 {
                let (mut sock, _) = listener.accept().expect("accept");
                let _ = sock.set_read_timeout(Some(Duration::from_secs(2)));
                let mut buf = [0u8; 4096];
                let n = sock.read(&mut buf).expect("read");
                let req = String::from_utf8_lossy(&buf[..n]).to_string();
                let body = req.split_once("\r\n\r\n").map(|(_, b)| b).unwrap_or("");
                let json: Value = serde_json::from_str(body).expect("valid json");
                captured.push(json);

                let resp_body = r#"{"jsonrpc":"2.0","id":1,"result":{"ok":true}}"#;
                let resp = format!(
                    "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
                    resp_body.len(),
                    resp_body
                );
                let _ = sock.write_all(resp.as_bytes());
            }
            captured
        });

        let ep = RpcEndpoint {
            port,
            token: "test-secret-token".into(),
            pid: Some(42),
        };

        let r1 = send_rpc_to(
            &ep,
            "isleit.registerPlugin",
            json!({ "id": PLUGIN_ID, "name": PLUGIN_NAME, "accent": PLUGIN_ACCENT }),
        )
        .expect("registerPlugin");
        assert_eq!(r1["result"]["ok"], json!(true));

        let r2 = send_rpc_to(
            &ep,
            "isleit.pushWidget",
            json!({ "id": PLUGIN_ID, "title": PLUGIN_NAME, "value": "120 FPS", "accent": PLUGIN_ACCENT }),
        )
        .expect("pushWidget");
        assert_eq!(r2["result"]["ok"], json!(true));

        let r3 = send_rpc_to(
            &ep,
            "isleit.toast",
            json!({ "title": PLUGIN_NAME, "value": "Playback started", "accent": PLUGIN_ACCENT }),
        )
        .expect("toast");
        assert_eq!(r3["result"]["ok"], json!(true));

        let r4 = send_rpc_to(
            &ep,
            "isleit.shelfAdd",
            json!({ "paths": ["D:\\Exports\\clip_120fps.mp4"] }),
        )
        .expect("shelfAdd");
        assert_eq!(r4["result"]["ok"], json!(true));

        let captured = server.join().expect("server thread");
        assert_eq!(captured.len(), 4);
        assert_eq!(captured[0]["method"], "isleit.registerPlugin");
        assert_eq!(captured[0]["params"]["token"], "test-secret-token");
        assert_eq!(captured[1]["method"], "isleit.pushWidget");
        assert_eq!(captured[1]["params"]["value"], "120 FPS");
        assert_eq!(captured[2]["method"], "isleit.toast");
        assert_eq!(captured[3]["method"], "isleit.shelfAdd");
    }
}
