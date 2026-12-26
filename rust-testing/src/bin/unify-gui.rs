//! UNIFY Rust desktop wallet GUI (egui/eframe).
//!
//! Frontend for the UNIFY node (C++ daemon) via JSON-RPC.
//! Shows balances/transactions, sends/receives, and network/staking status.

use unify_rust_testing::base58::{decode_address, encode_address, AddressKind};
use unify_rust_testing::checkpoint::{genesis_hash, HARD_CHECKPOINTS};
use unify_rust_testing::difficulty::proof_of_work_limit_compact;
use unify_rust_testing::serialize::{
    CLIENT_VERSION, POW_CLIENT_VERSION, POW_PROTOCOL_VERSION, PROTOCOL_VERSION,
};
use unify_rust_testing::wallet::{default_wallet_path, load_wallet, WalletFile};
use unify_rust_testing::rpc::{
    backup_wallet, dump_privkey, fetch_status, fetch_transactions, get_new_address,
    get_staking_info, get_wallet_info, import_privkey, list_receive_addresses, send_to_address,
    NodeStatus, TxEntry,
};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

#[derive(Clone, Copy, PartialEq, Eq)]
enum Tab {
    Overview,
    Send,
    Receive,
    Transactions,
    Network,
    Settings,
}

#[derive(Clone, Debug)]
struct RpcConfig {
    host: String,
    port: String,
    user: String,
    pass: String,
}

struct UnifyGui {
    logo: Option<egui::TextureHandle>,
    tab: Tab,
    hash160_hex: String,
    encoded: Option<String>,
    address_input: String,
    decoded: Option<String>,
    wallet: WalletFile,
    wallet_path: String,
    import_label: String,
    import_key: String,
    import_status: String,
    export_address: String,
    export_result: String,
    export_revealed: bool,
    backup_path: String,
    backup_status: String,
    rpc_host: String,
    rpc_port: String,
    rpc_user: String,
    rpc_pass: String,
    node_status: NodeStatus,
    send_address: String,
    send_amount: String,
    send_status: String,
    txs: Vec<TxEntry>,
    tx_status: String,
    receive_addresses: Vec<String>,
    receive_status: String,
    staking_status: String,
    last_refresh: std::time::Instant,
    shared_status: Arc<Mutex<NodeStatus>>,
    shared_rpc: Arc<Mutex<RpcConfig>>,
    refresh_requested: Arc<AtomicBool>,
}

impl Default for UnifyGui {
    fn default() -> Self {
        let path = default_wallet_path();
        let wallet = load_wallet(&path).unwrap_or_default();
        let shared_status = Arc::new(Mutex::new(NodeStatus::default()));
        let shared_rpc = Arc::new(Mutex::new(RpcConfig {
            host: "127.0.0.1".to_string(),
            port: "28455".to_string(),
            user: "unifyrpc".to_string(),
            pass: "localpass".to_string(),
        }));
        let refresh_requested = Arc::new(AtomicBool::new(true));

        // background status poller
        let st = Arc::clone(&shared_status);
        let rp = Arc::clone(&shared_rpc);
        let rr = Arc::clone(&refresh_requested);
        std::thread::spawn(move || loop {
            let should = rr.swap(false, Ordering::SeqCst);
            // poll every loop; manual refresh just wakes sooner
            let cfg = rp.lock().unwrap().clone();
            if let Ok(port) = cfg.port.trim().parse::<u16>() {
                let status = fetch_status(cfg.host.trim(), port, cfg.user.trim(), &cfg.pass);
                if let Ok(mut s) = st.lock() {
                    *s = status;
                }
            } else if let Ok(mut s) = st.lock() {
                *s = NodeStatus { ok: false, error: "bad RPC port".into(), ..Default::default() };
            }
            // sleep in small chunks so manual refresh is responsive
            for _ in 0..20 {
                if rr.load(Ordering::SeqCst) { break; }
                std::thread::sleep(std::time::Duration::from_millis(500));
            }
            let _ = should;
        });

        Self {
            logo: None,
            tab: Tab::Overview,
            hash160_hex: "0000000000000000000000000000000000000000".to_string(),
            encoded: None,
            address_input: String::new(),
            decoded: None,
            wallet,
            wallet_path: path.display().to_string(),
            import_label: String::new(),
            import_key: String::new(),
            import_status: String::new(),
            export_address: String::new(),
            export_result: String::new(),
            export_revealed: false,
            backup_path: default_backup_path(),
            backup_status: String::new(),
            rpc_host: "127.0.0.1".to_string(),
            rpc_port: "28455".to_string(),
            rpc_user: "unifyrpc".to_string(),
            rpc_pass: "localpass".to_string(),
            node_status: NodeStatus::default(),
            send_address: String::new(),
            send_amount: String::new(),
            send_status: String::new(),
            txs: Vec::new(),
            tx_status: String::new(),
            receive_addresses: Vec::new(),
            receive_status: String::new(),
            staking_status: String::new(),
            last_refresh: std::time::Instant::now(),
            shared_status,
            shared_rpc,
            refresh_requested,
        }
    }
}

