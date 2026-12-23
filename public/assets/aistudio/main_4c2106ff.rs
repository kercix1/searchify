#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use eframe::egui::{
    self, Color32, Margin, Pos2, RichText, Rounding, Stroke, Vec2, ViewportCommand, WindowLevel,
};
use serde::{Deserialize, Serialize};
use std::{
    fs,
    path::PathBuf,
    sync::{Arc, Mutex},
};
use tray_icon::{
    menu::{Menu, MenuEvent, MenuItem, PredefinedMenuItem, Submenu},
    Icon, TrayIconBuilder,
};

#[derive(Clone, Serialize, Deserialize, PartialEq)]
enum SearchEngine {
    DuckDuckGo,
    DuckDuckGoNoAI,
    Google,
    Brave,
    Startpage,
}

impl SearchEngine {
    fn placeholder(&self) -> &'static str {
        match self {
            SearchEngine::DuckDuckGo => "Search DuckDuckGo...",
            SearchEngine::DuckDuckGoNoAI => "Search DuckDuckGo (No AI)...",
            SearchEngine::Google => "Search Google...",
            SearchEngine::Brave => "Search Brave...",
            SearchEngine::Startpage => "Search Startpage...",
        }
    }

    fn url(&self, encoded: &str) -> String {
        match self {
            SearchEngine::DuckDuckGo => format!("https://duckduckgo.com/?q={}", encoded),
            SearchEngine::DuckDuckGoNoAI => format!("https://noai.duckduckgo.com/?q={}", encoded),
            SearchEngine::Google => format!("https://www.google.com/search?q={}", encoded),
            SearchEngine::Brave => format!("https://search.brave.com/search?q={}", encoded),
            SearchEngine::Startpage => format!("https://www.startpage.com/do/search?q={}", encoded),
        }
    }
}

#[derive(Clone, Serialize, Deserialize)]
struct Settings {
    engine: SearchEngine,
    theme_dark: bool,
    opacity: u8,         // 180..=255
    corner_radius: f32,  // 0.0..=26.0
    desktop_only: bool,  // true = AlwaysOnBottom (stays behind open apps)
    locked: bool,        // true = disable dragging
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            engine: SearchEngine::DuckDuckGo,
            theme_dark: true,
            opacity: 255,
            corner_radius: 18.0,
            desktop_only: true,
            locked: false,
        }
    }
}

fn settings_path() -> PathBuf {
    std::env::current_exe()
        .ok()
        .and_then(|p| p.parent().map(|d| d.join("settings.json")))
        .unwrap_or_else(|| PathBuf::from("settings.json"))
}

fn load_settings() -> Settings {
    fs::read_to_string(settings_path())
        .ok()
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or_default()
}

fn save_settings(settings: &Settings) {
    if let Ok(json) = serde_json::to_string_pretty(settings) {
        let _ = fs::write(settings_path(), json);
    }
}

fn create_tray_icon() -> Icon {
    // Simple 16x16 dark rounded square with a light search icon
    let size = 16usize;
    let mut rgba = vec![0u8; size * size * 4];
    for y in 0..size {
        for x in 0..size {
            let idx = (y * size + x) * 4;
            let dx = x as f32 - 7.0;
            let dy = y as f32 - 7.0;
            let dist = (dx * dx + dy * dy).sqrt();
            if dist <= 7.2 {
                rgba[idx] = 28;
                rgba[idx + 1] = 28;
                rgba[idx + 2] = 28;
                rgba[idx + 3] = 255;
                let rdx = x as f32 - 6.5;
                let rdy = y as f32 - 6.5;
                let rdist = (rdx * rdx + rdy * rdy).sqrt();
                if (rdist - 3.2).abs() < 0.9 || (x >= 9 && x <= 11 && y >= 9 && y <= 11 && x == y) {
                    rgba[idx] = 220;
                    rgba[idx + 1] = 220;
                    rgba[idx + 2] = 220;
                }
            }
        }
    }
    Icon::from_rgba(rgba, size as u32, size as u32).expect("Failed to create tray icon")
}

