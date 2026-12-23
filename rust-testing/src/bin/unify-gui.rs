//! Modern GUI for the Unify Rust *testing* port.
//!
//! This is **not** the Unify wallet and cannot send/receive coins. It is a
//! read-only dashboard over the testing library: original constants,
//! hardened checkpoints, difficulty, and Base58 address encoding/decoding.
//! For the runnable wallet use the original C++ Qt build in
//! `../unify-app/output/unify-qt`.

use unify_rust_testing::base58::{decode_address, encode_address, AddressKind};
use unify_rust_testing::checkpoint::{genesis_hash, HARD_CHECKPOINTS};
use unify_rust_testing::difficulty::proof_of_work_limit_compact;
use unify_rust_testing::serialize::{
    CLIENT_VERSION, POW_CLIENT_VERSION, POW_PROTOCOL_VERSION, PROTOCOL_VERSION,
};
use unify_rust_testing::wallet::{default_wallet_path, load_wallet, WalletFile};
use unify_rust_testing::rpc::{fetch_status, fetch_transactions, get_new_address, get_staking_info, list_receive_addresses, send_to_address, NodeStatus, TxEntry};

#[derive(Clone, Copy, PartialEq, Eq)]
enum Tab {
    Overview,
    Send,
    Receive,
    Transactions,
    Network,
    Settings,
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
}

impl Default for UnifyGui {
    fn default() -> Self {
        let path = default_wallet_path();
        let wallet = load_wallet(&path).unwrap_or_default();
        let mut g = Self {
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
        };
        g.refresh_node_status();
        g
    }
}

impl UnifyGui {
    fn refresh_node_status(&mut self) {
        if let Ok(port) = self.rpc_port.trim().parse::<u16>() {
            self.node_status = fetch_status(self.rpc_host.trim(), port, self.rpc_user.trim(), &self.rpc_pass);
        } else {
            self.node_status = NodeStatus { ok: false, error: "bad RPC port".into(), ..Default::default() };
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

impl UnifyGui {
    fn overview(&mut self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            ui.heading(egui::RichText::new("UNIFY").size(30.0).strong().color(ACCENT));
            ui.add_space(8.0);
            ui.label(egui::RichText::new("Wallet").size(20.0).color(MUTED));
        });
        ui.add_space(10.0);

        let bal = if self.node_status.ok { format!("{:.2} UNIFY", self.node_status.balance) } else { "—".to_string() };
        let unconfirmed = if self.node_status.ok { format!("{:.2} UNIFY", self.node_status.unconfirmed) } else { "—".to_string() };
        let stake = if self.node_status.ok { format!("{:.2} UNIFY", self.node_status.stake) } else { "—".to_string() };
        let total_val = if self.node_status.ok { self.node_status.balance + self.node_status.unconfirmed + self.node_status.stake } else { 0.0 };
        let total = if self.node_status.ok { format!("{:.2} UNIFY", total_val) } else { "—".to_string() };

        card(ui, "Balance", |ui| {
            ui.label(egui::RichText::new(bal).size(34.0).strong());
        });

        ui.columns(3, |cols| {
            for (i, (label, value)) in [("Unconfirmed", unconfirmed), ("Stake", stake), ("Total", total)].iter().enumerate() {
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
            if ui.button("Refresh").clicked() { self.refresh_node_status(); }
        });



        card(ui, "Wallet", |ui| {
            ui.horizontal(|ui| {
                kv(ui, "Wallet file", &self.wallet_path);
                if ui.button("Reload").clicked() {
                    if let Ok(w) = load_wallet(std::path::Path::new(&self.wallet_path)) { self.wallet = w; self.import_status = "Reloaded.".into(); }
                }
            });
            if self.wallet.keys.is_empty() {
                ui.label(egui::RichText::new("No keys imported.").color(MUTED));
            } else {
                let mut total: u64 = 0;
                for k in &self.wallet.keys {
                    let amount = unify_rust_testing::own_genesis::premine_for_address(&k.address);
                    total += amount;
                    ui.separator();
                    kv(ui, "Label", &k.label);
                    kv(ui, "Address", &k.address);
                    kv(ui, "Genesis premine", &format!("{} UNIFY", amount as f64 / 100_000_000.0));
                }
                ui.add_space(6.0);
                kv(ui, "Total premine (loaded keys)", &format!("{} UNIFY", total as f64 / 100_000_000.0));
                ui.label(egui::RichText::new("Genesis premine keys loaded locally.").color(MUTED).small());
            }

            ui.add_space(10.0);
            ui.separator();
            ui.add_space(8.0);
            ui.label(egui::RichText::new("Import private key (hex or WIF)").strong());
            ui.horizontal(|ui| {
                ui.label("Label");
                ui.add(egui::TextEdit::singleline(&mut self.import_label).desired_width(180.0));
            });
            ui.horizontal(|ui| {
                ui.label("Key");
                ui.add(egui::TextEdit::singleline(&mut self.import_key).password(true).desired_width(420.0));
            });
            if ui.button("Import & Save").clicked() {
                let label = if self.import_label.trim().is_empty() { "imported-key".to_string() } else { self.import_label.trim().to_string() };
                match unify_rust_testing::wallet::import_key_auto(&mut self.wallet, &label, &self.import_key) {
                    Ok(addr) => {
                        let path = std::path::Path::new(&self.wallet_path);
                        match unify_rust_testing::wallet::save_wallet(path, &self.wallet) {
                            Ok(()) => { self.import_status = format!("Imported {}", addr); self.import_key.clear(); }
                            Err(e) => { self.import_status = format!("Imported but save failed: {}", e); }
                        }
                    }
                    Err(e) => { self.import_status = format!("Import failed: {}", e); }
                }
            }
            if !self.import_status.is_empty() {
                ui.label(egui::RichText::new(&self.import_status).color(MUTED).small());
            }
        });

        card(ui, "Protocol", |ui| {
            kv(ui, "Client version (packed)", &CLIENT_VERSION.to_string());
            kv(ui, "Protocol version", &PROTOCOL_VERSION.to_string());
            kv(
                ui,
                "PoW protocol version",
                &POW_PROTOCOL_VERSION.to_string(),
            );
            kv(ui, "PoW client version", &POW_CLIENT_VERSION.to_string());
            kv(
                ui,
                "nProofOfWorkLimit",
                &format!("{:#010x}", proof_of_work_limit_compact()),
            );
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
                    ui.label(egui::RichText::new(short).small().color(MUTED));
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
                    ui.monospace(a);
                }
            }
        });
        card(ui, "Local imported premine keys (legacy/local)", |ui| {
            if self.wallet.keys.is_empty() {
                ui.label(egui::RichText::new("No local premine keys imported.").color(MUTED));
            } else {
                for k in &self.wallet.keys {
                    ui.separator();
                    kv(ui, "Label", &k.label);
                    ui.horizontal(|ui| { ui.label(egui::RichText::new("Address").color(MUTED)); ui.monospace(&k.address); });
                }
            }
        });
    }

