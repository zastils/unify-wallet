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

#[derive(Clone, Copy, PartialEq, Eq)]
enum Tab {
    Overview,
    Blocks,
    Addresses,
    About,
}

struct UnifyGui {
    logo: Option<egui::TextureHandle>,
    tab: Tab,
    hash160_hex: String,
    encoded: Option<String>,
    address_input: String,
    decoded: Option<String>,
}

impl Default for UnifyGui {
    fn default() -> Self {
        Self {
            logo: None,
            tab: Tab::Overview,
            hash160_hex: "0000000000000000000000000000000000000000".to_string(),
            encoded: None,
            address_input: String::new(),
            decoded: None,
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
        ui.heading(egui::RichText::new("Overview").size(26.0).strong());
        ui.label(
            egui::RichText::new("Unify Rust testing port — read-only dashboard over library data.")
                .color(MUTED),
        );
        ui.add_space(16.0);

        ui.columns(4, |cols| {
            for (i, (label, value)) in [
                ("Balance", "0.00 UNIFY"),
                ("Stake", "0.00 UNIFY"),
                ("Unconfirmed", "0.00 UNIFY"),
                ("Total", "0.00 UNIFY"),
            ]
            .iter()
            .enumerate()
            {
                card(&mut cols[i], label, |ui| {
                    ui.label(egui::RichText::new(*value).size(20.0).strong());
                });
            }
        });

        card(ui, "Network", |ui| {
            kv(ui, "Status", "Out of sync (testing port, no networking)");
            kv(ui, "Connections", "0");
            kv(ui, "Blocks", "0");
            let gh = genesis_hash().to_string();
            kv(
                ui,
                "Genesis hash",
                &format!("{}...{}", &gh[..16], &gh[gh.len() - 8..]),
            );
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

    fn blocks(&mut self, ui: &mut egui::Ui) {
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

    fn addresses(&mut self, ui: &mut egui::Ui) {
        ui.heading(egui::RichText::new("Addresses").size(26.0).strong());
        ui.label(
            egui::RichText::new(
                "Base58Check encoding (mainnet PUBKEY_ADDRESS=68 decimal version prefix).",
            )
            .color(MUTED),
        );
        ui.add_space(16.0);

        card(ui, "Encode hash160 to address", |ui| {
            ui.label("Hash160 (40 hex chars):");
            ui.text_edit_singleline(&mut self.hash160_hex);
            ui.add_space(6.0);
            if ui.button("Encode").clicked() {
                self.encoded = encode_hash160_hex(&self.hash160_hex);
            }
            if let Some(addr) = &self.encoded {
                ui.label(egui::RichText::new(addr).monospace().color(ACCENT));
            } else {
                ui.label(
                    egui::RichText::new("Enter a valid 40-char hex hash160, then Encode.")
                        .color(MUTED),
                );
            }
        });

        card(ui, "Decode address to hash160", |ui| {
            ui.label("Address:");
            ui.text_edit_singleline(&mut self.address_input);
            ui.add_space(6.0);
            if ui.button("Decode").clicked() {
                self.decoded = match decode_address(self.address_input.trim(), false) {
                    Some((kind, hash)) => Some(format!(
                        "{} {}",
                        match kind {
                            AddressKind::PubKey => "PUBKEY",
                            AddressKind::Script => "SCRIPT",
                        },
                        hex_encode(&hash)
                    )),
                    None => Some("Invalid address for mainnet".to_string()),
                };
            }
            if let Some(out) = &self.decoded {
                ui.label(egui::RichText::new(out).monospace());
            }
        });
    }

    fn about(&mut self, ui: &mut egui::Ui) {
        ui.heading(egui::RichText::new("About").size(26.0).strong());
        ui.add_space(12.0);
        card(ui, "Unify Rust testing port", |ui| {
            ui.label(
                "Incomplete differential-testing port of the original Unify 1.3.0.5 codebase.",
            );
            ui.label("Not a wallet, not consensus-compatible, no networking, signing-for-spend, or chain sync.");
            ui.label("Original Unify remains unmodified. For the runnable wallet, use the original C++ Qt build (../unify-app).");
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
                    (Tab::Blocks, "Blocks & Checkpoints"),
                    (Tab::Addresses, "Addresses"),
                    (Tab::About, "About"),
                ] {
                    if ui.selectable_label(self.tab == tab, label).clicked() {
                        self.tab = tab;
                    }
                }
                ui.add_space(16.0);
                ui.label(
                    egui::RichText::new("Testing port —\nnot a wallet")
                        .color(MUTED)
                        .small(),
                );
            });

        egui::CentralPanel::default().show(ctx, |ui| match self.tab {
            Tab::Overview => self.overview(ui),
            Tab::Blocks => self.blocks(ui),
            Tab::Addresses => self.addresses(ui),
            Tab::About => self.about(ui),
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