#[cfg(windows)]
fn apply_rounded_window_region(width: i32, height: i32, radius: i32) {
    use windows_sys::Win32::Graphics::Gdi::{CreateRoundRectRgn, SetWindowRgn};
    use windows_sys::Win32::UI::WindowsAndMessaging::FindWindowW;

    let title: Vec<u16> = "DuckDuckGo Widget\0".encode_utf16().collect();
    unsafe {
        let hwnd = FindWindowW(std::ptr::null(), title.as_ptr());
        if hwnd != 0 {
            let r = radius * 2;
            let hrgn = CreateRoundRectRgn(0, 0, width + 1, height + 1, r, r);
            if hrgn != 0 {
                SetWindowRgn(hwnd, hrgn, 1);
            }
        }
    }
}

fn main() -> eframe::Result<()> {
    let settings = load_settings();

    // Build right-click tray menu
    let menu = Menu::new();

    let engine_menu = Submenu::new("Search Engine", true);
    let m_ddg = MenuItem::new("DuckDuckGo", true, None);
    let m_ddg_noai = MenuItem::new("DuckDuckGo (No AI)", true, None);
    let m_google = MenuItem::new("Google", true, None);
    let m_brave = MenuItem::new("Brave Search", true, None);
    let m_startpage = MenuItem::new("Startpage", true, None);
    let _ = engine_menu.append_items(&[&m_ddg, &m_ddg_noai, &m_google, &m_brave, &m_startpage]);

    let appearance_menu = Submenu::new("Appearance", true);
    let m_dark = MenuItem::new("Theme: Dark Charcoal", true, None);
    let m_light = MenuItem::new("Theme: Light", true, None);
    let m_round_pill = MenuItem::new("Corners: Pill (26px)", true, None);
    let m_round_std = MenuItem::new("Corners: Rounded (18px)", true, None);
    let m_round_sq = MenuItem::new("Corners: Soft (8px)", true, None);
    let _ = appearance_menu.append_items(&[
        &m_dark,
        &m_light,
        &PredefinedMenuItem::separator(),
        &m_round_pill,
        &m_round_std,
        &m_round_sq,
    ]);

    let m_desktop_only = MenuItem::new("Toggle: Desktop Only / On Top", true, None);
    let m_lock = MenuItem::new("Toggle: Lock Position", true, None);
    let m_quit = MenuItem::new("Quit", true, None);

    let _ = menu.append_items(&[
        &engine_menu,
        &appearance_menu,
        &PredefinedMenuItem::separator(),
        &m_desktop_only,
        &m_lock,
        &PredefinedMenuItem::separator(),
        &m_quit,
    ]);

    let _tray = TrayIconBuilder::new()
        .with_menu(Box::new(menu))
        .with_tooltip("Search Widget (Right-click for settings)")
        .with_icon(create_tray_icon())
        .build()
        .expect("Failed to build tray icon");

    let shared_ids = Arc::new(Mutex::new((
        m_ddg.id().clone(),
        m_ddg_noai.id().clone(),
        m_google.id().clone(),
        m_brave.id().clone(),
        m_startpage.id().clone(),
        m_dark.id().clone(),
        m_light.id().clone(),
        m_round_pill.id().clone(),
        m_round_std.id().clone(),
        m_round_sq.id().clone(),
        m_desktop_only.id().clone(),
        m_lock.id().clone(),
        m_quit.id().clone(),
    )));

    let initial_level = if settings.desktop_only {
        WindowLevel::AlwaysOnBottom
    } else {
        WindowLevel::AlwaysOnTop
    };

    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_inner_size([360.0, 52.0])
            .with_decorations(false)
            .with_transparent(true)
            .with_resizable(false)
            .with_taskbar(false)
            .with_window_level(initial_level),
        ..Default::default()
    };

    eframe::run_native(
        "DuckDuckGo Widget",
        options,
        Box::new(move |_cc| {
            Ok(Box::new(SearchWidget {
                query: String::new(),
                settings,
                region_applied: false,
                ids: shared_ids,
            }))
        }),
    )
}

