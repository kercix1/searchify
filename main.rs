#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use eframe::egui::{
    self, Align, Align2, Color32, CursorIcon, FontFamily, FontId, Frame, Layout, Margin, Pos2,
    Rect, RichText, Rounding, ScrollArea, Sense, Stroke, Vec2, ViewportBuilder, ViewportCommand,
    ViewportId, WindowLevel,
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
use tray_icon::{Icon, MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};

const APP_NAME: &str = "Searchify";
const APP_VERSION: &str = "1.2.0";
const APP_VERSION_LABEL: &str = "v1.2";
const DEFAULT_GITHUB_REPO: &str = "kercix1/searchify";
const SETTINGS_TITLE: &str = "Searchify Settings";
const TRAY_MENU_TITLE: &str = "SearchifyMenu";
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

#[derive(Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
enum AnimStyle {
    Fluid,
    Bouncy,
    Snappy,
    None,
}

impl AnimStyle {
    fn label(self) -> &'static str {
        match self {
            AnimStyle::Fluid => "Fluid",
            AnimStyle::Bouncy => "Bouncy",
            AnimStyle::Snappy => "Snappy",
            AnimStyle::None => "Off",
        }
    }

    const ALL: [AnimStyle; 4] = [
        AnimStyle::Fluid,
        AnimStyle::Bouncy,
        AnimStyle::Snappy,
        AnimStyle::None,
    ];
}

#[derive(Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
enum TypingAnimStyle {
    WavePulse,
    KeystrokeSpark,
    SmoothCaret,
    Combined,
}

impl TypingAnimStyle {
    fn label(self) -> &'static str {
        match self {
            TypingAnimStyle::WavePulse => "Wave Pulse",
            TypingAnimStyle::KeystrokeSpark => "Keystroke Spark",
            TypingAnimStyle::SmoothCaret => "Smooth Caret",
            TypingAnimStyle::Combined => "Combined",
        }
    }

    fn description(self) -> &'static str {
        match self {
            TypingAnimStyle::WavePulse => "Glowing energy bar pulses smoothly along your text.",
            TypingAnimStyle::KeystrokeSpark => "Crisp expanding ripple spark on every keystroke.",
            TypingAnimStyle::SmoothCaret => "Spring-gliding accent bar tracks the end of your text.",
            TypingAnimStyle::Combined => "Smooth caret, pulsing wave bar, and keystroke sparks.",
        }
    }

    const ALL: [TypingAnimStyle; 4] = [
        TypingAnimStyle::WavePulse,
        TypingAnimStyle::KeystrokeSpark,
        TypingAnimStyle::SmoothCaret,
        TypingAnimStyle::Combined,
    ];
}

#[derive(Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
enum TypingBarPos {
    Bottom,
    Top,
    FullBorder,
}

impl TypingBarPos {
    fn label(self) -> &'static str {
        match self {
            TypingBarPos::Bottom => "Bottom",
            TypingBarPos::Top => "Top",
            TypingBarPos::FullBorder => "Border",
        }
    }

    const ALL: [TypingBarPos; 3] = [
        TypingBarPos::Bottom,
        TypingBarPos::Top,
        TypingBarPos::FullBorder,
    ];
}

#[derive(Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
enum TextAlign {
    Left,
    Center,
}

impl TextAlign {
    fn label(self) -> &'static str {
        match self {
            TextAlign::Left => "Left",
            TextAlign::Center => "Center",
        }
    }
}

#[derive(Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
enum FontChoice {
    Sans,
    Mono,
}

