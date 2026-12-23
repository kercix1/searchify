#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use eframe::egui::{
    self, Align, Align2, Color32, CursorIcon, FontId, Frame, Layout, Margin, Pos2, Rect, RichText,
    Rounding, ScrollArea, Sense, Stroke, Vec2, ViewportBuilder, ViewportCommand, ViewportId,
    WindowLevel,
};
use serde::{Deserialize, Serialize};
use std::{
    fs,
    path::{Path, PathBuf},
    sync::{
        atomic::{AtomicBool, Ordering},
        Arc, Mutex,
    },
    time::{Duration, Instant},
};
use tray_icon::{
    menu::{Menu, MenuEvent, MenuItem, PredefinedMenuItem},
    Icon, TrayIconBuilder,
};

const APP_NAME: &str = "Searchify";
const SETTINGS_TITLE: &str = "Searchify Settings";
const STARTUP_TASK_NAME: &str = "Searchify";
const STARTUP_REG_VALUE: &str = "Searchify";
const OLD_STARTUP_NAME: &str = "DuckDuckGoWidget";

// Dark settings palette
const SIDEBAR_BG: Color32 = Color32::from_rgb(25, 25, 25);
const CONTENT_BG: Color32 = Color32::from_rgb(33, 33, 33);
const CARD_BG: Color32 = Color32::from_rgb(40, 40, 40);
const CARD_BORDER: Color32 = Color32::from_rgb(56, 56, 56);
const DIVIDER_COL: Color32 = Color32::from_rgb(52, 52, 52);
const INPUT_BG: Color32 = Color32::from_rgb(30, 30, 30);
const INPUT_BORDER: Color32 = Color32::from_rgb(62, 62, 66);
const BTN_SEC_BG: Color32 = Color32::from_rgb(56, 56, 60);
const BTN_SEC_HOVER: Color32 = Color32::from_rgb(72, 72, 76);
const ACCENT_BLUE: Color32 = Color32::from_rgb(10, 132, 255);
const ACCENT_BLUE_HOVER: Color32 = Color32::from_rgb(32, 148, 255);
const TEXT_PRIMARY: Color32 = Color32::from_rgb(238, 238, 240);
const TEXT_MUTED: Color32 = Color32::from_rgb(148, 148, 154);
const TOGGLE_OFF: Color32 = Color32::from_rgb(86, 86, 90);
const DANGER_RED: Color32 = Color32::from_rgb(232, 64, 64);

#[derive(Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
enum SearchEngine {
    DuckDuckGo,
    DuckDuckGoNoAI,
    Google,
    Brave,
    Startpage,
    Custom,
}

impl SearchEngine {
    fn display_name(self) -> &'static str {
        match self {
            SearchEngine::DuckDuckGo => "DuckDuckGo",
            SearchEngine::DuckDuckGoNoAI => "DuckDuckGo (No AI)",
            SearchEngine::Google => "Google",
            SearchEngine::Brave => "Brave Search",
            SearchEngine::Startpage => "Startpage",
            SearchEngine::Custom => "Custom Search Engine",
        }
    }

    fn description(self) -> &'static str {
        match self {
            SearchEngine::DuckDuckGo => "Private web search with instant answers.",
            SearchEngine::DuckDuckGoNoAI => "Classic DuckDuckGo results without AI features.",
            SearchEngine::Google => "Standard Google web search.",
            SearchEngine::Brave => "Independent privacy-first search index.",
            SearchEngine::Startpage => "Google results through a private proxy.",
            SearchEngine::Custom => "Use any search URL with {query} placeholder.",
        }
    }

    fn placeholder(self) -> &'static str {
        match self {
            SearchEngine::DuckDuckGo => "Search DuckDuckGo...",
            SearchEngine::DuckDuckGoNoAI => "Search DuckDuckGo (No AI)...",
            SearchEngine::Google => "Search Google...",
            SearchEngine::Brave => "Search Brave...",
            SearchEngine::Startpage => "Search Startpage...",
            SearchEngine::Custom => "Search...",
        }
    }

    fn url(self, encoded: &str, custom_url: &str) -> String {
        match self {
            SearchEngine::DuckDuckGo => format!("https://duckduckgo.com/?q={}", encoded),
            SearchEngine::DuckDuckGoNoAI => format!("https://noai.duckduckgo.com/?q={}", encoded),
            SearchEngine::Google => format!("https://www.google.com/search?q={}", encoded),
            SearchEngine::Brave => format!("https://search.brave.com/search?q={}", encoded),
            SearchEngine::Startpage => format!("https://www.startpage.com/do/search?q={}", encoded),
            SearchEngine::Custom => {
                let tpl = custom_url.trim();
                if tpl.is_empty() {
                    format!("https://duckduckgo.com/?q={}", encoded)
                } else if tpl.contains("{query}") {
                    tpl.replace("{query}", encoded)
                } else {
                    format!("{}{}", tpl, encoded)
                }
            }
        }
    }

    const ALL: [SearchEngine; 6] = [
        SearchEngine::DuckDuckGo,
        SearchEngine::DuckDuckGoNoAI,
        SearchEngine::Google,
        SearchEngine::Brave,
        SearchEngine::Startpage,
        SearchEngine::Custom,
    ];
}

#[derive(Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
enum ThemePreset {
    DarkCharcoal,
    MidnightOled,
    FrostedSlate,
    Light,
    Custom,
}

impl ThemePreset {
    fn label(self) -> &'static str {
        match self {
            ThemePreset::DarkCharcoal => "Dark Charcoal",
            ThemePreset::MidnightOled => "Midnight OLED",
            ThemePreset::FrostedSlate => "Frosted Slate",
            ThemePreset::Light => "Light",
            ThemePreset::Custom => "Custom Colors",
        }
    }

    const ALL: [ThemePreset; 5] = [
        ThemePreset::DarkCharcoal,
        ThemePreset::MidnightOled,
        ThemePreset::FrostedSlate,
        ThemePreset::Light,
        ThemePreset::Custom,
    ];
}

#[derive(Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
enum WindowLayer {
    DesktopOnly,
    Normal,
    AlwaysOnTop,
}

impl WindowLayer {
    fn label(self) -> &'static str {
        match self {
            WindowLayer::DesktopOnly => "Desktop Only (Behind Apps)",
            WindowLayer::Normal => "Normal Window",
            WindowLayer::AlwaysOnTop => "Always on Top",
        }
    }

    fn description(self) -> &'static str {
        match self {
            WindowLayer::DesktopOnly => "Stays pinned on your desktop behind open windows.",
            WindowLayer::Normal => "Behaves like a regular window when switching apps.",
            WindowLayer::AlwaysOnTop => "Floats above every window for instant access.",
        }
    }

    fn egui_level(self) -> WindowLevel {
        match self {
            WindowLayer::DesktopOnly => WindowLevel::AlwaysOnBottom,
            WindowLayer::Normal => WindowLevel::Normal,
            WindowLayer::AlwaysOnTop => WindowLevel::AlwaysOnTop,
        }
    }

    const ALL: [WindowLayer; 3] = [
        WindowLayer::DesktopOnly,
        WindowLayer::Normal,
        WindowLayer::AlwaysOnTop,
    ];
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum SettingsTab {
    General,
    SearchEngine,
    Appearance,
    Position,
    Advanced,
}

impl SettingsTab {
    fn title(self) -> &'static str {
        match self {
            SettingsTab::General => "General",
            SettingsTab::SearchEngine => "Search Engine",
            SettingsTab::Appearance => "Appearance",
            SettingsTab::Position => "Position & Window",
            SettingsTab::Advanced => "Advanced",
        }
    }

    const ALL: [SettingsTab; 5] = [
        SettingsTab::General,
        SettingsTab::SearchEngine,
        SettingsTab::Appearance,
        SettingsTab::Position,
        SettingsTab::Advanced,
    ];
}

fn default_true() -> bool {
    true
}
fn default_opacity() -> u8 {
    255
}
fn default_radius() -> f32 {
    18.0
}
fn default_width() -> f32 {
    360.0
}
fn default_height() -> f32 {
    52.0
}
fn default_font_size() -> f32 {
    16.5
}
fn default_padding_x() -> f32 {
    16.0
}
fn default_border_width() -> f32 {
    1.0
}
fn default_dpi_scale() -> f32 {
    1.0
}
fn default_sleep_secs() -> u32 {
    15
}
fn default_custom_bg() -> [u8; 3] {
    [28, 28, 30]
}
fn default_custom_text() -> [u8; 3] {
    [238, 238, 240]
}
fn default_custom_hint() -> [u8; 3] {
    [160, 160, 166]
}
fn default_custom_border() -> [u8; 3] {
    [68, 68, 72]
}
fn default_engine() -> SearchEngine {
    SearchEngine::DuckDuckGo
}
fn default_theme() -> ThemePreset {
    ThemePreset::DarkCharcoal
}
fn default_layer() -> WindowLayer {
    WindowLayer::DesktopOnly
}
fn default_custom_engine_url() -> String {
    "https://duckduckgo.com/?q={query}".to_string()
}

#[derive(Clone, Serialize, Deserialize)]
struct Settings {
    #[serde(default = "default_engine")]
    engine: SearchEngine,
    #[serde(default)]
    custom_engine_name: String,
    #[serde(default = "default_custom_engine_url")]
    custom_engine_url: String,

    // Custom search bar placeholder label
    #[serde(default)]
    use_custom_label: bool,
    #[serde(default)]
    custom_label: String,

    // Appearance
    #[serde(default = "default_theme")]
    theme_preset: ThemePreset,
    #[serde(default = "default_custom_bg")]
    custom_bg: [u8; 3],
    #[serde(default = "default_custom_text")]
    custom_text: [u8; 3],
    #[serde(default = "default_custom_hint")]
    custom_hint: [u8; 3],
    #[serde(default = "default_custom_border")]
    custom_border: [u8; 3],
    #[serde(default = "default_opacity")]
    opacity: u8,
    #[serde(default = "default_radius")]
    corner_radius: f32,
    #[serde(default = "default_width")]
    width: f32,
    #[serde(default = "default_height")]
    height: f32,
    #[serde(default = "default_font_size")]
    font_size: f32,
    #[serde(default = "default_padding_x")]
    padding_x: f32,
    #[serde(default)]
    show_border: bool,
    #[serde(default = "default_border_width")]
    border_width: f32,
    #[serde(default = "default_true")]
    show_search_icon: bool,
    #[serde(default = "default_true")]
    show_submit_arrow: bool,

    // Window & Position
    #[serde(default = "default_layer")]
    window_layer: WindowLayer,
    #[serde(default)]
    locked: bool,
    #[serde(default = "default_true")]
    remember_position: bool,
    #[serde(default = "default_true")]
    keep_visible_win_d: bool,
    #[serde(default)]
    pos_x: Option<i32>,
    #[serde(default)]
    pos_y: Option<i32>,
    #[serde(default = "default_dpi_scale")]
    pos_dpi_scale: f32,
    #[serde(default)]
    show_in_taskbar: bool,

    // Startup & Performance
    #[serde(default)]
    launch_at_login: bool,
    #[serde(default = "default_true")]
    fast_startup: bool,
    #[serde(default)]
    admin_startup_priority: bool,
    #[serde(default)]
    high_priority: bool,
    #[serde(default = "default_true")]
    sleep_when_idle: bool,
    #[serde(default = "default_sleep_secs")]
    sleep_after_secs: u32,

    // Search behavior
    #[serde(default = "default_true")]
    clear_after_search: bool,
    #[serde(default = "default_true")]
    refocus_after_search: bool,
    #[serde(default = "default_true")]
    open_direct_urls: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            engine: default_engine(),
            custom_engine_name: String::new(),
            custom_engine_url: default_custom_engine_url(),
            use_custom_label: false,
            custom_label: String::new(),
            theme_preset: default_theme(),
            custom_bg: default_custom_bg(),
            custom_text: default_custom_text(),
            custom_hint: default_custom_hint(),
            custom_border: default_custom_border(),
            opacity: default_opacity(),
            corner_radius: default_radius(),
            width: default_width(),
            height: default_height(),
            font_size: default_font_size(),
            padding_x: default_padding_x(),
            show_border: false,
            border_width: default_border_width(),
            show_search_icon: true,
            show_submit_arrow: true,
            window_layer: default_layer(),
            locked: false,
            remember_position: true,
            keep_visible_win_d: true,
            pos_x: None,
            pos_y: None,
            pos_dpi_scale: default_dpi_scale(),
            show_in_taskbar: false,
            launch_at_login: false,
            fast_startup: true,
            admin_startup_priority: false,
            high_priority: false,
            sleep_when_idle: true,
            sleep_after_secs: default_sleep_secs(),
            clear_after_search: true,
            refocus_after_search: true,
            open_direct_urls: true,
        }
    }
}

impl Settings {
    fn active_placeholder(&self) -> String {
        if self.use_custom_label && !self.custom_label.trim().is_empty() {
            self.custom_label.clone()
        } else if self.engine == SearchEngine::Custom {
            let name = self.custom_engine_name.trim();
            if name.is_empty() {
                "Search...".to_string()
            } else {
                format!("Search {}...", name)
            }
        } else {
            self.engine.placeholder().to_string()
        }
    }