struct SearchWidget {
    query: String,
    settings: Settings,
    region_applied: bool,
    ids: Arc<
        Mutex<(
            tray_icon::menu::MenuId,
            tray_icon::menu::MenuId,
            tray_icon::menu::MenuId,
            tray_icon::menu::MenuId,
            tray_icon::menu::MenuId,
            tray_icon::menu::MenuId,
            tray_icon::menu::MenuId,
            tray_icon::menu::MenuId,
            tray_icon::menu::MenuId,
            tray_icon::menu::MenuId,
            tray_icon::menu::MenuId,
            tray_icon::menu::MenuId,
            tray_icon::menu::MenuId,
        )>,
    >,
}

impl SearchWidget {
    fn submit_search(&mut self) {
        let trimmed = self.query.trim();
        if !trimmed.is_empty() {
            let encoded = urlencoding::encode(trimmed);
            let url = self.settings.engine.url(&encoded);
            let _ = open::that(url);
            self.query.clear();
        }
    }

    fn handle_tray_events(&mut self, ctx: &egui::Context) {
        let ids = self.ids.lock().unwrap().clone();
        while let Ok(event) = MenuEvent::receiver().try_recv() {
            let mut changed = false;
            if event.id == ids.0 {
                self.settings.engine = SearchEngine::DuckDuckGo;
                changed = true;
            } else if event.id == ids.1 {
                self.settings.engine = SearchEngine::DuckDuckGoNoAI;
                changed = true;
            } else if event.id == ids.2 {
                self.settings.engine = SearchEngine::Google;
                changed = true;
            } else if event.id == ids.3 {
                self.settings.engine = SearchEngine::Brave;
                changed = true;
            } else if event.id == ids.4 {
                self.settings.engine = SearchEngine::Startpage;
                changed = true;
            } else if event.id == ids.5 {
                self.settings.theme_dark = true;
                changed = true;
            } else if event.id == ids.6 {
                self.settings.theme_dark = false;
                changed = true;
            } else if event.id == ids.7 {
                self.settings.corner_radius = 26.0;
                self.region_applied = false;
                changed = true;
            } else if event.id == ids.8 {
                self.settings.corner_radius = 18.0;
                self.region_applied = false;
                changed = true;
            } else if event.id == ids.9 {
                self.settings.corner_radius = 8.0;
                self.region_applied = false;
                changed = true;
            } else if event.id == ids.10 {
                self.settings.desktop_only = !self.settings.desktop_only;
                let level = if self.settings.desktop_only {
                    WindowLevel::AlwaysOnBottom
                } else {
                    WindowLevel::AlwaysOnTop
                };
                ctx.send_viewport_cmd(ViewportCommand::WindowLevel(level));
                changed = true;
            } else if event.id == ids.11 {
                self.settings.locked = !self.settings.locked;
                changed = true;
            } else if event.id == ids.12 {
                ctx.send_viewport_cmd(ViewportCommand::Close);
            }

            if changed {
                save_settings(&self.settings);
                ctx.request_repaint();
            }
        }
    }
}

impl eframe::App for SearchWidget {
    fn clear_color(&self, _visuals: &egui::Visuals) -> [f32; 4] {
        egui::Rgba::TRANSPARENT.to_array()
    }

    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.handle_tray_events(ctx);

        // Apply crisp Windows rounded-corner mask so no white/square corner artifacts appear
        #[cfg(windows)]
        if !self.region_applied {
            let ppp = ctx.pixels_per_point();
            apply_rounded_window_region(
                (360.0 * ppp) as i32,
                (52.0 * ppp) as i32,
                (self.settings.corner_radius * ppp) as i32,
            );
            self.region_applied = true;
        }