impl FontChoice {
    fn label(self) -> &'static str {
        match self {
            FontChoice::Sans => "Clean Sans",
            FontChoice::Mono => "Monospace",
        }
    }

    fn font_id(self, size: f32) -> FontId {
        match self {
            FontChoice::Sans => FontId::new(size, FontFamily::Proportional),
            FontChoice::Mono => FontId::new(size, FontFamily::Monospace),
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum SettingsTab {
    General,
    SearchEngine,
    Appearance,
    Animations,
    Position,
    Advanced,
}

impl SettingsTab {
    fn title(self) -> &'static str {
        match self {
            SettingsTab::General => "General",
            SettingsTab::SearchEngine => "Search Engine",
            SettingsTab::Appearance => "Appearance",
            SettingsTab::Animations => "Motion & Effects",
            SettingsTab::Position => "Position & Window",
            SettingsTab::Advanced => "Advanced",
        }
    }

    const ALL: [SettingsTab; 6] = [
        SettingsTab::General,
        SettingsTab::SearchEngine,
        SettingsTab::Appearance,
        SettingsTab::Animations,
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
fn default_anim_style() -> AnimStyle {
    AnimStyle::Fluid
}
fn default_typing_style() -> TypingAnimStyle {
    TypingAnimStyle::Combined
}
fn default_typing_pos() -> TypingBarPos {
    TypingBarPos::Bottom
}
fn default_text_align() -> TextAlign {
    TextAlign::Left
}
fn default_font_choice() -> FontChoice {
    FontChoice::Sans
}
fn default_accent() -> [u8; 3] {
    [10, 132, 255]
}
fn default_anim_speed() -> f32 {
    1.0
}
fn default_typing_thickness() -> f32 {
    2.5
}
fn default_glow_intensity() -> f32 {
    0.7
}
fn default_idle_dim() -> f32 {
    1.0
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

    // Auto-update (GitHub Releases — uses DEFAULT_GITHUB_REPO)
    #[serde(default = "default_true")]
    auto_update: bool,
    #[serde(default = "default_true")]
    auto_install_updates: bool,

    // Extra Appearance
    #[serde(default = "default_accent")]
    accent_color: [u8; 3],
    #[serde(default)]
    tint_icons_accent: bool,
    #[serde(default = "default_text_align")]
    text_align: TextAlign,
    #[serde(default = "default_font_choice")]
    font_choice: FontChoice,
    #[serde(default = "default_true")]
    show_clear_button: bool,
    #[serde(default)]
    show_enter_hint: bool,
    #[serde(default = "default_idle_dim")]
    idle_opacity_mult: f32,

    // Animations & Typing Effects
    #[serde(default = "default_true")]
    animations_enabled: bool,
    #[serde(default = "default_anim_style")]
    anim_style: AnimStyle,
    #[serde(default = "default_anim_speed")]
    anim_speed: f32,
    #[serde(default = "default_true")]
    hover_glow: bool,
    #[serde(default = "default_true")]
    focus_glow: bool,
    #[serde(default = "default_true")]
    submit_bounce: bool,
    #[serde(default = "default_true")]
    icon_animations: bool,
    #[serde(default = "default_true")]
    typing_anim_enabled: bool,
    #[serde(default = "default_typing_style")]
    typing_anim_style: TypingAnimStyle,
    #[serde(default = "default_typing_pos")]
    typing_bar_pos: TypingBarPos,
    #[serde(default = "default_accent")]
    typing_anim_color: [u8; 3],
    #[serde(default = "default_typing_thickness")]
    typing_bar_thickness: f32,
    #[serde(default = "default_glow_intensity")]
    typing_glow_intensity: f32,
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
            auto_update: true,
            auto_install_updates: true,
            accent_color: default_accent(),
            tint_icons_accent: false,
            text_align: default_text_align(),
            font_choice: default_font_choice(),
            show_clear_button: true,
            show_enter_hint: false,
            idle_opacity_mult: default_idle_dim(),
            animations_enabled: true,
            anim_style: default_anim_style(),
            anim_speed: default_anim_speed(),
            hover_glow: true,
            focus_glow: true,
            submit_bounce: true,
            icon_animations: true,
            typing_anim_enabled: true,
            typing_anim_style: default_typing_style(),
            typing_bar_pos: default_typing_pos(),
            typing_anim_color: default_accent(),
            typing_bar_thickness: default_typing_thickness(),
            typing_glow_intensity: default_glow_intensity(),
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
    s.anim_speed = s.anim_speed.clamp(0.4, 2.2);
    s.typing_bar_thickness = s.typing_bar_thickness.clamp(1.0, 5.0);
    s.typing_glow_intensity = s.typing_glow_intensity.clamp(0.0, 1.0);
    s.idle_opacity_mult = s.idle_opacity_mult.clamp(0.25, 1.0);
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

fn render_app_icon_rgba(size: u32) -> Vec<u8> {
    let s = size as usize;
    let mut rgba = vec![0u8; s * s * 4];
    let scale = size as f32 / 32.0_f32;
    let center = (size as f32 - 1.0_f32) * 0.5_f32;
    let outer_r = 14.5_f32 * scale;
    let ring_inner_r = 13.2_f32 * scale;
    let lens_cx = 13.5_f32 * scale;
    let lens_cy = 13.5_f32 * scale;
    let lens_r = 6.0_f32 * scale;
    let stroke_half = 1.35_f32 * scale;
    let h_min = 17.0_f32 * scale;
    let h_max = 23.0_f32 * scale;
    let h_half = 1.35_f32 * scale;

    for y in 0..s {
        for x in 0..s {
            let idx = (y * s + x) * 4;
            let xf = x as f32;
            let yf = y as f32;
            let dx = xf - center;
            let dy = yf - center;
            let dist = (dx * dx + dy * dy).sqrt();
            let edge_alpha = ((outer_r + 0.5_f32 - dist).clamp(0.0, 1.0) * 255.0).round() as u8;
            if edge_alpha == 0 {
                continue;
            }

            let (mut r, mut g, mut b) = if dist >= ring_inner_r {
                (76u8, 76u8, 84u8)
            } else {
                (28u8, 28u8, 32u8)
            };

            let rdx = xf - lens_cx;
            let rdy = yf - lens_cy;
            let rdist = (rdx * rdx + rdy * rdy).sqrt();
            let on_ring = (rdist - lens_r).abs() < stroke_half;
            let on_handle =
                xf >= h_min && xf <= h_max && yf >= h_min && yf <= h_max && (xf - yf).abs() <= h_half;
            if on_ring || on_handle {
                r = 236;
                g = 236;
                b = 240;
            }

            rgba[idx] = r;
            rgba[idx + 1] = g;
            rgba[idx + 2] = b;
            rgba[idx + 3] = edge_alpha;
        }
    }
    rgba
}

fn create_tray_icon() -> Icon {
    let size = 32u32;
    Icon::from_rgba(render_app_icon_rgba(size), size, size).expect("Failed to create tray icon")
}

fn create_window_icon() -> Arc<egui::IconData> {
    let size = 48u32;
    Arc::new(egui::IconData {
        rgba: render_app_icon_rgba(size),
        width: size,
        height: size,
    })
}

// ---------- Lightweight Spring Physics ----------

struct Spring {
    value: f32,
    vel: f32,
}

impl Spring {
    fn new(v: f32) -> Self {
        Self { value: v, vel: 0.0 }
    }

    fn step(&mut self, target: f32, dt: f32, style: AnimStyle, speed: f32) -> bool {
        if (target - self.value).abs() < 0.002 && self.vel.abs() < 0.01 {
            self.value = target;
            self.vel = 0.0;
            return false;
        }
        let dt = dt.clamp(0.001, 0.05) * speed.clamp(0.4, 2.2);
        match style {
            AnimStyle::None => {
                self.value = target;
                self.vel = 0.0;
                false
            }
            AnimStyle::Snappy => {
                let k = 28.0_f32;
                self.value += (target - self.value) * (1.0 - (-k * dt).exp());
                self.vel = 0.0;
                if (target - self.value).abs() < 0.002 {
                    self.value = target;
                    false
                } else {
                    true
                }
            }
            AnimStyle::Fluid => {
                let k = 14.0_f32;
                self.value += (target - self.value) * (1.0 - (-k * dt).exp());
                self.vel = 0.0;
                if (target - self.value).abs() < 0.002 {
                    self.value = target;
                    false
                } else {
                    true
                }
            }
            AnimStyle::Bouncy => {
                let stiffness = 240.0_f32;
                let damping = 15.5_f32;
                let accel = (target - self.value) * stiffness - self.vel * damping;
                self.vel += accel * dt;
                self.value += self.vel * dt;
                if (target - self.value).abs() < 0.002 && self.vel.abs() < 0.01 {
                    self.value = target;
                    self.vel = 0.0;
                    false
                } else {
                    true
                }
            }
        }
    }
}

// ---------- Instant Tray Signal ----------

struct TraySignal {
    open_menu: AtomicBool,
    focus_widget: AtomicBool,
    open_settings: AtomicBool,
    ctx: Mutex<Option<egui::Context>>,
}

impl TraySignal {
    fn new() -> Self {
        Self {
            open_menu: AtomicBool::new(false),
            focus_widget: AtomicBool::new(false),
            open_settings: AtomicBool::new(false),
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

    fn wake(&self) {
        if let Ok(guard) = self.ctx.lock() {
            if let Some(c) = guard.as_ref() {
                c.request_repaint();
            }
        }
    }
}

// ---------- Windows Native Helpers ----------

mod win_util {
    use super::{WindowLayer, APP_NAME};
    use std::ffi::c_void;
    use windows_sys::Win32::Foundation::{BOOL, HWND, LPARAM, POINT, RECT};
    use windows_sys::Win32::System::Threading::{
        GetCurrentProcess, SetPriorityClass, ABOVE_NORMAL_PRIORITY_CLASS, NORMAL_PRIORITY_CLASS,
    };
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        EnumWindows, FindWindowExW, FindWindowW, GetCursorPos, GetSystemMetrics, GetWindowRect,
        IsIconic, SetForegroundWindow, SetWindowPos, ShowWindow, GWL_EXSTYLE, HWND_BOTTOM,
        HWND_NOTOPMOST, HWND_TOPMOST, SM_CXSCREEN, SM_CXVIRTUALSCREEN, SM_CYSCREEN,
        SM_CYVIRTUALSCREEN, SM_XVIRTUALSCREEN, SM_YVIRTUALSCREEN, SWP_FRAMECHANGED, SWP_NOACTIVATE,
        SWP_NOMOVE, SWP_NOSIZE, SWP_NOZORDER, SW_SHOWNOACTIVATE, WS_EX_APPWINDOW, WS_EX_TOOLWINDOW,
    };

    const GWLP_HWNDPARENT: i32 = -8;
    const DWMWA_TRANSITIONS_FORCEDISABLED: u32 = 3;
    const DWMWA_EXCLUDED_FROM_PEEK: u32 = 12;
    const DWMWA_WINDOW_CORNER_PREFERENCE: u32 = 33;
    const DWMWA_BORDER_COLOR: u32 = 34;
    const DWMWCP_DONOTROUND: u32 = 1;
    const DWMWCP_ROUND: u32 = 2;

    #[link(name = "dwmapi")]
    extern "system" {
        fn DwmSetWindowAttribute(
            hwnd: HWND,
            dwattribute: u32,
            pvattribute: *const c_void,
            cbattribute: u32,
        ) -> i32;
    }

    #[link(name = "kernel32")]
    extern "system" {
        fn LoadLibraryA(lplibfilename: *const u8) -> isize;
        fn GetProcAddress(hmodule: isize, lpprocname: *const u8) -> usize;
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

    pub fn find_hwnd_by_title(title_str: &str) -> HWND {
        let title: Vec<u16> = title_str.encode_utf16().chain(std::iter::once(0)).collect();
        unsafe { FindWindowW(std::ptr::null(), title.as_ptr()) }
    }

    pub fn find_widget_hwnd() -> HWND {
        find_hwnd_by_title(APP_NAME)
    }

    pub fn cursor_pos() -> (i32, i32) {
        let mut pt = POINT { x: 0, y: 0 };
        unsafe {
            if GetCursorPos(&mut pt) != 0 {
                (pt.x, pt.y)
            } else {
                (100, 100)
            }
        }
    }

    pub fn bring_to_front(hwnd: HWND) {
        if hwnd != 0 {
            unsafe {
                SetForegroundWindow(hwnd);
            }
        }
    }

    /// Tells Windows DWM to skip fade/scale transitions, Aero Peek dimming, and forced
    /// window rounding so clicking or pressing Win never causes a visual glitch.
    pub fn configure_dwm_widget(hwnd: HWND) {
        if hwnd == 0 {
            return;
        }
        unsafe {
            let one: u32 = 1;
            let _ = DwmSetWindowAttribute(
                hwnd,
                DWMWA_TRANSITIONS_FORCEDISABLED,
                &one as *const u32 as *const c_void,
                4,
            );
            let _ = DwmSetWindowAttribute(
                hwnd,
                DWMWA_EXCLUDED_FROM_PEEK,
                &one as *const u32 as *const c_void,
                4,
            );
            let corner = DWMWCP_DONOTROUND;
            let _ = DwmSetWindowAttribute(
                hwnd,
                DWMWA_WINDOW_CORNER_PREFERENCE,
                &corner as *const u32 as *const c_void,
                4,
            );
        }
    }

    /// Applies crisp native Windows 11 rounded corners and subtle border to the tray popup.
    pub fn configure_rounded_menu(hwnd: HWND) {
        if hwnd == 0 {
            return;
        }
        unsafe {
            let one: u32 = 1;
            let _ = DwmSetWindowAttribute(
                hwnd,
                DWMWA_TRANSITIONS_FORCEDISABLED,
                &one as *const u32 as *const c_void,
                4,
            );
            let _ = DwmSetWindowAttribute(
                hwnd,
                DWMWA_EXCLUDED_FROM_PEEK,
                &one as *const u32 as *const c_void,
                4,
            );
            let corner = DWMWCP_ROUND;
            let _ = DwmSetWindowAttribute(
                hwnd,
                DWMWA_WINDOW_CORNER_PREFERENCE,
                &corner as *const u32 as *const c_void,
                4,
            );
            // COLORREF 0x00BBGGRR for subtle dark border rgb(64, 64, 70)
            let border_color: u32 = 0x0046_4040;
            let _ = DwmSetWindowAttribute(
                hwnd,
                DWMWA_BORDER_COLOR,
                &border_color as *const u32 as *const c_void,
                4,
            );
        }
    }

    /// Enables native dark mode for Windows context menus (TextEdit menus, dialogs, etc.).
    pub fn enable_dark_mode_menus() {
        unsafe {
            let hmod = LoadLibraryA(b"uxtheme.dll\0".as_ptr());
            if hmod == 0 {
                return;
            }
            let set_mode = GetProcAddress(hmod, 135usize as *const u8);
            if set_mode != 0 {
                let f: extern "system" fn(i32) -> i32 = std::mem::transmute(set_mode);
                f(2); // ForceDark
            }
            let flush = GetProcAddress(hmod, 136usize as *const u8);
            if flush != 0 {
                let f: extern "system" fn() = std::mem::transmute(flush);
                f();
            }
        }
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

    pub fn apply_size(hwnd: HWND, width: i32, height: i32) {
        if hwnd == 0 {
            return;
        }
        unsafe {
            SetWindowPos(
                hwnd,
                0,
                0,
                0,
                width.max(100),
                height.max(30),
                SWP_NOMOVE | SWP_NOZORDER | SWP_NOACTIVATE,
            );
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
    use std::os::windows::process::CommandExt;
    use std::process::Command;
    use windows_sys::Win32::System::Registry::{
        RegCloseKey, RegCreateKeyExW, RegDeleteValueW, RegOpenKeyExW, RegSetValueExW, HKEY,
        HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE, KEY_SET_VALUE, REG_DWORD, REG_SZ,
    };

    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    const KEY_WOW64_64KEY: u32 = 0x0100;
    const RUN_KEY: &str = "Software\\Microsoft\\Windows\\CurrentVersion\\Run";
    const SERIALIZE_KEY: &str =
        "Software\\Microsoft\\Windows\\CurrentVersion\\Explorer\\Serialize";
    const APPROVED_KEY: &str =
        "Software\\Microsoft\\Windows\\CurrentVersion\\Explorer\\StartupApproved\\Run";

    fn to_wide(s: &str) -> Vec<u16> {
        s.encode_utf16().chain(std::iter::once(0)).collect()
    }

    fn is_admin() -> bool {
        Command::new("fltmc")
            .creation_flags(CREATE_NO_WINDOW)
            .output()
            .map(|o| o.status.success())
            .unwrap_or(false)
    }

    fn disable_explorer_startup_delay(root: HKEY) -> bool {
        let subkey = to_wide(SERIALIZE_KEY);
        let mut hkey: HKEY = 0;
        unsafe {
            if RegCreateKeyExW(
                root,
                subkey.as_ptr(),
                0,
                std::ptr::null(),
                0,
                KEY_SET_VALUE | KEY_WOW64_64KEY,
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

    fn set_run_key(root: HKEY, exe_path: &str) -> bool {
        let subkey = to_wide(RUN_KEY);
        let val_name = to_wide(STARTUP_REG_VALUE);
        let data = to_wide(&format!("\"{}\"", exe_path));
        let mut hkey: HKEY = 0;
        unsafe {
            if RegOpenKeyExW(
                root,
                subkey.as_ptr(),
                0,
                KEY_SET_VALUE | KEY_WOW64_64KEY,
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

    fn remove_reg_value(root: HKEY, key_path: &str, name: &str) {
        let subkey = to_wide(key_path);
        let val_name = to_wide(name);
        let mut hkey: HKEY = 0;
        unsafe {
            if RegOpenKeyExW(
                root,
                subkey.as_ptr(),
                0,
                KEY_SET_VALUE | KEY_WOW64_64KEY,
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
        delete_task(STARTUP_TASK_NAME);
        remove_reg_value(HKEY_CURRENT_USER, RUN_KEY, OLD_STARTUP_NAME);
        remove_reg_value(HKEY_LOCAL_MACHINE, RUN_KEY, OLD_STARTUP_NAME);
    }

    pub fn apply(enabled: bool, fast_startup: bool, admin_priority: bool) -> (bool, String) {
        cleanup_old_entries();

        if !enabled {
            remove_reg_value(HKEY_CURRENT_USER, RUN_KEY, STARTUP_REG_VALUE);
            remove_reg_value(HKEY_CURRENT_USER, APPROVED_KEY, STARTUP_REG_VALUE);
            if is_admin() {
                remove_reg_value(HKEY_LOCAL_MACHINE, RUN_KEY, STARTUP_REG_VALUE);
                remove_reg_value(HKEY_LOCAL_MACHINE, APPROVED_KEY, STARTUP_REG_VALUE);
            }
            return (true, "Startup disabled.".to_string());
        }

        let exe_path = match std::env::current_exe() {
            Ok(p) => p.to_string_lossy().to_string(),
            Err(_) => return (false, "Could not locate searchify.exe.".to_string()),
        };

        // Windows runs HKLM\Run BEFORE HKCU\Run, Startup folder, and Task Scheduler tasks.
        // Task Scheduler <LogonTrigger> is intentionally deferred by Windows, so we remove it.
        if admin_priority {
            if !is_admin() {
                return (
                    false,
                    "Needs administrator access: right-click searchify.exe, choose 'Run as administrator', then enable this option."
                        .to_string(),
                );
            }
            let _ = disable_explorer_startup_delay(HKEY_LOCAL_MACHINE);
            let _ = disable_explorer_startup_delay(HKEY_CURRENT_USER);
            if set_run_key(HKEY_LOCAL_MACHINE, &exe_path) {
                remove_reg_value(HKEY_LOCAL_MACHINE, APPROVED_KEY, STARTUP_REG_VALUE);
                remove_reg_value(HKEY_CURRENT_USER, RUN_KEY, STARTUP_REG_VALUE);
                (
                    true,
                    "Earliest startup active via HKLM\\Run (runs before HKCU, Startup folder, and scheduled tasks)."
                        .to_string(),
                )
            } else {
                (false, "Failed to write HKLM Run registry entry.".to_string())
            }
        } else if fast_startup {
            if is_admin() {
                remove_reg_value(HKEY_LOCAL_MACHINE, RUN_KEY, STARTUP_REG_VALUE);
            }
            let delay_ok = disable_explorer_startup_delay(HKEY_CURRENT_USER);
            if set_run_key(HKEY_CURRENT_USER, &exe_path) {
                remove_reg_value(HKEY_CURRENT_USER, APPROVED_KEY, STARTUP_REG_VALUE);
                let msg = if delay_ok {
                    "Fast startup active (HKCU\\Run + Explorer startup delay disabled)."
                } else {
                    "Fast startup active (HKCU\\Run)."
                };
                (true, msg.to_string())
            } else {
                (false, "Failed to write Windows Run registry entry.".to_string())
            }
        } else {
            if is_admin() {
                remove_reg_value(HKEY_LOCAL_MACHINE, RUN_KEY, STARTUP_REG_VALUE);
            }
            if set_run_key(HKEY_CURRENT_USER, &exe_path) {
                remove_reg_value(HKEY_CURRENT_USER, APPROVED_KEY, STARTUP_REG_VALUE);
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

// ---------- Lightweight GitHub Auto-Updater ----------

mod updater {
    use super::APP_VERSION;
    use eframe::egui;
    use serde::Deserialize;
    use std::fs;
    use std::io::Read;
    use std::os::windows::process::CommandExt;
    use std::path::{Path, PathBuf};
    use std::process::Command;
    use std::sync::{
        atomic::{AtomicBool, Ordering},
        Arc, Mutex,
    };
    use std::thread;
    use std::time::Duration;

    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    const UPDATE_TMP_NAME: &str = "searchify_update.exe";
    const MIN_EXE_BYTES: u64 = 100_000;

    #[derive(Deserialize)]
    struct GhRelease {
        tag_name: String,
        #[serde(default)]
        html_url: String,
        #[serde(default)]
        assets: Vec<GhAsset>,
    }

    #[derive(Deserialize)]
    struct GhAsset {
        name: String,
        browser_download_url: String,
    }

    #[derive(Clone)]
    pub enum UpdatePhase {
        Idle,
        Checking,
        UpToDate,
        Available {
            version: String,
            download_url: String,
            release_url: String,
        },
        Downloading {
            version: String,
        },
        ReadyToApply {
            version: String,
            tmp_path: PathBuf,
        },
        Error(String),
    }

    pub struct UpdateState {
        busy: AtomicBool,
        phase: Mutex<UpdatePhase>,
        ctx: Mutex<Option<egui::Context>>,
    }

    impl UpdateState {
        pub fn new() -> Self {
            Self {
                busy: AtomicBool::new(false),
                phase: Mutex::new(UpdatePhase::Idle),
                ctx: Mutex::new(None),
            }
        }

        pub fn bind_context(&self, ctx: &egui::Context) {
            if let Ok(mut guard) = self.ctx.lock() {
                if guard.is_none() {
                    *guard = Some(ctx.clone());
                }
            }
        }

        pub fn phase(&self) -> UpdatePhase {
            self.phase
                .lock()
                .map(|g| g.clone())
                .unwrap_or(UpdatePhase::Idle)
        }

        pub fn set_phase(&self, phase: UpdatePhase) {
            if let Ok(mut guard) = self.phase.lock() {
                *guard = phase;
            }
            if let Ok(guard) = self.ctx.lock() {
                if let Some(c) = guard.as_ref() {
                    c.request_repaint();
                }
            }
        }

        pub fn take_ready_to_apply(&self) -> Option<(String, PathBuf)> {
            let mut guard = self.phase.lock().ok()?;
            if let UpdatePhase::ReadyToApply { version, tmp_path } = guard.clone() {
                *guard = UpdatePhase::Downloading {
                    version: version.clone(),
                };
                Some((version, tmp_path))
            } else {
                None
            }
        }
    }

    fn curl_bin() -> &'static str {
        const SYS_CURL: &str = r"C:\Windows\System32\curl.exe";
        if Path::new(SYS_CURL).exists() {
            SYS_CURL
        } else {
            "curl.exe"
        }
    }

    fn temp_update_path() -> Result<PathBuf, String> {
        let exe = std::env::current_exe().map_err(|_| "Could not locate searchify.exe.".to_string())?;
        let dir = exe
            .parent()
            .ok_or_else(|| "Could not determine application folder.".to_string())?;
        Ok(dir.join(UPDATE_TMP_NAME))
    }

    pub fn cleanup_leftover() {
        if let Ok(path) = temp_update_path() {
            if path.exists() {
                let _ = fs::remove_file(path);
            }
        }
    }

    pub fn normalize_repo(input: &str) -> Option<String> {
        let s = input.trim().trim_end_matches('/');
        if s.is_empty() {
            return None;
        }
        let path = s
            .strip_prefix("https://github.com/")
            .or_else(|| s.strip_prefix("http://github.com/"))
            .or_else(|| s.strip_prefix("github.com/"))
            .unwrap_or(s);
        let mut parts = path.split('/').filter(|p| !p.is_empty());
        let owner = parts.next()?;
        let raw_repo = parts.next()?;
        let repo = raw_repo.strip_suffix(".git").unwrap_or(raw_repo);
        let valid = |p: &str| {
            !p.is_empty()
                && p.len() <= 100
                && p.chars()
                    .all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.'))
        };
        if valid(owner) && valid(repo) {
            Some(format!("{}/{}", owner, repo))
        } else {
            None
        }
    }

    fn parse_version(raw: &str) -> Option<Vec<u32>> {
        let cleaned = raw.trim().trim_start_matches(['v', 'V']);
        let core = cleaned.split(['-', '+']).next()?.trim();
        if core.is_empty() {
            return None;
        }
        let parts: Vec<u32> = core
            .split('.')
            .map(|p| p.parse::<u32>().ok())
            .collect::<Option<Vec<_>>>()?;
        if parts.is_empty() {
            None
        } else {
            Some(parts)
        }
    }

    fn is_newer_version(remote: &str, current: &str) -> bool {
        let (Some(r), Some(c)) = (parse_version(remote), parse_version(current)) else {
            return false;
        };
        let max_len = r.len().max(c.len());
        for i in 0..max_len {
            let rv = *r.get(i).unwrap_or(&0);
            let cv = *c.get(i).unwrap_or(&0);
            if rv != cv {
                return rv > cv;
            }
        }
        false
    }

    fn is_allowed_download_url(url: &str) -> bool {
        (url.starts_with("https://github.com/")
            || url.starts_with("https://objects.githubusercontent.com/"))
            && !url.chars().any(|c| c.is_control() || c == '"')
    }

    fn fetch_latest_release(slug: &str) -> Result<GhRelease, String> {
        let api_url = format!("https://api.github.com/repos/{}/releases/latest", slug);
        let out = Command::new(curl_bin())
            .args([
                "-sSL",
                "--max-time",
                "15",
                "-H",
                "Accept: application/vnd.github+json",
                "-H",
                "User-Agent: Searchify-Updater",
                "-w",
                "\n%{http_code}",
                &api_url,
            ])
            .creation_flags(CREATE_NO_WINDOW)
            .output()
            .map_err(|_| "Could not run Windows curl.exe to check updates.".to_string())?;

        if !out.status.success() {
            return Err("Could not reach GitHub. Check your internet connection.".to_string());
        }

        let raw = String::from_utf8_lossy(&out.stdout);
        let (body, code_str) = raw.rsplit_once('\n').unwrap_or((raw.as_ref(), "0"));
        let code: u16 = code_str.trim().parse().unwrap_or(0);
        match code {
            200 => serde_json::from_str::<GhRelease>(body)
                .map_err(|_| "Unexpected response from GitHub Releases.".to_string()),
            404 => Err("No published release found for that GitHub repo yet.".to_string()),
            403 => Err("GitHub rate limit reached. Try again in a bit.".to_string()),
            _ => Err(format!("GitHub returned HTTP {}.", code)),
        }
    }

    fn download_and_verify(url: &str) -> Result<PathBuf, String> {
        if !is_allowed_download_url(url) {
            return Err("Release asset URL is not from GitHub.".to_string());
        }
        let tmp_path = temp_update_path()?;
        if tmp_path.exists() {
            let _ = fs::remove_file(&tmp_path);
        }

        let out = Command::new(curl_bin())
            .args([
                "-fSL",
                "--max-time",
                "120",
                "-H",
                "User-Agent: Searchify-Updater",
                "-o",
            ])
            .arg(&tmp_path)
            .arg(url)
            .creation_flags(CREATE_NO_WINDOW)
            .output()
            .map_err(|_| "Could not run Windows curl.exe to download update.".to_string())?;

        if !out.status.success() {
            let _ = fs::remove_file(&tmp_path);
            return Err("Failed to download update (check permissions or internet).".to_string());
        }

        let meta = fs::metadata(&tmp_path)
            .map_err(|_| "Downloaded update file could not be read.".to_string())?;
        if meta.len() < MIN_EXE_BYTES {
            let _ = fs::remove_file(&tmp_path);
            return Err("Downloaded file is too small to be a valid executable.".to_string());
        }

        let mut magic = [0u8; 2];
        let mut f = fs::File::open(&tmp_path)
            .map_err(|_| "Could not verify downloaded executable.".to_string())?;
        f.read_exact(&mut magic)
            .map_err(|_| "Could not read downloaded executable header.".to_string())?;
        if &magic != b"MZ" {
            let _ = fs::remove_file(&tmp_path);
            return Err("Downloaded file is not a valid Windows .exe.".to_string());
        }

        Ok(tmp_path)
    }

    pub fn spawn_check(
        state: Arc<UpdateState>,
        repo_input: String,
        auto_install: bool,
        startup_delay: bool,
    ) {
        let Some(slug) = normalize_repo(&repo_input) else {
            if !startup_delay {
                state.set_phase(UpdatePhase::Error(
                    "Enter a valid GitHub repo (e.g. username/searchify).".to_string(),
                ));
            }
            return;
        };

        if state
            .busy
            .compare_exchange(false, true, Ordering::SeqCst, Ordering::SeqCst)
            .is_err()
        {
            return;
        }

        thread::spawn(move || {
            if startup_delay {
                thread::sleep(Duration::from_secs(3));
            }
            state.set_phase(UpdatePhase::Checking);

            match fetch_latest_release(&slug) {
                Ok(rel) => {
                    if !is_newer_version(&rel.tag_name, APP_VERSION) {
                        state.set_phase(UpdatePhase::UpToDate);
                    } else {
                        let asset = rel
                            .assets
                            .iter()
                            .find(|a| {
                                let lower = a.name.to_lowercase();
                                lower.ends_with(".exe") && lower.contains("searchify")
                            })
                            .or_else(|| rel.assets.iter().find(|a| a.name.to_lowercase().ends_with(".exe")));

                        if let Some(exe_asset) = asset {
                            if auto_install {
                                state.set_phase(UpdatePhase::Downloading {
                                    version: rel.tag_name.clone(),
                                });
                                match download_and_verify(&exe_asset.browser_download_url) {
                                    Ok(tmp_path) => {
                                        state.set_phase(UpdatePhase::ReadyToApply {
                                            version: rel.tag_name,
                                            tmp_path,
                                        });
                                    }
                                    Err(e) => state.set_phase(UpdatePhase::Error(e)),
                                }
                            } else {
                                state.set_phase(UpdatePhase::Available {
                                    version: rel.tag_name,
                                    download_url: exe_asset.browser_download_url.clone(),
                                    release_url: rel.html_url,
                                });
                            }
                        } else {
                            state.set_phase(UpdatePhase::Available {
                                version: rel.tag_name,
                                download_url: String::new(),
                                release_url: rel.html_url,
                            });
                        }
                    }
                }
                Err(e) => state.set_phase(UpdatePhase::Error(e)),
            }

            state.busy.store(false, Ordering::SeqCst);
        });
    }

    pub fn spawn_download(state: Arc<UpdateState>, version: String, download_url: String) {
        if state
            .busy
            .compare_exchange(false, true, Ordering::SeqCst, Ordering::SeqCst)
            .is_err()
        {
            return;
        }
        thread::spawn(move || {
            state.set_phase(UpdatePhase::Downloading {
                version: version.clone(),
            });
            match download_and_verify(&download_url) {
                Ok(tmp_path) => state.set_phase(UpdatePhase::ReadyToApply { version, tmp_path }),
                Err(e) => state.set_phase(UpdatePhase::Error(e)),
            }
            state.busy.store(false, Ordering::SeqCst);
        });
    }

    pub fn launch_apply_script(tmp_path: &Path) -> Result<(), String> {
        let exe_path =
            std::env::current_exe().map_err(|_| "Could not locate searchify.exe.".to_string())?;
        let src = tmp_path.to_string_lossy().replace('%', "%%");
        let dst = exe_path.to_string_lossy().replace('%', "%%");
        let script = format!(
            "@echo off\r\n\
setlocal\r\n\
set \"SRC={src}\"\r\n\
set \"DST={dst}\"\r\n\
for /l %%i in (1,1,20) do (\r\n\
  move /Y \"%SRC%\" \"%DST%\" >nul 2>&1 && goto launched\r\n\
  ping 127.0.0.1 -n 2 >nul\r\n\
)\r\n\
goto done\r\n\
:launched\r\n\
start \"\" \"%DST%\"\r\n\
:done\r\n\
del \"%~f0\" >nul 2>&1\r\n"
        );
        let script_path = std::env::temp_dir().join("searchify_apply_update.cmd");
        fs::write(&script_path, script)
            .map_err(|_| "Could not write update helper script.".to_string())?;

        Command::new("cmd")
            .args(["/D", "/C", "call"])
            .arg(&script_path)
            .creation_flags(CREATE_NO_WINDOW)
            .spawn()
            .map_err(|_| "Could not launch update installer.".to_string())?;
        Ok(())
    }
}

// ---------- Entry Point ----------

fn main() -> eframe::Result<()> {
    updater::cleanup_leftover();
    let settings = load_settings();
    win_util::apply_priority(settings.high_priority);

    let update_state = Arc::new(updater::UpdateState::new());
    if settings.auto_update {
        updater::spawn_check(
            update_state.clone(),
            DEFAULT_GITHUB_REPO.to_string(),
            settings.auto_install_updates,
            true,
        );
    }

    win_util::enable_dark_mode_menus();
    let app_icon = create_window_icon();

    let signal = Arc::new(TraySignal::new());
    let sig_cb = signal.clone();
    TrayIconEvent::set_event_handler(Some(move |event: TrayIconEvent| match event {
        TrayIconEvent::Click {
            button: MouseButton::Right,
            button_state: MouseButtonState::Up,
            ..
        } => {
            sig_cb.open_menu.store(true, Ordering::SeqCst);
            sig_cb.wake();
        }
        TrayIconEvent::Click {
            button: MouseButton::Left,
            button_state: MouseButtonState::Up,
            ..
        } => {
            sig_cb.focus_widget.store(true, Ordering::SeqCst);
            sig_cb.wake();
        }
        TrayIconEvent::DoubleClick {
            button: MouseButton::Left,
            ..
        } => {
            sig_cb.open_settings.store(true, Ordering::SeqCst);
            sig_cb.wake();
        }
        _ => {}
    }));

    let _tray = TrayIconBuilder::new()
        .with_tooltip("Searchify (Right-click for Menu)")
        .with_icon(create_tray_icon())
        .build()
        .expect("Failed to build tray icon");

    let mut viewport = ViewportBuilder::default()
        .with_icon(app_icon.clone())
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
            Ok(Box::new(SearchifyApp::new(
                settings,
                signal,
                update_state,
                app_icon,
            )))
        }),
    )
}

// ---------- App State ----------

struct SearchifyApp {
    query: String,
    settings: Settings,
    settings_path_str: String,
    tray_signal: Arc<TraySignal>,
    update_state: Arc<updater::UpdateState>,
    app_icon: Arc<egui::IconData>,

    widget_hwnd: isize,
    applied_dwm_widget: bool,
    applied_desktop_owner: bool,
    applied_toolwindow: Option<bool>,
    startup_ram_trimmed: bool,
    restore_frames_left: u8,
    last_observed_pos: Option<(i32, i32)>,
    last_move_time: Option<Instant>,
    pos_dirty: bool,
    live_pos: Option<(i32, i32)>,
    press_origin: Option<Pos2>,
    is_dragging_widget: bool,
    pending_widget_resize: bool,
    pending_widget_layer: bool,
    pending_focus_search: bool,

    // Animations & Typing Effects
    hover_spring: Spring,
    focus_spring: Spring,
    submit_spring: Spring,
    typing_energy: Spring,
    caret_x_spring: Spring,
    typing_pulses: Vec<(f32, Instant)>,
    last_query_len: usize,
    last_frame_time: Instant,
    preview_bounce: Spring,
    preview_energy: Spring,
    preview_pulses: Vec<(f32, Instant)>,

    last_active_time: Instant,
    is_sleeping: bool,
    ram_status: Option<String>,

    // Custom Dark Tray Popup
    tray_menu_open: bool,
    tray_menu_pos: (f32, f32),
    tray_menu_opened_at: Instant,
    tray_menu_focused_once: bool,
    tray_menu_dwm_applied: bool,

    // Settings Window
    settings_alive: bool,
    settings_visible: bool,
    settings_needs_focus: bool,
    settings_theme_applied: bool,
    sidebar_expanded: bool,
    last_win_narrow: bool,
    active_tab: SettingsTab,
    tab_history: Vec<SettingsTab>,
    history_idx: usize,
    settings_search: String,
    startup_status: Option<String>,
    confirm_reset: bool,
}

impl SearchifyApp {
    fn new(
        settings: Settings,
        tray_signal: Arc<TraySignal>,
        update_state: Arc<updater::UpdateState>,
        app_icon: Arc<egui::IconData>,
    ) -> Self {
        let live_pos = settings.pos_x.zip(settings.pos_y);
        let now = Instant::now();
        Self {
            query: String::new(),
            settings,
            settings_path_str: settings_path().to_string_lossy().to_string(),
            tray_signal,
            update_state,
            app_icon,
            widget_hwnd: 0,
            applied_dwm_widget: false,
            applied_desktop_owner: false,
            applied_toolwindow: None,
            startup_ram_trimmed: false,
            restore_frames_left: 3,
            last_observed_pos: live_pos,
            last_move_time: None,
            pos_dirty: false,
            live_pos,
            press_origin: None,
            is_dragging_widget: false,
            pending_widget_resize: false,
            pending_widget_layer: false,
            pending_focus_search: false,
            hover_spring: Spring::new(0.0),
            focus_spring: Spring::new(0.0),
            submit_spring: Spring::new(0.0),
            typing_energy: Spring::new(0.0),
            caret_x_spring: Spring::new(0.0),
            typing_pulses: Vec::new(),
            last_query_len: 0,
            last_frame_time: now,
            preview_bounce: Spring::new(0.0),
            preview_energy: Spring::new(0.0),
            preview_pulses: Vec::new(),
            last_active_time: now,
            is_sleeping: false,
            ram_status: None,
            tray_menu_open: false,
            tray_menu_pos: (100.0, 100.0),
            tray_menu_opened_at: now,
            tray_menu_focused_once: false,
            tray_menu_dwm_applied: false,
            settings_alive: false,
            settings_visible: false,
            settings_needs_focus: false,
            settings_theme_applied: false,
            sidebar_expanded: true,
            last_win_narrow: false,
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
        self.settings_alive = false;
        self.settings_theme_applied = false;
        self.settings_search.clear();
        self.preview_pulses.clear();
        win_util::trim_ram();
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

    fn open_tray_menu(&mut self, ctx: &egui::Context) {
        let ppp = ctx.pixels_per_point().max(0.5);
        let (cx, cy) = win_util::cursor_pos();
        let menu_w = (192.0 * ppp) as i32;
        let menu_h = (128.0 * ppp) as i32;
        let (px, py) =
            win_util::clamp_to_virtual_screen(cx - menu_w + (8.0 * ppp) as i32, cy - menu_h - (6.0 * ppp) as i32, menu_w, menu_h);
        self.tray_menu_pos = (px as f32 / ppp, py as f32 / ppp);
        self.tray_menu_open = true;
        self.tray_menu_opened_at = Instant::now();
        self.tray_menu_focused_once = false;
        self.tray_menu_dwm_applied = false;
        self.last_active_time = Instant::now();
        self.is_sleeping = false;
        ctx.request_repaint();
    }

    fn close_tray_menu(&mut self) {
        self.tray_menu_open = false;
        self.tray_menu_focused_once = false;
        self.tray_menu_dwm_applied = false;
    }

    fn handle_tray_events(&mut self, ctx: &egui::Context) {
        if self.tray_signal.open_menu.swap(false, Ordering::SeqCst) {
            self.open_tray_menu(ctx);
        }
        if self.tray_signal.focus_widget.swap(false, Ordering::SeqCst) {
            self.pending_focus_search = true;
            win_util::bring_to_front(self.ensure_hwnd());
            ctx.send_viewport_cmd_to(ViewportId::ROOT, ViewportCommand::Focus);
            ctx.request_repaint();
        }
        if self.tray_signal.open_settings.swap(false, Ordering::SeqCst) {
            self.close_tray_menu();
            self.open_settings(ctx);
        }
    }

    fn sync_window_geometry(&mut self, ctx: &egui::Context) {
        let ppp = ctx.pixels_per_point();
        let hwnd = self.ensure_hwnd();
        if hwnd == 0 {
            return;
        }

        let w_px = (self.settings.width * ppp).round() as i32;
        let h_px = (self.settings.height * ppp).round() as i32;

        if !self.applied_dwm_widget {
            win_util::configure_dwm_widget(hwnd);
            self.applied_dwm_widget = true;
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

        if !self.startup_ram_trimmed {
            self.startup_ram_trimmed = true;
            win_util::trim_ram();
        }

        if self.settings.keep_visible_win_d {
            win_util::ensure_not_minimized(hwnd, self.settings.window_layer);
        }

        if self.is_sleeping && !self.pos_dirty && !self.settings.locked {
            return;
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

    fn apply_settings_changes(&mut self, resize_changed: bool, layer_changed: bool) {
        save_settings(&self.settings);
        if resize_changed {
            self.pending_widget_resize = true;
        }
        if layer_changed {
            self.pending_widget_layer = true;
        }
    }

    fn update_sleep_state(&mut self, ctx: &egui::Context) {
        let active = self.settings_visible
            || self.tray_menu_open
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
        egui::Rgba::TRANSPARENT.to_array()
    }

    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.tray_signal.bind_context(ctx);
        self.update_state.bind_context(ctx);
        self.handle_tray_events(ctx);
        self.sync_window_geometry(ctx);
        self.update_sleep_state(ctx);

        if let Some((_ver, tmp_path)) = self.update_state.take_ready_to_apply() {
            self.save_current_position_now(ctx.pixels_per_point());
            match updater::launch_apply_script(&tmp_path) {
                Ok(()) => ctx.send_viewport_cmd(ViewportCommand::Close),
                Err(e) => self.update_state.set_phase(updater::UpdatePhase::Error(e)),
            }
        }

        if ctx.input(|i| i.viewport().close_requested()) {
            self.save_current_position_now(ctx.pixels_per_point());
        }

        let now = Instant::now();
        let dt = now.duration_since(self.last_frame_time).as_secs_f32().clamp(0.001, 0.05);
        self.last_frame_time = now;

        let effective_style = if self.settings.animations_enabled {
            self.settings.anim_style
        } else {
            AnimStyle::None
        };
        let speed = self.settings.anim_speed;

        let hovered = ctx.input(|i| i.pointer.hover_pos().is_some());
        let focused = ctx.input(|i| i.focused);

        let mut anim_active = false;
        if self.settings.animations_enabled {
            anim_active |= self
                .hover_spring
                .step(if hovered { 1.0 } else { 0.0 }, dt, effective_style, speed);
            anim_active |= self
                .focus_spring
                .step(if focused { 1.0 } else { 0.0 }, dt, effective_style, speed);
            anim_active |= self.submit_spring.step(0.0, dt, effective_style, speed);
            anim_active |= self.typing_energy.step(0.0, dt, effective_style, speed);

            if !self.typing_pulses.is_empty() {
                self.typing_pulses
                    .retain(|(_, t)| now.duration_since(*t).as_secs_f32() < 0.45);
                if !self.typing_pulses.is_empty() {
                    anim_active = true;
                }
            }
        } else {
            self.hover_spring.value = if hovered { 1.0 } else { 0.0 };
            self.hover_spring.vel = 0.0;
            self.focus_spring.value = if focused { 1.0 } else { 0.0 };
            self.focus_spring.vel = 0.0;
            self.submit_spring.value = 0.0;
            self.submit_spring.vel = 0.0;
            self.typing_energy.value = 0.0;
            self.typing_energy.vel = 0.0;
            self.typing_pulses.clear();
        }

        let (base_bg, text_col, hint_col, border_col) = self.settings.colors();
        let accent = Color32::from_rgb(
            self.settings.accent_color[0],
            self.settings.accent_color[1],
            self.settings.accent_color[2],
        );
        let typing_col = Color32::from_rgb(
            self.settings.typing_anim_color[0],
            self.settings.typing_anim_color[1],
            self.settings.typing_anim_color[2],
        );

        let active_factor = self.hover_spring.value.max(self.focus_spring.value).clamp(0.0, 1.0);
        let idle_mult = if self.is_sleeping {
            self.settings.idle_opacity_mult
        } else {
            1.0_f32 - (1.0_f32 - self.settings.idle_opacity_mult) * (1.0_f32 - active_factor)
        };
        let bg = Color32::from_rgba_unmultiplied(
            base_bg.r(),
            base_bg.g(),
            base_bg.b(),
            ((base_bg.a() as f32) * idle_mult).round().clamp(40.0, 255.0) as u8,
        );

        let border_w = if self.settings.show_border && self.settings.border_width > 0.0 {
            self.settings.border_width.clamp(0.5, 3.0)
        } else {
            0.0
        };

        let search_input_id = egui::Id::new("searchify_query_input");

        egui::CentralPanel::default()
            .frame(Frame::none())
            .show(ctx, |ui| {
                let outer = ui.max_rect();
                let inset = (border_w * 0.5_f32 + 1.0_f32).max(1.5_f32);
                let bounce_dy = if self.settings.animations_enabled && self.settings.submit_bounce {
                    self.submit_spring.value * 2.2_f32
                } else {
                    0.0_f32
                };
                let pill_rect = outer
                    .shrink(inset)
                    .translate(Vec2::new(0.0, bounce_dy * 0.35_f32));
                let radius = self
                    .settings
                    .corner_radius
                    .min(pill_rect.height() * 0.5_f32)
                    .max(0.0_f32);
                let rounding = Rounding::same(radius);
                let p = ui.painter();

                p.rect_filled(pill_rect, rounding, bg);

                // Hover & focus glow (inset so DWM never clips it)
                let glow_t = (if self.settings.focus_glow {
                    self.focus_spring.value.clamp(0.0, 1.0)
                } else {
                    0.0
                })
                .max(if self.settings.hover_glow {
                    self.hover_spring.value.clamp(0.0, 1.0) * 0.65_f32
                } else {
                    0.0
                });
                if self.settings.animations_enabled && glow_t > 0.01 {
                    let ga = (glow_t * 95.0_f32).round().clamp(0.0, 140.0) as u8;
                    p.rect_stroke(
                        pill_rect.expand(0.5_f32),
                        Rounding::same(radius + 0.5_f32),
                        Stroke::new(
                            1.8_f32,
                            Color32::from_rgba_unmultiplied(
                                accent.r(),
                                accent.g(),
                                accent.b(),
                                ga,
                            ),
                        ),
                    );
                }

                // Typing animations
                let typing_active =
                    self.settings.animations_enabled && self.settings.typing_anim_enabled;
                let energy = self.typing_energy.value.clamp(0.0, 1.0);
                let glow_int = self.settings.typing_glow_intensity.clamp(0.0, 1.0);
                let bar_h = self.settings.typing_bar_thickness.clamp(1.0, 5.0);

                if typing_active && (energy > 0.01 || !self.typing_pulses.is_empty()) {
                    let clipped = p.with_clip_rect(pill_rect);
                    let show_wave = matches!(
                        self.settings.typing_anim_style,
                        TypingAnimStyle::WavePulse | TypingAnimStyle::Combined
                    );
                    let show_sparks = matches!(
                        self.settings.typing_anim_style,
                        TypingAnimStyle::KeystrokeSpark | TypingAnimStyle::Combined
                    );
                    let show_caret = matches!(
                        self.settings.typing_anim_style,
                        TypingAnimStyle::SmoothCaret | TypingAnimStyle::Combined
                    );

                    match self.settings.typing_bar_pos {
                        TypingBarPos::FullBorder => {
                            let ga = ((energy * 190.0_f32 * (0.45 + 0.55 * glow_int)) as i32)
                                .clamp(0, 230) as u8;
                            if glow_int > 0.02 {
                                clipped.rect_stroke(
                                    pill_rect.shrink(bar_h * 0.6_f32),
                                    Rounding::same((radius - 1.0).max(0.0)),
                                    Stroke::new(
                                        bar_h + 3.0_f32 * glow_int,
                                        Color32::from_rgba_unmultiplied(
                                            typing_col.r(),
                                            typing_col.g(),
                                            typing_col.b(),
                                            (ga as f32 * 0.35_f32) as u8,
                                        ),
                                    ),
                                );
                            }
                            clipped.rect_stroke(
                                pill_rect.shrink(bar_h * 0.45_f32),
                                Rounding::same((radius - 0.5).max(0.0)),
                                Stroke::new(
                                    bar_h,
                                    Color32::from_rgba_unmultiplied(
                                        typing_col.r(),
                                        typing_col.g(),
                                        typing_col.b(),
                                        ga,
                                    ),
                                ),
                            );
                        }
                        TypingBarPos::Bottom | TypingBarPos::Top => {
                            let y = if self.settings.typing_bar_pos == TypingBarPos::Bottom {
                                pill_rect.bottom() - bar_h * 0.5_f32 - 0.8_f32
                            } else {
                                pill_rect.top() + bar_h * 0.5_f32 + 0.8_f32
                            };
                            let usable_l = pill_rect.left() + radius.max(10.0);
                            let usable_r = pill_rect.right() - radius.max(10.0);
                            let span = (usable_r - usable_l).max(16.0);

                            if show_wave && energy > 0.01 {
                                let seg_w = span * (0.28 + 0.72 * energy);
                                let cx = usable_l + span * 0.5_f32;
                                let seg = Rect::from_center_size(
                                    Pos2::new(cx, y),
                                    Vec2::new(seg_w, bar_h),
                                );
                                if glow_int > 0.02 {
                                    clipped.rect_filled(
                                        seg.expand2(Vec2::new(6.0, 2.5 * glow_int)),
                                        Rounding::same(bar_h + 2.0),
                                        Color32::from_rgba_unmultiplied(
                                            typing_col.r(),
                                            typing_col.g(),
                                            typing_col.b(),
                                            ((energy * 95.0 * glow_int) as i32).clamp(0, 120) as u8,
                                        ),
                                    );
                                }
                                clipped.rect_filled(
                                    seg,
                                    Rounding::same(bar_h),
                                    Color32::from_rgba_unmultiplied(
                                        typing_col.r(),
                                        typing_col.g(),
                                        typing_col.b(),
                                        ((energy * 225.0) as i32).clamp(0, 255) as u8,
                                    ),
                                );
                            }

                            if show_caret && energy > 0.01 {
                                let target_cx = self.caret_x_spring.value.clamp(usable_l, usable_r);
                                let seg = Rect::from_center_size(
                                    Pos2::new(target_cx, y),
                                    Vec2::new(28.0 + 18.0 * energy, bar_h + 0.6),
                                );
                                clipped.rect_filled(
                                    seg,
                                    Rounding::same(bar_h),
                                    Color32::from_rgba_unmultiplied(
                                        typing_col.r(),
                                        typing_col.g(),
                                        typing_col.b(),
                                        ((energy * 245.0) as i32).clamp(0, 255) as u8,
                                    ),
                                );
                            }
                        }
                    }

                    if show_sparks {
                        for &(px, started) in &self.typing_pulses {
                            let age = now.duration_since(started).as_secs_f32() / 0.45_f32;
                            if (0.0..1.0).contains(&age) {
                                let ease = 1.0_f32 - (1.0_f32 - age).powi(3);
                                let alpha = ((1.0_f32 - ease) * 185.0_f32 * (0.4 + 0.6 * glow_int))
                                    as u8;
                                let sy = match self.settings.typing_bar_pos {
                                    TypingBarPos::Top => pill_rect.top() + bar_h + 2.0,
                                    _ => pill_rect.bottom() - bar_h - 2.0,
                                };
                                clipped.circle_filled(
                                    Pos2::new(px.clamp(pill_rect.left() + 8.0, pill_rect.right() - 8.0), sy),
                                    3.0 + ease * (18.0 + 10.0 * glow_int),
                                    Color32::from_rgba_unmultiplied(
                                        typing_col.r(),
                                        typing_col.g(),
                                        typing_col.b(),
                                        alpha / 2,
                                    ),
                                );
                                clipped.circle_stroke(
                                    Pos2::new(px.clamp(pill_rect.left() + 8.0, pill_rect.right() - 8.0), sy),
                                    2.0 + ease * (22.0 + 10.0 * glow_int),
                                    Stroke::new(
                                        1.4_f32,
                                        Color32::from_rgba_unmultiplied(
                                            typing_col.r(),
                                            typing_col.g(),
                                            typing_col.b(),
                                            alpha,
                                        ),
                                    ),
                                );
                            }
                        }
                    }
                }

                // Crisp inset border stroke (never clipped by HWND)
                if border_w > 0.0 {
                    let b_col = if self.settings.animations_enabled && glow_t > 0.02 {
                        lerp_color(border_col, accent, glow_t * 0.55_f32)
                    } else {
                        border_col
                    };
                    p.rect_stroke(pill_rect, rounding, Stroke::new(border_w, b_col));
                }

                // Content layout inside the pill
                let pad_x = self.settings.padding_x.clamp(8.0, 28.0);
                let content_rect = pill_rect.shrink2(Vec2::new(pad_x, 0.0));
                let has_text = !self.query.is_empty();
                let icon_w = if self.settings.show_search_icon { 26.0 } else { 0.0 };
                let clear_w = if self.settings.show_clear_button && has_text { 22.0 } else { 0.0 };
                let hint_w = if self.settings.show_enter_hint && has_text { 42.0 } else { 0.0 };
                let arrow_w = if self.settings.show_submit_arrow { 24.0 } else { 0.0 };
                let input_w = (content_rect.width() - icon_w - clear_w - hint_w - arrow_w - 8.0)
                    .max(60.0);

                let icon_col = if self.settings.tint_icons_accent {
                    accent
                } else {
                    hint_col
                };
                let icon_scale = if self.settings.animations_enabled && self.settings.icon_animations {
                    1.0_f32 + self.hover_spring.value * 0.06_f32 + self.submit_spring.value * 0.14_f32
                } else {
                    1.0_f32
                };

                let mut clicked_control = false;
                let mut text_rect_opt: Option<Rect> = None;
                let placeholder = self.settings.active_placeholder();
                let font_id = self.settings.font_choice.font_id(self.settings.font_size);

                ui.allocate_new_ui(
                    egui::UiBuilder::new().max_rect(content_rect),
                    |ui| {
                        ui.horizontal_centered(|ui| {
                            ui.spacing_mut().item_spacing = Vec2::new(8.0, 0.0);

                            if self.settings.show_search_icon {
                                let (icon_rect, _) =
                                    ui.allocate_exact_size(Vec2::new(18.0, 18.0), Sense::hover());
                                draw_search_icon(
                                    ui.painter(),
                                    icon_rect.center(),
                                    icon_scale,
                                    icon_col,
                                );
                            }

                            let mut text_edit = egui::TextEdit::singleline(&mut self.query)
                                .id(search_input_id)
                                .hint_text(
                                    RichText::new(placeholder)
                                        .font(font_id.clone())
                                        .color(hint_col),
                                )
                                .font(font_id)
                                .text_color(text_col)
                                .frame(false)
                                .desired_width(input_w);
                            if self.settings.text_align == TextAlign::Center {
                                text_edit = text_edit.horizontal_align(Align::Center);
                            }

                            let response = ui.add(text_edit);
                            text_rect_opt = Some(response.rect);

                            if self.pending_focus_search {
                                response.request_focus();
                                self.pending_focus_search = false;
                            }

                            if response.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter))
                            {
                                self.submit_search();
                                if self.settings.animations_enabled && self.settings.submit_bounce {
                                    self.submit_spring.vel = 8.5_f32;
                                    self.submit_spring.value = 0.65_f32;
                                }
                                if self.settings.refocus_after_search {
                                    response.request_focus();
                                }
                            }

                            if self.settings.show_clear_button && !self.query.is_empty() {
                                let (cr, c_resp) =
                                    ui.allocate_exact_size(Vec2::new(18.0, 18.0), Sense::click());
                                if c_resp.hovered() {
                                    ui.painter().circle_filled(
                                        cr.center(),
                                        8.5,
                                        Color32::from_rgba_unmultiplied(128, 128, 136, 48),
                                    );
                                }
                                draw_clear_icon(
                                    ui.painter(),
                                    cr.center(),
                                    if c_resp.hovered() { text_col } else { hint_col },
                                );
                                if c_resp.on_hover_cursor(CursorIcon::PointingHand).clicked() {
                                    self.query.clear();
                                    self.last_query_len = 0;
                                    clicked_control = true;
                                    response.request_focus();
                                }
                            }

                            if self.settings.show_enter_hint && !self.query.is_empty() {
                                Frame::none()
                                    .fill(Color32::from_rgba_unmultiplied(
                                        hint_col.r(),
                                        hint_col.g(),
                                        hint_col.b(),
                                        28,
                                    ))
                                    .rounding(Rounding::same(4.5))
                                    .inner_margin(Margin::symmetric(5.0, 2.0))
                                    .show(ui, |ui| {
                                        ui.label(
                                            RichText::new("Enter")
                                                .size(10.0)
                                                .color(hint_col),
                                        );
                                    });
                            }

                            if self.settings.show_submit_arrow {
                                let (arrow_rect, arrow_resp) =
                                    ui.allocate_exact_size(Vec2::new(18.0, 18.0), Sense::click());
                                let arrow_col = if arrow_resp.hovered() {
                                    if self.settings.tint_icons_accent {
                                        accent
                                    } else {
                                        text_col
                                    }
                                } else {
                                    icon_col
                                };
                                let dx = if self.settings.animations_enabled
                                    && self.settings.icon_animations
                                    && arrow_resp.hovered()
                                {
                                    1.8_f32
                                } else {
                                    0.0_f32
                                };
                                draw_return_arrow(
                                    ui.painter(),
                                    arrow_rect.center() + Vec2::new(dx, 0.0),
                                    arrow_col,
                                );
                                if arrow_resp
                                    .on_hover_cursor(CursorIcon::PointingHand)
                                    .clicked()
                                {
                                    clicked_control = true;
                                    self.submit_search();
                                    if self.settings.animations_enabled && self.settings.submit_bounce
                                    {
                                        self.submit_spring.vel = 8.5_f32;
                                        self.submit_spring.value = 0.65_f32;
                                    }
                                }
                            }
                        });
                    },
                );

                // Track typing pulses & caret position
                let cur_len = self.query.chars().count();
                if cur_len != self.last_query_len {
                    self.last_query_len = cur_len;
                    let approx_x = if let Some(tr) = text_rect_opt {
                        let est = (cur_len as f32) * (self.settings.font_size * 0.54_f32);
                        if self.settings.text_align == TextAlign::Center {
                            (tr.center().x + est * 0.5_f32).clamp(tr.left() + 8.0, tr.right() - 8.0)
                        } else {
                            (tr.left() + est).clamp(tr.left() + 8.0, tr.right() - 8.0)
                        }
                    } else {
                        pill_rect.center().x
                    };
                    if self.settings.animations_enabled && self.settings.typing_anim_enabled {
                        self.typing_energy.value = 1.0_f32;
                        self.typing_energy.vel = 2.0_f32;
                        if self.caret_x_spring.value <= 1.0 {
                            self.caret_x_spring.value = approx_x;
                            self.caret_x_spring.vel = 0.0;
                        } else {
                            self.caret_x_spring
                                .step(approx_x, dt, effective_style, speed);
                        }
                        self.typing_pulses.push((approx_x, now));
                        if self.typing_pulses.len() > 8 {
                            self.typing_pulses.remove(0);
                        }
                        anim_active = true;
                    }
                } else if typing_active && !self.query.is_empty() {
                    if let Some(tr) = text_rect_opt {
                        let est = (cur_len as f32) * (self.settings.font_size * 0.54_f32);
                        let target_x = if self.settings.text_align == TextAlign::Center {
                            (tr.center().x + est * 0.5_f32).clamp(tr.left() + 8.0, tr.right() - 8.0)
                        } else {
                            (tr.left() + est).clamp(tr.left() + 8.0, tr.right() - 8.0)
                        };
                        anim_active |=
                            self.caret_x_spring
                                .step(target_x, dt, effective_style, speed);
                    }
                }

                // Threshold-based drag vs click (fixes Win/top-edge tap glitch!)
                if !clicked_control {
                    let (pressed, down, released, pos) = ctx.input(|i| {
                        (
                            i.pointer.primary_pressed(),
                            i.pointer.primary_down(),
                            i.pointer.primary_released(),
                            i.pointer.interact_pos(),
                        )
                    });
                    if pressed {
                        if let Some(pt) = pos {
                            if outer.contains(pt) {
                                self.press_origin = Some(pt);
                                self.is_dragging_widget = false;
                            }
                        }
                    }
                    if down && !self.settings.locked {
                        if let (Some(orig), Some(cur)) = (self.press_origin, pos) {
                            if !self.is_dragging_widget && orig.distance(cur) > 5.0 {
                                self.is_dragging_widget = true;
                                ctx.send_viewport_cmd(ViewportCommand::StartDrag);
                            }
                        }
                    }
                    if released {
                        if !self.is_dragging_widget {
                            if let (Some(orig), Some(cur)) = (self.press_origin, pos) {
                                if outer.contains(cur) && orig.distance(cur) <= 5.0 {
                                    ctx.memory_mut(|m| m.request_focus(search_input_id));
                                }
                            }
                        }
                        self.press_origin = None;
                        self.is_dragging_widget = false;
                    }
                }
            });

        // Custom dark tray right-click menu popup (native Windows 11 rounded corners)
        if self.tray_menu_open {
            let menu_id = ViewportId::from_hash_of("searchify_tray_menu");
            let menu_builder = ViewportBuilder::default()
                .with_title(TRAY_MENU_TITLE)
                .with_position([self.tray_menu_pos.0, self.tray_menu_pos.1])
                .with_inner_size([192.0, 128.0])
                .with_decorations(false)
                .with_transparent(false)
                .with_resizable(false)
                .with_taskbar(false)
                .with_always_on_top()
                .with_window_level(WindowLevel::AlwaysOnTop);

            ctx.show_viewport_immediate(menu_id, menu_builder, |mctx, _class| {
                let elapsed = self.tray_menu_opened_at.elapsed();
                if !self.tray_menu_dwm_applied {
                    let hwnd = win_util::find_hwnd_by_title(TRAY_MENU_TITLE);
                    if hwnd != 0 {
                        win_util::configure_rounded_menu(hwnd);
                        win_util::bring_to_front(hwnd);
                        self.tray_menu_dwm_applied = true;
                    }
                }
                if !self.tray_menu_focused_once {
                    mctx.send_viewport_cmd(ViewportCommand::Focus);
                    self.tray_menu_focused_once = true;
                }

                let m_focused = mctx.input(|i| i.focused);
                let esc = mctx.input(|i| i.key_pressed(egui::Key::Escape));
                if esc || (self.tray_menu_focused_once && !m_focused && elapsed > Duration::from_millis(180)) {
                    self.close_tray_menu();
                    return;
                }

                let mut open_settings_clicked = false;
                let mut lock_clicked = false;
                let mut quit_clicked = false;

                egui::CentralPanel::default()
                    .frame(Frame::none().fill(Color32::from_rgb(30, 30, 32)))
                    .show(mctx, |ui| {
                        let r = ui.max_rect();
                        ui.allocate_new_ui(
                            egui::UiBuilder::new().max_rect(r.shrink(7.0)),
                            |ui| {
                                ui.spacing_mut().item_spacing = Vec2::new(0.0, 2.0);

                                // Header
                                ui.horizontal(|ui| {
                                    ui.add_space(6.0);
                                    ui.label(
                                        RichText::new(APP_NAME)
                                            .size(11.5)
                                            .strong()
                                            .color(TEXT_MUTED),
                                    );
                                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                        ui.add_space(6.0);
                                        ui.label(
                                            RichText::new(APP_VERSION_LABEL)
                                                .size(11.0)
                                                .color(Color32::from_rgb(112, 112, 120)),
                                        );
                                    });
                                });

                                let (div1, _) = ui.allocate_exact_size(
                                    Vec2::new(ui.available_width(), 5.0),
                                    Sense::hover(),
                                );
                                ui.painter().line_segment(
                                    [
                                        Pos2::new(div1.left() + 4.0, div1.center().y),
                                        Pos2::new(div1.right() - 4.0, div1.center().y),
                                    ],
                                    Stroke::new(1.0_f32, DIVIDER_COL),
                                );

                                // Lock Position toggle
                                let lock_label = if self.settings.locked {
                                    "Unlock Position"
                                } else {
                                    "Lock Position"
                                };
                                let (lr, l_resp) = ui.allocate_exact_size(
                                    Vec2::new(ui.available_width(), 28.0),
                                    Sense::click(),
                                );
                                if l_resp.hovered() {
                                    ui.painter().rect_filled(
                                        lr,
                                        Rounding::same(6.0),
                                        Color32::from_rgba_unmultiplied(255, 255, 255, 18),
                                    );
                                }
                                draw_lock_icon(
                                    ui.painter(),
                                    Pos2::new(lr.left() + 14.0, lr.center().y),
                                    self.settings.locked,
                                    if self.settings.locked {
                                        ACCENT_BLUE
                                    } else {
                                        TEXT_MUTED
                                    },
                                );
                                ui.painter().text(
                                    Pos2::new(lr.left() + 30.0, lr.center().y),
                                    Align2::LEFT_CENTER,
                                    lock_label,
                                    FontId::proportional(13.0),
                                    TEXT_PRIMARY,
                                );
                                if self.settings.locked {
                                    ui.painter().circle_filled(
                                        Pos2::new(lr.right() - 10.0, lr.center().y),
                                        3.2,
                                        ACCENT_BLUE,
                                    );
                                }
                                if l_resp.on_hover_cursor(CursorIcon::PointingHand).clicked() {
                                    lock_clicked = true;
                                }

                                // Settings (directly above Quit)
                                let (sr, s_resp) = ui.allocate_exact_size(
                                    Vec2::new(ui.available_width(), 28.0),
                                    Sense::click(),
                                );
                                if s_resp.hovered() {
                                    ui.painter().rect_filled(
                                        sr,
                                        Rounding::same(6.0),
                                        ACCENT_BLUE,
                                    );
                                }
                                draw_gear_icon(
                                    ui.painter(),
                                    Pos2::new(sr.left() + 14.0, sr.center().y),
                                    if s_resp.hovered() {
                                        Color32::WHITE
                                    } else {
                                        TEXT_MUTED
                                    },
                                );
                                ui.painter().text(
                                    Pos2::new(sr.left() + 30.0, sr.center().y),
                                    Align2::LEFT_CENTER,
                                    "Settings",
                                    FontId::proportional(13.0),
                                    if s_resp.hovered() {
                                        Color32::WHITE
                                    } else {
                                        TEXT_PRIMARY
                                    },
                                );
                                if s_resp.on_hover_cursor(CursorIcon::PointingHand).clicked() {
                                    open_settings_clicked = true;
                                }

                                let (div2, _) = ui.allocate_exact_size(
                                    Vec2::new(ui.available_width(), 5.0),
                                    Sense::hover(),
                                );
                                ui.painter().line_segment(
                                    [
                                        Pos2::new(div2.left() + 4.0, div2.center().y),
                                        Pos2::new(div2.right() - 4.0, div2.center().y),
                                    ],
                                    Stroke::new(1.0_f32, DIVIDER_COL),
                                );

                                // Quit (bottom)
                                let (qr, q_resp) = ui.allocate_exact_size(
                                    Vec2::new(ui.available_width(), 28.0),
                                    Sense::click(),
                                );
                                if q_resp.hovered() {
                                    ui.painter().rect_filled(
                                        qr,
                                        Rounding::same(6.0),
                                        Color32::from_rgba_unmultiplied(232, 64, 64, 48),
                                    );
                                }
                                let q_col = if q_resp.hovered() {
                                    Color32::from_rgb(255, 118, 118)
                                } else {
                                    TEXT_MUTED
                                };
                                draw_quit_icon(
                                    ui.painter(),
                                    Pos2::new(qr.left() + 14.0, qr.center().y),
                                    q_col,
                                );
                                ui.painter().text(
                                    Pos2::new(qr.left() + 30.0, qr.center().y),
                                    Align2::LEFT_CENTER,
                                    "Quit",
                                    FontId::proportional(13.0),
                                    if q_resp.hovered() {
                                        Color32::from_rgb(255, 145, 145)
                                    } else {
                                        TEXT_PRIMARY
                                    },
                                );
                                if q_resp.on_hover_cursor(CursorIcon::PointingHand).clicked() {
                                    quit_clicked = true;
                                }
                            },
                        );
                    });

                if lock_clicked {
                    self.settings.locked = !self.settings.locked;
                    self.save_current_position_now(ctx.pixels_per_point());
                    self.close_tray_menu();
                } else if open_settings_clicked {
                    self.close_tray_menu();
                    self.open_settings(ctx);
                } else if quit_clicked {
                    self.close_tray_menu();
                    self.save_current_position_now(ctx.pixels_per_point());
                    ctx.send_viewport_cmd_to(ViewportId::ROOT, ViewportCommand::Close);
                }
            });
        }

        // Settings window (never calls InnerSize on root viewport inside this closure!)
        let mut preview_anim_active = false;
        if self.settings_alive {
            let ppp = ctx.pixels_per_point();
            let viewport_id = ViewportId::from_hash_of("searchify_settings_window");
            let builder = ViewportBuilder::default()
                .with_title(SETTINGS_TITLE)
                .with_icon(self.app_icon.clone())
                .with_inner_size([860.0, 580.0])
                .with_min_inner_size([440.0, 380.0])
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

                let win_w = sctx.screen_rect().width();
                let narrow = win_w < 680.0;
                if narrow != self.last_win_narrow {
                    self.sidebar_expanded = !narrow;
                    self.last_win_narrow = narrow;
                }
                let very_narrow = win_w < 460.0;
                let show_sidebar = self.sidebar_expanded || !very_narrow;
                let compact_sidebar = !self.sidebar_expanded && !very_narrow;

                let mut changed = false;
                let mut resize_changed = false;
                let mut layer_changed = false;
                let mut close_clicked = false;

                if show_sidebar {
                    let sidebar_w = if compact_sidebar { 54.0 } else { 214.0 };
                    let pad_x = if compact_sidebar { 8.0 } else { 12.0 };
                    egui::SidePanel::left("settings_sidebar")
                        .resizable(false)
                        .exact_width(sidebar_w)
                        .frame(
                            Frame::none()
                                .fill(SIDEBAR_BG)
                                .inner_margin(Margin {
                                    left: pad_x,
                                    right: pad_x,
                                    top: 14.0,
                                    bottom: 14.0,
                                })
                                .stroke(Stroke::NONE),
                        )
                        .show(sctx, |ui| {
                            let r = ui.max_rect();
                            ui.painter().line_segment(
                                [
                                    Pos2::new(r.right() + pad_x, r.top() - 14.0),
                                    Pos2::new(r.right() + pad_x, r.bottom() + 14.0),
                                ],
                                Stroke::new(1.0_f32, DIVIDER_COL),
                            );

                            if !compact_sidebar {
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
                                                egui::TextEdit::singleline(
                                                    &mut self.settings_search,
                                                )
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
                            } else {
                                ui.add_space(4.0);
                            }

                            for tab in SettingsTab::ALL {
                                let selected =
                                    self.active_tab == tab && self.settings_search.trim().is_empty();
                                if sidebar_tab_item(ui, tab, selected, compact_sidebar).clicked() {
                                    self.settings_search.clear();
                                    self.navigate_to_tab(tab);
                                    if very_narrow {
                                        self.sidebar_expanded = false;
                                    }
                                }
                                ui.add_space(3.0);
                            }
                        });
                }

                egui::TopBottomPanel::top("settings_topbar")
                    .resizable(false)
                    .exact_height(46.0)
                    .frame(
                        Frame::none()
                            .fill(CONTENT_BG)
                            .inner_margin(Margin {
                                left: 12.0,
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

                            if sidebar_toggle_button(ui, self.sidebar_expanded).clicked() {
                                self.sidebar_expanded = !self.sidebar_expanded;
                            }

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

                            let avail = (ui.available_width() - 122.0).max(16.0);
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

                let content_pad = if win_w < 540.0 { 14.0 } else { 28.0 };
                egui::CentralPanel::default()
                    .frame(
                        Frame::none()
                            .fill(CONTENT_BG)
                            .inner_margin(Margin {
                                left: content_pad,
                                right: content_pad,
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
                                let max_w = ui.available_width().min(560.0);
                                ui.vertical_centered(|ui| {
                                    ui.set_max_width(max_w);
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
                                                SettingsTab::Animations => {
                                                    preview_anim_active =
                                                        self.render_animations_tab(
                                                            ui,
                                                            dt,
                                                            &mut changed,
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
                    self.apply_settings_changes(resize_changed, layer_changed);
                }

                if close_clicked {
                    sctx.send_viewport_cmd(ViewportCommand::Visible(false));
                    self.close_settings();
                }

                if preview_anim_active {
                    sctx.request_repaint();
                }
            });
        }

        // Apply queued widget resize/layer strictly on ROOT viewport (fixes Bug #4!)
        if self.pending_widget_resize {
            self.pending_widget_resize = false;
            let ppp = ctx.pixels_per_point();
            let hwnd = self.ensure_hwnd();
            let w_px = (self.settings.width * ppp).round() as i32;
            let h_px = (self.settings.height * ppp).round() as i32;
            win_util::apply_size(hwnd, w_px, h_px);
            ctx.send_viewport_cmd_to(
                ViewportId::ROOT,
                ViewportCommand::InnerSize(Vec2::new(self.settings.width, self.settings.height)),
            );
        }
        if self.pending_widget_layer {
            self.pending_widget_layer = false;
            let hwnd = self.ensure_hwnd();
            win_util::apply_layer(hwnd, self.settings.window_layer);
            ctx.send_viewport_cmd_to(
                ViewportId::ROOT,
                ViewportCommand::WindowLevel(self.settings.window_layer.egui_level()),
            );
        }

        if anim_active || preview_anim_active {
            ctx.request_repaint();
        } else if self.pos_dirty {
            ctx.request_repaint_after(Duration::from_millis(260));
        } else if self.settings_visible || self.tray_menu_open {
            // Event-driven: wakes instantly on input, zero idle CPU spikes.
        } else if self.is_sleeping {
            if self.settings.keep_visible_win_d {
                ctx.request_repaint_after(Duration::from_secs(3));
            }
            // Otherwise wait purely for OS/tray events (0.0% idle CPU).
        } else if self.settings.sleep_when_idle {
            let sleep_after = Duration::from_secs(self.settings.sleep_after_secs as u64);
            let elapsed = self.last_active_time.elapsed();
            if elapsed < sleep_after {
                // Single wakeup right when it's time to sleep & trim RAM.
                ctx.request_repaint_after(sleep_after - elapsed + Duration::from_millis(50));
            }
        }
    }
}

// ---------- Settings Tabs ----------

impl SearchifyApp {
    fn render_search_results(&mut self, ui: &mut egui::Ui, q: &str) {
        let entries: &[(&str, &str, SettingsTab)] = &[
            ("Open Searchify at login", "Startup and quitting", SettingsTab::General),
            (
                "Fast startup (skip Windows delay)",
                "Uses HKCU Run key & disables Explorer startup delay",
                SettingsTab::General,
            ),
            (
                "Launch before other apps (needs administrator access)",
                "Uses HKLM Run key so Windows launches it before user apps",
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
                "Auto-update from GitHub Releases",
                "Check, download, and install new versions automatically",
                SettingsTab::General,
            ),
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
            ("Accent color & icon tint", "Customize glow, focus, and icon color", SettingsTab::Appearance),
            ("Font style & text alignment", "Clean Sans or Monospace, Left or Center", SettingsTab::Appearance),
            ("Clear button & Enter hint", "Show × clear button or Enter badge while typing", SettingsTab::Appearance),
            ("Idle opacity fade", "Softly dim the bar when not in use", SettingsTab::Appearance),
            ("Opacity / transparency", "Adjust widget background opacity", SettingsTab::Appearance),
            ("Corner radius / pill shape", "Roundness of widget corners", SettingsTab::Appearance),
            ("Width & height size", "Resize the search bar", SettingsTab::Appearance),
            ("Font size & padding", "Text size and spacing", SettingsTab::Appearance),
            ("Border & icons", "Show border, search icon, submit arrow", SettingsTab::Appearance),
            (
                "Motion & Effects / Animations",
                "Fluid, bouncy, snappy spring motion and speed",
                SettingsTab::Animations,
            ),
            (
                "Typing animation & color",
                "Wave Pulse, Keystroke Spark, Smooth Caret (may increase CPU & RAM usage while in use)",
                SettingsTab::Animations,
            ),
            (
                "Hover & focus glow / submit bounce",
                "Interactive glow and bouncy press feedback",
                SettingsTab::Animations,
            ),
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
                    "Sets Explorer StartupDelayInMSec=0 and WaitForIdleState=0 with a direct HKCU Run entry (no admin needed).",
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
                    "Registers Searchify in HKLM\\...\\Run and disables Explorer startup delay system-wide so it launches before user Run apps and scheduled tasks. Run searchify.exe as administrator once to apply.",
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
        section_heading(ui, "Updates (GitHub Releases)");
        settings_card(ui, |ui| {
            setting_toggle_row(
                ui,
                "Check for updates automatically",
                Some("Checks your GitHub Releases page once in the background when Searchify starts."),
                &mut self.settings.auto_update,
                |_| *changed = true,
            );

            card_divider(ui);

            setting_toggle_row(
                ui,
                "Download & install updates automatically",
                Some("Automatically downloads the new .exe from GitHub, verifies it, and restarts."),
                &mut self.settings.auto_install_updates,
                |_| *changed = true,
            );

            card_divider(ui);

            let phase = self.update_state.phase();
            ui.horizontal(|ui| {
                ui.vertical(|ui| {
                    let (msg, col) = match &phase {
                        updater::UpdatePhase::Idle => {
                            (format!("Current version: {}", APP_VERSION_LABEL), TEXT_MUTED)
                        }
                        updater::UpdatePhase::Checking => {
                            ("Checking GitHub for updates...".to_string(), ACCENT_BLUE)
                        }
                        updater::UpdatePhase::UpToDate => (
                            format!("You're up to date ({}).", APP_VERSION_LABEL),
                            Color32::from_rgb(76, 217, 100),
                        ),
                        updater::UpdatePhase::Available { version, .. } => {
                            (format!("Update {} is available.", version), ACCENT_BLUE)
                        }
                        updater::UpdatePhase::Downloading { version } => {
                            (format!("Downloading {}...", version), ACCENT_BLUE)
                        }
                        updater::UpdatePhase::ReadyToApply { version, .. } => {
                            (format!("Installing {} and restarting...", version), ACCENT_BLUE)
                        }
                        updater::UpdatePhase::Error(e) => {
                            (e.clone(), Color32::from_rgb(255, 179, 64))
                        }
                    };
                    ui.add(egui::Label::new(RichText::new(msg).size(12.0).color(col)).wrap());
                });

                ui.with_layout(Layout::right_to_left(Align::Center), |ui| match phase {
                    updater::UpdatePhase::Available {
                        version,
                        download_url,
                        release_url,
                    } => {
                        if !download_url.is_empty() {
                            if primary_button(ui, "Update & Restart").clicked() {
                                updater::spawn_download(
                                    self.update_state.clone(),
                                    version,
                                    download_url,
                                );
                            }
                        } else if !release_url.is_empty() && primary_button(ui, "Open Release").clicked() {
                            let _ = open::that(release_url);
                        }
                    }
                    updater::UpdatePhase::Checking
                    | updater::UpdatePhase::Downloading { .. }
                    | updater::UpdatePhase::ReadyToApply { .. } => {}
                    _ => {
                        if secondary_button(ui, "Check Now").clicked() {
                            updater::spawn_check(
                                self.update_state.clone(),
                                DEFAULT_GITHUB_REPO.to_string(),
                                self.settings.auto_install_updates,
                                false,
                            );
                        }
                    }
                });
            });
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
            let accent = Color32::from_rgb(
                self.settings.accent_color[0],
                self.settings.accent_color[1],
                self.settings.accent_color[2],
            );
            let icon_col = if self.settings.tint_icons_accent {
                accent
            } else {
                hint_col
            };
            let preview_w = self.settings.width.min(ui.available_width() - 8.0).min(480.0).max(160.0);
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

                let pad = self.settings.padding_x.min(28.0);
                let mut left_x = rect.left() + pad;
                if self.settings.show_search_icon {
                    draw_search_icon(
                        p,
                        Pos2::new(left_x + 9.0, rect.center().y),
                        0.95_f32,
                        icon_col,
                    );
                    left_x += 26.0;
                }
                let right_edge = rect.right() - pad - if self.settings.show_submit_arrow { 24.0 } else { 0.0 };
                let (text_pos, align) = if self.settings.text_align == TextAlign::Center {
                    (Pos2::new((left_x + right_edge) * 0.5, rect.center().y), Align2::CENTER_CENTER)
                } else {
                    (Pos2::new(left_x, rect.center().y), Align2::LEFT_CENTER)
                };

                p.text(
                    text_pos,
                    align,
                    self.settings.active_placeholder(),
                    self.settings.font_choice.font_id(self.settings.font_size.min(20.0)),
                    hint_col,
                );

                if self.settings.show_submit_arrow {
                    draw_return_arrow(
                        p,
                        Pos2::new(rect.right() - pad - 9.0, rect.center().y),
                        if self.settings.tint_icons_accent {
                            accent
                        } else {
                            text_col.linear_multiply(0.8)
                        },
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
                    [(ui.available_width() - 78.0).max(80.0), 32.0],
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
        section_heading(ui, "Accent & typography");
        settings_card(ui, |ui| {
            color_row(ui, "Accent glow color", &mut self.settings.accent_color, changed);
            ui.add_space(4.0);
            if color_swatches(ui, &mut self.settings.accent_color) {
                *changed = true;
            }

            card_divider(ui);

            setting_toggle_row(
                ui,
                "Tint icons with accent color",
                Some("Applies your accent color to the search icon and submit arrow."),
                &mut self.settings.tint_icons_accent,
                |_| *changed = true,
            );

            card_divider(ui);

            ui.horizontal(|ui| {
                ui.label(RichText::new("Font style").size(13.5).color(TEXT_PRIMARY));
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    for fc in [FontChoice::Mono, FontChoice::Sans] {
                        if preset_chip(ui, fc.label(), self.settings.font_choice == fc).clicked() {
                            self.settings.font_choice = fc;
                            *changed = true;
                        }
                    }
                });
            });

            card_divider(ui);

            ui.horizontal(|ui| {
                ui.label(RichText::new("Text alignment").size(13.5).color(TEXT_PRIMARY));
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    for ta in [TextAlign::Center, TextAlign::Left] {
                        if preset_chip(ui, ta.label(), self.settings.text_align == ta).clicked() {
                            self.settings.text_align = ta;
                            *changed = true;
                        }
                    }
                });
            });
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

            let idle_pct = format!("{}%", (self.settings.idle_opacity_mult * 100.0).round() as i32);
            if slider_row(
                ui,
                "Idle fade opacity",
                &mut self.settings.idle_opacity_mult,
                0.25..=1.0,
                &idle_pct,
            ) {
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
                *changed = true;
            }
            ui.add_space(4.0);
            ui.horizontal_wrapped(|ui| {
                for (name, r) in [
                    ("Square", 0.0),
                    ("Soft", 8.0),
                    ("Rounded", 18.0),
                    ("Pill", max_r),
                ] {
                    let selected = (self.settings.corner_radius - r).abs() < 1.0;
                    if preset_chip(ui, name, selected).clicked() {
                        self.settings.corner_radius = r;
                        *changed = true;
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
        section_heading(ui, "Border & controls");
        settings_card(ui, |ui| {
            setting_toggle_row(
                ui,
                "Show border outline",
                Some("Crisp anti-aliased border rendered inside the widget bounds."),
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
                "Show clear (×) button when typing",
                None,
                &mut self.settings.show_clear_button,
                |_| *changed = true,
            );

            card_divider(ui);

            setting_toggle_row(
                ui,
                "Show \"Enter\" hint badge when typing",
                None,
                &mut self.settings.show_enter_hint,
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

    fn render_animations_tab(
        &mut self,
        ui: &mut egui::Ui,
        dt: f32,
        changed: &mut bool,
    ) -> bool {
        let now = Instant::now();
        let style = if self.settings.animations_enabled {
            self.settings.anim_style
        } else {
            AnimStyle::None
        };
        let speed = self.settings.anim_speed;
        let mut active = false;
        active |= self.preview_bounce.step(0.0, dt, style, speed);
        active |= self.preview_energy.step(0.0, dt, style, speed);
        self.preview_pulses
            .retain(|(_, t)| now.duration_since(*t).as_secs_f32() < 0.45);
        if !self.preview_pulses.is_empty() {
            active = true;
        }

        section_heading(ui, "Live motion preview");
        settings_card(ui, |ui| {
            let (bg, _text_col, hint_col, border_col) = self.settings.colors();
            let typing_col = Color32::from_rgb(
                self.settings.typing_anim_color[0],
                self.settings.typing_anim_color[1],
                self.settings.typing_anim_color[2],
            );
            let pw = ui.available_width().min(440.0).max(160.0);
            let ph = 48.0_f32;
            let bar_h = self.settings.typing_bar_thickness.clamp(1.0, 5.0);
            let glow_int = self.settings.typing_glow_intensity.clamp(0.0, 1.0);
            let energy = self.preview_energy.value.clamp(0.0, 1.0);
            let dy = self.preview_bounce.value * 4.0_f32;

            ui.vertical_centered(|ui| {
                let (rect, _) = ui.allocate_exact_size(Vec2::new(pw, ph + 10.0), Sense::hover());
                let pill = Rect::from_center_size(
                    rect.center() + Vec2::new(0.0, dy),
                    Vec2::new(pw - 8.0, ph),
                );
                let radius = self.settings.corner_radius.min(ph * 0.5_f32);
                let p = ui.painter();
                p.rect(
                    pill,
                    Rounding::same(radius),
                    bg,
                    Stroke::new(1.0_f32, border_col),
                );

                if self.settings.animations_enabled && self.settings.typing_anim_enabled {
                    let clipped = p.with_clip_rect(pill);
                    if self.settings.typing_bar_pos == TypingBarPos::FullBorder {
                        if energy > 0.01 {
                            clipped.rect_stroke(
                                pill.shrink(bar_h * 0.5),
                                Rounding::same((radius - 1.0).max(0.0)),
                                Stroke::new(
                                    bar_h,
                                    Color32::from_rgba_unmultiplied(
                                        typing_col.r(),
                                        typing_col.g(),
                                        typing_col.b(),
                                        ((energy * 230.0) as i32).clamp(0, 255) as u8,
                                    ),
                                ),
                            );
                        }
                    } else {
                        let y = if self.settings.typing_bar_pos == TypingBarPos::Top {
                            pill.top() + bar_h * 0.5 + 1.0
                        } else {
                            pill.bottom() - bar_h * 0.5 - 1.0
                        };
                        let seg_w = (pill.width() - 28.0).max(20.0) * (0.25 + 0.75 * energy);
                        let seg = Rect::from_center_size(
                            Pos2::new(pill.center().x, y),
                            Vec2::new(seg_w, bar_h),
                        );
                        if energy > 0.01 {
                            if glow_int > 0.02 {
                                clipped.rect_filled(
                                    seg.expand2(Vec2::new(6.0, 2.5 * glow_int)),
                                    Rounding::same(bar_h + 2.0),
                                    Color32::from_rgba_unmultiplied(
                                        typing_col.r(),
                                        typing_col.g(),
                                        typing_col.b(),
                                        ((energy * 95.0 * glow_int) as i32).clamp(0, 120) as u8,
                                    ),
                                );
                            }
                            clipped.rect_filled(
                                seg,
                                Rounding::same(bar_h),
                                Color32::from_rgba_unmultiplied(
                                    typing_col.r(),
                                    typing_col.g(),
                                    typing_col.b(),
                                    ((energy * 235.0) as i32).clamp(0, 255) as u8,
                                ),
                            );
                        }
                    }
                    for &(t_pos, started) in &self.preview_pulses {
                        let age = now.duration_since(started).as_secs_f32() / 0.45_f32;
                        if (0.0..1.0).contains(&age) {
                            let ease = 1.0_f32 - (1.0_f32 - age).powi(3);
                            let alpha = ((1.0_f32 - ease) * 185.0 * (0.4 + 0.6 * glow_int)) as u8;
                            let px = pill.left() + t_pos * pill.width();
                            let sy = if self.settings.typing_bar_pos == TypingBarPos::Top {
                                pill.top() + bar_h + 2.0
                            } else {
                                pill.bottom() - bar_h - 2.0
                            };
                            clipped.circle_stroke(
                                Pos2::new(px, sy),
                                2.0 + ease * (22.0 + 8.0 * glow_int),
                                Stroke::new(
                                    1.4_f32,
                                    Color32::from_rgba_unmultiplied(
                                        typing_col.r(),
                                        typing_col.g(),
                                        typing_col.b(),
                                        alpha,
                                    ),
                                ),
                            );
                        }
                    }
                }

                p.text(
                    Pos2::new(pill.left() + 18.0, pill.center().y),
                    Align2::LEFT_CENTER,
                    "Preview search typing effect...",
                    FontId::proportional(13.5),
                    hint_col,
                );
            });

            ui.add_space(6.0);
            ui.horizontal(|ui| {
                if secondary_button(ui, "Test Bounce").clicked() {
                    self.preview_bounce.value = 1.0_f32;
                    self.preview_bounce.vel = 9.0_f32;
                    active = true;
                }
                if primary_button(ui, "Test Typing").clicked() {
                    self.preview_energy.value = 1.0_f32;
                    self.preview_energy.vel = 2.0_f32;
                    let idx = (self.preview_pulses.len() as f32 * 0.19) % 0.72;
                    self.preview_pulses.push((0.14 + idx, now));
                    active = true;
                }
            });
        });

        ui.add_space(18.0);
        section_heading(ui, "Motion style");
        settings_card(ui, |ui| {
            setting_toggle_row(
                ui,
                "Enable animations",
                Some("Animations pause automatically when idle so CPU stays at 0%."),
                &mut self.settings.animations_enabled,
                |_| *changed = true,
            );

            if self.settings.animations_enabled {
                card_divider(ui);
                ui.label(RichText::new("Motion curve").size(13.0).color(TEXT_MUTED));
                ui.add_space(4.0);
                ui.horizontal_wrapped(|ui| {
                    for st in AnimStyle::ALL {
                        if preset_chip(ui, st.label(), self.settings.anim_style == st).clicked() {
                            self.settings.anim_style = st;
                            self.preview_bounce.value = 0.85_f32;
                            self.preview_bounce.vel = 7.5_f32;
                            *changed = true;
                            active = true;
                        }
                    }
                });

                card_divider(ui);

                let spd_txt = format!("{:.1}×", self.settings.anim_speed);
                if slider_row(
                    ui,
                    "Animation speed",
                    &mut self.settings.anim_speed,
                    0.4..=2.2,
                    &spd_txt,
                ) {
                    *changed = true;
                }

                card_divider(ui);
                setting_toggle_row(
                    ui,
                    "Hover glow",
                    None,
                    &mut self.settings.hover_glow,
                    |_| *changed = true,
                );
                card_divider(ui);
                setting_toggle_row(
                    ui,
                    "Focus glow",
                    None,
                    &mut self.settings.focus_glow,
                    |_| *changed = true,
                );
                card_divider(ui);
                setting_toggle_row(
                    ui,
                    "Submit bounce",
                    None,
                    &mut self.settings.submit_bounce,
                    |_| *changed = true,
                );
                card_divider(ui);
                setting_toggle_row(
                    ui,
                    "Icon micro-animations",
                    None,
                    &mut self.settings.icon_animations,
                    |_| *changed = true,
                );
            }
        });

        ui.add_space(18.0);
        section_heading(ui, "Typing animation");
        settings_card(ui, |ui| {
            setting_toggle_row(
                ui,
                "Enable typing animation (may increase CPU and RAM usage in use)",
                Some("Adds fluid reactive motion and glow as you type in the search bar."),
                &mut self.settings.typing_anim_enabled,
                |_| *changed = true,
            );

            if self.settings.typing_anim_enabled {
                card_divider(ui);

                let cur_style = self.settings.typing_anim_style;
                for (i, ts) in TypingAnimStyle::ALL.into_iter().enumerate() {
                    if i > 0 {
                        card_divider(ui);
                    }
                    if radio_option_row(ui, ts.label(), ts.description(), cur_style == ts).clicked()
                    {
                        self.settings.typing_anim_style = ts;
                        self.preview_energy.value = 1.0_f32;
                        self.preview_pulses.push((0.5, now));
                        *changed = true;
                        active = true;
                    }
                }

                card_divider(ui);

                ui.horizontal(|ui| {
                    ui.label(RichText::new("Bar position").size(13.5).color(TEXT_PRIMARY));
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        for pos in TypingBarPos::ALL.into_iter().rev() {
                            if preset_chip(ui, pos.label(), self.settings.typing_bar_pos == pos)
                                .clicked()
                            {
                                self.settings.typing_bar_pos = pos;
                                self.preview_energy.value = 1.0_f32;
                                *changed = true;
                                active = true;
                            }
                        }
                    });
                });

                card_divider(ui);

                color_row(
                    ui,
                    "Typing animation color",
                    &mut self.settings.typing_anim_color,
                    changed,
                );
                ui.add_space(4.0);
                if color_swatches(ui, &mut self.settings.typing_anim_color) {
                    self.preview_energy.value = 1.0_f32;
                    self.preview_pulses.push((0.5, now));
                    *changed = true;
                    active = true;
                }

                card_divider(ui);

                let th_txt = format!("{:.1} px", self.settings.typing_bar_thickness);
                if slider_row(
                    ui,
                    "Bar thickness",
                    &mut self.settings.typing_bar_thickness,
                    1.0..=5.0,
                    &th_txt,
                ) {
                    *changed = true;
                }

                card_divider(ui);

                let gl_txt = format!(
                    "{}%",
                    (self.settings.typing_glow_intensity * 100.0).round() as i32
                );
                if slider_row(
                    ui,
                    "Glow intensity",
                    &mut self.settings.typing_glow_intensity,
                    0.0..=1.0,
                    &gl_txt,
                ) {
                    *changed = true;
                }
            }
        });

        active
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
                            let auto_u = self.settings.auto_update;
                            let auto_i = self.settings.auto_install_updates;
                            self.settings = Settings::default();
                            self.settings.launch_at_login = launch;
                            self.settings.fast_startup = fast;
                            self.settings.admin_startup_priority = admin;
                            self.settings.auto_update = auto_u;
                            self.settings.auto_install_updates = auto_i;
                            self.confirm_reset = false;
                            self.applied_dwm_widget = false;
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
                    ui.label(RichText::new(APP_VERSION_LABEL).size(12.5).color(TEXT_MUTED));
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

fn color_swatches(ui: &mut egui::Ui, rgb: &mut [u8; 3]) -> bool {
    const SWATCHES: [[u8; 3]; 8] = [
        [10, 132, 255],  // Blue
        [94, 92, 230],   // Indigo
        [191, 90, 242],  // Purple
        [255, 55, 95],   // Pink
        [255, 159, 10],  // Amber
        [48, 209, 88],   // Green
        [100, 210, 255], // Cyan
        [238, 238, 240], // White
    ];
    let mut picked = false;
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = Vec2::new(7.0, 6.0);
        for sw in SWATCHES {
            let (rect, resp) = ui.allocate_exact_size(Vec2::splat(20.0), Sense::click());
            let selected = *rgb == sw;
            let col = Color32::from_rgb(sw[0], sw[1], sw[2]);
            let p = ui.painter();
            if selected {
                p.circle_stroke(rect.center(), 10.0, Stroke::new(1.8_f32, Color32::WHITE));
            } else if resp.hovered() {
                p.circle_stroke(
                    rect.center(),
                    10.0,
                    Stroke::new(1.2_f32, Color32::from_rgb(160, 160, 168)),
                );
            }
            p.circle_filled(rect.center(), 7.5, col);
            if resp.on_hover_cursor(CursorIcon::PointingHand).clicked() {
                *rgb = sw;
                picked = true;
            }
        }
    });
    picked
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
        let text_w = (ui.available_width() - 52.0).max(100.0);
        ui.vertical(|ui| {
            ui.set_max_width(text_w);
            ui.spacing_mut().item_spacing.y = 2.0;
            ui.add(egui::Label::new(RichText::new(label).size(13.5).color(TEXT_PRIMARY)).wrap());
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
    let min = *range.start();
    let max = *range.end();
    let span = (max - min).max(f32::EPSILON);
    let total_w = ui.available_width().max(160.0);
    let row_h = 26.0_f32;
    let readout_w = 58.0_f32;
    let gap = 10.0_f32;
    let compact = total_w < 300.0;
    let label_w = if compact {
        (total_w * 0.36_f32).clamp(80.0, 130.0)
    } else {
        (total_w * 0.38_f32).clamp(112.0, 175.0)
    };
    let slider_w = (total_w - label_w - readout_w - gap * 2.0).max(56.0);

    let (row_rect, _) = ui.allocate_exact_size(Vec2::new(total_w, row_h), Sense::hover());
    let label_rect = Rect::from_min_size(row_rect.min, Vec2::new(label_w, row_h));
    let track_rect = Rect::from_min_size(
        Pos2::new(label_rect.right() + gap, row_rect.top()),
        Vec2::new(slider_w, row_h),
    );
    let readout_rect = Rect::from_min_size(
        Pos2::new(track_rect.right() + gap, row_rect.top() + 2.0),
        Vec2::new(readout_w, row_h - 4.0),
    );

    let p = ui.painter();
    p.with_clip_rect(label_rect).text(
        Pos2::new(label_rect.left(), label_rect.center().y),
        Align2::LEFT_CENTER,
        label,
        FontId::proportional(13.5),
        TEXT_PRIMARY,
    );

    let mut changed = false;
    let id = ui.id().with(("slider_row", label));
    let resp = ui.interact(track_rect, id, Sense::click_and_drag());
    let thumb_r = 7.0_f32;
    let usable_l = track_rect.left() + thumb_r;
    let usable_r = track_rect.right() - thumb_r;
    let usable_w = (usable_r - usable_l).max(1.0);

    if resp.clicked() || resp.dragged() {
        if let Some(pos) = resp.interact_pointer_pos() {
            let t = ((pos.x - usable_l) / usable_w).clamp(0.0, 1.0);
            let new_val = min + t * span;
            if (new_val - *value).abs() > 1e-4 {
                *value = new_val;
                changed = true;
            }
        }
    }

    let t = ((*value - min) / span).clamp(0.0, 1.0);
    let cy = track_rect.center().y;
    let thumb_x = usable_l + t * usable_w;
    let bg_bar = Rect::from_min_max(
        Pos2::new(usable_l, cy - 2.2),
        Pos2::new(usable_r, cy + 2.2),
    );
    p.rect_filled(bg_bar, Rounding::same(2.2), Color32::from_rgb(64, 64, 70));

    let fill_bar = Rect::from_min_max(
        Pos2::new(usable_l, cy - 2.2),
        Pos2::new(thumb_x.max(usable_l), cy + 2.2),
    );
    p.rect_filled(fill_bar, Rounding::same(2.2), ACCENT_BLUE);

    let r = if resp.dragged() {
        thumb_r + 1.0
    } else if resp.hovered() {
        thumb_r + 0.5
    } else {
        thumb_r
    };
    p.circle_filled(Pos2::new(thumb_x, cy), r, Color32::WHITE);
    p.circle_stroke(
        Pos2::new(thumb_x, cy),
        r,
        Stroke::new(1.0_f32, Color32::from_rgba_unmultiplied(0, 0, 0, 60)),
    );

    p.rect(
        readout_rect,
        Rounding::same(5.0),
        INPUT_BG,
        Stroke::new(1.0_f32, INPUT_BORDER),
    );
    p.text(
        readout_rect.center(),
        Align2::CENTER_CENTER,
        readout,
        FontId::proportional(11.5),
        TEXT_PRIMARY,
    );

    if resp.hovered() || resp.dragged() {
        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
    }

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

fn sidebar_tab_item(
    ui: &mut egui::Ui,
    tab: SettingsTab,
    selected: bool,
    compact: bool,
) -> egui::Response {
    let w = if compact {
        38.0
    } else {
        ui.available_width()
    };
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(w, 34.0), Sense::click());
    let bg = if selected {
        ACCENT_BLUE
    } else if resp.hovered() {
        Color32::from_rgb(42, 42, 45)
    } else {
        Color32::TRANSPARENT
    };
    ui.painter().rect_filled(rect, Rounding::same(8.0), bg);

    let badge_center = if compact {
        rect.center()
    } else {
        Pos2::new(rect.left() + 18.0, rect.center().y)
    };
    let badge_rect = Rect::from_center_size(badge_center, Vec2::splat(20.0));
    let badge_col = if selected {
        Color32::from_rgba_unmultiplied(255, 255, 255, 58)
    } else {
        match tab {
            SettingsTab::General => Color32::from_rgb(122, 122, 128),
            SettingsTab::SearchEngine => ACCENT_BLUE,
            SettingsTab::Appearance => Color32::from_rgb(94, 92, 230),
            SettingsTab::Animations => Color32::from_rgb(255, 55, 95),
            SettingsTab::Position => Color32::from_rgb(255, 159, 10),
            SettingsTab::Advanced => Color32::from_rgb(142, 142, 147),
        }
    };
    ui.painter()
        .rect_filled(badge_rect, Rounding::same(5.5), badge_col);
    draw_tab_icon(ui.painter(), badge_rect.center(), tab, Color32::WHITE);

    if !compact {
        ui.painter().text(
            Pos2::new(rect.left() + 36.0, rect.center().y),
            Align2::LEFT_CENTER,
            tab.title(),
            FontId::proportional(13.0),
            if selected { Color32::WHITE } else { TEXT_PRIMARY },
        );
    }

    let resp = resp.on_hover_cursor(CursorIcon::PointingHand);
    if compact {
        resp.on_hover_text(tab.title())
    } else {
        resp
    }
}

fn sidebar_toggle_button(ui: &mut egui::Ui, expanded: bool) -> egui::Response {
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(28.0, 26.0), Sense::click());
    if resp.hovered() {
        ui.painter().rect_filled(
            rect,
            Rounding::same(6.0),
            Color32::from_rgba_unmultiplied(255, 255, 255, 18),
        );
    }
    let col = if expanded {
        TEXT_PRIMARY
    } else {
        TEXT_MUTED
    };
    let st = Stroke::new(1.3_f32, col);
    let box_r = Rect::from_center_size(rect.center(), Vec2::new(14.0, 11.0));
    ui.painter().rect_stroke(box_r, Rounding::same(2.2), st);
    let div_x = box_r.left() + 4.8;
    ui.painter().line_segment(
        [Pos2::new(div_x, box_r.top() + 0.5), Pos2::new(div_x, box_r.bottom() - 0.5)],
        st,
    );
    if expanded {
        ui.painter().rect_filled(
            Rect::from_min_max(
                Pos2::new(box_r.left() + 1.0, box_r.top() + 1.0),
                Pos2::new(div_x, box_r.bottom() - 1.0),
            ),
            Rounding::same(1.0),
            Color32::from_rgba_unmultiplied(col.r(), col.g(), col.b(), 110),
        );
    }
    resp.on_hover_cursor(CursorIcon::PointingHand)
        .on_hover_text(if expanded { "Collapse sidebar" } else { "Expand sidebar" })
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

fn draw_clear_icon(p: &egui::Painter, c: Pos2, color: Color32) {
    let st = Stroke::new(1.5_f32, color);
    p.line_segment([c + Vec2::new(-3.2, -3.2), c + Vec2::new(3.2, 3.2)], st);
    p.line_segment([c + Vec2::new(3.2, -3.2), c + Vec2::new(-3.2, 3.2)], st);
}

fn draw_lock_icon(p: &egui::Painter, c: Pos2, locked: bool, color: Color32) {
    let st = Stroke::new(1.3_f32, color);
    let body = Rect::from_center_size(c + Vec2::new(0.0, 2.0), Vec2::new(8.5, 6.2));
    p.rect_stroke(body, Rounding::same(1.5), st);
    let shackle_dx = if locked { 0.0 } else { 1.4 };
    p.line_segment(
        [Pos2::new(c.x - 2.6 + shackle_dx, c.y - 1.1), Pos2::new(c.x - 2.6 + shackle_dx, c.y - 3.6)],
        st,
    );
    p.line_segment(
        [Pos2::new(c.x - 2.6 + shackle_dx, c.y - 3.6), Pos2::new(c.x + 2.6 + shackle_dx, c.y - 3.6)],
        st,
    );
    p.line_segment(
        [Pos2::new(c.x + 2.6 + shackle_dx, c.y - 3.6), Pos2::new(c.x + 2.6 + shackle_dx, c.y - 1.1)],
        st,
    );
}

fn draw_gear_icon(p: &egui::Painter, c: Pos2, color: Color32) {
    let st = Stroke::new(1.25_f32, color);
    p.circle_stroke(c, 3.0, st);
    for i in 0..6 {
        let ang = (i as f32) * std::f32::consts::TAU / 6.0;
        let dir = Vec2::new(ang.cos(), ang.sin());
        p.line_segment([c + dir * 3.4, c + dir * 5.2], st);
    }
}

fn draw_quit_icon(p: &egui::Painter, c: Pos2, color: Color32) {
    let st = Stroke::new(1.35_f32, color);
    p.line_segment([Pos2::new(c.x, c.y - 5.2), Pos2::new(c.x, c.y - 0.8)], st);
    let mut pts = Vec::with_capacity(13);
    for i in 0..=12 {
        let ang = -0.35_f32 + (i as f32 / 12.0) * (std::f32::consts::TAU - 2.4_f32);
        let a = ang - std::f32::consts::FRAC_PI_2 + 1.55_f32;
        pts.push(c + Vec2::new(a.cos(), a.sin()) * 4.6);
    }
    p.add(egui::Shape::line(pts, st));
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
        SettingsTab::Animations => {
            let pts = vec![
                c + Vec2::new(0.0, -5.8),
                c + Vec2::new(1.6, -1.6),
                c + Vec2::new(5.8, 0.0),
                c + Vec2::new(1.6, 1.6),
                c + Vec2::new(0.0, 5.8),
                c + Vec2::new(-1.6, 1.6),
                c + Vec2::new(-5.8, 0.0),
                c + Vec2::new(-1.6, -1.6),
            ];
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