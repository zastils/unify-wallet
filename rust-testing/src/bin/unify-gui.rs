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
    get_staking_info, get_wallet_info, import_privkey, list_receive_addresses, rpc_console,
    send_to_address, NodeStatus, TxEntry,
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
    Console,
    Settings,
}

#[derive(Clone, Debug)]
struct RpcConfig {
    host: String,
    port: String,
    user: String,
    pass: String,
}

type LabelAddr = (String, String);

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
    receive_addresses: Vec<LabelAddr>,
    receive_status: String,
    staking_status: String,
    last_refresh: std::time::Instant,
    shared_status: Arc<Mutex<NodeStatus>>,
    shared_rpc: Arc<Mutex<RpcConfig>>,
    refresh_requested: Arc<AtomicBool>,
    console_input: String,
    console_output: String,
    address_book: Vec<(String, String)>,
    new_book_label: String,
    new_book_address: String,
    txs_auto_loaded: bool,
    selected_tx: Option<TxEntry>,
    shared_txs: Arc<Mutex<Vec<TxEntry>>>,
    tx_loading: Arc<AtomicBool>,
    last_tx_refresh: std::time::Instant,
    receive_loaded: bool,
    receive_loading: Arc<AtomicBool>,
    shared_receive: Arc<Mutex<Vec<LabelAddr>>>,
    show_new_addr_dialog: bool,
    new_addr_label: String,
    show_book_picker: bool,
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
            console_input: String::new(),
            console_output: String::new(),
            address_book: load_address_book(),
            new_book_label: String::new(),
            new_book_address: String::new(),
            txs_auto_loaded: false,
            selected_tx: None,
            shared_txs: Arc::new(Mutex::new(Vec::new())),
            tx_loading: Arc::new(AtomicBool::new(false)),
            last_tx_refresh: std::time::Instant::now() - std::time::Duration::from_secs(60),
            receive_loaded: false,
            receive_loading: Arc::new(AtomicBool::new(false)),
            shared_receive: Arc::new(Mutex::new(Vec::new())),
            show_new_addr_dialog: false,
            new_addr_label: String::new(),
            show_book_picker: false,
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
        ui.heading(egui::RichText::new("Overview").size(28.0).strong());
        ui.add_space(14.0);

        let bal = if self.node_status.ok { fmt_unify(self.node_status.balance) } else { "—".to_string() };
        let unconfirmed = if self.node_status.ok { fmt_unify(self.node_status.unconfirmed) } else { "—".to_string() };
        let stake = if self.node_status.ok { fmt_unify(self.node_status.stake) } else { "—".to_string() };
        let total_val = if self.node_status.ok { self.node_status.balance + self.node_status.unconfirmed + self.node_status.stake } else { 0.0 };
        let total = if self.node_status.ok { fmt_unify(total_val) } else { "—".to_string() };

        card(ui, "Balance", |ui| {
            amount_row(ui, "Balance", &format!("{} UNIFY", bal), egui::Color32::WHITE);
            ui.add_space(8.0);
            amount_row(ui, "Unconfirmed", &format!("{} UNIFY", unconfirmed), egui::Color32::from_rgb(245, 158, 11));
            ui.add_space(8.0);
            amount_row(ui, "Stake", &format!("{} UNIFY", stake), MUTED);
            ui.add_space(8.0);
            amount_row(ui, "Total", &format!("{} UNIFY", total), egui::Color32::WHITE);
        });

        ui.add_space(4.0);
        ui.label(egui::RichText::new("Recent transactions").size(18.0).strong());
        ui.add_space(8.0);
        if self.txs.is_empty() {
            ui.label(egui::RichText::new("No transactions yet").color(MUTED));
        } else {
            let mut clicked: Option<TxEntry> = None;
            for tx in self.txs.iter().take(5) {
                let incoming = tx.amount >= 0.0;
                let arrow = if incoming { "↓" } else { "↑" };
                let arrow_color = if incoming { egui::Color32::from_rgb(34, 197, 94) } else { egui::Color32::from_rgb(239, 68, 68) };
                let amount = format!("{:+.8} UNIFY", tx.amount);
                let meta = if tx.time > 0 {
                    format!("{} · conf {}", fmt_time(tx.time), tx.confirmations)
                } else {
                    format!("conf {}", tx.confirmations)
                };
                let resp = egui::Frame::none().fill(CARD_BG).rounding(egui::Rounding::same(10.0)).inner_margin(egui::Margin::same(12.0)).show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.horizontal(|ui| {
                        ui.label(egui::RichText::new(arrow).size(20.0).color(arrow_color).strong());
                        ui.add_space(8.0);
                        ui.vertical(|ui| {
                            ui.label(egui::RichText::new(amount).strong());
                            ui.label(egui::RichText::new(meta).small().color(MUTED));
                        });
                    });
                }).response.interact(egui::Sense::click());
                if resp.clicked() { clicked = Some(tx.clone()); }
                if resp.hovered() { ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand); }
                ui.add_space(6.0);
            }
            if let Some(tx) = clicked { self.selected_tx = Some(tx); }
        }
        if let Some(tx) = self.selected_tx.clone() {
            let mut open = true;
            egui::Window::new("Transaction details").open(&mut open).collapsible(false).resizable(false).show(ui.ctx(), |ui| {
                kv(ui, "Category", &tx.category);
                kv(ui, "Amount", &format!("{:+.8} UNIFY", tx.amount));
                kv(ui, "Confirmations", &tx.confirmations.to_string());
                if !tx.address.is_empty() { kv(ui, "Address", &tx.address); }
                if tx.time > 0 { kv(ui, "Time", &fmt_time(tx.time)); }
                ui.add_space(6.0);
                ui.label(egui::RichText::new("TxID").color(MUTED));
                ui.monospace(&tx.txid);
                if ui.small_button("Copy txid").clicked() {
                    ui.output_mut(|o| o.copied_text = tx.txid.clone());
                }
            });
            if !open { self.selected_tx = None; }
        }
    }

    fn network(&mut self, ui: &mut egui::Ui) {
        ui.heading(egui::RichText::new("Network").size(28.0).strong());
        ui.label(egui::RichText::new("Node connection and chain status").color(MUTED));
        ui.add_space(16.0);
        card(ui, "Status", |ui| {
            if self.node_status.ok {
                kv(ui, "Status", "Connected");
                kv(ui, "Connections", &self.node_status.connections.to_string());
                kv(ui, "Blocks", &self.node_status.blocks.to_string());
            } else {
                kv(ui, "Status", "Not connected");
                if !self.node_status.error.is_empty() {
                    ui.label(egui::RichText::new(&format!("Error: {}", self.node_status.error)).color(MUTED).small());
                }
            }
        });


        ui.heading(
            egui::RichText::new("Chain")
                .size(26.0)
                .strong(),
        );
        ui.label(
            egui::RichText::new("New-genesis UNIFY chain (reset5).")
                .color(MUTED),
        );
        ui.add_space(16.0);
        card(ui, "Chain params", |ui| {
            let gh = genesis_hash().to_string();
            kv(ui, "Genesis hash", &gh);
            kv(ui, "PoW end", "Block 14 (LAST_POW_BLOCK=14)");
            kv(ui, "PoS start", "Block 15");
            kv(ui, "PoW reward", "0 (premine only)");
            kv(ui, "Premine", "2,100,000 UNIFY");
        });
    }

    fn send_page(&mut self, ui: &mut egui::Ui) {
        ui.heading(egui::RichText::new("Send Coins").size(28.0).strong());
        ui.add_space(16.0);
        card(ui, "Send", |ui| {
            egui::Grid::new("send_grid").num_columns(2).spacing([10.0, 10.0]).show(ui, |ui| {
                ui.label("Pay To:");
                ui.horizontal(|ui| {
                    ui.add(egui::TextEdit::singleline(&mut self.send_address).desired_width(420.0).hint_text("Enter a Unify address"));
                    if ui.button("Address Book").clicked() { self.show_book_picker = true; }
                    if ui.button("Paste").clicked() { self.send_address = ui.output(|o| o.copied_text.clone()); }
                    if ui.button("Clear").clicked() { self.send_address.clear(); self.send_amount.clear(); self.send_status.clear(); }
                });
                ui.end_row();

                ui.label("Amount:");
                ui.horizontal(|ui| {
                    ui.add(egui::TextEdit::singleline(&mut self.send_amount).desired_width(180.0).hint_text("0.00"));
                    ui.label("UNIFY");
                });
                ui.end_row();
            });
            ui.add_space(10.0);
            ui.horizontal(|ui| {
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
                if ui.button("Clear All").clicked() { self.send_address.clear(); self.send_amount.clear(); self.send_status.clear(); }
            });
            if !self.send_status.is_empty() {
                ui.add_space(8.0);
                ui.label(egui::RichText::new(&self.send_status).color(MUTED));
            }
        });

        if self.show_book_picker {
            let mut open = true;
            egui::Window::new("Address Book").open(&mut open).collapsible(false).resizable(true).default_width(520.0).show(ui.ctx(), |ui| {
                if self.address_book.is_empty() {
                    ui.label(egui::RichText::new("No saved addresses yet.").color(MUTED));
                } else {
                    let mut pick: Option<String> = None;
                    egui::Grid::new("book_pick").striped(true).num_columns(2).show(ui, |ui| {
                        ui.label(egui::RichText::new("Label").strong().color(MUTED));
                        ui.label(egui::RichText::new("Address").strong().color(MUTED));
                        ui.end_row();
                        for (label, addr) in &self.address_book {
                            let lbl = if label.is_empty() { "(no label)".to_string() } else { label.clone() };
                            if ui.selectable_label(false, lbl).clicked() { pick = Some(addr.clone()); }
                            if ui.selectable_label(false, addr).clicked() { pick = Some(addr.clone()); }
                            ui.end_row();
                        }
                    });
                    if let Some(a) = pick { self.send_address = a; self.show_book_picker = false; }
                }
            });
            if !open { self.show_book_picker = false; }
        }

        card(ui, "Address Book", |ui| {
            ui.horizontal(|ui| {
                ui.label("Label"); ui.add(egui::TextEdit::singleline(&mut self.new_book_label).desired_width(140.0));
                ui.label("Address"); ui.add(egui::TextEdit::singleline(&mut self.new_book_address).desired_width(320.0));
                if ui.button("Add").clicked() {
                    let a = self.new_book_address.trim().to_string();
                    let l = self.new_book_label.trim().to_string();
                    if !a.is_empty() {
                        self.address_book.retain(|(_,x)| x != &a);
                        self.address_book.push((l, a));
                        save_address_book(&self.address_book);
                        self.new_book_label.clear();
                        self.new_book_address.clear();
                    }
                }
            });
            ui.add_space(8.0);
            if self.address_book.is_empty() {
                ui.label(egui::RichText::new("No saved addresses yet.").color(MUTED));
            } else {
                let mut remove: Option<usize> = None;
                egui::Grid::new("book_grid").striped(true).num_columns(3).show(ui, |ui| {
                    ui.label(egui::RichText::new("Label").strong().color(MUTED));
                    ui.label(egui::RichText::new("Address").strong().color(MUTED));
                    ui.label("");
                    ui.end_row();
                    for (i,(label,addr)) in self.address_book.clone().iter().enumerate() {
                        let lbl = if label.is_empty() { "(no label)".to_string() } else { label.clone() };
                        ui.label(lbl);
                        ui.monospace(addr);
                        ui.horizontal(|ui| {
                            if ui.small_button("Use").clicked() { self.send_address = addr.clone(); }
                            if ui.small_button("Copy").clicked() { ui.output_mut(|o| o.copied_text = addr.clone()); }
                            if ui.small_button("Delete").clicked() { remove = Some(i); }
                        });
                        ui.end_row();
                    }
                });
                if let Some(i) = remove { if i < self.address_book.len() { self.address_book.remove(i); save_address_book(&self.address_book); } }
            }
        });
    }

    fn transactions_page(&mut self, ui: &mut egui::Ui) {
        ui.heading(egui::RichText::new("Transactions").size(28.0).strong());
        ui.label(egui::RichText::new("Recent wallet activity").color(MUTED));
        ui.add_space(16.0);
        card(ui, "Recent transactions", |ui| {
            if !self.tx_status.is_empty() {
                ui.label(egui::RichText::new(&self.tx_status).color(MUTED));
                ui.add_space(8.0);
            }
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
                if ui.button("New Address").clicked() {
                    self.show_new_addr_dialog = true;
                    self.new_addr_label.clear();
                }
            });
            if self.show_new_addr_dialog {
                let mut open = true;
                egui::Window::new("New address").open(&mut open).collapsible(false).resizable(false).show(ui.ctx(), |ui| {
                    ui.label("Label (optional)");
                    ui.add(egui::TextEdit::singleline(&mut self.new_addr_label).desired_width(260.0));
                    ui.add_space(8.0);
                    ui.horizontal(|ui| {
                        if ui.button("Create").clicked() {
                            if let Ok(port) = self.rpc_port.trim().parse::<u16>() {
                                let label = self.new_addr_label.trim().to_string();
                                match get_new_address(self.rpc_host.trim(), port, self.rpc_user.trim(), &self.rpc_pass, &label) {
                                    Ok(a) => {
                                        self.receive_status = format!("New address: {}", a);
                                        self.show_new_addr_dialog = false;
                                        self.new_addr_label.clear();
                                        if let Ok(addrs) = list_receive_addresses(self.rpc_host.trim(), port, self.rpc_user.trim(), &self.rpc_pass) {
                                            if let Ok(mut s) = self.shared_receive.lock() { *s = addrs.clone(); }
                                            self.receive_addresses = addrs;
                                        }
                                    }
                                    Err(e) => { self.receive_status = format!("Error: {}", e); }
                                }
                            }
                        }
                        if ui.button("Cancel").clicked() { self.show_new_addr_dialog = false; }
                    });
                });
                if !open { self.show_new_addr_dialog = false; }
            }
            if !self.receive_status.is_empty() {
                ui.add_space(6.0);
                ui.label(egui::RichText::new(&self.receive_status).color(MUTED));
            }
            ui.add_space(8.0);
            if self.receive_addresses.is_empty() {
                ui.label(egui::RichText::new("No addresses yet. Click New address.").color(MUTED));
            } else {
                egui::Grid::new("recv_grid").striped(true).num_columns(3).min_col_width(120.0).show(ui, |ui| {
                    ui.label(egui::RichText::new("Label").strong().color(MUTED));
                    ui.label(egui::RichText::new("Address").strong().color(MUTED));
                    ui.label(egui::RichText::new("").strong());
                    ui.end_row();
                    for (label, addr) in &self.receive_addresses {
                        let lbl = if label.is_empty() { "(no label)".to_string() } else { label.clone() };
                        ui.label(lbl);
                        ui.monospace(addr);
                        if ui.small_button("Copy").clicked() { ui.output_mut(|o| o.copied_text = addr.clone()); }
                        ui.end_row();
                    }
                });
            }
        });

    }

    fn console_page(&mut self, ui: &mut egui::Ui) {
        ui.heading(egui::RichText::new("Console").size(28.0).strong());
        ui.label(egui::RichText::new("Run node RPC commands (e.g. addnode, getinfo, getpeerinfo)").color(MUTED));
        ui.add_space(16.0);
        card(ui, "Command", |ui| {
            ui.label(egui::RichText::new("Format: <method> [params-json]").color(MUTED).small());
            ui.label(egui::RichText::new("Examples: getinfo | addnode [\"1.2.3.4:28444\",\"add\"] | getblockcount").color(MUTED).small());
            ui.add_space(8.0);
            let mut run = false;
            ui.horizontal(|ui| {
                let resp = ui.add(egui::TextEdit::singleline(&mut self.console_input).desired_width(700.0).hint_text("getinfo"));
                if resp.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) { run = true; }
                if ui.button("Run").clicked() { run = true; }
            });
            if run {
                let line = self.console_input.trim().to_string();
                if !line.is_empty() {
                    let (method, params) = if let Some(i) = line.find(' ') {
                        (&line[..i], line[i+1..].trim().to_string())
                    } else {
                        (line.as_str(), "[]".to_string())
                    };
                    let out = if let Ok(port) = self.rpc_port.trim().parse::<u16>() {
                        match rpc_console(self.rpc_host.trim(), port, self.rpc_user.trim(), &self.rpc_pass, method.trim(), &params) {
                            Ok(v) => v,
                            Err(e) => format!("Error: {}", e),
                        }
                    } else { "Invalid RPC port".to_string() };
                    self.console_output = format!("> {}\n{}\n\n{}", line, out, self.console_output);
                    self.console_input.clear();
                }
            }
            ui.add_space(8.0);
            egui::ScrollArea::vertical().max_height(420.0).show(ui, |ui| {
                ui.add(egui::TextEdit::multiline(&mut self.console_output).font(egui::TextStyle::Monospace).desired_width(f32::INFINITY).desired_rows(18));
            });
        });
    }

    fn settings(&mut self, ui: &mut egui::Ui) {
        ui.heading(egui::RichText::new("Settings").size(28.0).strong());
        ui.label(egui::RichText::new("Wallet and chain details").color(MUTED));
        ui.add_space(16.0);
        card(ui, "Import private key into node wallet.dat", |ui| {
            ui.label(egui::RichText::new("Imports via RPC (importprivkey). Key is sent to local node RPC only.").color(MUTED).small());
            ui.horizontal(|ui| { ui.label("Label (optional)"); ui.add(egui::TextEdit::singleline(&mut self.import_label).desired_width(180.0)); });
            ui.horizontal(|ui| { ui.label("Private key"); ui.add(egui::TextEdit::singleline(&mut self.import_key).password(true).desired_width(420.0)); });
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

fn fmt_unify(v: f64) -> String {
    if v == 0.0 { return "0.00".to_string(); }
    let s = format!("{:.2}", v);
    // add thousands separators
    let parts: Vec<&str> = s.split('.').collect();
    let int_part = parts[0];
    let dec = parts.get(1).copied().unwrap_or("00");
    let neg = int_part.starts_with('-');
    let digits: String = int_part.chars().filter(|c| c.is_ascii_digit()).collect();
    let mut out = String::new();
    for (i, c) in digits.chars().rev().enumerate() {
        if i > 0 && i % 3 == 0 { out.push(','); }
        out.push(c);
    }
    let out: String = out.chars().rev().collect();
    if neg { format!("-{}.{}", out, dec) } else { format!("{}.{}", out, dec) }
}

fn fmt_time(ts: i64) -> String {
    // simple UTC-ish formatting without extra deps
    if ts <= 0 { return String::new(); }
    let secs = ts as u64;
    let days = secs / 86400;
    let time_of_day = secs % 86400;
    let hour = time_of_day / 3600;
    let min = (time_of_day % 3600) / 60;
    // days since epoch to Y-M-D (civil)
    let z = days as i64 + 719468;
    let era = if z >= 0 { z } else { z - 146096 } / 146097;
    let doe = (z - era * 146097) as u64;
    let yoe = (doe - doe/1460 + doe/36524 - doe/146096) / 365;
    let y = yoe as i64 + era * 400;
    let doy = doe - (365*yoe + yoe/4 - yoe/100);
    let mp = (5*doy + 2)/153;
    let d = doy - (153*mp + 2)/5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = y + if m <= 2 { 1 } else { 0 };
    format!("{:04}-{:02}-{:02} {:02}:{:02}", year, m, d, hour, min)
}

fn amount_row(ui: &mut egui::Ui, label: &str, value: &str, value_color: egui::Color32) {
    ui.horizontal(|ui| {
        ui.label(egui::RichText::new(label).color(MUTED));
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            ui.label(egui::RichText::new(value).color(value_color).strong());
        });
    });
}

fn address_book_path() -> std::path::PathBuf {
    let mut p = unify_rust_testing::wallet::default_wallet_path();
    p.set_file_name("addressbook.json");
    p
}

fn load_address_book() -> Vec<(String, String)> {
    let p = address_book_path();
    if let Ok(s) = std::fs::read_to_string(&p) {
        if let Ok(v) = serde_json::from_str::<Vec<serde_json::Value>>(&s) {
            return v.iter().filter_map(|e| {
                Some((e.get("label")?.as_str()?.to_string(), e.get("address")?.as_str()?.to_string()))
            }).collect();
        }
    }
    Vec::new()
}

fn save_address_book(book: &[(String, String)]) {
    let p = address_book_path();
    if let Some(parent) = p.parent() { let _ = std::fs::create_dir_all(parent); }
    let v: Vec<serde_json::Value> = book.iter().map(|(l,a)| serde_json::json!({"label":l,"address":a})).collect();
    let _ = std::fs::write(p, serde_json::to_string_pretty(&v).unwrap_or_else(|_| "[]".into()));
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
        // pull txs loaded in background
        if let Ok(txs) = self.shared_txs.lock() {
            if !txs.is_empty() { self.txs = txs.clone(); }
        }
        if let Ok(addrs) = self.shared_receive.lock() {
            if !addrs.is_empty() { self.receive_addresses = addrs.clone(); }
        }
        // auto-refresh transactions periodically when connected
        if self.node_status.ok && !self.tx_loading.load(Ordering::SeqCst) && self.last_tx_refresh.elapsed() > std::time::Duration::from_secs(15) {
            self.last_tx_refresh = std::time::Instant::now();
            self.tx_loading.store(true, Ordering::SeqCst);
            let host = self.rpc_host.clone();
            let port = self.rpc_port.trim().parse::<u16>().unwrap_or(28455);
            let user = self.rpc_user.clone();
            let pass = self.rpc_pass.clone();
            let shared_txs = Arc::clone(&self.shared_txs);
            let tx_loading = Arc::clone(&self.tx_loading);
            std::thread::spawn(move || {
                if let Ok(txs) = fetch_transactions(&host, port, &user, &pass, 20) {
                    if let Ok(mut s) = shared_txs.lock() { *s = txs; }
                }
                tx_loading.store(false, Ordering::SeqCst);
            });
        }
        // auto-load receive addresses once
        if self.node_status.ok && !self.receive_loaded && !self.receive_loading.load(Ordering::SeqCst) {
            self.receive_loaded = true;
            self.receive_loading.store(true, Ordering::SeqCst);
            let host = self.rpc_host.clone();
            let port = self.rpc_port.trim().parse::<u16>().unwrap_or(28455);
            let user = self.rpc_user.clone();
            let pass = self.rpc_pass.clone();
            let shared_receive = Arc::clone(&self.shared_receive);
            let receive_loading = Arc::clone(&self.receive_loading);
            std::thread::spawn(move || {
                if let Ok(addrs) = list_receive_addresses(&host, port, &user, &pass) {
                    if let Ok(mut s) = shared_receive.lock() { *s = addrs; }
                }
                receive_loading.store(false, Ordering::SeqCst);
            });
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
                    (Tab::Console, "Console"),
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
                ui.label(egui::RichText::new("PoS chain • reset5").color(MUTED).small());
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
                    Tab::Console => self.console_page(ui),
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
            .with_title("Unify Wallet"),
        ..Default::default()
    };
    eframe::run_native(
        "Unify Wallet",
        options,
        Box::new(move |cc| {
            cc.egui_ctx.set_visuals(visuals.clone());
            Ok(Box::new(UnifyGui::default()))
        }),
    )
}