    fn colors(&self) -> (Color32, Color32, Color32, Color32) {
        let a = self.opacity;
        match self.theme_preset {
            ThemePreset::DarkCharcoal => (
                Color32::from_rgba_unmultiplied(28, 28, 30, a),
                Color32::from_rgb(236, 236, 238),
                Color32::from_rgb(160, 160, 166),
                Color32::from_rgba_unmultiplied(72, 72, 78, a.max(120)),
            ),
            ThemePreset::MidnightOled => (
                Color32::from_rgba_unmultiplied(8, 8, 10, a),
                Color32::from_rgb(245, 245, 247),
                Color32::from_rgb(138, 138, 145),
                Color32::from_rgba_unmultiplied(54, 54, 60, a.max(120)),
            ),
            ThemePreset::FrostedSlate => (
                Color32::from_rgba_unmultiplied(44, 48, 58, a),
                Color32::from_rgb(240, 244, 250),
                Color32::from_rgb(172, 180, 196),
                Color32::from_rgba_unmultiplied(92, 100, 118, a.max(120)),
            ),
            ThemePreset::Light => (
                Color32::from_rgba_unmultiplied(245, 245, 248, a),
                Color32::from_rgb(24, 24, 28),
                Color32::from_rgb(110, 110, 118),
                Color32::from_rgba_unmultiplied(206, 206, 212, a.max(120)),
            ),
            ThemePreset::Custom => (
                Color32::from_rgba_unmultiplied(
                    self.custom_bg[0],
                    self.custom_bg[1],
                    self.custom_bg[2],
                    a,
                ),
                Color32::from_rgb(self.custom_text[0], self.custom_text[1], self.custom_text[2]),
                Color32::from_rgb(self.custom_hint[0], self.custom_hint[1], self.custom_hint[2]),
                Color32::from_rgba_unmultiplied(
                    self.custom_border[0],
                    self.custom_border[1],
                    self.custom_border[2],
                    a.max(120),
                ),
            ),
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
    let mut s: Settings = fs::read_to_string(settings_path())
        .ok()
        .and_then(|txt| serde_json::from_str(&txt).ok())
        .unwrap_or_default();

    s.width = s.width.clamp(240.0, 680.0);
    s.height = s.height.clamp(38.0, 82.0);
    s.corner_radius = s.corner_radius.clamp(0.0, s.height * 0.5);
    s.font_size = s.font_size.clamp(12.0, 24.0);
    s.padding_x = s.padding_x.clamp(8.0, 32.0);
    s.opacity = s.opacity.clamp(80, 255);
    s.border_width = s.border_width.clamp(0.5, 4.0);
    s.sleep_after_secs = s.sleep_after_secs.clamp(5, 120);
    s.pos_dpi_scale = if s.pos_dpi_scale.is_finite() && s.pos_dpi_scale >= 0.5 {
        s.pos_dpi_scale
    } else {
        1.0
    };
    s
}

fn save_settings(settings: &Settings) {
    let path = settings_path();
    let tmp = path.with_extension("json.tmp");
    if let Ok(json) = serde_json::to_string_pretty(settings) {
        if fs::write(&tmp, &json).is_ok() {
            if fs::rename(&tmp, &path).is_err() {
                let _ = fs::write(&path, json);
                let _ = fs::remove_file(&tmp);
            }
        } else {
            let _ = fs::write(&path, json);
        }
    }
}

fn create_tray_icon() -> Icon {
    let size = 32usize;
    let mut rgba = vec![0u8; size * size * 4];
    let center = 15.5_f32;
    for y in 0..size {
        for x in 0..size {
            let idx = (y * size + x) * 4;
            let dx = x as f32 - center;
            let dy = y as f32 - center;
            let dist = (dx * dx + dy * dy).sqrt();
            if dist <= 14.5 {
                rgba[idx] = 30;
                rgba[idx + 1] = 30;
                rgba[idx + 2] = 32;
                rgba[idx + 3] = 255;

                if dist >= 13.3 {
                    rgba[idx] = 68;
                    rgba[idx + 1] = 68;
                    rgba[idx + 2] = 74;
                }

                let rdx = x as f32 - 13.5;
                let rdy = y as f32 - 13.5;
                let rdist = (rdx * rdx + rdy * rdy).sqrt();
                let ring = (rdist - 6.0).abs() < 1.35;
                let handle =
                    x >= 17 && x <= 23 && y >= 17 && y <= 23 && (x as i32 - y as i32).abs() <= 1;
                if ring || handle {
                    rgba[idx] = 232;
                    rgba[idx + 1] = 232;
                    rgba[idx + 2] = 236;
                }
            }
        }
    }
    Icon::from_rgba(rgba, size as u32, size as u32).expect("Failed to create tray icon")
}

// ---------- Instant Tray Signal ----------

struct TraySignal {
    open_settings: AtomicBool,
    quit: AtomicBool,
    ctx: Mutex<Option<egui::Context>>,
}

impl TraySignal {
    fn new() -> Self {
        Self {
            open_settings: AtomicBool::new(false),
            quit: AtomicBool::new(false),
            ctx: Mutex::new(None),
        }
    }

    fn bind_context(&self, ctx: &egui::Context) {
        if let Ok(mut guard) = self.ctx.lock() {
            if guard.is_none() {
                *guard = Some(ctx.clone());
            }
        }
    }
}

// ---------- Windows Native Helpers ----------

mod win_util {
    use super::{WindowLayer, APP_NAME};
    use windows_sys::Win32::Foundation::{BOOL, HWND, LPARAM, RECT};
    use windows_sys::Win32::Graphics::Gdi::{CreateRoundRectRgn, SetWindowRgn};
    use windows_sys::Win32::System::Threading::{
        GetCurrentProcess, SetPriorityClass, ABOVE_NORMAL_PRIORITY_CLASS, NORMAL_PRIORITY_CLASS,
    };
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        EnumWindows, FindWindowExW, FindWindowW, GetSystemMetrics, GetWindowRect, IsIconic,
        SetWindowPos, ShowWindow, GWL_EXSTYLE, HWND_BOTTOM, HWND_NOTOPMOST, HWND_TOPMOST,
        SM_CXSCREEN, SM_CXVIRTUALSCREEN, SM_CYSCREEN, SM_CYVIRTUALSCREEN, SM_XVIRTUALSCREEN,
        SM_YVIRTUALSCREEN, SWP_FRAMECHANGED, SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE, SWP_NOZORDER,
        SW_SHOWNOACTIVATE, WS_EX_APPWINDOW, WS_EX_TOOLWINDOW,
    };

    const GWLP_HWNDPARENT: i32 = -8;

    extern "system" {
        fn SetProcessWorkingSetSize(
            hprocess: isize,
            dwminimumworkingsetsize: usize,
            dwmaximumworkingsetsize: usize,
        ) -> i32;
    }

    #[cfg(target_pointer_width = "64")]
    unsafe fn set_window_long_ptr(hwnd: HWND, index: i32, value: isize) -> isize {
        windows_sys::Win32::UI::WindowsAndMessaging::SetWindowLongPtrW(hwnd, index, value)
    }

    #[cfg(target_pointer_width = "32")]
    unsafe fn set_window_long_ptr(hwnd: HWND, index: i32, value: isize) -> isize {
        windows_sys::Win32::UI::WindowsAndMessaging::SetWindowLongW(hwnd, index, value as i32)
            as isize
    }

    #[cfg(target_pointer_width = "64")]
    unsafe fn get_window_long_ptr(hwnd: HWND, index: i32) -> isize {
        windows_sys::Win32::UI::WindowsAndMessaging::GetWindowLongPtrW(hwnd, index)
    }

    #[cfg(target_pointer_width = "32")]
    unsafe fn get_window_long_ptr(hwnd: HWND, index: i32) -> isize {
        windows_sys::Win32::UI::WindowsAndMessaging::GetWindowLongW(hwnd, index) as isize
    }

    pub fn find_widget_hwnd() -> HWND {
        let title: Vec<u16> = APP_NAME.encode_utf16().chain(std::iter::once(0)).collect();
        unsafe { FindWindowW(std::ptr::null(), title.as_ptr()) }
    }

    pub fn get_window_rect(hwnd: HWND) -> Option<(i32, i32)> {
        if hwnd == 0 {
            return None;
        }
        let mut rect = RECT {
            left: 0,
            top: 0,
            right: 0,
            bottom: 0,
        };
        unsafe {
            if GetWindowRect(hwnd, &mut rect) != 0 {
                Some((rect.left, rect.top))
            } else {
                None
            }
        }
    }

    pub fn primary_screen_size() -> (i32, i32) {
        unsafe {
            (
                GetSystemMetrics(SM_CXSCREEN).max(800),
                GetSystemMetrics(SM_CYSCREEN).max(600),
            )
        }
    }

    pub fn clamp_to_virtual_screen(x: i32, y: i32, win_w: i32, win_h: i32) -> (i32, i32) {
        unsafe {
            let vx = GetSystemMetrics(SM_XVIRTUALSCREEN);
            let vy = GetSystemMetrics(SM_YVIRTUALSCREEN);
            let vw = GetSystemMetrics(SM_CXVIRTUALSCREEN)
                .max(GetSystemMetrics(SM_CXSCREEN))
                .max(800);
            let vh = GetSystemMetrics(SM_CYVIRTUALSCREEN)
                .max(GetSystemMetrics(SM_CYSCREEN))
                .max(600);
            let max_x = (vx + vw - win_w.max(100)).max(vx);
            let max_y = (vy + vh - win_h.max(30)).max(vy);
            (x.clamp(vx, max_x), y.clamp(vy, max_y))
        }
    }

    fn z_order(layer: WindowLayer) -> HWND {
        match layer {
            WindowLayer::DesktopOnly => HWND_BOTTOM,
            WindowLayer::Normal => HWND_NOTOPMOST,
            WindowLayer::AlwaysOnTop => HWND_TOPMOST,
        }
    }

    /// Attaches GWLP_HWNDPARENT (owner, not child) to the desktop WorkerW/Progman host
    /// so Windows' Win+D Show Desktop leaves the widget visible.
    pub fn set_desktop_owner(hwnd: HWND, pin_to_desktop: bool) {
        if hwnd == 0 {
            return;
        }
        let target = if pin_to_desktop {
            unsafe extern "system" fn enum_proc(h: HWND, lparam: LPARAM) -> BOOL {
                let name: Vec<u16> = "SHELLDLL_DefView\0".encode_utf16().collect();
                if FindWindowExW(h, 0, name.as_ptr(), std::ptr::null()) != 0 {
                    *(lparam as *mut HWND) = h;
                    return 0;
                }
                1
            }
            let mut found: HWND = 0;
            unsafe {
                EnumWindows(Some(enum_proc), &mut found as *mut HWND as LPARAM);
                if found == 0 {
                    let progman: Vec<u16> = "Progman\0".encode_utf16().collect();
                    found = FindWindowW(progman.as_ptr(), std::ptr::null());
                }
            }
            found
        } else {
            0
        };
        unsafe {
            set_window_long_ptr(hwnd, GWLP_HWNDPARENT, target);
        }
    }

    pub fn apply_toolwindow_style(hwnd: HWND, toolwindow: bool) {
        if hwnd == 0 {
            return;
        }
        unsafe {
            let cur = get_window_long_ptr(hwnd, GWL_EXSTYLE) as u32;
            let next = if toolwindow {
                (cur | WS_EX_TOOLWINDOW) & !WS_EX_APPWINDOW
            } else {
                (cur & !WS_EX_TOOLWINDOW) | WS_EX_APPWINDOW
            };
            if next != cur {
                set_window_long_ptr(hwnd, GWL_EXSTYLE, next as isize);
                SetWindowPos(
                    hwnd,
                    0,
                    0,
                    0,
                    0,
                    0,
                    SWP_NOMOVE | SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE | SWP_FRAMECHANGED,
                );
            }
        }
    }

    pub fn ensure_not_minimized(hwnd: HWND, layer: WindowLayer) {
        if hwnd == 0 {
            return;
        }
        unsafe {
            if IsIconic(hwnd) != 0 {
                ShowWindow(hwnd, SW_SHOWNOACTIVATE);
                SetWindowPos(
                    hwnd,
                    z_order(layer),
                    0,
                    0,
                    0,
                    0,
                    SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE,
                );
            }
        }
    }

    pub fn apply_position(hwnd: HWND, x: i32, y: i32, layer: WindowLayer) {
        if hwnd == 0 {
            return;
        }
        unsafe {
            SetWindowPos(hwnd, z_order(layer), x, y, 0, 0, SWP_NOSIZE | SWP_NOACTIVATE);
        }
    }

    pub fn apply_position_only(hwnd: HWND, x: i32, y: i32) {
        if hwnd == 0 {
            return;
        }
        unsafe {
            SetWindowPos(hwnd, 0, x, y, 0, 0, SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE);
        }
    }

    pub fn apply_layer(hwnd: HWND, layer: WindowLayer) {
        if hwnd == 0 {
            return;
        }
        unsafe {
            SetWindowPos(
                hwnd,
                z_order(layer),
                0,
                0,
                0,
                0,
                SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE,
            );
        }
    }

    pub fn apply_rounded_region(hwnd: HWND, width: i32, height: i32, radius: i32) {
        if hwnd == 0 {
            return;
        }
        unsafe {
            if radius <= 0 {
                SetWindowRgn(hwnd, 0, 1);
            } else {
                let d = radius * 2;
                let hrgn = CreateRoundRectRgn(0, 0, width + 1, height + 1, d, d);
                if hrgn != 0 {
                    SetWindowRgn(hwnd, hrgn, 1);
                }
            }
        }
    }

    pub fn apply_priority(high: bool) {
        unsafe {
            let class = if high {
                ABOVE_NORMAL_PRIORITY_CLASS
            } else {
                NORMAL_PRIORITY_CLASS
            };
            SetPriorityClass(GetCurrentProcess(), class);
        }
    }

    pub fn trim_ram() {
        unsafe {
            SetProcessWorkingSetSize(GetCurrentProcess(), usize::MAX, usize::MAX);
        }
    }
}

mod win_startup {
    use super::{OLD_STARTUP_NAME, STARTUP_REG_VALUE, STARTUP_TASK_NAME};
    use std::fs;
    use std::os::windows::process::CommandExt;
    use std::path::Path;
    use std::process::Command;
    use windows_sys::Win32::System::Registry::{
        RegCloseKey, RegCreateKeyExW, RegDeleteValueW, RegOpenKeyExW, RegSetValueExW, HKEY,
        HKEY_CURRENT_USER, KEY_SET_VALUE, REG_DWORD, REG_SZ,
    };

    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    const RUN_KEY: &str = "Software\\Microsoft\\Windows\\CurrentVersion\\Run";
    const SERIALIZE_KEY: &str =
        "Software\\Microsoft\\Windows\\CurrentVersion\\Explorer\\Serialize";

