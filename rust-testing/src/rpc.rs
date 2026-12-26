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
    let mut stream = TcpStream::connect_timeout(&format!("{}:{}", host, port).parse().map_err(|e| format!("{}", e))?, Duration::from_millis(300)).map_err(|e| e.to_string())?;
    stream.set_read_timeout(Some(Duration::from_millis(500))).ok();
    stream.set_write_timeout(Some(Duration::from_millis(500))).ok();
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

#[derive(Clone, Debug, Default)]
pub struct TxEntry {
    pub category: String,
    pub amount: f64,
    pub address: String,
    pub confirmations: i64,
    pub txid: String,
    pub time: i64,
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

pub fn fetch_transactions(host: &str, port: u16, user: &str, pass: &str, count: usize) -> Result<Vec<TxEntry>, String> {
    let body = format!("{{\"jsonrpc\":\"1.0\",\"id\":\"gui\",\"method\":\"listtransactions\",\"params\":[\"*\",{}]}}", count);
    let resp = http_post_jsonrpc(host, port, user, pass, &body)?;
    let v: serde_json::Value = serde_json::from_str(resp.trim()).map_err(|e| format!("{}: {}", e, resp.chars().take(120).collect::<String>()))?;
    if let Some(err) = v.get("error") { if !err.is_null() { return Err(err.to_string()); } }
    let arr = v.get("result").and_then(|r| r.as_array()).cloned().unwrap_or_default();
    let mut out = Vec::new();
    for t in arr.iter().rev() {
        out.push(TxEntry {
            category: t.get("category").and_then(|x| x.as_str()).unwrap_or("").to_string(),
            amount: t.get("amount").and_then(|x| x.as_f64()).unwrap_or(0.0),
            address: t.get("address").and_then(|x| x.as_str()).unwrap_or("").to_string(),
            confirmations: t.get("confirmations").and_then(|x| x.as_i64()).unwrap_or(0),
            txid: t.get("txid").and_then(|x| x.as_str()).unwrap_or("").to_string(),
            time: t.get("time").and_then(|x| x.as_i64()).unwrap_or(0),
        });
    }
    Ok(out)
}

pub fn send_to_address(host: &str, port: u16, user: &str, pass: &str, address: &str, amount: f64) -> Result<String, String> {
    let body = format!("{{\"jsonrpc\":\"1.0\",\"id\":\"gui\",\"method\":\"sendtoaddress\",\"params\":[\"{}\",{}]}}", address.replace('"',""), amount);
    let resp = http_post_jsonrpc(host, port, user, pass, &body)?;
    let v: serde_json::Value = serde_json::from_str(resp.trim()).map_err(|e| format!("{}: {}", e, resp.chars().take(120).collect::<String>()))?;
    if let Some(err) = v.get("error") { if !err.is_null() { return Err(err.to_string()); } }
    Ok(v.get("result").and_then(|x| x.as_str()).unwrap_or("").to_string())
}

pub fn get_new_address(host: &str, port: u16, user: &str, pass: &str, label: &str) -> Result<String, String> {
    let body = format!("{{\"jsonrpc\":\"1.0\",\"id\":\"gui\",\"method\":\"getnewaddress\",\"params\":[\"{}\"]}}", label.replace('"',""));
    let resp = http_post_jsonrpc(host, port, user, pass, &body)?;
    let v: serde_json::Value = serde_json::from_str(resp.trim()).map_err(|e| format!("{}: {}", e, resp.chars().take(120).collect::<String>()))?;
    if let Some(err) = v.get("error") { if !err.is_null() { return Err(err.to_string()); } }
    Ok(v.get("result").and_then(|x| x.as_str()).unwrap_or("").to_string())
}

pub fn get_staking_info(host: &str, port: u16, user: &str, pass: &str) -> Result<serde_json::Value, String> {
    rpc_call(host, port, user, pass, "getstakinginfo")
}

pub fn list_receive_addresses(host: &str, port: u16, user: &str, pass: &str) -> Result<Vec<(String, String)>, String> {
    // returns (label, address)
    let body = r#"{"jsonrpc":"1.0","id":"gui","method":"listreceivedbyaddress","params":[0,true]}"#;
    let resp = http_post_jsonrpc(host, port, user, pass, body)?;
    let v: serde_json::Value = serde_json::from_str(resp.trim()).map_err(|e| format!("{}: {}", e, resp.chars().take(120).collect::<String>()))?;
    if let Some(err) = v.get("error") { if !err.is_null() { return Err(err.to_string()); } }
    let arr = v.get("result").and_then(|r| r.as_array()).cloned().unwrap_or_default();
    let mut out = Vec::new();
    for it in arr {
        let addr = it.get("address").and_then(|x| x.as_str()).unwrap_or("").to_string();
        let label = it.get("account").and_then(|x| x.as_str()).unwrap_or("").to_string();
        if !addr.is_empty() { out.push((label, addr)); }
    }
    // also include addresses with no received history
    let body2 = r#"{"jsonrpc":"1.0","id":"gui","method":"getaddressesbyaccount","params":[""]}"#;
    if let Ok(resp2) = http_post_jsonrpc(host, port, user, pass, body2) {
        if let Ok(v2) = serde_json::from_str::<serde_json::Value>(resp2.trim()) {
            if let Some(arr2) = v2.get("result").and_then(|r| r.as_array()) {
                for x in arr2 {
                    if let Some(a) = x.as_str() {
                        if !out.iter().any(|(_,ea)| ea == a) {
                            out.push((String::new(), a.to_string()));
                        }
                    }
                }
            }
        }
    }
    Ok(out)
}

pub fn import_privkey(host: &str, port: u16, user: &str, pass: &str, key: &str, label: &str, rescan: bool) -> Result<String, String> {
    let body = format!("{{\"jsonrpc\":\"1.0\",\"id\":\"gui\",\"method\":\"importprivkey\",\"params\":[\"{}\",\"{}\",{}]}}", key.replace('"',""), label.replace('"',""), if rescan {"true"} else {"false"});
    let resp = http_post_jsonrpc(host, port, user, pass, &body)?;
    let v: serde_json::Value = serde_json::from_str(resp.trim()).map_err(|e| format!("{}: {}", e, resp.chars().take(120).collect::<String>()))?;
    if let Some(err) = v.get("error") { if !err.is_null() { return Err(err.to_string()); } }
    Ok("Imported to node wallet (wallet.dat)".to_string())
}

pub fn get_wallet_info(host: &str, port: u16, user: &str, pass: &str) -> Result<serde_json::Value, String> {
    rpc_call(host, port, user, pass, "getinfo")
}

pub fn dump_privkey(host: &str, port: u16, user: &str, pass: &str, address: &str) -> Result<String, String> {
    let body = format!(
        "{{\"jsonrpc\":\"1.0\",\"id\":\"gui\",\"method\":\"dumpprivkey\",\"params\":[\"{}\"]}}",
        address.replace('"', "")
    );
    let resp = http_post_jsonrpc(host, port, user, pass, &body)?;
    let v: serde_json::Value = serde_json::from_str(resp.trim())
        .map_err(|e| format!("{}: {}", e, resp.chars().take(120).collect::<String>()))?;
    if let Some(err) = v.get("error") {
        if !err.is_null() {
            return Err(err.to_string());
        }
    }
    Ok(v.get("result").and_then(|x| x.as_str()).unwrap_or("").to_string())
}

pub fn backup_wallet(host: &str, port: u16, user: &str, pass: &str, destination: &str) -> Result<String, String> {
    let dest = destination.replace('\\', "\\\\").replace('"', "");
    let body = format!(
        "{{\"jsonrpc\":\"1.0\",\"id\":\"gui\",\"method\":\"backupwallet\",\"params\":[\"{}\"]}}",
        dest
    );
    let resp = http_post_jsonrpc(host, port, user, pass, &body)?;
    let v: serde_json::Value = serde_json::from_str(resp.trim())
        .map_err(|e| format!("{}: {}", e, resp.chars().take(120).collect::<String>()))?;
    if let Some(err) = v.get("error") {
        if !err.is_null() {
            return Err(err.to_string());
        }
    }
    Ok("Wallet backup created".to_string())
}

pub fn rpc_console(host: &str, port: u16, user: &str, pass: &str, method: &str, params_json: &str) -> Result<String, String> {
    let params = if params_json.trim().is_empty() { "[]".to_string() } else { params_json.trim().to_string() };
    let body = format!("{{\"jsonrpc\":\"1.0\",\"id\":\"gui\",\"method\":\"{}\",\"params\":{}}}", method.replace('"',""), params);
    let resp = http_post_jsonrpc(host, port, user, pass, &body)?;
    let v: serde_json::Value = serde_json::from_str(resp.trim()).map_err(|e| format!("{}: {}", e, resp.chars().take(300).collect::<String>()))?;
    Ok(serde_json::to_string_pretty(&v).unwrap_or(resp))
}