        let (bg, text_col, hint_col) = if self.settings.theme_dark {
            (
                Color32::from_rgba_unmultiplied(28, 28, 28, self.settings.opacity),
                Color32::from_rgb(235, 235, 235),
                Color32::from_rgb(165, 165, 165),
            )
        } else {
            (
                Color32::from_rgba_unmultiplied(245, 245, 247, self.settings.opacity),
                Color32::from_rgb(25, 25, 25),
                Color32::from_rgb(110, 110, 115),
            )
        };

        let pill_frame = egui::Frame::none()
            .fill(bg)
            .rounding(Rounding::same(self.settings.corner_radius))
            .inner_margin(Margin::symmetric(16.0, 0.0))
            .stroke(Stroke::NONE);

        egui::CentralPanel::default()
            .frame(pill_frame)
            .show(ctx, |ui| {
                if !self.settings.locked {
                    let drag_resp = ui.interact(
                        ui.max_rect(),
                        ui.id().with("drag"),
                        egui::Sense::click_and_drag(),
                    );
                    if drag_resp.drag_started() {
                        ctx.send_viewport_cmd(ViewportCommand::StartDrag);
                    }
                }

                ui.horizontal_centered(|ui| {
                    ui.spacing_mut().item_spacing = Vec2::new(10.0, 0.0);

                    // Clean vector magnifying glass icon (no missing-font box)
                    let (icon_rect, _) =
                        ui.allocate_exact_size(Vec2::new(18.0, 18.0), egui::Sense::hover());
                    let center = icon_rect.center() - Vec2::new(1.5, 1.5);
                    ui.painter()
                        .circle_stroke(center, 5.5, Stroke::new(1.7_f32, hint_col));
                    ui.painter().line_segment(
                        [center + Vec2::new(4.0, 4.0), center + Vec2::new(7.5, 7.5)],
                        Stroke::new(1.7_f32, hint_col),
                    );

                    // Search text box
                    let text_edit = egui::TextEdit::singleline(&mut self.query)
                        .hint_text(
                            RichText::new(self.settings.engine.placeholder())
                                .size(17.0)
                                .color(hint_col),
                        )
                        .font(egui::FontId::proportional(17.0))
                        .text_color(text_col)
                        .frame(false)
                        .desired_width(256.0);

                    let response = ui.add(text_edit);
                    if response.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) {
                        self.submit_search();
                        response.request_focus();
                    }

                    // Clean vector return arrow (replaces the buggy square)
                    let (arrow_rect, arrow_resp) =
                        ui.allocate_exact_size(Vec2::new(18.0, 18.0), egui::Sense::click());
                    let c = arrow_rect.center();
                    let st = Stroke::new(1.6_f32, hint_col);
                    let p = ui.painter();
                    p.line_segment(
                        [Pos2::new(c.x + 5.0, c.y - 4.0), Pos2::new(c.x + 5.0, c.y + 2.0)],
                        st,
                    );
                    p.line_segment(
                        [Pos2::new(c.x + 5.0, c.y + 2.0), Pos2::new(c.x - 5.0, c.y + 2.0)],
                        st,
                    );
                    p.line_segment(
                        [Pos2::new(c.x - 5.0, c.y + 2.0), Pos2::new(c.x - 1.5, c.y - 1.5)],
                        st,
                    );
                    p.line_segment(
                        [Pos2::new(c.x - 5.0, c.y + 2.0), Pos2::new(c.x - 1.5, c.y + 5.5)],
                        st,
                    );

                    if arrow_resp.clicked() {
                        self.submit_search();
                    }
                });
            });

        // Keep tray menu responsive even when the widget isn't focused
        ctx.request_repaint_after(std::time::Duration::from_millis(120));
    }
}