    fn to_wide(s: &str) -> Vec<u16> {
        s.encode_utf16().chain(std::iter::once(0)).collect()
    }

    fn xml_escape(s: &str) -> String {
        s.replace('&', "&amp;")
            .replace('<', "&lt;")
            .replace('>', "&gt;")
            .replace('"', "&quot;")
    }

    fn is_admin() -> bool {
        Command::new("fltmc")
            .creation_flags(CREATE_NO_WINDOW)
            .output()
            .map(|o| o.status.success())
            .unwrap_or(false)
    }

    fn disable_explorer_startup_delay() -> bool {
        let subkey = to_wide(SERIALIZE_KEY);
        let mut hkey: HKEY = 0;
        unsafe {
            if RegCreateKeyExW(
                HKEY_CURRENT_USER,
                subkey.as_ptr(),
                0,
                std::ptr::null(),
                0,
                KEY_SET_VALUE,
                std::ptr::null(),
                &mut hkey,
                std::ptr::null_mut(),
            ) != 0
            {
                return false;
            }
            let zero = 0u32.to_le_bytes();
            let v1 = to_wide("StartupDelayInMSec");
            let v2 = to_wide("WaitForIdleState");
            let r1 = RegSetValueExW(hkey, v1.as_ptr(), 0, REG_DWORD, zero.as_ptr(), 4);
            let r2 = RegSetValueExW(hkey, v2.as_ptr(), 0, REG_DWORD, zero.as_ptr(), 4);
            RegCloseKey(hkey);
            r1 == 0 && r2 == 0
        }
    }

    fn set_run_key(exe_path: &str) -> bool {
        let subkey = to_wide(RUN_KEY);
        let val_name = to_wide(STARTUP_REG_VALUE);
        let data = to_wide(&format!("\"{}\"", exe_path));
        let mut hkey: HKEY = 0;
        unsafe {
            if RegOpenKeyExW(
                HKEY_CURRENT_USER,
                subkey.as_ptr(),
                0,
                KEY_SET_VALUE,
                &mut hkey,
            ) != 0
            {
                return false;
            }
            let bytes = (data.len() * 2) as u32;
            let status = RegSetValueExW(
                hkey,
                val_name.as_ptr(),
                0,
                REG_SZ,
                data.as_ptr() as *const u8,
                bytes,
            );
            RegCloseKey(hkey);
            status == 0
        }
    }

    fn remove_run_value(name: &str) {
        let subkey = to_wide(RUN_KEY);
        let val_name = to_wide(name);
        let mut hkey: HKEY = 0;
        unsafe {
            if RegOpenKeyExW(
                HKEY_CURRENT_USER,
                subkey.as_ptr(),
                0,
                KEY_SET_VALUE,
                &mut hkey,
            ) == 0
            {
                RegDeleteValueW(hkey, val_name.as_ptr());
                RegCloseKey(hkey);
            }
        }
    }

    fn delete_task(name: &str) {
        let _ = Command::new("schtasks")
            .args(["/Delete", "/TN", name, "/F"])
            .creation_flags(CREATE_NO_WINDOW)
            .output();
    }

    fn cleanup_old_entries() {
        delete_task(OLD_STARTUP_NAME);
        remove_run_value(OLD_STARTUP_NAME);
    }

    fn create_priority_task_xml(exe_path: &str, elevated: bool) -> Result<(), String> {
        let work_dir = Path::new(exe_path)
            .parent()
            .map(|p| p.to_string_lossy().to_string())
            .unwrap_or_default();
        let (run_level, priority) = if elevated {
            ("HighestAvailable", 2)
        } else {
            ("LeastPrivilege", 4)
        };

        let xml = format!(
            "<?xml version=\"1.0\" encoding=\"UTF-16\"?>\r\n\
<Task version=\"1.2\" xmlns=\"http://schemas.microsoft.com/windows/2004/02/mit/task\">\r\n\
  <Triggers>\r\n\
    <LogonTrigger>\r\n\
      <Enabled>true</Enabled>\r\n\
      <Delay>PT0S</Delay>\r\n\
    </LogonTrigger>\r\n\
  </Triggers>\r\n\
  <Principals>\r\n\
    <Principal id=\"Author\">\r\n\
      <LogonType>InteractiveToken</LogonType>\r\n\
      <RunLevel>{run_level}</RunLevel>\r\n\
    </Principal>\r\n\
  </Principals>\r\n\
  <Settings>\r\n\
    <MultipleInstancesPolicy>IgnoreNew</MultipleInstancesPolicy>\r\n\
    <DisallowStartIfOnBatteries>false</DisallowStartIfOnBatteries>\r\n\
    <StopIfGoingOnBatteries>false</StopIfGoingOnBatteries>\r\n\
    <AllowHardTerminate>true</AllowHardTerminate>\r\n\
    <StartWhenAvailable>true</StartWhenAvailable>\r\n\
    <RunOnlyIfNetworkAvailable>false</RunOnlyIfNetworkAvailable>\r\n\
    <AllowStartOnDemand>true</AllowStartOnDemand>\r\n\
    <Enabled>true</Enabled>\r\n\
    <Hidden>false</Hidden>\r\n\
    <ExecutionTimeLimit>PT0S</ExecutionTimeLimit>\r\n\
    <Priority>{priority}</Priority>\r\n\
  </Settings>\r\n\
  <Actions Context=\"Author\">\r\n\
    <Exec>\r\n\
      <Command>{cmd}</Command>\r\n\
      <WorkingDirectory>{wd}</WorkingDirectory>\r\n\
    </Exec>\r\n\
  </Actions>\r\n\
</Task>\r\n",
            cmd = xml_escape(exe_path),
            wd = xml_escape(&work_dir),
        );

        let xml_path = std::env::temp_dir().join("searchify_task.xml");
        let mut utf16 = Vec::with_capacity(xml.len() * 2 + 2);
        utf16.extend_from_slice(&[0xFF, 0xFE]);
        for u in xml.encode_utf16() {
            utf16.extend_from_slice(&u.to_le_bytes());
        }
        fs::write(&xml_path, utf16).map_err(|_| "Could not write task XML.".to_string())?;

        let out = Command::new("schtasks")
            .args([
                "/Create",
                "/TN",
                STARTUP_TASK_NAME,
                "/XML",
                &xml_path.to_string_lossy(),
                "/F",
            ])
            .creation_flags(CREATE_NO_WINDOW)
            .output();

        let _ = fs::remove_file(&xml_path);

        match out {
            Ok(o) if o.status.success() => Ok(()),
            Ok(o) => {
                let err = String::from_utf8_lossy(&o.stderr).trim().to_string();
                Err(if err.is_empty() {
                    "Task Scheduler rejected the startup task.".to_string()
                } else {
                    err
                })
            }
            Err(_) => Err("Could not run schtasks.exe.".to_string()),
        }
    }

    pub fn apply(enabled: bool, fast_startup: bool, admin_priority: bool) -> (bool, String) {
        cleanup_old_entries();

        if !enabled {
            delete_task(STARTUP_TASK_NAME);
            remove_run_value(STARTUP_REG_VALUE);
            return (true, "Startup disabled.".to_string());
        }

        let exe_path = match std::env::current_exe() {
            Ok(p) => p.to_string_lossy().to_string(),
            Err(_) => return (false, "Could not locate searchify.exe.".to_string()),
        };

        if admin_priority {
            if !is_admin() {
                return (
                    false,
                    "Needs administrator access: right-click searchify.exe, choose 'Run as administrator', then enable this option."
                        .to_string(),
                );
            }
            let _ = disable_explorer_startup_delay();
            match create_priority_task_xml(&exe_path, true) {
                Ok(()) => {
                    remove_run_value(STARTUP_REG_VALUE);
                    (
                        true,
                        "High-priority admin startup active (Priority 2, zero delay).".to_string(),
                    )
                }
                Err(e) => (false, format!("Admin task failed: {}", e)),
            }
        } else if fast_startup {
            let delay_ok = disable_explorer_startup_delay();
            match create_priority_task_xml(&exe_path, false) {
                Ok(()) => {
                    remove_run_value(STARTUP_REG_VALUE);
                    let msg = if delay_ok {
                        "Fast startup active (Priority 4 task + Windows 10s delay disabled)."
                    } else {
                        "Fast startup active (Priority 4 task, zero delay)."
                    };
                    (true, msg.to_string())
                }
                Err(_) => {
                    if set_run_key(&exe_path) {
                        (
                            true,
                            "Using Run key with Explorer startup delay disabled.".to_string(),
                        )
                    } else {
                        (false, "Failed to register startup entry.".to_string())
                    }
                }
            }
        } else {
            delete_task(STARTUP_TASK_NAME);
            if set_run_key(&exe_path) {
                (
                    true,
                    "Standard startup enabled (Windows Run key).".to_string(),
                )
            } else {
                (false, "Failed to write Windows Run registry entry.".to_string())
            }
        }
    }
}

// ---------- Entry Point ----------

fn main() -> eframe::Result<()> {
    let settings = load_settings();
    win_util::apply_priority(settings.high_priority);

    // Minimal tray menu: Settings above Quit
    let menu = Menu::new();
    let m_settings = MenuItem::new("Settings", true, None);
    let m_quit = MenuItem::new("Quit", true, None);
    let _ = menu.append_items(&[&m_settings, &PredefinedMenuItem::separator(), &m_quit]);

    let signal = Arc::new(TraySignal::new());
    let sig_cb = signal.clone();
    let s_id = m_settings.id().clone();
    let q_id = m_quit.id().clone();

    MenuEvent::set_event_handler(Some(move |event: MenuEvent| {
        if event.id == s_id {
            sig_cb.open_settings.store(true, Ordering::SeqCst);
        } else if event.id == q_id {
            sig_cb.quit.store(true, Ordering::SeqCst);
        }
        if let Ok(guard) = sig_cb.ctx.lock() {
            if let Some(c) = guard.as_ref() {
                c.request_repaint();
            }
        }
    }));

    let _tray = TrayIconBuilder::new()
        .with_menu(Box::new(menu))
        .with_menu_on_left_click(false)
        .with_tooltip("Searchify (Right-click for Settings)")
        .with_icon(create_tray_icon())
        .build()
        .expect("Failed to build tray icon");

    let mut viewport = ViewportBuilder::default()
        .with_inner_size([settings.width, settings.height])
        .with_decorations(false)
        .with_transparent(true)
        .with_resizable(false)
        .with_taskbar(settings.show_in_taskbar)
        .with_window_level(settings.window_layer.egui_level());

    if settings.remember_position {
        if let (Some(px), Some(py)) = (settings.pos_x, settings.pos_y) {
            let (cx, cy) = win_util::clamp_to_virtual_screen(
                px,
                py,
                (settings.width * settings.pos_dpi_scale) as i32,
                (settings.height * settings.pos_dpi_scale) as i32,
            );
            let scale = settings.pos_dpi_scale.max(0.5);
            viewport = viewport.with_position([cx as f32 / scale, cy as f32 / scale]);
        }
    }

    let options = eframe::NativeOptions {
        viewport,
        multisampling: 0,
        depth_buffer: 0,
        stencil_buffer: 0,
        ..Default::default()
    };

    eframe::run_native(
        APP_NAME,
        options,
        Box::new(move |cc| {
            let mut style = (*cc.egui_ctx.style()).clone();
            style.visuals.window_shadow = egui::epaint::Shadow::NONE;
            style.visuals.popup_shadow = egui::epaint::Shadow::NONE;
            cc.egui_ctx.set_style(style);
            Ok(Box::new(SearchifyApp::new(settings, signal)))
        }),
    )
}

// ---------- App State ----------

struct SearchifyApp {
    query: String,
    settings: Settings,
    settings_path_str: String,
    tray_signal: Arc<TraySignal>,

    widget_hwnd: isize,
    applied_desktop_owner: bool,
    applied_toolwindow: Option<bool>,
    restore_frames_left: u8,
    region_applied: bool,
    last_applied_ppp: f32,
    last_observed_pos: Option<(i32, i32)>,
    last_move_time: Option<Instant>,
    pos_dirty: bool,
    live_pos: Option<(i32, i32)>,

    last_active_time: Instant,
    is_sleeping: bool,
    ram_status: Option<String>,

    settings_alive: bool,
    settings_visible: bool,
    settings_needs_focus: bool,
    settings_theme_applied: bool,
    active_tab: SettingsTab,
    tab_history: Vec<SettingsTab>,
    history_idx: usize,
    settings_search: String,
    startup_status: Option<String>,
    confirm_reset: bool,
}

impl SearchifyApp {
    fn new(settings: Settings, tray_signal: Arc<TraySignal>) -> Self {
        let live_pos = settings.pos_x.zip(settings.pos_y);
        Self {
            query: String::new(),
            settings,
            settings_path_str: settings_path().to_string_lossy().to_string(),
            tray_signal,
            widget_hwnd: 0,
            applied_desktop_owner: false,
            applied_toolwindow: None,
            restore_frames_left: 3,
            region_applied: false,
            last_applied_ppp: 1.0,
            last_observed_pos: live_pos,
            last_move_time: None,
            pos_dirty: false,
            live_pos,
            last_active_time: Instant::now(),
            is_sleeping: false,
            ram_status: None,
            settings_alive: false,
            settings_visible: false,
            settings_needs_focus: false,
            settings_theme_applied: false,
            active_tab: SettingsTab::General,
            tab_history: vec![SettingsTab::General],
            history_idx: 0,
            settings_search: String::new(),
            startup_status: None,
            confirm_reset: false,
        }
    }

    fn open_settings(&mut self, ctx: &egui::Context) {
        self.settings_alive = true;
        self.settings_visible = true;
        self.settings_needs_focus = true;
        self.last_active_time = Instant::now();
        self.is_sleeping = false;
        ctx.request_repaint();
    }