impl UnifyGui {
    fn sync_rpc_config(&self) {
        if let Ok(mut cfg) = self.shared_rpc.lock() {
            cfg.host = self.rpc_host.clone();
            cfg.port = self.rpc_port.clone();
            cfg.user = self.rpc_user.clone();
            cfg.pass = self.rpc_pass.clone();
        }
    }

    fn refresh_node_status(&mut self) {
        self.sync_rpc_config();
        self.refresh_requested.store(true, Ordering::SeqCst);
        // pull latest cached status immediately
        if let Ok(s) = self.shared_status.lock() {
            self.node_status = s.clone();
        }
    }
}

/// Logo blue sampled from assets/unify.jpg (dominant mid-blue).
const ACCENT: egui::Color32 = egui::Color32::from_rgb(44, 160, 247);
/// Logo highlight blue (top-left of the gradient mark).
const ACCENT_LIGHT: egui::Color32 = egui::Color32::from_rgb(67, 201, 254);
const LOGO_BYTES: &[u8] = include_bytes!("../../assets/unify.png");
const CARD_BG: egui::Color32 = egui::Color32::from_rgb(30, 41, 59);
const MUTED: egui::Color32 = egui::Color32::from_rgb(148, 163, 184);

fn card(ui: &mut egui::Ui, title: &str, body: impl FnOnce(&mut egui::Ui)) {
    egui::Frame::none()
        .fill(CARD_BG)
        .rounding(egui::Rounding::same(10.0))
        .inner_margin(egui::Margin::same(16.0))
        .show(ui, |ui| {
            ui.label(
                egui::RichText::new(title.to_uppercase())
                    .size(11.0)
                    .color(MUTED)
                    .strong(),
            );
            ui.add_space(8.0);
            body(ui);
        });
    ui.add_space(12.0);
}

fn kv(ui: &mut egui::Ui, key: &str, value: &str) {
    ui.horizontal(|ui| {
        ui.label(egui::RichText::new(key).color(MUTED));
        ui.label(egui::RichText::new(value).strong());
    });
}

fn default_backup_path() -> String {
    let home = std::env::var("HOME").unwrap_or_else(|_| ".".into());
    format!("{}/unify-wallet-backup.dat", home)
}

