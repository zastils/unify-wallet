use std::io::{Read, Write};
use std::net::TcpStream;
use std::time::Duration;

#[derive(Clone, Debug, Default)]
pub struct NodeStatus {
    pub ok: bool,
    pub blocks: i64,
    pub connections: i64,
    pub balance: f64,
    pub stake: f64,
    pub unconfirmed: f64,
    pub error: String,
}

fn http_post_jsonrpc(host: &str, port: u16, user: &str, pass: &str, body: &str) -> Result<String, String> {
    let mut stream = TcpStream::connect_timeout(&format!("{}:{}", host, port).parse().map_err(|e| format!("{}", e))?, Duration::from_millis(800)).map_err(|e| e.to_string())?;
    stream.set_read_timeout(Some(Duration::from_millis(1200))).ok();
    stream.set_write_timeout(Some(Duration::from_millis(1200))).ok();
    let auth = base64_basic(user, pass);
    let req = format!(
        "POST / HTTP/1.1\r\nHost: {}:{}\r\nAuthorization: Basic {}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
        host, port, auth, body.len(), body
    );
    stream.write_all(req.as_bytes()).map_err(|e| e.to_string())?;
    let mut buf = Vec::new();
    stream.read_to_end(&mut buf).map_err(|e| e.to_string())?;
    let s = String::from_utf8_lossy(&buf).to_string();
    if let Some(idx) = s.find("\r\n\r\n") {
        return Ok(s[idx+4..].to_string());
    }
    Ok(s)
}

fn base64_basic(user: &str, pass: &str) -> String {
    const CHARS: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let input = format!("{}:{}", user, pass);
    let bytes = input.as_bytes();
    let mut out = String::new();
    let mut i = 0;
    while i < bytes.len() {
        let b0 = bytes[i] as u32;
        let b1 = if i+1 < bytes.len() { bytes[i+1] as u32 } else { 0 };
        let b2 = if i+2 < bytes.len() { bytes[i+2] as u32 } else { 0 };
        let triple = (b0 << 16) | (b1 << 8) | b2;
        out.push(CHARS[((triple >> 18) & 63) as usize] as char);
        out.push(CHARS[((triple >> 12) & 63) as usize] as char);
        out.push(if i+1 < bytes.len() { CHARS[((triple >> 6) & 63) as usize] as char } else { '=' });
        out.push(if i+2 < bytes.len() { CHARS[(triple & 63) as usize] as char } else { '=' });
        i += 3;
    }
    out
}

fn rpc_call(host: &str, port: u16, user: &str, pass: &str, method: &str) -> Result<serde_json::Value, String> {
    let body = format!("{{\"jsonrpc\":\"1.0\",\"id\":\"gui\",\"method\":\"{}\",\"params\":[]}}", method);
    let resp = http_post_jsonrpc(host, port, user, pass, &body)?;
    let v: serde_json::Value = serde_json::from_str(resp.trim()).map_err(|e| format!("{}: {}", e, resp.chars().take(120).collect::<String>()))?;
    if let Some(err) = v.get("error") {
        if !err.is_null() { return Err(err.to_string()); }
    }
    Ok(v.get("result").cloned().unwrap_or(serde_json::Value::Null))
}

pub fn fetch_status(host: &str, port: u16, user: &str, pass: &str) -> NodeStatus {
    let mut st = NodeStatus::default();
    match rpc_call(host, port, user, pass, "getblockcount") {
        Ok(v) => { st.blocks = v.as_i64().unwrap_or(0); st.ok = true; }
        Err(e) => { st.error = e; return st; }
    }
    if let Ok(v) = rpc_call(host, port, user, pass, "getconnectioncount") {
        st.connections = v.as_i64().unwrap_or(0);
    } else if let Ok(v) = rpc_call(host, port, user, pass, "getinfo") {
        st.connections = v.get("connections").and_then(|x| x.as_i64()).unwrap_or(0);
    }
    if let Ok(v) = rpc_call(host, port, user, pass, "getinfo") {
        st.balance = v.get("balance").and_then(|x| x.as_f64()).unwrap_or(0.0);
        st.stake = v.get("stake").and_then(|x| x.as_f64()).unwrap_or(0.0);
        st.unconfirmed = v.get("unconfirmedbalance").and_then(|x| x.as_f64()).or_else(|| v.get("newmint").and_then(|x| x.as_f64())).unwrap_or(0.0);
    }
    st
}