    fn close_settings(&mut self) {
        self.settings_visible = false;
        if self.settings.sleep_when_idle {
            self.settings_alive = false;
            self.settings_theme_applied = false;
            win_util::trim_ram();
        }
    }

    fn navigate_to_tab(&mut self, tab: SettingsTab) {
        if self.active_tab == tab {
            return;
        }
        self.tab_history.truncate(self.history_idx + 1);
        self.tab_history.push(tab);
        self.history_idx = self.tab_history.len() - 1;
        self.active_tab = tab;
        self.confirm_reset = false;
    }

    fn navigate_back(&mut self) {
        if self.history_idx > 0 {
            self.history_idx -= 1;
            self.active_tab = self.tab_history[self.history_idx];
            self.confirm_reset = false;
        }
    }

    fn navigate_forward(&mut self) {
        if self.history_idx + 1 < self.tab_history.len() {
            self.history_idx += 1;
            self.active_tab = self.tab_history[self.history_idx];
            self.confirm_reset = false;
        }
    }

    fn submit_search(&mut self) {
        let trimmed = self.query.trim();
        if trimmed.is_empty() {
            return;
        }
        let target_url = if self.settings.open_direct_urls && looks_like_url(trimmed) {
            if trimmed.starts_with("http://") || trimmed.starts_with("https://") {
                trimmed.to_string()
            } else {
                format!("https://{}", trimmed)
            }
        } else {
            let encoded = urlencoding::encode(trimmed);
            self.settings
                .engine
                .url(&encoded, &self.settings.custom_engine_url)
        };
        let _ = open::that(target_url);
        if self.settings.clear_after_search {
            self.query.clear();
        }
    }

    fn ensure_hwnd(&mut self) -> isize {
        if self.widget_hwnd == 0 {
            self.widget_hwnd = win_util::find_widget_hwnd();
        }
        self.widget_hwnd
    }

    fn save_current_position_now(&mut self, ppp: f32) {
        let hwnd = self.ensure_hwnd();
        if let Some((x, y)) = win_util::get_window_rect(hwnd) {
            self.settings.pos_x = Some(x);
            self.settings.pos_y = Some(y);
            self.settings.pos_dpi_scale = ppp;
            self.live_pos = Some((x, y));
            self.last_observed_pos = Some((x, y));
            self.pos_dirty = false;
        }
        save_settings(&self.settings);
    }

    fn snap_position(&mut self, x: i32, y: i32, ppp: f32) {
        let hwnd = self.ensure_hwnd();
        let (cx, cy) = win_util::clamp_to_virtual_screen(
            x,
            y,
            (self.settings.width * ppp) as i32,
            (self.settings.height * ppp) as i32,
        );
        win_util::apply_position(hwnd, cx, cy, self.settings.window_layer);
        self.settings.pos_x = Some(cx);
        self.settings.pos_y = Some(cy);
        self.settings.pos_dpi_scale = ppp;
        self.live_pos = Some((cx, cy));
        self.last_observed_pos = Some((cx, cy));
        self.pos_dirty = false;
        save_settings(&self.settings);
    }

    fn handle_tray_events(&mut self, ctx: &egui::Context) {
        if self.tray_signal.open_settings.swap(false, Ordering::SeqCst) {
            self.open_settings(ctx);
        }
        if self.tray_signal.quit.swap(false, Ordering::SeqCst) {
            self.save_current_position_now(ctx.pixels_per_point());
            ctx.send_viewport_cmd(ViewportCommand::Close);
        }
    }

    fn sync_window_geometry(&mut self, ctx: &egui::Context) {
        let ppp = ctx.pixels_per_point();
        if (ppp - self.last_applied_ppp).abs() > 0.01 {
            self.last_applied_ppp = ppp;
            self.region_applied = false;
        }

        let hwnd = self.ensure_hwnd();
        if hwnd == 0 {
            return;
        }

        let w_px = (self.settings.width * ppp).round() as i32;
        let h_px = (self.settings.height * ppp).round() as i32;

        if !self.region_applied {
            let r_px = (self.settings.corner_radius * ppp).round() as i32;
            win_util::apply_rounded_region(hwnd, w_px, h_px, r_px);
            self.region_applied = true;
        }

        let want_tool = !self.settings.show_in_taskbar;
        if self.applied_toolwindow != Some(want_tool) {
            win_util::apply_toolwindow_style(hwnd, want_tool);
            self.applied_toolwindow = Some(want_tool);
        }
        if !self.applied_desktop_owner {
            win_util::set_desktop_owner(hwnd, self.settings.keep_visible_win_d);
            self.applied_desktop_owner = true;
        }

        if self.restore_frames_left > 0 {
            self.restore_frames_left -= 1;

            let (tx, ty) = if self.settings.remember_position {
                if let (Some(px), Some(py)) = (self.settings.pos_x, self.settings.pos_y) {
                    win_util::clamp_to_virtual_screen(px, py, w_px, h_px)
                } else {
                    let (sw, _) = win_util::primary_screen_size();
                    let dx = (sw - w_px) / 2;
                    let dy = (44.0 * ppp) as i32;
                    self.settings.pos_x = Some(dx);
                    self.settings.pos_y = Some(dy);
                    self.settings.pos_dpi_scale = ppp;
                    save_settings(&self.settings);
                    (dx, dy)
                }
            } else if let Some(pos) = win_util::get_window_rect(hwnd) {
                pos
            } else {
                let (sw, _) = win_util::primary_screen_size();
                ((sw - w_px) / 2, (44.0 * ppp) as i32)
            };

            win_util::apply_position(hwnd, tx, ty, self.settings.window_layer);
            self.last_observed_pos = Some((tx, ty));
            self.live_pos = Some((tx, ty));
            return;
        }

        if self.settings.keep_visible_win_d {
            win_util::ensure_not_minimized(hwnd, self.settings.window_layer);
        }

        if let Some((cur_x, cur_y)) = win_util::get_window_rect(hwnd) {
            self.live_pos = Some((cur_x, cur_y));

            if self.settings.locked {
                if let (Some(lx), Some(ly)) = (self.settings.pos_x, self.settings.pos_y) {
                    let (clx, cly) = win_util::clamp_to_virtual_screen(lx, ly, w_px, h_px);
                    if (cur_x - clx).abs() > 1 || (cur_y - cly).abs() > 1 {
                        win_util::apply_position_only(hwnd, clx, cly);
                    }
                } else {
                    self.settings.pos_x = Some(cur_x);
                    self.settings.pos_y = Some(cur_y);
                    self.settings.pos_dpi_scale = ppp;
                    save_settings(&self.settings);
                }
            } else if self.settings.remember_position {
                if self.last_observed_pos != Some((cur_x, cur_y)) {
                    self.last_observed_pos = Some((cur_x, cur_y));
                    self.last_move_time = Some(Instant::now());
                    self.pos_dirty = true;
                }
                if self.pos_dirty
                    && self
                        .last_move_time
                        .is_some_and(|t| t.elapsed() >= Duration::from_millis(250))
                {
                    self.settings.pos_x = Some(cur_x);
                    self.settings.pos_y = Some(cur_y);
                    self.settings.pos_dpi_scale = ppp;
                    self.pos_dirty = false;
                    save_settings(&self.settings);
                }
            }
        }
    }

    fn apply_settings_changes(
        &mut self,
        parent_ctx: &egui::Context,
        resize_changed: bool,
        layer_changed: bool,
    ) {
        save_settings(&self.settings);
        if resize_changed {
            parent_ctx.send_viewport_cmd(ViewportCommand::InnerSize(Vec2::new(
                self.settings.width,
                self.settings.height,
            )));
            self.region_applied = false;
        }
        if layer_changed {
            let layer = self.settings.window_layer;
            parent_ctx.send_viewport_cmd(ViewportCommand::WindowLevel(layer.egui_level()));
            win_util::apply_layer(self.widget_hwnd, layer);
        }
        parent_ctx.request_repaint();
    }

    fn update_sleep_state(&mut self, ctx: &egui::Context) {
        let active = self.settings_visible
            || ctx.input(|i| {
                i.focused
                    || i.pointer.any_down()
                    || i.pointer.any_pressed()
                    || i.pointer.hover_pos().is_some()
                    || !i.events.is_empty()
            });

        if active {
            self.last_active_time = Instant::now();
            self.is_sleeping = false;
        } else if self.settings.sleep_when_idle
            && !self.is_sleeping
            && self.last_active_time.elapsed()
                >= Duration::from_secs(self.settings.sleep_after_secs as u64)
        {
            self.is_sleeping = true;
            win_util::trim_ram();
        }
    }
}

impl eframe::App for SearchifyApp {
    fn clear_color(&self, _visuals: &egui::Visuals) -> [f32; 4] {
        if self.settings.opacity >= 255 {
            let (bg, _, _, _) = self.settings.colors();
            [
                bg.r() as f32 / 255.0,
                bg.g() as f32 / 255.0,
                bg.b() as f32 / 255.0,
                1.0,
            ]
        } else {
            egui::Rgba::TRANSPARENT.to_array()
        }
    }

    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.tray_signal.bind_context(ctx);
        self.handle_tray_events(ctx);
        self.sync_window_geometry(ctx);
        self.update_sleep_state(ctx);

        if ctx.input(|i| i.viewport().close_requested()) {
            self.save_current_position_now(ctx.pixels_per_point());
        }

        let (bg, text_col, hint_col, border_col) = self.settings.colors();
        let border_stroke = if self.settings.show_border && self.settings.border_width > 0.0 {
            Stroke::new(self.settings.border_width, border_col)
        } else {
            Stroke::NONE
        };

        let pill_frame = Frame::none()
            .fill(bg)
            .rounding(Rounding::same(self.settings.corner_radius))
            .inner_margin(Margin::symmetric(self.settings.padding_x, 0.0))
            .stroke(border_stroke);

        egui::CentralPanel::default()
            .frame(pill_frame)
            .show(ctx, |ui| {
                if !self.settings.locked {
                    let drag_resp = ui.interact(
                        ui.max_rect(),
                        ui.id().with("widget_drag"),
                        Sense::click_and_drag(),
                    );
                    if drag_resp.drag_started() {
                        ctx.send_viewport_cmd(ViewportCommand::StartDrag);
                    }
                }

                let icon_w = if self.settings.show_search_icon {
                    28.0
                } else {
                    0.0
                };
                let arrow_w = if self.settings.show_submit_arrow {
                    28.0
                } else {
                    0.0
                };
                let input_w = (self.settings.width - self.settings.padding_x * 2.0 - icon_w - arrow_w)
                    .max(80.0);
                let placeholder = self.settings.active_placeholder();

                ui.horizontal_centered(|ui| {
                    ui.spacing_mut().item_spacing = Vec2::new(10.0, 0.0);

                    if self.settings.show_search_icon {
                        let (icon_rect, _) =
                            ui.allocate_exact_size(Vec2::new(18.0, 18.0), Sense::hover());
                        draw_search_icon(ui.painter(), icon_rect.center(), 1.0_f32, hint_col);
                    }

                    let text_edit = egui::TextEdit::singleline(&mut self.query)
                        .hint_text(
                            RichText::new(placeholder)
                                .size(self.settings.font_size)
                                .color(hint_col),
                        )
                        .font(FontId::proportional(self.settings.font_size))
                        .text_color(text_col)
                        .frame(false)
                        .desired_width(input_w);

                    let response = ui.add(text_edit);
                    if response.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) {
                        self.submit_search();
                        if self.settings.refocus_after_search {
                            response.request_focus();
                        }
                    }

                    if self.settings.show_submit_arrow {
                        let (arrow_rect, arrow_resp) =
                            ui.allocate_exact_size(Vec2::new(18.0, 18.0), Sense::click());
                        let arrow_col = if arrow_resp.hovered() {
                            text_col
                        } else {
                            hint_col
                        };
                        draw_return_arrow(ui.painter(), arrow_rect.center(), arrow_col);
                        if arrow_resp.on_hover_cursor(CursorIcon::PointingHand).clicked() {
                            self.submit_search();
                        }
                    }
                });
            });