impl UnifyGui {
    fn overview(&mut self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            ui.heading(egui::RichText::new("Dashboard").size(28.0).strong());
        });
        ui.label(egui::RichText::new("Your UNIFY wallet overview").color(MUTED));
        ui.add_space(14.0);

        let bal = if self.node_status.ok { format!("{:.2} UNIFY", self.node_status.balance) } else { "—".to_string() };
        let unconfirmed = if self.node_status.ok { format!("{:.2} UNIFY", self.node_status.unconfirmed) } else { "—".to_string() };
        let stake = if self.node_status.ok { format!("{:.2} UNIFY", self.node_status.stake) } else { "—".to_string() };
        let total_val = if self.node_status.ok { self.node_status.balance + self.node_status.unconfirmed + self.node_status.stake } else { 0.0 };
        let total = if self.node_status.ok { format!("{:.2} UNIFY", total_val) } else { "—".to_string() };

        card(ui, "Available Balance", |ui| {
            ui.label(egui::RichText::new(bal).size(34.0).strong().color(ACCENT_LIGHT));
            ui.label(egui::RichText::new(if self.node_status.ok { "Connected to local node" } else { "Node not connected" }).color(MUTED).small());
        });

        ui.columns(3, |cols| {
            for (i, (label, value)) in [("Unconfirmed", unconfirmed), ("Staking", stake), ("Total", total)].iter().enumerate() {
                card(&mut cols[i], label, |ui| {
                    ui.label(egui::RichText::new(value.clone()).size(20.0).strong());
                });
            }
        });

        card(ui, "Network", |ui| {
            let status = if self.node_status.ok { "Connected" } else { "Not connected" };
            kv(ui, "Status", status);
            kv(ui, "Blocks", &if self.node_status.ok { self.node_status.blocks.to_string() } else { "—".to_string() });
            kv(ui, "Connections", &if self.node_status.ok { self.node_status.connections.to_string() } else { "—".to_string() });
            kv(ui, "RPC", &format!("{}:{}", self.rpc_host, self.rpc_port));
        });

        card(ui, "Recent activity", |ui| {
            ui.horizontal(|ui| {
                ui.label(egui::RichText::new("Latest transactions").color(MUTED));
                if ui.small_button("Refresh").clicked() {
                    if let Ok(port) = self.rpc_port.trim().parse::<u16>() {
                        match fetch_transactions(self.rpc_host.trim(), port, self.rpc_user.trim(), &self.rpc_pass, 8) {
                            Ok(txs) => { self.txs = txs; self.tx_status.clear(); }
                            Err(e) => { self.tx_status = format!("Error: {}", e); }
                        }
                    }
                }
            });
            ui.add_space(6.0);
            if self.txs.is_empty() {
                ui.label(egui::RichText::new("No transactions loaded. Click Refresh.").color(MUTED));
            } else {
                for tx in self.txs.iter().take(5) {
                    ui.separator();
                    ui.horizontal(|ui| {
                        ui.label(egui::RichText::new(&tx.category).strong());
                        ui.label(format!("{:+.8} UNIFY", tx.amount));
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            ui.label(egui::RichText::new(format!("{} conf", tx.confirmations)).color(MUTED).small());
                        });
                    });
                }
            }
        });
    }

    fn network(&mut self, ui: &mut egui::Ui) {
        ui.heading(egui::RichText::new("Network").size(28.0).strong());
        ui.label(egui::RichText::new("Node connection and chain status").color(MUTED));
        ui.add_space(16.0);
        card(ui, "Node RPC", |ui| {
            ui.horizontal(|ui| {
                ui.label("Host"); ui.add(egui::TextEdit::singleline(&mut self.rpc_host).desired_width(120.0));
                ui.label("Port"); ui.add(egui::TextEdit::singleline(&mut self.rpc_port).desired_width(70.0));
                ui.label("User"); ui.add(egui::TextEdit::singleline(&mut self.rpc_user).desired_width(90.0));
                ui.label("Pass"); ui.add(egui::TextEdit::singleline(&mut self.rpc_pass).password(true).desired_width(90.0));
                if ui.button("Refresh").clicked() { self.refresh_node_status(); }
            });
            ui.add_space(6.0);
            if self.node_status.ok {
                kv(ui, "Status", "Connected");
                kv(ui, "Connections", &self.node_status.connections.to_string());
                kv(ui, "Blocks", &self.node_status.blocks.to_string());
            } else {
                kv(ui, "Status", "Not connected");
                if !self.node_status.error.is_empty() {
                    ui.label(egui::RichText::new(&format!("RPC error: {}", self.node_status.error)).color(MUTED).small());
                }
            }
            let gh = genesis_hash().to_string();
            kv(ui, "Genesis hash", &format!("{}...{}", &gh[..16], &gh[gh.len() - 8..]));
        });

        card(ui, "Staking", |ui| {
            if ui.button("Refresh staking").clicked() {
                if let Ok(port) = self.rpc_port.trim().parse::<u16>() {
                    match get_staking_info(self.rpc_host.trim(), port, self.rpc_user.trim(), &self.rpc_pass) {
                        Ok(v) => {
                            let enabled = v.get("enabled").and_then(|x| x.as_bool()).unwrap_or(false);
                            let staking = v.get("staking").and_then(|x| x.as_bool()).unwrap_or(false);
                            let weight = v.get("weight").and_then(|x| x.as_i64()).unwrap_or(0);
                            let net = v.get("netstakeweight").and_then(|x| x.as_i64()).unwrap_or(0);
                            self.staking_status = format!("enabled={} staking={} weight={} netstakeweight={}", enabled, staking, weight, net);
                        }
                        Err(e) => { self.staking_status = format!("Error: {}", e); }
                    }
                }
            }
            if !self.staking_status.is_empty() {
                ui.label(egui::RichText::new(&self.staking_status).color(MUTED));
            } else {
                ui.label(egui::RichText::new("Click Refresh staking (node RPC).").color(MUTED));
            }
        });

        ui.heading(
            egui::RichText::new("Blocks & Checkpoints")
                .size(26.0)
                .strong(),
        );
        ui.label(
            egui::RichText::new("Original hardened checkpoints (height 0 / 5000 / 10750).")
                .color(MUTED),
        );
        ui.add_space(16.0);
        card(ui, "Hardened checkpoints", |ui| {
            egui::Grid::new("checkpoints")
                .striped(true)
                .num_columns(2)
                .show(ui, |ui| {
                    ui.label(egui::RichText::new("Height").strong().color(MUTED));
                    ui.label(egui::RichText::new("Hash").strong().color(MUTED));
                    ui.end_row();
                    for (height, hash) in HARD_CHECKPOINTS {
                        ui.label(height.to_string());
                        ui.label(egui::RichText::new(*hash).monospace());
                        ui.end_row();
                    }
                });
        });
    }

    fn send_page(&mut self, ui: &mut egui::Ui) {
        ui.heading(egui::RichText::new("Send").size(28.0).strong());
        ui.label(egui::RichText::new("Send UNIFY to an address").color(MUTED));
        ui.add_space(16.0);
        card(ui, "Send UNIFY", |ui| {
            ui.label("Address");
            ui.add(egui::TextEdit::singleline(&mut self.send_address).desired_width(420.0));
            ui.add_space(8.0);
            ui.label("Amount (UNIFY)");
            ui.add(egui::TextEdit::singleline(&mut self.send_amount).desired_width(180.0));
            ui.add_space(10.0);
            if ui.button("Send").clicked() {
                if let Ok(port) = self.rpc_port.trim().parse::<u16>() {
                    match self.send_amount.trim().parse::<f64>() {
                        Ok(amount) => match send_to_address(self.rpc_host.trim(), port, self.rpc_user.trim(), &self.rpc_pass, self.send_address.trim(), amount) {
                            Ok(txid) => { self.send_status = format!("Sent: {}", txid); self.send_amount.clear(); }
                            Err(e) => { self.send_status = format!("Error: {}", e); }
                        },
                        Err(_) => { self.send_status = "Invalid amount".into(); }
                    }
                } else {
                    self.send_status = "Invalid RPC port".into();
                }
            }
            if !self.send_status.is_empty() {
                ui.add_space(8.0);
                ui.label(egui::RichText::new(&self.send_status).color(MUTED));
            }
        });
    }

    fn transactions_page(&mut self, ui: &mut egui::Ui) {
        ui.heading(egui::RichText::new("Transactions").size(28.0).strong());
        ui.label(egui::RichText::new("Recent wallet activity").color(MUTED));
        ui.add_space(16.0);
        card(ui, "Recent transactions", |ui| {
            if ui.button("Refresh").clicked() {
                if let Ok(port) = self.rpc_port.trim().parse::<u16>() {
                    match fetch_transactions(self.rpc_host.trim(), port, self.rpc_user.trim(), &self.rpc_pass, 20) {
                        Ok(txs) => { self.txs = txs; self.tx_status.clear(); }
                        Err(e) => { self.tx_status = format!("Error: {}", e); }
                    }
                }
            }
            if !self.tx_status.is_empty() {
                ui.label(egui::RichText::new(&self.tx_status).color(MUTED));
            }
            ui.add_space(8.0);
            if self.txs.is_empty() {
                ui.label(egui::RichText::new("No transactions loaded. Click Refresh.").color(MUTED));
            } else {
                for tx in &self.txs {
                    ui.separator();
                    ui.horizontal(|ui| {
                        ui.label(egui::RichText::new(&tx.category).strong());
                        ui.label(format!("{:+.8} UNIFY", tx.amount));
                        ui.label(egui::RichText::new(format!("{} conf", tx.confirmations)).color(MUTED));
                    });
                    if !tx.address.is_empty() {
                        ui.label(egui::RichText::new(&tx.address).small().color(MUTED));
                    }
                    let short = if tx.txid.len() > 16 { format!("{}...", &tx.txid[..16]) } else { tx.txid.clone() };
                    ui.horizontal(|ui| {
                        ui.label(egui::RichText::new(short).small().color(MUTED));
                        if ui.small_button("Copy txid").clicked() {
                            ui.output_mut(|o| o.copied_text = tx.txid.clone());
                        }
                    });
                }
            }
        });
    }

    fn receive(&mut self, ui: &mut egui::Ui) {
        ui.heading(egui::RichText::new("Receive").size(28.0).strong());
        ui.label(egui::RichText::new("Node wallet receive addresses").color(MUTED));
        ui.add_space(16.0);
        card(ui, "Receive addresses", |ui| {
            ui.horizontal(|ui| {
                if ui.button("Refresh").clicked() {
                    if let Ok(port) = self.rpc_port.trim().parse::<u16>() {
                        match list_receive_addresses(self.rpc_host.trim(), port, self.rpc_user.trim(), &self.rpc_pass) {
                            Ok(addrs) => { self.receive_addresses = addrs; self.receive_status.clear(); }
                            Err(e) => { self.receive_status = format!("Error: {}", e); }
                        }
                    }
                }
                if ui.button("New address").clicked() {
                    if let Ok(port) = self.rpc_port.trim().parse::<u16>() {
                        match get_new_address(self.rpc_host.trim(), port, self.rpc_user.trim(), &self.rpc_pass, "") {
                            Ok(a) => { self.receive_status = format!("New address: {}", a); let _ = list_receive_addresses(self.rpc_host.trim(), port, self.rpc_user.trim(), &self.rpc_pass).map(|addrs| self.receive_addresses = addrs); }
                            Err(e) => { self.receive_status = format!("Error: {}", e); }
                        }
                    }
                }
            });
            if !self.receive_status.is_empty() {
                ui.add_space(6.0);
                ui.label(egui::RichText::new(&self.receive_status).color(MUTED));
            }
            ui.add_space(8.0);
            if self.receive_addresses.is_empty() {
                ui.label(egui::RichText::new("No addresses loaded. Click Refresh (node RPC must be connected).").color(MUTED));
            } else {
                for a in &self.receive_addresses {
                    ui.separator();
                    ui.horizontal(|ui| {
                        ui.monospace(a);
                        if ui.small_button("Copy").clicked() {
                            ui.output_mut(|o| o.copied_text = a.clone());
                        }
                    });
                }
            }
        });

    }

    fn settings(&mut self, ui: &mut egui::Ui) {
        ui.heading(egui::RichText::new("Settings").size(28.0).strong());
        ui.label(egui::RichText::new("Wallet and chain details").color(MUTED));
        ui.add_space(16.0);
        card(ui, "Node wallet (wallet.dat)", |ui| {
            ui.label(egui::RichText::new("The Rust GUI uses the C++ node wallet via RPC.").color(MUTED).small());
            kv(ui, "RPC", &format!("{}:{}", self.rpc_host, self.rpc_port));
            if ui.button("Refresh wallet info").clicked() {
                if let Ok(port) = self.rpc_port.trim().parse::<u16>() {
                    match get_wallet_info(self.rpc_host.trim(), port, self.rpc_user.trim(), &self.rpc_pass) {
                        Ok(v) => {
                            let bal = v.get("balance").and_then(|x| x.as_f64()).unwrap_or(0.0);
                            let unlocked = !v.get("locked").and_then(|x| x.as_bool()).unwrap_or(false);
                            let encrypted = v.get("encrypted").and_then(|x| x.as_bool()).unwrap_or(false);
                            self.import_status = format!("balance={:.8} encrypted={} unlocked={}", bal, encrypted, unlocked);
                        }
                        Err(e) => { self.import_status = format!("Error: {}", e); }
                    }
                }
            }
        });

        card(ui, "Import private key into node wallet.dat", |ui| {
            ui.label(egui::RichText::new("Imports via RPC (importprivkey). Key is sent to local node RPC only.").color(MUTED).small());
            ui.horizontal(|ui| { ui.label("Label"); ui.add(egui::TextEdit::singleline(&mut self.import_label).desired_width(180.0)); });
            ui.horizontal(|ui| { ui.label("Key"); ui.add(egui::TextEdit::singleline(&mut self.import_key).password(true).desired_width(420.0)); });
            if ui.button("Import to node wallet").clicked() {
                let label = if self.import_label.trim().is_empty() { "imported".to_string() } else { self.import_label.trim().to_string() };
                if let Ok(port) = self.rpc_port.trim().parse::<u16>() {
                    match import_privkey(self.rpc_host.trim(), port, self.rpc_user.trim(), &self.rpc_pass, self.import_key.trim(), &label, false) {
                        Ok(msg) => { self.import_status = msg; self.import_key.clear(); }
                        Err(e) => { self.import_status = format!("Import failed: {}", e); }
                    }
                }
            }
            if !self.import_status.is_empty() {
                ui.label(egui::RichText::new(&self.import_status).color(MUTED).small());
            }
        });

        card(ui, "Export private key", |ui| {
            ui.label(
                egui::RichText::new(
                    "Exports a private key from the node wallet via RPC (dumpprivkey). Handle it carefully.",
                )
                .color(MUTED)
                .small(),
            );
            ui.horizontal(|ui| {
                ui.label("Address");
                ui.add(egui::TextEdit::singleline(&mut self.export_address).desired_width(420.0));
            });
            ui.horizontal(|ui| {
                if ui.button("Export private key").clicked() {
                    if let Ok(port) = self.rpc_port.trim().parse::<u16>() {
                        match dump_privkey(
                            self.rpc_host.trim(),
                            port,
                            self.rpc_user.trim(),
                            &self.rpc_pass,
                            self.export_address.trim(),
                        ) {
                            Ok(key) => {
                                self.export_result = key;
                                self.export_revealed = false;
                            }
                            Err(e) => {
                                self.export_result = format!("Error: {}", e);
                                self.export_revealed = true;
                            }
                        }
                    } else {
                        self.export_result = "Invalid RPC port".into();
                        self.export_revealed = true;
                    }
                }
                if !self.export_result.is_empty() && !self.export_result.starts_with("Error:") {
                    let label = if self.export_revealed { "Hide" } else { "Reveal" };
                    if ui.button(label).clicked() {
                        self.export_revealed = !self.export_revealed;
                    }
                    if ui.button("Copy").clicked() {
                        ui.output_mut(|o| o.copied_text = self.export_result.clone());
                    }
                }
            });
            if !self.export_result.is_empty() {
                ui.add_space(6.0);
                let mut shown = if self.export_revealed || self.export_result.starts_with("Error:") {
                    self.export_result.clone()
                } else {
                    "•".repeat(self.export_result.chars().count().min(64))
                };
                ui.add(egui::TextEdit::singleline(&mut shown).desired_width(420.0).interactive(false));
                ui.label(
                    egui::RichText::new("Anyone with this key can spend the funds for this address.")
                        .color(egui::Color32::from_rgb(245, 158, 11))
                        .small(),
                );
            }
        });

        card(ui, "Backup wallet", |ui| {
            ui.label(
                egui::RichText::new("Creates a backup of the node wallet.dat via RPC (backupwallet).")
                    .color(MUTED)
                    .small(),
            );
            ui.horizontal(|ui| {
                ui.label("Destination");
                ui.add(egui::TextEdit::singleline(&mut self.backup_path).desired_width(420.0));
            });
            if ui.button("Backup wallet").clicked() {
                if let Ok(port) = self.rpc_port.trim().parse::<u16>() {
                    match backup_wallet(
                        self.rpc_host.trim(),
                        port,
                        self.rpc_user.trim(),
                        &self.rpc_pass,
                        self.backup_path.trim(),
                    ) {
                        Ok(msg) => {
                            self.backup_status = format!("{}: {}", msg, self.backup_path.trim());
                        }
                        Err(e) => {
                            self.backup_status = format!("Backup failed: {}", e);
                        }
                    }
                } else {
                    self.backup_status = "Invalid RPC port".into();
                }
            }
            if !self.backup_status.is_empty() {
                ui.add_space(6.0);
                ui.label(egui::RichText::new(&self.backup_status).color(MUTED).small());
            }
        });

        card(ui, "Chain", |ui| {
            let gh = genesis_hash().to_string();
            kv(ui, "Genesis hash", &gh);
            kv(ui, "Premine", "2,100,000 UNIFY (2% owner + 8% rewards/giveaway)");
            kv(ui, "Network", "UNIFY own-genesis (WIP)");
        });
        card(ui, "About", |ui| {
            ui.label("UNIFY Rust desktop wallet (egui) + C++ node backend.");
            ui.label("New-genesis chain. Android app remains the official Kotlin release.");
        });
    }
}