    fn settings(&mut self, ui: &mut egui::Ui) {
        ui.heading(egui::RichText::new("Settings").size(28.0).strong());
        ui.label(egui::RichText::new("Wallet and chain details").color(MUTED));
        ui.add_space(16.0);
        card(ui, "Wallet", |ui| {
            kv(ui, "Wallet file", &self.wallet_path);
            kv(ui, "Keys loaded", &self.wallet.keys.len().to_string());
        });
        card(ui, "Chain", |ui| {
            let gh = genesis_hash().to_string();
            kv(ui, "Genesis hash", &gh);
            kv(ui, "Premine", "2,100,000 UNIFY (2% owner + 8% rewards/giveaway)");
            kv(ui, "Network", "UNIFY own-genesis (WIP)");
        });
        card(ui, "Protocol", |ui| {
            kv(ui, "Client version (packed)", &CLIENT_VERSION.to_string());
            kv(ui, "Protocol version", &PROTOCOL_VERSION.to_string());
            kv(ui, "PoW protocol / PoW client", &format!("{} / {}", POW_PROTOCOL_VERSION, POW_CLIENT_VERSION));
            kv(ui, "PoW limit (compact bits)", &format!("0x{:08x}", proof_of_work_limit_compact()));
        });

        ui.heading(egui::RichText::new("About").size(26.0).strong());
        ui.add_space(12.0);
        card(ui, "Unify Rust testing port", |ui| {
            ui.label(
                "Incomplete differential-testing port of the original Unify 1.3.0.5 codebase.",
            );
            ui.label("UNIFY Rust wallet (WIP). Own-genesis chain. Local premine keys loaded; networking/signing/sync still TODO.");
            ui.label("Original Unify C++ wallet remains available in ../unify-app.");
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
        egui::TopBottomPanel::top("topbar").show(ctx, |ui| {
            ui.horizontal(|ui| {
                let texture = self.logo.get_or_insert_with(|| {
                    let img =
                        image::load_from_memory(LOGO_BYTES).expect("bundled logo png decodes");
                    let rgba = img.to_rgba8();
                    let (w, h) = rgba.dimensions();
                    let color = egui::ColorImage::from_rgba_unmultiplied(
                        [w as usize, h as usize],
                        &rgba.into_raw(),
                    );
                    ctx.load_texture("unify-logo", color, egui::TextureOptions::LINEAR)
                });
                let (rect, _response) =
                    ui.allocate_exact_size(egui::vec2(30.0, 30.0), egui::Sense::hover());
                ui.painter().image(
                    texture.id(),
                    rect,
                    egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)),
                    egui::Color32::WHITE,
                );
                ui.label(
                    egui::RichText::new("UNIFY")
                        .size(18.0)
                        .strong()
                        .color(ACCENT_LIGHT),
                );
                ui.label(egui::RichText::new("Rust Testing Port").size(18.0));
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.label(
                        egui::RichText::new("OUT OF SYNC")
                            .color(egui::Color32::from_rgb(245, 158, 11))
                            .strong(),
                    );
                });
            });
        });

        egui::SidePanel::left("nav")
            .default_width(190.0)
            .resizable(false)
            .show(ctx, |ui| {
                ui.add_space(8.0);
                for (tab, label) in [
                    (Tab::Overview, "Overview"),
                    (Tab::Receive, "Receive"),
                    (Tab::Network, "Network"),
                    (Tab::Settings, "Settings"),
                ] {
                    if ui.selectable_label(self.tab == tab, label).clicked() {
                        self.tab = tab;
                    }
                }
                ui.add_space(16.0);
                ui.label(
                    egui::RichText::new("UNIFY Rust\nWallet (WIP)")
                        .color(MUTED)
                        .small(),
                );
            });

        egui::CentralPanel::default().show(ctx, |ui| match self.tab {
            Tab::Overview => self.overview(ui),
            Tab::Send => self.send_page(ui),
            Tab::Receive => self.receive(ui),
            Tab::Transactions => self.transactions_page(ui),
            Tab::Network => self.network(ui),
            Tab::Settings => self.settings(ui),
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