        if self.settings_alive {
            let parent_ctx = ctx.clone();
            let viewport_id = ViewportId::from_hash_of("searchify_settings_window");
            let builder = ViewportBuilder::default()
                .with_title(SETTINGS_TITLE)
                .with_inner_size([860.0, 560.0])
                .with_min_inner_size([720.0, 460.0])
                .with_decorations(false)
                .with_transparent(false)
                .with_resizable(true)
                .with_taskbar(true)
                .with_visible(self.settings_visible)
                .with_window_level(WindowLevel::Normal);

            ctx.show_viewport_immediate(viewport_id, builder, |sctx, _class| {
                if !self.settings_theme_applied {
                    apply_settings_theme(sctx);
                    self.settings_theme_applied = true;
                }

                if self.settings_needs_focus && self.settings_visible {
                    sctx.send_viewport_cmd(ViewportCommand::Visible(true));
                    sctx.send_viewport_cmd(ViewportCommand::Focus);
                    self.settings_needs_focus = false;
                }

                if !self.settings_visible {
                    return;
                }

                if sctx.input(|i| i.viewport().close_requested()) {
                    sctx.send_viewport_cmd(ViewportCommand::CancelClose);
                    sctx.send_viewport_cmd(ViewportCommand::Visible(false));
                    self.close_settings();
                    return;
                }

                let mut changed = false;
                let mut resize_changed = false;
                let mut layer_changed = false;
                let mut close_clicked = false;
                let ppp = parent_ctx.pixels_per_point();

                egui::SidePanel::left("settings_sidebar")
                    .resizable(false)
                    .exact_width(214.0)
                    .frame(
                        Frame::none()
                            .fill(SIDEBAR_BG)
                            .inner_margin(Margin {
                                left: 12.0,
                                right: 12.0,
                                top: 14.0,
                                bottom: 14.0,
                            })
                            .stroke(Stroke::NONE),
                    )
                    .show(sctx, |ui| {
                        let r = ui.max_rect();
                        ui.painter().line_segment(
                            [
                                Pos2::new(r.right() + 12.0, r.top() - 14.0),
                                Pos2::new(r.right() + 12.0, r.bottom() + 14.0),
                            ],
                            Stroke::new(1.0_f32, DIVIDER_COL),
                        );

                        Frame::none()
                            .fill(INPUT_BG)
                            .rounding(Rounding::same(8.0))
                            .stroke(Stroke::new(1.0_f32, INPUT_BORDER))
                            .inner_margin(Margin::symmetric(9.0, 6.0))
                            .show(ui, |ui| {
                                ui.horizontal(|ui| {
                                    ui.spacing_mut().item_spacing = Vec2::new(7.0, 0.0);
                                    let (ic, _) = ui.allocate_exact_size(
                                        Vec2::new(14.0, 14.0),
                                        Sense::hover(),
                                    );
                                    draw_search_icon(
                                        ui.painter(),
                                        ic.center(),
                                        0.76_f32,
                                        TEXT_MUTED,
                                    );
                                    ui.add(
                                        egui::TextEdit::singleline(&mut self.settings_search)
                                            .hint_text(
                                                RichText::new("Search")
                                                    .size(13.0)
                                                    .color(TEXT_MUTED),
                                            )
                                            .font(FontId::proportional(13.0))
                                            .text_color(TEXT_PRIMARY)
                                            .frame(false)
                                            .desired_width(142.0),
                                    );
                                });
                            });

                        ui.add_space(12.0);

                        for tab in SettingsTab::ALL {
                            let selected =
                                self.active_tab == tab && self.settings_search.trim().is_empty();
                            if sidebar_tab_item(ui, tab, selected).clicked() {
                                self.settings_search.clear();
                                self.navigate_to_tab(tab);
                            }
                            ui.add_space(3.0);
                        }
                    });

                egui::TopBottomPanel::top("settings_topbar")
                    .resizable(false)
                    .exact_height(46.0)
                    .frame(
                        Frame::none()
                            .fill(CONTENT_BG)
                            .inner_margin(Margin {
                                left: 16.0,
                                right: 8.0,
                                top: 6.0,
                                bottom: 6.0,
                            })
                            .stroke(Stroke::NONE),
                    )
                    .show(sctx, |ui| {
                        let is_max = sctx.input(|i| i.viewport().maximized).unwrap_or(false);
                        ui.horizontal_centered(|ui| {
                            ui.spacing_mut().item_spacing = Vec2::new(6.0, 0.0);

                            let can_back = self.history_idx > 0;
                            if nav_arrow_button(ui, true, can_back) && can_back {
                                self.navigate_back();
                            }

                            let can_fwd = self.history_idx + 1 < self.tab_history.len();
                            if nav_arrow_button(ui, false, can_fwd) && can_fwd {
                                self.navigate_forward();
                            }

                            ui.add_space(6.0);
                            let heading_text = if !self.settings_search.trim().is_empty() {
                                "Search Results"
                            } else {
                                self.active_tab.title()
                            };
                            ui.label(
                                RichText::new(heading_text)
                                    .size(15.0)
                                    .strong()
                                    .color(TEXT_PRIMARY),
                            );

                            let avail = (ui.available_width() - 122.0).max(20.0);
                            let (_, drag_resp) = ui.allocate_exact_size(
                                Vec2::new(avail, 34.0),
                                Sense::click_and_drag(),
                            );
                            if drag_resp.drag_started() {
                                sctx.send_viewport_cmd(ViewportCommand::StartDrag);
                            }
                            if drag_resp.double_clicked() {
                                sctx.send_viewport_cmd(ViewportCommand::Maximized(!is_max));
                            }

                            if win_control_button(ui, WinControl::Minimize).clicked() {
                                sctx.send_viewport_cmd(ViewportCommand::Minimized(true));
                            }
                            if win_control_button(ui, WinControl::Maximize(is_max)).clicked() {
                                sctx.send_viewport_cmd(ViewportCommand::Maximized(!is_max));
                            }
                            if win_control_button(ui, WinControl::Close).clicked() {
                                close_clicked = true;
                            }
                        });
                    });

                egui::CentralPanel::default()
                    .frame(
                        Frame::none()
                            .fill(CONTENT_BG)
                            .inner_margin(Margin {
                                left: 28.0,
                                right: 28.0,
                                top: 6.0,
                                bottom: 24.0,
                            })
                            .stroke(Stroke::NONE),
                    )
                    .show(sctx, |ui| {
                        let outer = sctx.screen_rect();
                        sctx.layer_painter(egui::LayerId::new(
                            egui::Order::Foreground,
                            egui::Id::new("settings_outer_border"),
                        ))
                        .rect_stroke(outer, Rounding::ZERO, Stroke::new(1.0_f32, CARD_BORDER));

                        ScrollArea::vertical()
                            .auto_shrink([false, false])
                            .show(ui, |ui| {
                                ui.vertical_centered(|ui| {
                                    ui.set_max_width(540.0);
                                    ui.with_layout(Layout::top_down(Align::LEFT), |ui| {
                                        let query = self.settings_search.trim().to_lowercase();
                                        if !query.is_empty() {
                                            self.render_search_results(ui, &query);
                                        } else {
                                            match self.active_tab {
                                                SettingsTab::General => {
                                                    self.render_general_tab(ui, &mut changed);
                                                }
                                                SettingsTab::SearchEngine => {
                                                    self.render_engine_tab(ui, &mut changed);
                                                }
                                                SettingsTab::Appearance => {
                                                    self.render_appearance_tab(
                                                        ui,
                                                        &mut changed,
                                                        &mut resize_changed,
                                                    );
                                                }
                                                SettingsTab::Position => {
                                                    self.render_position_tab(
                                                        ui,
                                                        ppp,
                                                        &mut changed,
                                                        &mut layer_changed,
                                                    );
                                                }
                                                SettingsTab::Advanced => {
                                                    self.render_advanced_tab(
                                                        ui,
                                                        ppp,
                                                        &mut changed,
                                                        &mut resize_changed,
                                                        &mut layer_changed,
                                                    );
                                                }
                                            }
                                        }
                                        ui.add_space(16.0);
                                    });
                                });
                            });
                    });

                if changed || resize_changed || layer_changed {
                    self.apply_settings_changes(&parent_ctx, resize_changed, layer_changed);
                }

                if close_clicked {
                    sctx.send_viewport_cmd(ViewportCommand::Visible(false));
                    self.close_settings();
                }
            });
        }

        let sleep_ms = if self.settings_visible {
            300
        } else if self.is_sleeping {
            if self.settings.keep_visible_win_d {
                550
            } else {
                1200
            }
        } else {
            250
        };
        ctx.request_repaint_after(Duration::from_millis(sleep_ms));
    }
}

// ---------- Settings Tabs ----------