fn encode_hash160_hex(hex: &str) -> Option<String> {
    let bytes = hex_decode(hex.trim())?;
    if bytes.len() != 20 {
        return None;
    }
    let mut hash = [0u8; 20];
    hash.copy_from_slice(&bytes);
    Some(encode_address(AddressKind::PubKey, &hash, false))
}

fn hex_decode(s: &str) -> Option<Vec<u8>> {
    if !s.len().is_multiple_of(2) {
        return None;
    }
    let mut out = Vec::with_capacity(s.len() / 2);
    let bytes = s.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        let hi = (bytes[i] as char).to_digit(16)?;
        let lo = (bytes[i + 1] as char).to_digit(16)?;
        out.push(((hi << 4) | lo) as u8);
        i += 2;
    }
    Some(out)
}

fn hex_encode(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

impl eframe::App for UnifyGui {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        // pull latest status from background poller
        if let Ok(s) = self.shared_status.lock() {
            self.node_status = s.clone();
        }
        // keep config in sync and nudge refresh periodically
        if self.last_refresh.elapsed() > std::time::Duration::from_secs(10) {
            self.sync_rpc_config();
            self.refresh_requested.store(true, Ordering::SeqCst);
            self.last_refresh = std::time::Instant::now();
        }
        ctx.request_repaint_after(std::time::Duration::from_secs(2));

        egui::TopBottomPanel::top("topbar").show(ctx, |ui| {
            ui.add_space(6.0);
            ui.horizontal(|ui| {
                let texture = self.logo.get_or_insert_with(|| {
                    let img = image::load_from_memory(LOGO_BYTES).expect("bundled logo png decodes");
                    let rgba = img.to_rgba8();
                    let (w, h) = rgba.dimensions();
                    let color = egui::ColorImage::from_rgba_unmultiplied([w as usize, h as usize], &rgba.into_raw());
                    ctx.load_texture("unify-logo", color, egui::TextureOptions::LINEAR)
                });
                let (rect, _) = ui.allocate_exact_size(egui::vec2(32.0, 32.0), egui::Sense::hover());
                ui.painter().image(texture.id(), rect, egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)), egui::Color32::WHITE);
                ui.add_space(6.0);
                ui.label(egui::RichText::new("UNIFY").size(20.0).strong().color(ACCENT_LIGHT));
                ui.label(egui::RichText::new("Wallet").size(20.0).color(MUTED));

                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    let (label, color) = if self.node_status.ok {
                        ("CONNECTED", egui::Color32::from_rgb(34, 197, 94))
                    } else {
                        ("OFFLINE", egui::Color32::from_rgb(245, 158, 11))
                    };
                    ui.label(egui::RichText::new(label).color(color).strong().small());
                    ui.label(egui::RichText::new(format!("Blocks {}", if self.node_status.ok { self.node_status.blocks.to_string() } else { "-".into() })).color(MUTED).small());
                    if ui.small_button("Refresh").clicked() { self.refresh_node_status(); self.last_refresh = std::time::Instant::now(); }
                });
            });
            ui.add_space(6.0);
        });

        egui::SidePanel::left("nav")
            .default_width(180.0)
            .resizable(false)
            .show(ctx, |ui| {
                ui.add_space(10.0);
                let tabs = [
                    (Tab::Overview, "Overview"),
                    (Tab::Send, "Send"),
                    (Tab::Receive, "Receive"),
                    (Tab::Transactions, "Transactions"),
                    (Tab::Network, "Network"),
                    (Tab::Settings, "Settings"),
                ];
                for (tab, label) in tabs {
                    let selected = self.tab == tab;
                    let text = if selected { egui::RichText::new(label).strong().color(ACCENT_LIGHT) } else { egui::RichText::new(label).color(egui::Color32::from_rgb(220,220,225)) };
                    if ui.add_sized([160.0, 28.0], egui::SelectableLabel::new(selected, text)).clicked() {
                        self.tab = tab;
                    }
                }
                ui.add_space(20.0);
                ui.separator();
                ui.add_space(8.0);
                ui.label(egui::RichText::new("UNIFY new-genesis").color(MUTED).small());
                ui.label(egui::RichText::new("C++ node + Rust GUI").color(MUTED).small());
            });

        egui::CentralPanel::default().show(ctx, |ui| {
            egui::ScrollArea::vertical().show(ui, |ui| {
                ui.add_space(4.0);
                match self.tab {
                    Tab::Overview => self.overview(ui),
                    Tab::Send => self.send_page(ui),
                    Tab::Receive => self.receive(ui),
                    Tab::Transactions => self.transactions_page(ui),
                    Tab::Network => self.network(ui),
                    Tab::Settings => self.settings(ui),
                }
            });
        });
    }
}

fn main() -> eframe::Result {
    let mut visuals = egui::Visuals::dark();
    visuals.panel_fill = egui::Color32::from_rgb(15, 23, 42);
    visuals.selection.bg_fill = ACCENT;

    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_inner_size([1100.0, 720.0])
            .with_title("Unify — Rust Testing Port"),
        ..Default::default()
    };
    eframe::run_native(
        "Unify Rust Testing Port",
        options,
        Box::new(move |cc| {
            cc.egui_ctx.set_visuals(visuals.clone());
            Ok(Box::new(UnifyGui::default()))
        }),
    )
}