impl SearchifyApp {
    fn render_search_results(&mut self, ui: &mut egui::Ui, q: &str) {
        let entries: &[(&str, &str, SettingsTab)] = &[
            ("Open Searchify at login", "Startup and quitting", SettingsTab::General),
            (
                "Fast startup (skip Windows delay)",
                "Disables Explorer 10s delay & uses Priority 4 task",
                SettingsTab::General,
            ),
            (
                "Launch before other apps (needs administrator access)",
                "HighestAvailable Priority 2 logon task",
                SettingsTab::General,
            ),
            (
                "Sleep & save RAM when idle",
                "Trim unused RAM pages when Searchify isn't used",
                SettingsTab::General,
            ),
            (
                "Boost process priority",
                "Higher CPU priority for snappy response",
                SettingsTab::General,
            ),
            ("Clear search after searching", "Behavior checkbox", SettingsTab::General),
            ("Open typed URLs directly", "Navigate straight to websites", SettingsTab::General),
            (
                "Search Engine",
                "DuckDuckGo, No AI, Google, Brave, Startpage, Custom",
                SettingsTab::SearchEngine,
            ),
            ("Custom search URL", "Use any engine with {query}", SettingsTab::SearchEngine),
            (
                "Custom search label / name",
                "Rename the placeholder text in the search bar",
                SettingsTab::Appearance,
            ),
            (
                "Theme presets & custom colors",
                "Dark Charcoal, OLED, Frosted Slate, Light, Custom RGB",
                SettingsTab::Appearance,
            ),
            ("Opacity / transparency", "Adjust widget background opacity", SettingsTab::Appearance),
            ("Corner radius / pill shape", "Roundness of widget corners", SettingsTab::Appearance),
            ("Width & height size", "Resize the search bar", SettingsTab::Appearance),
            ("Font size & padding", "Text size and spacing", SettingsTab::Appearance),
            ("Border & icons", "Show border, search icon, submit arrow", SettingsTab::Appearance),
            (
                "Stay visible on Win + D",
                "Pin widget to desktop shell so Show Desktop won't hide it",
                SettingsTab::Position,
            ),
            (
                "Window layer / desktop only / on top",
                "Control stacking behind or above apps",
                SettingsTab::Position,
            ),
            (
                "Lock position",
                "Prevent dragging and keep fixed coordinates",
                SettingsTab::Position,
            ),
            (
                "Remember position on startup",
                "Restore last location on Windows boot",
                SettingsTab::Position,
            ),
            ("Snap position & center", "Quick screen placement buttons", SettingsTab::Position),
            ("Show in taskbar", "Toggle taskbar entry visibility", SettingsTab::Position),
            ("Reset settings & open config folder", "Manage settings.json", SettingsTab::Advanced),
        ];

        section_heading(ui, "Matching Settings");
        let matches: Vec<_> = entries
            .iter()
            .filter(|(title, desc, tab)| {
                title.to_lowercase().contains(q)
                    || desc.to_lowercase().contains(q)
                    || tab.title().to_lowercase().contains(q)
            })
            .collect();

        settings_card(ui, |ui| {
            if matches.is_empty() {
                ui.label(
                    RichText::new("No matching settings found.")
                        .size(13.0)
                        .color(TEXT_MUTED),
                );
            } else {
                for (idx, (title, desc, tab)) in matches.iter().enumerate() {
                    if idx > 0 {
                        card_divider(ui);
                    }
                    ui.horizontal(|ui| {
                        ui.vertical(|ui| {
                            ui.spacing_mut().item_spacing.y = 2.0;
                            ui.label(RichText::new(*title).size(13.5).color(TEXT_PRIMARY));
                            ui.label(RichText::new(*desc).size(11.5).color(TEXT_MUTED));
                        });
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            if secondary_button(ui, tab.title()).clicked() {
                                self.settings_search.clear();
                                self.navigate_to_tab(*tab);
                            }
                        });
                    });
                }
            }
        });
    }

    fn render_general_tab(&mut self, ui: &mut egui::Ui, changed: &mut bool) {
        section_heading(ui, "Startup and quitting");
        settings_card(ui, |ui| {
            let mut login_toggled = false;
            setting_toggle_row(
                ui,
                "Open Searchify at login",
                Some("Automatically launch Searchify when you sign in to Windows."),
                &mut self.settings.launch_at_login,
                |_| login_toggled = true,
            );
            if login_toggled {
                let (ok, msg) = win_startup::apply(
                    self.settings.launch_at_login,
                    self.settings.fast_startup,
                    self.settings.admin_startup_priority,
                );
                if !ok && self.settings.launch_at_login {
                    self.settings.launch_at_login = false;
                }
                self.startup_status = Some(msg);
                *changed = true;
            }

            card_divider(ui);

            let mut fast_toggled = false;
            setting_toggle_row(
                ui,
                "Fast startup (skip Windows delay)",
                Some(
                    "Sets Explorer StartupDelayInMSec=0 and creates a Priority 4 task with zero delay (no admin needed).",
                ),
                &mut self.settings.fast_startup,
                |_| fast_toggled = true,
            );
            if fast_toggled {
                if self.settings.launch_at_login {
                    let (_, msg) = win_startup::apply(
                        true,
                        self.settings.fast_startup,
                        self.settings.admin_startup_priority,
                    );
                    self.startup_status = Some(msg);
                }
                *changed = true;
            }

            card_divider(ui);

            let mut admin_toggled = false;
            setting_toggle_row(
                ui,
                "Launch before other apps (needs administrator access)",
                Some(
                    "Uses an elevated Priority 2 logon task to start ahead of normal startup apps. Right-click searchify.exe and run as administrator once to apply.",
                ),
                &mut self.settings.admin_startup_priority,
                |_| admin_toggled = true,
            );
            if admin_toggled {
                if self.settings.admin_startup_priority {
                    let (ok, msg) = win_startup::apply(true, self.settings.fast_startup, true);
                    if ok {
                        self.settings.launch_at_login = true;
                    } else {
                        self.settings.admin_startup_priority = false;
                    }
                    self.startup_status = Some(msg);
                } else if self.settings.launch_at_login {
                    let (_, msg) = win_startup::apply(true, self.settings.fast_startup, false);
                    self.startup_status = Some(msg);
                }
                *changed = true;
            }

            if let Some(status) = &self.startup_status {
                card_divider(ui);
                let col = if status.contains("Needs administrator") || status.contains("Failed") {
                    Color32::from_rgb(255, 179, 64)
                } else {
                    ACCENT_BLUE
                };
                ui.add(egui::Label::new(RichText::new(status).size(12.0).color(col)).wrap());
            }
        });

        ui.add_space(18.0);
        section_heading(ui, "Performance & RAM saver");
        settings_card(ui, |ui| {
            setting_toggle_row(
                ui,
                "Sleep & save RAM when idle",
                Some(
                    "Reduces background wakeups, closes unused Settings buffers, and trims RAM when not used.",
                ),
                &mut self.settings.sleep_when_idle,
                |_| *changed = true,
            );

            if self.settings.sleep_when_idle {
                card_divider(ui);
                let mut secs = self.settings.sleep_after_secs as f32;
                let txt = format!("{} s", self.settings.sleep_after_secs);
                if slider_row(ui, "Sleep after idle", &mut secs, 5.0..=120.0, &txt) {
                    self.settings.sleep_after_secs = secs.round() as u32;
                    *changed = true;
                }
            }

            card_divider(ui);

            setting_toggle_row(
                ui,
                "Boost process priority",
                Some("Runs at Above Normal priority for snappy launch and instant typing."),
                &mut self.settings.high_priority,
                |val| {
                    win_util::apply_priority(val);
                    *changed = true;
                },
            );

            card_divider(ui);

            ui.horizontal(|ui| {
                ui.vertical(|ui| {
                    ui.label(RichText::new("Memory cleanup").size(13.5).color(TEXT_PRIMARY));
                    let sub = self
                        .ram_status
                        .as_deref()
                        .unwrap_or("Release unused RAM pages back to Windows right away.");
                    ui.label(RichText::new(sub).size(11.5).color(TEXT_MUTED));
                });
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if secondary_button(ui, "Trim RAM Now").clicked() {
                        win_util::trim_ram();
                        self.ram_status =
                            Some("Unused memory pages trimmed back to Windows.".to_string());
                    }
                });
            });
        });

        ui.add_space(18.0);
        section_heading(ui, "Search behavior");
        settings_card(ui, |ui| {
            ui.label(
                RichText::new("Active options")
                    .size(13.0)
                    .strong()
                    .color(TEXT_PRIMARY),
            );
            ui.label(
                RichText::new("Blue checkmarks indicate enabled behaviors.")
                    .size(11.5)
                    .color(TEXT_MUTED),
            );
            ui.add_space(6.0);

            if checkbox_row(
                ui,
                "Clear search text after submitting",
                &mut self.settings.clear_after_search,
            ) {
                *changed = true;
            }
            if checkbox_row(
                ui,
                "Keep focus in search bar after searching",
                &mut self.settings.refocus_after_search,
            ) {
                *changed = true;
            }
            if checkbox_row(
                ui,
                "Open typed URLs directly (e.g. youtube.com)",
                &mut self.settings.open_direct_urls,
            ) {
                *changed = true;
            }
            if checkbox_row(
                ui,
                "Remember exact widget position on startup",
                &mut self.settings.remember_position,
            ) {
                *changed = true;
            }
        });

        ui.add_space(18.0);
        section_heading(ui, "Quick status");
        settings_card(ui, |ui| {
            ui.horizontal(|ui| {
                ui.label(
                    RichText::new("Current search engine")
                        .size(13.5)
                        .color(TEXT_PRIMARY),
                );
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if secondary_button(ui, "Change...").clicked() {
                        self.navigate_to_tab(SettingsTab::SearchEngine);
                    }
                    ui.label(
                        RichText::new(self.settings.engine.display_name())
                            .size(13.0)
                            .color(TEXT_MUTED),
                    );
                });
            });
            card_divider(ui);
            ui.horizontal(|ui| {
                ui.label(
                    RichText::new("Search bar label")
                        .size(13.5)
                        .color(TEXT_PRIMARY),
                );
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if secondary_button(ui, "Edit...").clicked() {
                        self.navigate_to_tab(SettingsTab::Appearance);
                    }
                    ui.label(
                        RichText::new(self.settings.active_placeholder())
                            .size(13.0)
                            .color(TEXT_MUTED),
                    );
                });
            });
        });
    }

    fn render_engine_tab(&mut self, ui: &mut egui::Ui, changed: &mut bool) {
        section_heading(ui, "Default search engine");
        settings_card(ui, |ui| {
            for (i, eng) in SearchEngine::ALL.into_iter().enumerate() {
                if i > 0 {
                    card_divider(ui);
                }
                let selected = self.settings.engine == eng;
                if radio_option_row(ui, eng.display_name(), eng.description(), selected).clicked() {
                    self.settings.engine = eng;
                    *changed = true;
                }
            }
        });

        if self.settings.engine == SearchEngine::Custom {
            ui.add_space(18.0);
            section_heading(ui, "Custom search engine");
            settings_card(ui, |ui| {
                ui.label(RichText::new("Engine name").size(12.5).color(TEXT_MUTED));
                ui.add_space(2.0);
                if styled_text_input(
                    ui,
                    &mut self.settings.custom_engine_name,
                    "e.g. Kagi or SearXNG",
                ) {
                    *changed = true;
                }
                ui.add_space(10.0);
                ui.label(
                    RichText::new("Search URL (use {query} where the search terms go)")
                        .size(12.5)
                        .color(TEXT_MUTED),
                );
                ui.add_space(2.0);
                if styled_text_input(
                    ui,
                    &mut self.settings.custom_engine_url,
                    "https://example.com/search?q={query}",
                ) {
                    *changed = true;
                }
            });
        }

        ui.add_space(18.0);
        section_heading(ui, "Search label tip");
        settings_card(ui, |ui| {
            ui.horizontal(|ui| {
                ui.label(
                    RichText::new("Want a custom placeholder instead of the engine name?")
                        .size(13.0)
                        .color(TEXT_PRIMARY),
                );
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if primary_button(ui, "Customize Label").clicked() {
                        self.navigate_to_tab(SettingsTab::Appearance);
                    }
                });
            });
        });
    }

    fn render_appearance_tab(
        &mut self,
        ui: &mut egui::Ui,
        changed: &mut bool,
        resize_changed: &mut bool,
    ) {
        section_heading(ui, "Preview");
        settings_card(ui, |ui| {
            let (bg, text_col, hint_col, border_col) = self.settings.colors();
            let preview_w = self.settings.width.min(480.0);
            let preview_h = self.settings.height.min(68.0);
            let stroke = if self.settings.show_border && self.settings.border_width > 0.0 {
                Stroke::new(self.settings.border_width, border_col)
            } else {
                Stroke::NONE
            };

            ui.vertical_centered(|ui| {
                ui.add_space(4.0);
                let (rect, _) =
                    ui.allocate_exact_size(Vec2::new(preview_w, preview_h), Sense::hover());
                let p = ui.painter();
                p.rect(
                    rect,
                    Rounding::same(self.settings.corner_radius.min(preview_h * 0.5)),
                    bg,
                    stroke,
                );

                let mut left_x = rect.left() + self.settings.padding_x.min(28.0);
                if self.settings.show_search_icon {
                    draw_search_icon(
                        p,
                        Pos2::new(left_x + 9.0, rect.center().y),
                        0.95_f32,
                        hint_col,
                    );
                    left_x += 28.0;
                }

                p.text(
                    Pos2::new(left_x, rect.center().y),
                    Align2::LEFT_CENTER,
                    self.settings.active_placeholder(),
                    FontId::proportional(self.settings.font_size.min(20.0)),
                    hint_col,
                );

                if self.settings.show_submit_arrow {
                    draw_return_arrow(
                        p,
                        Pos2::new(
                            rect.right() - self.settings.padding_x.min(28.0) - 9.0,
                            rect.center().y,
                        ),
                        text_col.linear_multiply(0.8),
                    );
                }
                ui.add_space(4.0);
            });
        });

        ui.add_space(18.0);
        section_heading(ui, "Search bar label");
        settings_card(ui, |ui| {
            setting_toggle_row(
                ui,
                "Use custom search label",
                Some("Override the default engine name shown inside the search bar."),
                &mut self.settings.use_custom_label,
                |_| *changed = true,
            );

            card_divider(ui);

            ui.horizontal(|ui| {
                let hint = self.settings.engine.placeholder();
                let resp = ui.add_sized(
                    [ui.available_width() - 78.0, 32.0],
                    egui::TextEdit::singleline(&mut self.settings.custom_label)
                        .hint_text(RichText::new(hint).size(13.0).color(TEXT_MUTED))
                        .font(FontId::proportional(13.5))
                        .text_color(TEXT_PRIMARY)
                        .margin(Margin::symmetric(10.0, 6.0)),
                );
                if resp.changed() {
                    if !self.settings.custom_label.trim().is_empty() {
                        self.settings.use_custom_label = true;
                    }
                    *changed = true;
                }
                if secondary_button(ui, "Reset").clicked() {
                    self.settings.custom_label.clear();
                    self.settings.use_custom_label = false;
                    *changed = true;
                }
            });
        });

        ui.add_space(18.0);
        section_heading(ui, "Theme");
        settings_card(ui, |ui| {
            let active = self.settings.theme_preset;
            for (i, preset) in ThemePreset::ALL.into_iter().enumerate() {
                if i > 0 {
                    card_divider(ui);
                }
                if theme_preset_row(ui, preset, active == preset).clicked() {
                    self.settings.theme_preset = preset;
                    *changed = true;
                }
            }

            if active == ThemePreset::Custom {
                card_divider(ui);
                ui.add_space(4.0);
                color_row(ui, "Background", &mut self.settings.custom_bg, changed);
                color_row(ui, "Text", &mut self.settings.custom_text, changed);
                color_row(ui, "Placeholder & Icons", &mut self.settings.custom_hint, changed);
                color_row(ui, "Border", &mut self.settings.custom_border, changed);
            }
        });

        ui.add_space(18.0);
        section_heading(ui, "Shape & dimensions");
        settings_card(ui, |ui| {
            let mut op = self.settings.opacity as f32;
            let pct = format!("{}%", ((op / 255.0) * 100.0).round() as i32);
            if slider_row(ui, "Opacity", &mut op, 100.0..=255.0, &pct) {
                self.settings.opacity = op.round() as u8;
                *changed = true;
            }

            card_divider(ui);

            let max_r = (self.settings.height * 0.5).round();
            let rad_txt = format!("{} px", self.settings.corner_radius.round() as i32);
            if slider_row(
                ui,
                "Corner radius",
                &mut self.settings.corner_radius,
                0.0..=max_r,
                &rad_txt,
            ) {
                *resize_changed = true;
            }
            ui.add_space(4.0);
            ui.horizontal(|ui| {
                for (name, r) in [
                    ("Square", 0.0),
                    ("Soft", 8.0),
                    ("Rounded", 18.0),
                    ("Pill", max_r),
                ] {
                    let selected = (self.settings.corner_radius - r).abs() < 1.0;
                    if preset_chip(ui, name, selected).clicked() {
                        self.settings.corner_radius = r;
                        *resize_changed = true;
                    }
                }
            });

            card_divider(ui);

            let w_txt = format!("{} px", self.settings.width.round() as i32);
            if slider_row(ui, "Width", &mut self.settings.width, 240.0..=620.0, &w_txt) {
                *resize_changed = true;
            }

            card_divider(ui);

            let h_txt = format!("{} px", self.settings.height.round() as i32);
            if slider_row(ui, "Height", &mut self.settings.height, 38.0..=76.0, &h_txt) {
                let new_max = self.settings.height * 0.5;
                if self.settings.corner_radius > new_max {
                    self.settings.corner_radius = new_max;
                }
                *resize_changed = true;
            }

            card_divider(ui);

            let fs_txt = format!("{:.1} px", self.settings.font_size);
            if slider_row(
                ui,
                "Font size",
                &mut self.settings.font_size,
                12.0..=22.0,
                &fs_txt,
            ) {
                *changed = true;
            }

            card_divider(ui);

            let pd_txt = format!("{} px", self.settings.padding_x.round() as i32);
            if slider_row(
                ui,
                "Side padding",
                &mut self.settings.padding_x,
                8.0..=28.0,
                &pd_txt,
            ) {
                *changed = true;
            }
        });

        ui.add_space(18.0);
        section_heading(ui, "Border & icons");
        settings_card(ui, |ui| {
            setting_toggle_row(
                ui,
                "Show border outline",
                None,
                &mut self.settings.show_border,
                |_| *changed = true,
            );
            if self.settings.show_border {
                let bw_txt = format!("{:.1} px", self.settings.border_width);
                if slider_row(
                    ui,
                    "Border thickness",
                    &mut self.settings.border_width,
                    0.5..=3.0,
                    &bw_txt,
                ) {
                    *changed = true;
                }
            }

            card_divider(ui);

            setting_toggle_row(
                ui,
                "Show magnifying glass icon",
                None,
                &mut self.settings.show_search_icon,
                |_| *changed = true,
            );

            card_divider(ui);

            setting_toggle_row(
                ui,
                "Show submit arrow button",
                None,
                &mut self.settings.show_submit_arrow,
                |_| *changed = true,
            );
        });
    }

    fn render_position_tab(
        &mut self,
        ui: &mut egui::Ui,
        ppp: f32,
        changed: &mut bool,
        layer_changed: &mut bool,
    ) {
        section_heading(ui, "Window layer");
        settings_card(ui, |ui| {
            let current = self.settings.window_layer;
            for (i, layer) in WindowLayer::ALL.into_iter().enumerate() {
                if i > 0 {
                    card_divider(ui);
                }
                if radio_option_row(ui, layer.label(), layer.description(), current == layer)
                    .clicked()
                {
                    self.settings.window_layer = layer;
                    *layer_changed = true;
                }
            }
        });

        ui.add_space(18.0);
        section_heading(ui, "Show Desktop (Win + D)");
        settings_card(ui, |ui| {
            let mut wind_toggled = false;
            setting_toggle_row(
                ui,
                "Stay visible when pressing Win + D",
                Some(
                    "Attaches Searchify to Windows' desktop host so Show Desktop never hides or minimizes it.",
                ),
                &mut self.settings.keep_visible_win_d,
                |_| wind_toggled = true,
            );
            if wind_toggled {
                win_util::set_desktop_owner(self.widget_hwnd, self.settings.keep_visible_win_d);
                self.applied_desktop_owner = true;
                *layer_changed = true;
            }
        });

        ui.add_space(18.0);
        section_heading(ui, "Position lock & saving");
        settings_card(ui, |ui| {
            let mut locked_toggled = false;
            setting_toggle_row(
                ui,
                "Lock position",
                Some("Prevents dragging and keeps the widget pinned at its saved coordinates."),
                &mut self.settings.locked,
                |_| locked_toggled = true,
            );
            if locked_toggled {
                self.save_current_position_now(ppp);
                *changed = true;
            }

            card_divider(ui);

            let mut remember_toggled = false;
            setting_toggle_row(
                ui,
                "Remember position on startup",
                Some("Restores the exact pixel location every time Windows starts."),
                &mut self.settings.remember_position,
                |_| remember_toggled = true,
            );
            if remember_toggled {
                self.save_current_position_now(ppp);
                *changed = true;
            }

            card_divider(ui);

            let mut taskbar_toggled = false;
            setting_toggle_row(
                ui,
                "Show in taskbar",
                Some("Applies tool-window style immediately; full taskbar refresh on restart."),
                &mut self.settings.show_in_taskbar,
                |_| taskbar_toggled = true,
            );
            if taskbar_toggled {
                self.applied_toolwindow = None;
                *changed = true;
            }

            card_divider(ui);

            let pos_str = match self.live_pos.or(self.settings.pos_x.zip(self.settings.pos_y)) {
                Some((x, y)) => format!("X: {} px,  Y: {} px", x, y),
                None => "Default position".to_string(),
            };
            ui.horizontal(|ui| {
                ui.vertical(|ui| {
                    ui.label(
                        RichText::new("Current location")
                            .size(13.5)
                            .color(TEXT_PRIMARY),
                    );
                    ui.label(RichText::new(pos_str).size(12.0).color(TEXT_MUTED));
                });
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if primary_button(ui, "Save Current").clicked() {
                        self.save_current_position_now(ppp);
                    }
                });
            });
        });

        ui.add_space(18.0);
        section_heading(ui, "Quick snap placement");
        settings_card(ui, |ui| {
            let (sw, sh) = win_util::primary_screen_size();
            let ww = (self.settings.width * ppp) as i32;
            let wh = (self.settings.height * ppp) as i32;
            let pad = (28.0 * ppp) as i32;

            ui.horizontal_wrapped(|ui| {
                if secondary_button(ui, "Top Left").clicked() {
                    self.snap_position(pad, pad, ppp);
                }
                if secondary_button(ui, "Top Center").clicked() {
                    self.snap_position((sw - ww) / 2, pad, ppp);
                }
                if secondary_button(ui, "Top Right").clicked() {
                    self.snap_position(sw - ww - pad, pad, ppp);
                }
                if secondary_button(ui, "Center").clicked() {
                    self.snap_position((sw - ww) / 2, (sh - wh) / 2, ppp);
                }
                if secondary_button(ui, "Bottom Center").clicked() {
                    self.snap_position((sw - ww) / 2, sh - wh - (64.0 * ppp) as i32, ppp);
                }
            });
        });
    }

    fn render_advanced_tab(
        &mut self,
        ui: &mut egui::Ui,
        ppp: f32,
        changed: &mut bool,
        resize_changed: &mut bool,
        layer_changed: &mut bool,
    ) {
        section_heading(ui, "Configuration file");
        settings_card(ui, |ui| {
            ui.horizontal(|ui| {
                ui.vertical(|ui| {
                    ui.label(
                        RichText::new("Settings file")
                            .size(13.5)
                            .color(TEXT_PRIMARY),
                    );
                    ui.label(
                        RichText::new(&self.settings_path_str)
                            .size(11.5)
                            .color(TEXT_MUTED),
                    );
                });
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if secondary_button(ui, "Open Folder").clicked() {
                        if let Some(dir) = Path::new(&self.settings_path_str).parent() {
                            let _ = std::process::Command::new("explorer").arg(dir).spawn();
                        }
                    }
                });
            });
        });

        ui.add_space(18.0);
        section_heading(ui, "Reset");
        settings_card(ui, |ui| {
            ui.horizontal(|ui| {
                ui.vertical(|ui| {
                    ui.label(
                        RichText::new("Reset widget position")
                            .size(13.5)
                            .color(TEXT_PRIMARY),
                    );
                    ui.label(
                        RichText::new("Moves Searchify back to top-center of your main monitor.")
                            .size(11.5)
                            .color(TEXT_MUTED),
                    );
                });
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if secondary_button(ui, "Reset Position").clicked() {
                        let (sw, _) = win_util::primary_screen_size();
                        let ww = (self.settings.width * ppp) as i32;
                        self.snap_position((sw - ww) / 2, (44.0 * ppp) as i32, ppp);
                    }
                });
            });

            card_divider(ui);

            ui.horizontal(|ui| {
                ui.vertical(|ui| {
                    ui.label(
                        RichText::new("Reset all settings")
                            .size(13.5)
                            .color(TEXT_PRIMARY),
                    );
                    ui.label(
                        RichText::new(if self.confirm_reset {
                            "Click Confirm Reset to restore all defaults."
                        } else {
                            "Restores appearance, search label, and window defaults."
                        })
                        .size(11.5)
                        .color(if self.confirm_reset {
                            DANGER_RED
                        } else {
                            TEXT_MUTED
                        }),
                    );
                });
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if self.confirm_reset {
                        if danger_button(ui, "Confirm Reset").clicked() {
                            let launch = self.settings.launch_at_login;
                            let fast = self.settings.fast_startup;
                            let admin = self.settings.admin_startup_priority;
                            self.settings = Settings::default();
                            self.settings.launch_at_login = launch;
                            self.settings.fast_startup = fast;
                            self.settings.admin_startup_priority = admin;
                            self.confirm_reset = false;
                            self.applied_desktop_owner = false;
                            self.applied_toolwindow = None;
                            *changed = true;
                            *resize_changed = true;
                            *layer_changed = true;
                        }
                    } else if secondary_button(ui, "Reset Defaults").clicked() {
                        self.confirm_reset = true;
                    }
                });
            });
        });

        ui.add_space(18.0);
        section_heading(ui, "About");
        settings_card(ui, |ui| {
            ui.horizontal(|ui| {
                ui.label(RichText::new(APP_NAME).size(13.5).color(TEXT_PRIMARY));
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    ui.label(RichText::new("v0.2.0").size(12.5).color(TEXT_MUTED));
                });
            });
        });
    }
}

// ---------- UI Helper Components ----------

fn apply_settings_theme(ctx: &egui::Context) {
    let mut style = (*ctx.style()).clone();
    style.visuals.dark_mode = true;
    style.visuals.panel_fill = CONTENT_BG;
    style.visuals.window_fill = CONTENT_BG;
    style.visuals.extreme_bg_color = INPUT_BG;
    style.visuals.window_shadow = egui::epaint::Shadow::NONE;
    style.visuals.popup_shadow = egui::epaint::Shadow::NONE;
    style.visuals.selection.bg_fill = ACCENT_BLUE;
    style.visuals.selection.stroke = Stroke::new(1.0_f32, Color32::WHITE);
    style.visuals.widgets.inactive.bg_fill = BTN_SEC_BG;
    style.visuals.widgets.inactive.bg_stroke = Stroke::new(1.0_f32, INPUT_BORDER);
    style.visuals.widgets.inactive.rounding = Rounding::same(6.0);
    style.visuals.widgets.inactive.fg_stroke = Stroke::new(1.0_f32, TEXT_PRIMARY);
    style.visuals.widgets.hovered.bg_fill = BTN_SEC_HOVER;
    style.visuals.widgets.hovered.bg_stroke =
        Stroke::new(1.0_f32, Color32::from_rgb(95, 95, 102));
    style.visuals.widgets.hovered.rounding = Rounding::same(6.0);
    style.visuals.widgets.active.bg_fill = ACCENT_BLUE;
    style.visuals.widgets.active.rounding = Rounding::same(6.0);
    ctx.set_style(style);
}

fn section_heading(ui: &mut egui::Ui, text: &str) {
    ui.label(RichText::new(text).size(13.0).strong().color(TEXT_PRIMARY));
    ui.add_space(6.0);
}

fn settings_card(ui: &mut egui::Ui, add_contents: impl FnOnce(&mut egui::Ui)) {
    Frame::none()
        .fill(CARD_BG)
        .rounding(Rounding::same(10.0))
        .stroke(Stroke::new(1.0_f32, CARD_BORDER))
        .inner_margin(Margin::symmetric(14.0, 12.0))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            add_contents(ui);
        });
}

fn card_divider(ui: &mut egui::Ui) {
    ui.add_space(7.0);
    let (rect, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 1.0), Sense::hover());
    ui.painter().line_segment(
        [rect.left_center(), rect.right_center()],
        Stroke::new(1.0_f32, DIVIDER_COL),
    );
    ui.add_space(7.0);
}

fn color_row(ui: &mut egui::Ui, label: &str, rgb: &mut [u8; 3], changed: &mut bool) {
    ui.horizontal(|ui| {
        ui.label(RichText::new(label).size(13.0).color(TEXT_PRIMARY));
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            if ui.color_edit_button_srgb(rgb).changed() {
                *changed = true;
            }
        });
    });
}

fn setting_toggle_row(
    ui: &mut egui::Ui,
    label: &str,
    subtitle: Option<&str>,
    value: &mut bool,
    on_change: impl FnOnce(bool),
) {
    let mut toggled = false;
    ui.horizontal(|ui| {
        ui.vertical(|ui| {
            ui.spacing_mut().item_spacing.y = 2.0;
            ui.label(RichText::new(label).size(13.5).color(TEXT_PRIMARY));
            if let Some(sub) = subtitle {
                ui.add(egui::Label::new(RichText::new(sub).size(11.5).color(TEXT_MUTED)).wrap());
            }
        });
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            if pill_toggle(ui, value).clicked() {
                toggled = true;
            }
        });
    });
    if toggled {
        on_change(*value);
    }
}

fn pill_toggle(ui: &mut egui::Ui, on: &mut bool) -> egui::Response {
    let (rect, mut resp) = ui.allocate_exact_size(Vec2::new(38.0, 22.0), Sense::click());
    if resp.clicked() {
        *on = !*on;
        resp.mark_changed();
    }
    let t = ui.ctx().animate_bool(resp.id, *on);
    let track_col = lerp_color(TOGGLE_OFF, ACCENT_BLUE, t);
    let radius = rect.height() * 0.5;
    ui.painter()
        .rect_filled(rect, Rounding::same(radius), track_col);

    let cx = egui::lerp((rect.left() + radius)..=(rect.right() - radius), t);
    ui.painter()
        .circle_filled(Pos2::new(cx, rect.center().y), 8.0, Color32::WHITE);

    resp.on_hover_cursor(CursorIcon::PointingHand)
}

fn checkbox_row(ui: &mut egui::Ui, label: &str, value: &mut bool) -> bool {
    let (row_rect, mut resp) =
        ui.allocate_exact_size(Vec2::new(ui.available_width(), 24.0), Sense::click());
    if resp.clicked() {
        *value = !*value;
        resp.mark_changed();
    }

    let box_rect = Rect::from_center_size(
        Pos2::new(row_rect.left() + 9.0, row_rect.center().y),
        Vec2::splat(16.0),
    );
    if *value {
        ui.painter()
            .rect_filled(box_rect, Rounding::same(4.5), ACCENT_BLUE);
        draw_checkmark(ui.painter(), box_rect.center(), 1.0_f32, Color32::WHITE);
    } else {
        let fill = if resp.hovered() {
            Color32::from_rgb(66, 66, 70)
        } else {
            Color32::from_rgb(52, 52, 56)
        };
        ui.painter().rect(
            box_rect,
            Rounding::same(4.5),
            fill,
            Stroke::new(1.0_f32, Color32::from_rgb(92, 92, 98)),
        );
    }

    ui.painter().text(
        Pos2::new(row_rect.left() + 26.0, row_rect.center().y),
        Align2::LEFT_CENTER,
        label,
        FontId::proportional(13.0),
        TEXT_PRIMARY,
    );

    resp.on_hover_cursor(CursorIcon::PointingHand).clicked()
}

fn draw_radio_indicator(p: &egui::Painter, center: Pos2, radius: f32, selected: bool) {
    if selected {
        p.circle_filled(center, radius, ACCENT_BLUE);
        draw_checkmark(p, center, radius / 9.5_f32, Color32::WHITE);
    } else {
        p.circle_stroke(
            center,
            radius - 0.5,
            Stroke::new(1.4_f32, Color32::from_rgb(98, 98, 104)),
        );
    }
}

fn draw_selection_bg(p: &egui::Painter, rect: Rect, hovered: bool, selected: bool) {
    let r = rect.expand2(Vec2::new(4.0, 2.0));
    if selected {
        p.rect(
            r,
            Rounding::same(7.0),
            Color32::from_rgba_unmultiplied(10, 132, 255, 24),
            Stroke::new(1.0_f32, Color32::from_rgba_unmultiplied(10, 132, 255, 140)),
        );
    } else if hovered {
        p.rect_filled(
            r,
            Rounding::same(7.0),
            Color32::from_rgba_unmultiplied(255, 255, 255, 10),
        );
    }
}

fn radio_option_row(
    ui: &mut egui::Ui,
    title: &str,
    description: &str,
    selected: bool,
) -> egui::Response {
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 40.0), Sense::click());
    let p = ui.painter();
    draw_selection_bg(p, rect, resp.hovered(), selected);

    p.text(
        Pos2::new(rect.left() + 6.0, rect.center().y - 8.0),
        Align2::LEFT_CENTER,
        title,
        FontId::proportional(13.5),
        TEXT_PRIMARY,
    );
    p.text(
        Pos2::new(rect.left() + 6.0, rect.center().y + 9.0),
        Align2::LEFT_CENTER,
        description,
        FontId::proportional(11.5),
        TEXT_MUTED,
    );
    draw_radio_indicator(p, Pos2::new(rect.right() - 14.0, rect.center().y), 9.0, selected);

    resp.on_hover_cursor(CursorIcon::PointingHand)
}

fn theme_preset_row(ui: &mut egui::Ui, preset: ThemePreset, selected: bool) -> egui::Response {
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 32.0), Sense::click());
    let p = ui.painter();
    draw_selection_bg(p, rect, resp.hovered(), selected);

    let swatch_col = match preset {
        ThemePreset::DarkCharcoal => Color32::from_rgb(28, 28, 30),
        ThemePreset::MidnightOled => Color32::from_rgb(8, 8, 10),
        ThemePreset::FrostedSlate => Color32::from_rgb(44, 48, 58),
        ThemePreset::Light => Color32::from_rgb(245, 245, 248),
        ThemePreset::Custom => ACCENT_BLUE,
    };
    let sw = Rect::from_center_size(
        Pos2::new(rect.left() + 14.0, rect.center().y),
        Vec2::splat(18.0),
    );
    p.rect(
        sw,
        Rounding::same(5.0),
        swatch_col,
        Stroke::new(1.0_f32, Color32::from_rgb(95, 95, 102)),
    );
    p.text(
        Pos2::new(rect.left() + 34.0, rect.center().y),
        Align2::LEFT_CENTER,
        preset.label(),
        FontId::proportional(13.5),
        TEXT_PRIMARY,
    );
    draw_radio_indicator(p, Pos2::new(rect.right() - 14.0, rect.center().y), 8.5, selected);

    resp.on_hover_cursor(CursorIcon::PointingHand)
}

fn slider_row(
    ui: &mut egui::Ui,
    label: &str,
    value: &mut f32,
    range: std::ops::RangeInclusive<f32>,
    readout: &str,
) -> bool {
    let mut changed = false;
    ui.horizontal(|ui| {
        ui.label(RichText::new(label).size(13.5).color(TEXT_PRIMARY));
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            Frame::none()
                .fill(INPUT_BG)
                .rounding(Rounding::same(5.0))
                .stroke(Stroke::new(1.0_f32, INPUT_BORDER))
                .inner_margin(Margin::symmetric(7.0, 2.0))
                .show(ui, |ui| {
                    ui.set_min_width(44.0);
                    ui.with_layout(
                        Layout::centered_and_justified(egui::Direction::LeftToRight),
                        |ui| {
                            ui.label(RichText::new(readout).size(11.5).color(TEXT_PRIMARY));
                        },
                    );
                });
            ui.add_space(6.0);
            if ui
                .add(egui::Slider::new(value, range).show_value(false))
                .changed()
            {
                changed = true;
            }
        });
    });
    changed
}

fn styled_button(
    ui: &mut egui::Ui,
    label: &str,
    fill: Color32,
    text_col: Color32,
    stroke: Stroke,
    min_size: Vec2,
    rounding: f32,
    font_size: f32,
) -> egui::Response {
    let btn = egui::Button::new(RichText::new(label).size(font_size).color(text_col))
        .fill(fill)
        .stroke(stroke)
        .rounding(Rounding::same(rounding))
        .min_size(min_size);
    ui.add(btn).on_hover_cursor(CursorIcon::PointingHand)
}

fn preset_chip(ui: &mut egui::Ui, label: &str, selected: bool) -> egui::Response {
    let (bg, stroke) = if selected {
        (ACCENT_BLUE, Stroke::NONE)
    } else {
        (BTN_SEC_BG, Stroke::new(1.0_f32, INPUT_BORDER))
    };
    styled_button(
        ui,
        label,
        bg,
        Color32::WHITE,
        stroke,
        Vec2::new(66.0, 24.0),
        6.0,
        12.0,
    )
}

fn primary_button(ui: &mut egui::Ui, label: &str) -> egui::Response {
    let r = styled_button(
        ui,
        label,
        ACCENT_BLUE,
        Color32::WHITE,
        Stroke::NONE,
        Vec2::new(0.0, 28.0),
        7.0,
        12.5,
    );
    if r.hovered() {
        ui.painter()
            .rect_filled(r.rect, Rounding::same(7.0), ACCENT_BLUE_HOVER);
        ui.painter().text(
            r.rect.center(),
            Align2::CENTER_CENTER,
            label,
            FontId::proportional(12.5),
            Color32::WHITE,
        );
    }
    r
}

fn secondary_button(ui: &mut egui::Ui, label: &str) -> egui::Response {
    styled_button(
        ui,
        label,
        BTN_SEC_BG,
        TEXT_PRIMARY,
        Stroke::new(1.0_f32, Color32::from_rgb(78, 78, 84)),
        Vec2::new(0.0, 28.0),
        7.0,
        12.5,
    )
}

fn danger_button(ui: &mut egui::Ui, label: &str) -> egui::Response {
    styled_button(
        ui,
        label,
        DANGER_RED,
        Color32::WHITE,
        Stroke::NONE,
        Vec2::new(0.0, 28.0),
        7.0,
        12.5,
    )
}

fn styled_text_input(ui: &mut egui::Ui, text: &mut String, hint: &str) -> bool {
    ui.add_sized(
        [ui.available_width(), 32.0],
        egui::TextEdit::singleline(text)
            .hint_text(RichText::new(hint).size(13.0).color(TEXT_MUTED))
            .font(FontId::proportional(13.0))
            .text_color(TEXT_PRIMARY)
            .margin(Margin::symmetric(10.0, 6.0)),
    )
    .changed()
}

fn sidebar_tab_item(ui: &mut egui::Ui, tab: SettingsTab, selected: bool) -> egui::Response {
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 34.0), Sense::click());
    let bg = if selected {
        ACCENT_BLUE
    } else if resp.hovered() {
        Color32::from_rgb(42, 42, 45)
    } else {
        Color32::TRANSPARENT
    };
    ui.painter().rect_filled(rect, Rounding::same(8.0), bg);

    let badge_rect =
        Rect::from_center_size(Pos2::new(rect.left() + 18.0, rect.center().y), Vec2::splat(20.0));
    let badge_col = if selected {
        Color32::from_rgba_unmultiplied(255, 255, 255, 58)
    } else {
        match tab {
            SettingsTab::General => Color32::from_rgb(122, 122, 128),
            SettingsTab::SearchEngine => ACCENT_BLUE,
            SettingsTab::Appearance => Color32::from_rgb(94, 92, 230),
            SettingsTab::Position => Color32::from_rgb(255, 159, 10),
            SettingsTab::Advanced => Color32::from_rgb(142, 142, 147),
        }
    };
    ui.painter()
        .rect_filled(badge_rect, Rounding::same(5.5), badge_col);
    draw_tab_icon(ui.painter(), badge_rect.center(), tab, Color32::WHITE);

    ui.painter().text(
        Pos2::new(rect.left() + 36.0, rect.center().y),
        Align2::LEFT_CENTER,
        tab.title(),
        FontId::proportional(13.0),
        if selected { Color32::WHITE } else { TEXT_PRIMARY },
    );

    resp.on_hover_cursor(CursorIcon::PointingHand)
}

fn nav_arrow_button(ui: &mut egui::Ui, is_back: bool, enabled: bool) -> bool {
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(26.0, 26.0), Sense::click());
    if enabled && resp.hovered() {
        ui.painter().rect_filled(
            rect,
            Rounding::same(6.0),
            Color32::from_rgba_unmultiplied(255, 255, 255, 18),
        );
    }
    let col = if enabled {
        TEXT_PRIMARY
    } else {
        Color32::from_rgb(92, 92, 98)
    };
    let c = rect.center();
    let dx = if is_back { -2.5 } else { 2.5 };
    let st = Stroke::new(1.5_f32, col);
    ui.painter()
        .line_segment([Pos2::new(c.x - dx, c.y - 5.0), Pos2::new(c.x + dx, c.y)], st);
    ui.painter()
        .line_segment([Pos2::new(c.x + dx, c.y), Pos2::new(c.x - dx, c.y + 5.0)], st);
    enabled && resp.on_hover_cursor(CursorIcon::PointingHand).clicked()
}

#[derive(Clone, Copy)]
enum WinControl {
    Minimize,
    Maximize(bool),
    Close,
}

fn win_control_button(ui: &mut egui::Ui, kind: WinControl) -> egui::Response {
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(34.0, 28.0), Sense::click());
    if resp.hovered() {
        let hover_bg = match kind {
            WinControl::Close => Color32::from_rgb(232, 17, 35),
            _ => Color32::from_rgba_unmultiplied(255, 255, 255, 22),
        };
        ui.painter().rect_filled(rect, Rounding::same(6.0), hover_bg);
    }
    let col = if resp.hovered() {
        Color32::WHITE
    } else {
        Color32::from_rgb(198, 198, 204)
    };
    let st = Stroke::new(1.2_f32, col);
    let c = rect.center();
    let p = ui.painter();
    match kind {
        WinControl::Minimize => {
            p.line_segment([Pos2::new(c.x - 5.0, c.y), Pos2::new(c.x + 5.0, c.y)], st);
        }
        WinControl::Maximize(is_max) => {
            if is_max {
                let b = Rect::from_center_size(c + Vec2::new(-1.0, 1.0), Vec2::splat(7.5));
                p.rect_stroke(b, Rounding::ZERO, st);
                p.line_segment(
                    [Pos2::new(c.x - 2.5, c.y - 4.5), Pos2::new(c.x + 4.5, c.y - 4.5)],
                    st,
                );
                p.line_segment(
                    [Pos2::new(c.x + 4.5, c.y - 4.5), Pos2::new(c.x + 4.5, c.y + 2.5)],
                    st,
                );
            } else {
                p.rect_stroke(Rect::from_center_size(c, Vec2::splat(9.0)), Rounding::ZERO, st);
            }
        }
        WinControl::Close => {
            p.line_segment(
                [Pos2::new(c.x - 4.5, c.y - 4.5), Pos2::new(c.x + 4.5, c.y + 4.5)],
                st,
            );
            p.line_segment(
                [Pos2::new(c.x + 4.5, c.y - 4.5), Pos2::new(c.x - 4.5, c.y + 4.5)],
                st,
            );
        }
    }
    resp
}

// ---------- Vector Icons ----------

fn draw_search_icon(p: &egui::Painter, center: Pos2, scale: f32, color: Color32) {
    let c = center - Vec2::new(1.2 * scale, 1.2 * scale);
    let st = Stroke::new(1.6_f32 * scale, color);
    p.circle_stroke(c, 5.2 * scale, st);
    p.line_segment(
        [
            c + Vec2::new(3.8 * scale, 3.8 * scale),
            c + Vec2::new(7.0 * scale, 7.0 * scale),
        ],
        st,
    );
}

fn draw_return_arrow(p: &egui::Painter, c: Pos2, color: Color32) {
    let st = Stroke::new(1.6_f32, color);
    p.line_segment([Pos2::new(c.x + 5.0, c.y - 4.0), Pos2::new(c.x + 5.0, c.y + 2.0)], st);
    p.line_segment([Pos2::new(c.x + 5.0, c.y + 2.0), Pos2::new(c.x - 5.0, c.y + 2.0)], st);
    p.line_segment([Pos2::new(c.x - 5.0, c.y + 2.0), Pos2::new(c.x - 1.5, c.y - 1.5)], st);
    p.line_segment([Pos2::new(c.x - 5.0, c.y + 2.0), Pos2::new(c.x - 1.5, c.y + 5.5)], st);
}

fn draw_checkmark(p: &egui::Painter, c: Pos2, scale: f32, color: Color32) {
    let st = Stroke::new(1.8_f32 * scale, color);
    p.line_segment(
        [
            c + Vec2::new(-3.8 * scale, 0.2 * scale),
            c + Vec2::new(-1.1 * scale, 3.0 * scale),
        ],
        st,
    );
    p.line_segment(
        [
            c + Vec2::new(-1.1 * scale, 3.0 * scale),
            c + Vec2::new(4.2 * scale, -3.0 * scale),
        ],
        st,
    );
}

fn draw_tab_icon(p: &egui::Painter, c: Pos2, tab: SettingsTab, color: Color32) {
    let st = Stroke::new(1.35_f32, color);
    match tab {
        SettingsTab::General => {
            p.circle_stroke(c, 3.3, st);
            for i in 0..6 {
                let ang = (i as f32) * std::f32::consts::TAU / 6.0;
                let dir = Vec2::new(ang.cos(), ang.sin());
                p.line_segment([c + dir * 3.8, c + dir * 5.8], st);
            }
        }
        SettingsTab::SearchEngine => draw_search_icon(p, c, 0.72_f32, color),
        SettingsTab::Appearance => {
            p.circle_stroke(c, 5.2, st);
            let mut pts = Vec::new();
            for i in 0..=12 {
                let ang = -std::f32::consts::FRAC_PI_2 + (i as f32 / 12.0) * std::f32::consts::PI;
                pts.push(c + Vec2::new(ang.cos(), ang.sin()) * 4.8);
            }
            p.add(egui::Shape::convex_polygon(pts, color, Stroke::NONE));
        }
        SettingsTab::Position => {
            p.rect_stroke(
                Rect::from_center_size(c, Vec2::new(10.0, 8.0)),
                Rounding::same(1.8),
                st,
            );
            p.line_segment([c + Vec2::new(-5.0, -1.5), c + Vec2::new(5.0, -1.5)], st);
        }
        SettingsTab::Advanced => {
            p.line_segment([c + Vec2::new(-5.0, -2.5), c + Vec2::new(5.0, -2.5)], st);
            p.line_segment([c + Vec2::new(-5.0, 2.5), c + Vec2::new(5.0, 2.5)], st);
            p.circle_filled(c + Vec2::new(1.8, -2.5), 1.9, color);
            p.circle_filled(c + Vec2::new(-1.8, 2.5), 1.9, color);
        }
    }
}

fn lerp_color(a: Color32, b: Color32, t: f32) -> Color32 {
    let f = |x: u8, y: u8| ((x as f32) + ((y as f32) - (x as f32)) * t).round() as u8;
    Color32::from_rgb(f(a.r(), b.r()), f(a.g(), b.g()), f(a.b(), b.b()))
}

fn looks_like_url(s: &str) -> bool {
    if s.contains(' ') {
        return false;
    }
    if s.starts_with("http://") || s.starts_with("https://") {
        return true;
    }
    if let Some((host, _)) = s.split_once('/').or(Some((s, ""))) {
        if let Some((_, tld)) = host.rsplit_once('.') {
            return tld.len() >= 2 && tld.len() <= 10 && tld.chars().all(|c| c.is_ascii_alphabetic());
        }
    }
    false
}