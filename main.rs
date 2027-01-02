#![windows_subsystem = "windows"]
#![allow(dead_code, clippy::too_many_arguments, clippy::upper_case_acronyms)]

use std::{
    ffi::c_void,
    fs,
    io::Write,
    mem::{size_of, zeroed},
    path::{Path, PathBuf},
    process::{Command, Stdio},
    ptr::{null, null_mut},
    sync::{
        atomic::{AtomicBool, Ordering},
        Arc, Mutex,
    },
    thread,
    time::{Duration, Instant},
};

#[cfg(windows)]
use std::os::windows::process::CommandExt;

const CREATE_NO_WINDOW: u32 = 0x0800_0000;

const APP_NAME: &str = "Searchify";
const APP_VERSION: &str = env!("CARGO_PKG_VERSION");
const APP_VERSION_LABEL: &str = concat!("v", env!("CARGO_PKG_VERSION"));
const DEFAULT_GITHUB_REPO: &str = "kercix1/searchify";
const WIDGET_CLASS: &str = "SearchifyWidgetClass";
const SETTINGS_CLASS: &str = "SearchifySettingsClass";
const MENU_CLASS: &str = "SearchifyMenuClass";
const BLUR_CLASS: &str = "SearchifyBlurClass";
const HOTKEY_CLASS: &str = "SearchifyHotkeyClass";
const SETTINGS_TITLE: &str = "Searchify Settings";
const STARTUP_TASK_NAME: &str = "Searchify";
const STARTUP_REG_VALUE: &str = "Searchify";
const OLD_STARTUP_NAME: &str = "DuckDuckGoWidget";

// Custom window messages
const WM_APP_TRAY: u32 = 0x8001;
const WM_APP_UPDATE: u32 = 0x8002;
const WM_APP_FOCUS_SEARCH: u32 = 0x8003;
const WM_APP_SEARCH_RESULTS: u32 = 0x8004;

// Hotkey ID
const HOTKEY_SUMMON_ID: i32 = 1;

// Timers
const TIMER_ANIM: usize = 1;
const TIMER_SLEEP: usize = 2;
const TIMER_SAVE_POS: usize = 3;
const TIMER_PREVIEW_ANIM: usize = 5;
const TIMER_SEARCH_DEBOUNCE: usize = 6;
const TIMER_CONFIG_WATCH: usize = 7;
const TIMER_UPDATE_OK: usize = 8;
const TIMER_CALC_COPIED: usize = 10;

// Dark settings palette (exact preserved theme)
const SIDEBAR_BG: u32 = rgb(25, 25, 25);
const CONTENT_BG: u32 = rgb(33, 33, 33);
const CARD_BG: u32 = rgb(40, 40, 40);
const CARD_BORDER: u32 = rgb(56, 56, 56);
const DIVIDER_COL: u32 = rgb(52, 52, 52);
const INPUT_BG: u32 = rgb(30, 30, 30);
const INPUT_BORDER: u32 = rgb(62, 62, 66);
const BTN_SEC_BG: u32 = rgb(56, 56, 60);
const BTN_SEC_HOVER: u32 = rgb(72, 72, 76);
const ACCENT_BLUE: u32 = rgb(10, 132, 255);
const ACCENT_BLUE_HOVER: u32 = rgb(32, 148, 255);
const TEXT_PRIMARY: u32 = rgb(238, 238, 240);
const TEXT_MUTED: u32 = rgb(148, 148, 154);
const TOGGLE_OFF: u32 = rgb(86, 86, 90);
const DANGER_RED: u32 = rgb(232, 64, 64);
const MENU_BG: u32 = rgb(30, 30, 32);

const fn rgb(r: u8, g: u8, b: u8) -> u32 {
    ((r as u32) << 16) | ((g as u32) << 8) | (b as u32)
}
const fn rr(c: u32) -> u8 {
    ((c >> 16) & 0xFF) as u8
}
const fn gg(c: u32) -> u8 {
    ((c >> 8) & 0xFF) as u8
}
const fn bb(c: u32) -> u8 {
    (c & 0xFF) as u8
}
const fn to_colorref(c: u32) -> u32 {
    (rr(c) as u32) | ((gg(c) as u32) << 8) | ((bb(c) as u32) << 16)
}
fn lerp_rgb(a: u32, b: u32, t: f32) -> u32 {
    let t = t.clamp(0.0, 1.0);
    let mix = |x: u8, y: u8| ((x as f32) + ((y as f32) - (x as f32)) * t).round() as u8;
    rgb(mix(rr(a), rr(b)), mix(gg(a), gg(b)), mix(bb(a), bb(b)))
}

// ---------- Minimal Zero-Crate Win32 FFI ----------

#[allow(non_camel_case_types)]
mod win32 {
    use std::ffi::c_void;

    pub type HWND = isize;
    pub type HINSTANCE = isize;
    pub type HDC = isize;
    pub type HBITMAP = isize;
    pub type HGDIOBJ = isize;
    pub type HFONT = isize;
    pub type HBRUSH = isize;
    pub type HICON = isize;
    pub type HCURSOR = isize;
    pub type HKEY = isize;
    pub type HANDLE = isize;
    pub type WPARAM = usize;
    pub type LPARAM = isize;
    pub type LRESULT = isize;
    pub type WNDPROC = Option<unsafe extern "system" fn(HWND, u32, WPARAM, LPARAM) -> LRESULT>;

    #[repr(C)]
    #[derive(Clone, Copy, Default)]
    pub struct POINT {
        pub x: i32,
        pub y: i32,
    }
    #[repr(C)]
    #[derive(Clone, Copy, Default)]
    pub struct SIZE {
        pub cx: i32,
        pub cy: i32,
    }
    #[repr(C)]
    #[derive(Clone, Copy, Default)]
    pub struct RECT {
        pub left: i32,
        pub top: i32,
        pub right: i32,
        pub bottom: i32,
    }
    #[repr(C)]
    pub struct MSG {
        pub hwnd: HWND,
        pub message: u32,
        pub wparam: WPARAM,
        pub lparam: LPARAM,
        pub time: u32,
        pub pt: POINT,
    }
    #[repr(C)]
    pub struct WNDCLASSEXW {
        pub cb_size: u32,
        pub style: u32,
        pub lpfn_wnd_proc: WNDPROC,
        pub cb_cls_extra: i32,
        pub cb_wnd_extra: i32,
        pub h_instance: HINSTANCE,
        pub h_icon: HICON,
        pub h_cursor: HCURSOR,
        pub hbr_background: HBRUSH,
        pub lpsz_menu_name: *const u16,
        pub lpsz_class_name: *const u16,
        pub h_icon_sm: HICON,
    }
    #[repr(C)]
    pub struct BITMAPINFOHEADER {
        pub bi_size: u32,
        pub bi_width: i32,
        pub bi_height: i32,
        pub bi_planes: u16,
        pub bi_bit_count: u16,
        pub bi_compression: u32,
        pub bi_size_image: u32,
        pub bi_xpels_per_meter: i32,
        pub bi_ypels_per_meter: i32,
        pub bi_clr_used: u32,
        pub bi_clr_important: u32,
    }
    #[repr(C)]
    pub struct BITMAPINFO {
        pub bmi_header: BITMAPINFOHEADER,
        pub bmi_colors: [u32; 1],
    }
    #[repr(C)]
    pub struct BLENDFUNCTION {
        pub blend_op: u8,
        pub blend_flags: u8,
        pub source_constant_alpha: u8,
        pub alpha_format: u8,
    }
    #[repr(C)]
    pub struct PAINTSTRUCT {
        pub hdc: HDC,
        pub f_erase: i32,
        pub rc_paint: RECT,
        pub f_restore: i32,
        pub f_inc_update: i32,
        pub rgb_reserved: [u8; 32],
    }
    #[repr(C)]
    pub struct ICONINFO {
        pub f_icon: i32,
        pub x_hotspot: u32,
        pub y_hotspot: u32,
        pub hbm_mask: HBITMAP,
        pub hbm_color: HBITMAP,
    }
    #[repr(C)]
    pub struct NOTIFYICONDATAW {
        pub cb_size: u32,
        pub hwnd: HWND,
        pub u_id: u32,
        pub u_flags: u32,
        pub u_callback_message: u32,
        pub h_icon: HICON,
        pub sz_tip: [u16; 128],
        pub dw_state: u32,
        pub dw_state_mask: u32,
        pub sz_info: [u16; 256],
        pub u_timeout_or_version: u32,
        pub sz_info_title: [u16; 64],
        pub dw_info_flags: u32,
        pub guid_item: [u8; 16],
        pub h_balloon_icon: HICON,
    }
    #[repr(C)]
    pub struct LOGFONTW {
        pub lf_height: i32,
        pub lf_width: i32,
        pub lf_escapement: i32,
        pub lf_orientation: i32,
        pub lf_weight: i32,
        pub lf_italic: u8,
        pub lf_underline: u8,
        pub lf_strike_out: u8,
        pub lf_char_set: u8,
        pub lf_out_precision: u8,
        pub lf_clip_precision: u8,
        pub lf_quality: u8,
        pub lf_pitch_and_family: u8,
        pub lf_face_name: [u16; 32],
    }
    #[repr(C)]
    pub struct TRACKMOUSEEVENT {
        pub cb_size: u32,
        pub dw_flags: u32,
        pub hwnd_track: HWND,
        pub dw_hover_time: u32,
    }
    #[repr(C)]
    pub struct MINMAXINFO {
        pub pt_reserved: POINT,
        pub pt_max_size: POINT,
        pub pt_max_position: POINT,
        pub pt_min_track_size: POINT,
        pub pt_max_track_size: POINT,
    }
    #[repr(C)]
    pub struct CHOOSECOLORW {
        pub l_struct_size: u32,
        pub hwnd_owner: HWND,
        pub h_instance: HWND,
        pub rgb_result: u32,
        pub lp_cust_colors: *mut u32,
        pub flags: u32,
        pub l_cust_data: isize,
        pub lpfn_hook: usize,
        pub lp_template_name: *const u16,
    }

    // Window styles & messages
    pub const WS_POPUP: u32 = 0x8000_0000;
    pub const WS_CHILD: u32 = 0x4000_0000;
    pub const WS_VISIBLE: u32 = 0x1000_0000;
    pub const WS_THICKFRAME: u32 = 0x0004_0000;
    pub const WS_SYSMENU: u32 = 0x0008_0000;
    pub const WS_MINIMIZEBOX: u32 = 0x0002_0000;
    pub const WS_MAXIMIZEBOX: u32 = 0x0001_0000;
    pub const WS_CLIPCHILDREN: u32 = 0x0200_0000;
    pub const WS_EX_LAYERED: u32 = 0x0008_0000;
    pub const WS_EX_TRANSPARENT: u32 = 0x0000_0020;
    pub const WS_EX_NOACTIVATE: u32 = 0x0800_0000;
    pub const WS_EX_TOPMOST: u32 = 0x0000_0008;
    pub const WS_EX_TOOLWINDOW: u32 = 0x0000_0080;
    pub const WS_EX_APPWINDOW: u32 = 0x0004_0000;
    pub const ES_AUTOHSCROLL: u32 = 0x0080;

    pub const CS_DBLCLKS: u32 = 0x0008;
    pub const GWLP_HWNDPARENT: i32 = -8;
    pub const GWL_STYLE: i32 = -16;
    pub const GWL_EXSTYLE: i32 = -20;

    pub const SW_HIDE: i32 = 0;
    pub const SW_SHOWNORMAL: i32 = 1;
    pub const SW_SHOWMINIMIZED: i32 = 2;
    pub const SW_MAXIMIZE: i32 = 3;
    pub const SW_SHOWNOACTIVATE: i32 = 4;
    pub const SW_SHOW: i32 = 5;
    pub const SW_MINIMIZE: i32 = 6;
    pub const SW_RESTORE: i32 = 9;

    pub const HWND_TOP: HWND = 0;
    pub const HWND_BOTTOM: HWND = 1;
    pub const HWND_TOPMOST: HWND = -1;
    pub const HWND_NOTOPMOST: HWND = -2;
    pub const HWND_MESSAGE: HWND = -3;
    pub const SWP_NOSIZE: u32 = 0x0001;
    pub const SWP_NOMOVE: u32 = 0x0002;
    pub const SWP_NOZORDER: u32 = 0x0004;
    pub const SWP_NOACTIVATE: u32 = 0x0010;
    pub const SWP_FRAMECHANGED: u32 = 0x0020;

    pub const WM_DESTROY: u32 = 0x0002;
    pub const WM_SIZE: u32 = 0x0005;
    pub const WM_ACTIVATE: u32 = 0x0006;
    pub const WM_SETFOCUS: u32 = 0x0007;
    pub const WM_KILLFOCUS: u32 = 0x0008;
    pub const WM_PAINT: u32 = 0x000F;
    pub const WM_CLOSE: u32 = 0x0010;
    pub const WM_QUIT: u32 = 0x0012;
    pub const WM_ERASEBKGND: u32 = 0x0014;
    pub const WM_SETCURSOR: u32 = 0x0020;
    pub const WM_GETMINMAXINFO: u32 = 0x0024;
    pub const WM_SETFONT: u32 = 0x0030;
    pub const WM_SETICON: u32 = 0x0080;
    pub const WM_NCCALCSIZE: u32 = 0x0083;
    pub const WM_NCHITTEST: u32 = 0x0084;
    pub const WM_NCPAINT: u32 = 0x0085;
    pub const WM_NCACTIVATE: u32 = 0x0086;
    pub const WM_ACTIVATEAPP: u32 = 0x001C;
    pub const WM_MOUSEACTIVATE: u32 = 0x0021;
    pub const MA_ACTIVATE: isize = 1;
    pub const MA_NOACTIVATE: isize = 3;
    pub const WM_KEYDOWN: u32 = 0x0100;
    pub const WM_KEYUP: u32 = 0x0101;
    pub const WM_CHAR: u32 = 0x0102;
    pub const WM_SYSKEYDOWN: u32 = 0x0104;
    pub const WM_SYSKEYUP: u32 = 0x0105;
    pub const WM_COMMAND: u32 = 0x0111;
    pub const WM_TIMER: u32 = 0x0113;
    pub const WM_CTLCOLOREDIT: u32 = 0x0133;
    pub const WM_MOUSEMOVE: u32 = 0x0200;
    pub const WM_LBUTTONDOWN: u32 = 0x0201;
    pub const WM_LBUTTONUP: u32 = 0x0202;
    pub const WM_LBUTTONDBLCLK: u32 = 0x0203;
    pub const WM_RBUTTONUP: u32 = 0x0205;
    pub const WM_MOUSEWHEEL: u32 = 0x020A;
    pub const WM_MOUSELEAVE: u32 = 0x02A3;
    pub const WM_DPICHANGED: u32 = 0x02E0;
    pub const WM_HOTKEY: u32 = 0x0312;
    pub const WM_DISPLAYCHANGE: u32 = 0x007E;
    pub const WM_GETTEXTLENGTH: u32 = 0x000E;
    pub const WM_GETTEXT: u32 = 0x000D;
    pub const WM_SETTEXT: u32 = 0x000C;

    pub const SPI_GETWORKAREA: u32 = 0x0030;
    pub const SPI_GETHIGHCONTRAST: u32 = 0x0042;
    pub const SPI_GETCLIENTAREAANIMATION: u32 = 0x1042;
    pub const HCF_HIGHCONTRASTON: u32 = 0x0000_0001;

    pub const MOD_ALT: u32 = 0x0001;
    pub const MOD_CONTROL: u32 = 0x0002;
    pub const MOD_SHIFT: u32 = 0x0004;
    pub const MOD_WIN: u32 = 0x0008;
    pub const MOD_NOREPEAT: u32 = 0x4000;

    pub const EVENT_SYSTEM_FOREGROUND: u32 = 0x0003;
    pub const WINEVENT_OUTOFCONTEXT: u32 = 0x0000;
    pub const WINEVENT_SKIPOWNPROCESS: u32 = 0x0002;
    pub const OBJID_WINDOW: i32 = 0;
    pub const CHILDID_SELF: i32 = 0;

    pub type WINEVENTPROC = Option<
        unsafe extern "system" fn(
            h_win_event_hook: isize,
            event: u32,
            hwnd: HWND,
            id_object: i32,
            id_child: i32,
            dw_event_thread: u32,
            dwms_event_time: u32,
        ),
    >;

    pub const EN_CHANGE: u32 = 0x0300;
    pub const EM_SETMARGINS: u32 = 0x00D3;
    pub const EM_SETCUEBANNER: u32 = 0x1501;

    pub const HTCLIENT: isize = 1;
    pub const HTLEFT: isize = 10;
    pub const HTRIGHT: isize = 11;
    pub const HTTOP: isize = 12;
    pub const HTTOPLEFT: isize = 13;
    pub const HTTOPRIGHT: isize = 14;
    pub const HTBOTTOM: isize = 15;
    pub const HTBOTTOMLEFT: isize = 16;
    pub const HTBOTTOMRIGHT: isize = 17;

    pub const VK_BACK: usize = 0x08;
    pub const VK_TAB: usize = 0x09;
    pub const VK_RETURN: usize = 0x0D;
    pub const VK_SHIFT: i32 = 0x10;
    pub const VK_CONTROL: i32 = 0x11;
    pub const VK_MENU: i32 = 0x12;
    pub const VK_CAPITAL: u32 = 0x14;
    pub const VK_ESCAPE: usize = 0x1B;
    pub const VK_SPACE: u32 = 0x20;
    pub const VK_END: usize = 0x23;
    pub const VK_HOME: usize = 0x24;
    pub const VK_LEFT: usize = 0x25;
    pub const VK_UP: usize = 0x26;
    pub const VK_RIGHT: usize = 0x27;
    pub const VK_DOWN: usize = 0x28;
    pub const VK_DELETE: usize = 0x2E;
    pub const VK_LWIN: i32 = 0x5B;
    pub const VK_RWIN: i32 = 0x5C;
    pub const VK_OEM_3: u32 = 0xC0;

    pub const IDC_ARROW: usize = 32512;
    pub const IDC_IBEAM: usize = 32513;
    pub const IDC_HAND: usize = 32649;

    pub const SM_CXSCREEN: i32 = 0;
    pub const SM_CYSCREEN: i32 = 1;
    pub const SM_CXFRAME: i32 = 32;
    pub const SM_CYFRAME: i32 = 33;
    pub const SM_XVIRTUALSCREEN: i32 = 76;
    pub const SM_YVIRTUALSCREEN: i32 = 77;
    pub const SM_CXVIRTUALSCREEN: i32 = 78;
    pub const SM_CYVIRTUALSCREEN: i32 = 79;
    pub const SM_CXPADDEDBORDER: i32 = 92;

    pub const BI_RGB: u32 = 0;
    pub const DIB_RGB_COLORS: u32 = 0;
    pub const AC_SRC_OVER: u8 = 0;
    pub const AC_SRC_ALPHA: u8 = 1;
    pub const ULW_ALPHA: u32 = 2;
    pub const SRCCOPY: u32 = 0x00CC_0020;
    pub const TRANSPARENT: i32 = 1;
    pub const OPAQUE: i32 = 2;
    pub const ANTIALIASED_QUALITY: u8 = 4;
    pub const CLEARTYPE_QUALITY: u8 = 5;
    pub const FW_NORMAL: i32 = 400;
    pub const FW_SEMIBOLD: i32 = 600;
    pub const DT_LEFT: u32 = 0x0000;
    pub const DT_CENTER: u32 = 0x0001;
    pub const DT_VCENTER: u32 = 0x0004;
    pub const DT_SINGLELINE: u32 = 0x0020;
    pub const DT_NOPREFIX: u32 = 0x0800;
    pub const DT_CALCRECT: u32 = 0x0400;
    pub const DT_WORDBREAK: u32 = 0x0010;
    pub const DT_END_ELLIPSIS: u32 = 0x8000;

    pub const NIF_MESSAGE: u32 = 0x01;
    pub const NIF_ICON: u32 = 0x02;
    pub const NIF_TIP: u32 = 0x04;
    pub const NIF_INFO: u32 = 0x10;
    pub const NIIF_INFO: u32 = 0x01;
    pub const NIIF_WARNING: u32 = 0x02;
    pub const NIM_ADD: u32 = 0x00;
    pub const NIM_MODIFY: u32 = 0x01;
    pub const NIM_DELETE: u32 = 0x02;

    pub const TME_LEAVE: u32 = 0x0002;
    pub const ICON_SMALL: usize = 0;
    pub const ICON_BIG: usize = 1;

    pub const CF_UNICODETEXT: u32 = 13;
    pub const GMEM_MOVEABLE: u32 = 0x0002;
    pub const CC_RGBINIT: u32 = 0x0001;
    pub const CC_FULLOPEN: u32 = 0x0002;

    pub const DWMWA_TRANSITIONS_FORCEDISABLED: u32 = 3;
    pub const DWMWA_EXTENDED_FRAME_BOUNDS: u32 = 9;
    pub const DWMWA_EXCLUDED_FROM_PEEK: u32 = 12;
    pub const DWMWA_USE_IMMERSIVE_DARK_MODE: u32 = 20;
    pub const DWMWA_WINDOW_CORNER_PREFERENCE: u32 = 33;
    pub const DWMWA_BORDER_COLOR: u32 = 34;
    pub const DWMWCP_DONOTROUND: u32 = 1;
    pub const DWMWCP_ROUND: u32 = 2;

    pub const ABOVE_NORMAL_PRIORITY_CLASS: u32 = 0x0000_8000;
    pub const NORMAL_PRIORITY_CLASS: u32 = 0x0000_0020;

    pub const HKEY_CURRENT_USER: HKEY = 0x8000_0001u32 as i32 as isize;
    pub const HKEY_LOCAL_MACHINE: HKEY = 0x8000_0002u32 as i32 as isize;
    pub const KEY_SET_VALUE: u32 = 0x0002;
    pub const KEY_QUERY_VALUE: u32 = 0x0001;
    pub const KEY_READ: u32 = 0x0002_0019;
    pub const KEY_WOW64_64KEY: u32 = 0x0100;
    pub const REG_SZ: u32 = 1;
    pub const REG_DWORD: u32 = 4;
    pub const REG_OPTION_NON_VOLATILE: u32 = 0;

    #[repr(C)]
    pub struct HIGHCONTRASTW {
        pub cb_size: u32,
        pub dw_flags: u32,
        pub lpsz_default_scheme: *mut u16,
    }

    #[link(name = "user32")]
    extern "system" {
        pub fn RegisterClassExW(lpwcx: *const WNDCLASSEXW) -> u16;
        pub fn CreateWindowExW(
            dwexstyle: u32,
            lpclassname: *const u16,
            lpwindowname: *const u16,
            dwstyle: u32,
            x: i32,
            y: i32,
            nwidth: i32,
            nheight: i32,
            hwndparent: HWND,
            hmenu: isize,
            hinstance: HINSTANCE,
            lpparam: *mut c_void,
        ) -> HWND;
        pub fn DestroyWindow(hwnd: HWND) -> i32;
        pub fn DefWindowProcW(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT;
        pub fn GetMessageW(lpmsg: *mut MSG, hwnd: HWND, min: u32, max: u32) -> i32;
        pub fn PeekMessageW(lpmsg: *mut MSG, hwnd: HWND, min: u32, max: u32, wremovemsg: u32) -> i32;
        pub fn MsgWaitForMultipleObjects(
            ncount: u32,
            phandles: *const HANDLE,
            fwaitall: i32,
            dwmilliseconds: u32,
            dwwakemask: u32,
        ) -> u32;
        pub fn TranslateMessage(lpmsg: *const MSG) -> i32;
        pub fn DispatchMessageW(lpmsg: *const MSG) -> LRESULT;
        pub fn MessageBoxW(hwnd: HWND, lptext: *const u16, lpcaption: *const u16, utype: u32) -> i32;
        pub fn PostQuitMessage(nexitcode: i32);
        pub fn PostMessageW(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> i32;
        pub fn SendMessageW(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT;
        pub fn ShowWindow(hwnd: HWND, ncmdshow: i32) -> i32;
        pub fn SetWindowPos(
            hwnd: HWND,
            hwndinsertafter: HWND,
            x: i32,
            y: i32,
            cx: i32,
            cy: i32,
            uflags: u32,
        ) -> i32;
        pub fn GetWindowRect(hwnd: HWND, lprect: *mut RECT) -> i32;
        pub fn GetClientRect(hwnd: HWND, lprect: *mut RECT) -> i32;
        pub fn UpdateLayeredWindow(
            hwnd: HWND,
            hdcdst: HDC,
            pptdst: *const POINT,
            psize: *const SIZE,
            hdcsrc: HDC,
            pptsrc: *const POINT,
            crkey: u32,
            pblend: *const BLENDFUNCTION,
            dwflags: u32,
        ) -> i32;
        pub fn BeginPaint(hwnd: HWND, lppaint: *mut PAINTSTRUCT) -> HDC;
        pub fn EndPaint(hwnd: HWND, lppaint: *const PAINTSTRUCT) -> i32;
        pub fn InvalidateRect(hwnd: HWND, lprect: *const RECT, berase: i32) -> i32;
        pub fn GetDC(hwnd: HWND) -> HDC;
        pub fn ReleaseDC(hwnd: HWND, hdc: HDC) -> i32;
        pub fn SetTimer(hwnd: HWND, nid: usize, uelapse: u32, lptimerfunc: usize) -> usize;
        pub fn KillTimer(hwnd: HWND, nid: usize) -> i32;
        pub fn SetCapture(hwnd: HWND) -> HWND;
        pub fn ReleaseCapture() -> i32;
        pub fn SetForegroundWindow(hwnd: HWND) -> i32;
        pub fn SetFocus(hwnd: HWND) -> HWND;
        pub fn IsIconic(hwnd: HWND) -> i32;
        pub fn IsZoomed(hwnd: HWND) -> i32;
        pub fn GetCursorPos(lppoint: *mut POINT) -> i32;
        pub fn ScreenToClient(hwnd: HWND, lppoint: *mut POINT) -> i32;
        pub fn SystemParametersInfoW(ui_action: u32, ui_param: u32, pv_param: *mut c_void, f_win_ini: u32) -> i32;
        pub fn RegisterHotKey(hwnd: HWND, id: i32, fsmodifiers: u32, vk: u32) -> i32;
        pub fn UnregisterHotKey(hwnd: HWND, id: i32) -> i32;
        pub fn SetWinEventHook(
            event_min: u32,
            event_max: u32,
            hmod_win_event_proc: HINSTANCE,
            pfn_win_event_proc: WINEVENTPROC,
            id_process: u32,
            id_thread: u32,
            dw_flags: u32,
        ) -> isize;
        pub fn UnhookWinEvent(h_win_event_hook: isize) -> i32;
        pub fn AttachThreadInput(id_attach: u32, id_attach_to: u32, f_attach: i32) -> i32;
        pub fn GetSystemMetrics(nindex: i32) -> i32;
        pub fn LoadCursorW(hinstance: HINSTANCE, lpcursorname: *const u16) -> HCURSOR;
        pub fn SetCursor(hcursor: HCURSOR) -> HCURSOR;
        pub fn CreateIconIndirect(piconinfo: *const ICONINFO) -> HICON;
        pub fn DestroyIcon(hicon: HICON) -> i32;
        pub fn TrackMouseEvent(lpeventtrack: *mut TRACKMOUSEEVENT) -> i32;
        pub fn GetKeyState(nvirtkey: i32) -> i16;
        pub fn EnumWindows(lpenumfunc: extern "system" fn(HWND, LPARAM) -> i32, lparam: LPARAM) -> i32;
        pub fn FindWindowW(lpclassname: *const u16, lpwindowname: *const u16) -> HWND;
        pub fn FindWindowExW(
            parent: HWND,
            childafter: HWND,
            lpszclass: *const u16,
            lpszwindow: *const u16,
        ) -> HWND;
        pub fn DrawTextW(
            hdc: HDC,
            lpchtext: *const u16,
            cchtext: i32,
            lprc: *mut RECT,
            format: u32,
        ) -> i32;
        pub fn OpenClipboard(hwnd: HWND) -> i32;
        pub fn CloseClipboard() -> i32;
        pub fn EmptyClipboard() -> i32;
        pub fn GetClipboardData(uformat: u32) -> HANDLE;
        pub fn SetClipboardData(uformat: u32, hmem: HANDLE) -> HANDLE;
        pub fn SetProcessDPIAware() -> i32;
        pub fn GetDpiForWindow(hwnd: HWND) -> u32;
        pub fn SetWindowTextW(hwnd: HWND, lpstring: *const u16) -> i32;
        pub fn GetWindowTextW(hwnd: HWND, lpstring: *mut u16, nmaxcount: i32) -> i32;
        pub fn GetWindowTextLengthW(hwnd: HWND) -> i32;
        pub fn MoveWindow(hwnd: HWND, x: i32, y: i32, w: i32, h: i32, repaint: i32) -> i32;
        #[cfg(target_pointer_width = "64")]
        pub fn SetWindowLongPtrW(hwnd: HWND, nindex: i32, dwnewlong: isize) -> isize;
        #[cfg(target_pointer_width = "64")]
        pub fn GetWindowLongPtrW(hwnd: HWND, nindex: i32) -> isize;
        #[cfg(target_pointer_width = "32")]
        pub fn SetWindowLongW(hwnd: HWND, nindex: i32, dwnewlong: i32) -> i32;
        #[cfg(target_pointer_width = "32")]
        pub fn GetWindowLongW(hwnd: HWND, nindex: i32) -> i32;
    }

    #[link(name = "gdi32")]
    extern "system" {
        pub fn CreateCompatibleDC(hdc: HDC) -> HDC;
        pub fn DeleteDC(hdc: HDC) -> i32;
        pub fn CreateDIBSection(
            hdc: HDC,
            pbmi: *const BITMAPINFO,
            usage: u32,
            ppvbits: *mut *mut c_void,
            hsection: HANDLE,
            offset: u32,
        ) -> HBITMAP;
        pub fn CreateBitmap(nwidth: i32, nheight: i32, nplanes: u32, nbitcount: u32, lpbits: *const c_void) -> HBITMAP;
        pub fn SelectObject(hdc: HDC, h: HGDIOBJ) -> HGDIOBJ;
        pub fn DeleteObject(ho: HGDIOBJ) -> i32;
        pub fn BitBlt(
            hdc: HDC,
            x: i32,
            y: i32,
            cx: i32,
            cy: i32,
            hdcsrc: HDC,
            x1: i32,
            y1: i32,
            rop: u32,
        ) -> i32;
        pub fn CreateFontIndirectW(lplf: *const LOGFONTW) -> HFONT;
        pub fn CreateSolidBrush(color: u32) -> HBRUSH;
        pub fn SetTextColor(hdc: HDC, color: u32) -> u32;
        pub fn SetBkColor(hdc: HDC, color: u32) -> u32;
        pub fn SetBkMode(hdc: HDC, mode: i32) -> i32;
        pub fn CreateRoundRectRgn(x1: i32, y1: i32, x2: i32, y2: i32, w: i32, h: i32) -> HANDLE;
        pub fn CombineRgn(hrgn_dst: HANDLE, hrgn_src1: HANDLE, hrgn_src2: HANDLE, i_mode: i32) -> i32;
    }

    pub const RGN_OR: i32 = 2;

    #[link(name = "kernel32")]
    extern "system" {
        pub fn GetModuleHandleW(lpmodulename: *const u16) -> HINSTANCE;
        pub fn LoadLibraryA(lplibfilename: *const u8) -> isize;
        pub fn GetProcAddress(hmodule: isize, lpprocname: *const u8) -> usize;
        pub fn GetCurrentProcess() -> HANDLE;
        pub fn GetCurrentThreadId() -> u32;
        pub fn SetPriorityClass(hprocess: HANDLE, dwpriorityclass: u32) -> i32;
        pub fn SetProcessWorkingSetSize(hprocess: HANDLE, dwmin: usize, dwmax: usize) -> i32;
        pub fn GlobalAlloc(uflags: u32, dwbytes: usize) -> HANDLE;
        pub fn GlobalLock(hmem: HANDLE) -> *mut c_void;
        pub fn GlobalUnlock(hmem: HANDLE) -> i32;
        pub fn GlobalFree(hmem: HANDLE) -> HANDLE;
        pub fn GetLastError() -> u32;
        pub fn GetModuleFileNameW(hmodule: HINSTANCE, lpfilename: *mut u16, nsize: u32) -> u32;
        pub fn GetCurrentProcessId() -> u32;
        pub fn CloseHandle(hobject: HANDLE) -> i32;
        pub fn CreateMutexW(
            lpmutexattributes: *const c_void,
            binitialowner: i32,
            lpname: *const u16,
        ) -> HANDLE;
        pub fn OpenMutexW(dwdesiredaccess: u32, binherithandle: i32, lpname: *const u16) -> HANDLE;
        pub fn ReleaseMutex(hmutex: HANDLE) -> i32;
        pub fn CreateEventW(
            lpeventattributes: *const c_void,
            bmanualreset: i32,
            binitialstate: i32,
            lpname: *const u16,
        ) -> HANDLE;
        pub fn OpenEventW(dwdesiredaccess: u32, binherithandle: i32, lpname: *const u16) -> HANDLE;
        pub fn SetEvent(hevent: HANDLE) -> i32;
        pub fn WaitForSingleObject(hhandle: HANDLE, dwmilliseconds: u32) -> u32;
        pub fn OpenProcess(dwdesiredaccess: u32, binherithandle: i32, dwprocessid: u32) -> HANDLE;
        pub fn TerminateProcess(hprocess: HANDLE, uexitcode: u32) -> i32;
        pub fn QueryFullProcessImageNameW(
            hprocess: HANDLE,
            dwflags: u32,
            lpexename: *mut u16,
            lpdwsize: *mut u32,
        ) -> i32;
        pub fn CreateToolhelp32Snapshot(dwflags: u32, th32processid: u32) -> HANDLE;
        pub fn Process32FirstW(hsnapshot: HANDLE, lppe: *mut PROCESSENTRY32W) -> i32;
        pub fn Process32NextW(hsnapshot: HANDLE, lppe: *mut PROCESSENTRY32W) -> i32;
    }

    #[repr(C)]
    pub struct PROCESSENTRY32W {
        pub dw_size: u32,
        pub cnt_usage: u32,
        pub th32_process_id: u32,
        pub th32_default_heap_id: usize,
        pub th32_module_id: u32,
        pub cnt_threads: u32,
        pub th32_parent_process_id: u32,
        pub pc_pri_class_base: i32,
        pub dw_flags: u32,
        pub sz_exe_file: [u16; 260],
    }

    pub const PM_REMOVE: u32 = 0x0001;
    pub const QS_ALLINPUT: u32 = 0x04FF;
    pub const WAIT_OBJECT_0: u32 = 0x0000_0000;
    pub const WAIT_ABANDONED: u32 = 0x0000_0080;
    pub const WAIT_TIMEOUT: u32 = 0x0000_0102;
    pub const WAIT_FAILED: u32 = 0xFFFF_FFFF;
    pub const INFINITE: u32 = 0xFFFF_FFFF;
    pub const ERROR_ALREADY_EXISTS: u32 = 183;
    pub const SYNCHRONIZE: u32 = 0x0010_0000;
    pub const EVENT_MODIFY_STATE: u32 = 0x0002;
    pub const PROCESS_TERMINATE: u32 = 0x0001;
    pub const PROCESS_QUERY_LIMITED_INFORMATION: u32 = 0x1000;
    pub const TH32CS_SNAPPROCESS: u32 = 0x0000_0002;
    pub const INVALID_HANDLE_VALUE: HANDLE = -1;
    pub const MB_OK: u32 = 0x0000_0000;
    pub const MB_YESNO: u32 = 0x0000_0004;
    pub const MB_ICONERROR: u32 = 0x0000_0010;
    pub const MB_ICONQUESTION: u32 = 0x0000_0020;
    pub const MB_ICONWARNING: u32 = 0x0000_0030;
    pub const MB_ICONINFORMATION: u32 = 0x0000_0040;
    pub const MB_DEFBUTTON2: u32 = 0x0000_0100;
    pub const IDYES: i32 = 6;

    #[link(name = "shell32")]
    extern "system" {
        pub fn Shell_NotifyIconW(dwmessage: u32, lpdata: *const NOTIFYICONDATAW) -> i32;
        pub fn ShellExecuteW(
            hwnd: HWND,
            lpoperation: *const u16,
            lpfile: *const u16,
            lpparameters: *const u16,
            lpdirectory: *const u16,
            nshowcmd: i32,
        ) -> isize;
    }

    #[link(name = "advapi32")]
    extern "system" {
        pub fn RegCreateKeyExW(
            hkey: HKEY,
            lpsubkey: *const u16,
            reserved: u32,
            lpclass: *const u16,
            dwoptions: u32,
            samdesired: u32,
            lpsecurityattributes: *const c_void,
            phkresult: *mut HKEY,
            lpdwdisposition: *mut u32,
        ) -> i32;
        pub fn RegOpenKeyExW(
            hkey: HKEY,
            lpsubkey: *const u16,
            uloptions: u32,
            samdesired: u32,
            phkresult: *mut HKEY,
        ) -> i32;
        pub fn RegSetValueExW(
            hkey: HKEY,
            lpvaluename: *const u16,
            reserved: u32,
            dwtype: u32,
            lpdata: *const u8,
            cbdata: u32,
        ) -> i32;
        pub fn RegQueryValueExW(
            hkey: HKEY,
            lpvaluename: *const u16,
            lpreserved: *mut u32,
            lptype: *mut u32,
            lpdata: *mut u8,
            lpcbdata: *mut u32,
        ) -> i32;
        pub fn RegDeleteValueW(hkey: HKEY, lpvaluename: *const u16) -> i32;
        pub fn RegDeleteKeyW(hkey: HKEY, lpsubkey: *const u16) -> i32;
        pub fn RegDeleteTreeW(hkey: HKEY, lpsubkey: *const u16) -> i32;
        pub fn RegCloseKey(hkey: HKEY) -> i32;
    }

    #[repr(C)]
    pub struct MARGINS {
        pub cx_left_width: i32,
        pub cx_right_width: i32,
        pub cy_top_height: i32,
        pub cy_bottom_height: i32,
    }
    #[repr(C)]
    pub struct NCCALCSIZE_PARAMS {
        pub rgrc: [RECT; 3],
        pub lppos: *mut c_void,
    }

    #[link(name = "dwmapi")]
    extern "system" {
        pub fn DwmSetWindowAttribute(
            hwnd: HWND,
            dwattribute: u32,
            pvattribute: *const c_void,
            cbattribute: u32,
        ) -> i32;
        pub fn DwmGetWindowAttribute(
            hwnd: HWND,
            dwattribute: u32,
            pvattribute: *mut c_void,
            cbattribute: u32,
        ) -> i32;
        pub fn DwmExtendFrameIntoClientArea(hwnd: HWND, p_mar_inset: *const MARGINS) -> i32;
    }

    #[cfg(target_pointer_width = "64")]
    pub unsafe fn set_window_long_ptr(hwnd: HWND, index: i32, value: isize) -> isize {
        SetWindowLongPtrW(hwnd, index, value)
    }
    #[cfg(target_pointer_width = "32")]
    pub unsafe fn set_window_long_ptr(hwnd: HWND, index: i32, value: isize) -> isize {
        SetWindowLongW(hwnd, index, value as i32) as isize
    }
    #[cfg(target_pointer_width = "64")]
    pub unsafe fn get_window_long_ptr(hwnd: HWND, index: i32) -> isize {
        GetWindowLongPtrW(hwnd, index)
    }
    #[cfg(target_pointer_width = "32")]
    pub unsafe fn get_window_long_ptr(hwnd: HWND, index: i32) -> isize {
        GetWindowLongW(hwnd, index) as isize
    }
}

use win32::*;

fn to_wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

fn enable_dpi_awareness() {
    unsafe {
        let user32 = LoadLibraryA(b"user32.dll\0".as_ptr());
        if user32 != 0 {
            let fptr = GetProcAddress(user32, b"SetProcessDpiAwarenessContext\0".as_ptr());
            if fptr != 0 {
                let f: extern "system" fn(isize) -> i32 = std::mem::transmute(fptr);
                if f(-4) != 0 {
                    // DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2
                    return;
                }
            }
        }
        SetProcessDPIAware();
    }
}

fn enable_dark_mode_menus() {
    unsafe {
        let hmod = LoadLibraryA(b"uxtheme.dll\0".as_ptr());
        if hmod == 0 {
            return;
        }
        let set_mode = GetProcAddress(hmod, 135usize as *const u8);
        if set_mode != 0 {
            let f: extern "system" fn(i32) -> i32 = std::mem::transmute(set_mode);
            f(2);
        }
        let flush = GetProcAddress(hmod, 136usize as *const u8);
        if flush != 0 {
            let f: extern "system" fn() = std::mem::transmute(flush);
            f();
        }
    }
}

fn dpi_scale(hwnd: HWND) -> f32 {
    unsafe {
        let dpi = if hwnd != 0 { GetDpiForWindow(hwnd) } else { 96 };
        if dpi == 0 {
            1.0
        } else {
            (dpi as f32 / 96.0).max(1.0)
        }
    }
}

fn trim_ram() {
    unsafe {
        let proc = GetCurrentProcess();
        let _ = SetProcessWorkingSetSize(proc, usize::MAX, usize::MAX);
    }
}

fn apply_priority(high: bool) {
    unsafe {
        let cls = if high {
            ABOVE_NORMAL_PRIORITY_CLASS
        } else {
            NORMAL_PRIORITY_CLASS
        };
        let _ = SetPriorityClass(GetCurrentProcess(), cls);
    }
}

fn open_url(url: &str) {
    let w = to_wide(url);
    let op = to_wide("open");
    unsafe {
        let _ = ShellExecuteW(0, op.as_ptr(), w.as_ptr(), null(), null(), SW_SHOWNORMAL);
    }
}

fn url_encode(input: &str) -> String {
    let mut out = String::with_capacity(input.len() + 8);
    for b in input.bytes() {
        if b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.' | b'~') {
            out.push(b as char);
        } else if b == b' ' {
            out.push('+');
        } else {
            const HEX: &[u8] = b"0123456789ABCDEF";
            out.push('%');
            out.push(HEX[(b >> 4) as usize] as char);
            out.push(HEX[(b & 0x0F) as usize] as char);
        }
    }
    out
}

fn looks_like_url(s: &str) -> bool {
    if s.contains(' ') {
        return false;
    }
    if s.starts_with("http://") || s.starts_with("https://") {
        return true;
    }
    let host = s.split('/').next().unwrap_or(s);
    if let Some((_, tld)) = host.rsplit_once('.') {
        return tld.len() >= 2 && tld.len() <= 10 && tld.chars().all(|c| c.is_ascii_alphabetic());
    }
    false
}

fn clipboard_get(hwnd: HWND) -> Option<String> {
    unsafe {
        if OpenClipboard(hwnd) == 0 {
            return None;
        }
        let h = GetClipboardData(CF_UNICODETEXT);
        let mut res = None;
        if h != 0 {
            let ptr = GlobalLock(h) as *const u16;
            if !ptr.is_null() {
                let mut len = 0usize;
                while *ptr.add(len) != 0 && len < 2048 {
                    len += 1;
                }
                let slice = std::slice::from_raw_parts(ptr, len);
                let s = String::from_utf16_lossy(slice)
                    .replace(['\r', '\n'], " ");
                res = Some(s);
                GlobalUnlock(h);
            }
        }
        CloseClipboard();
        res
    }
}

fn clipboard_set(hwnd: HWND, text: &str) {
    let w = to_wide(text);
    unsafe {
        if OpenClipboard(hwnd) == 0 {
            return;
        }
        EmptyClipboard();
        let bytes = w.len() * 2;
        let hmem = GlobalAlloc(GMEM_MOVEABLE, bytes);
        if hmem != 0 {
            let dst = GlobalLock(hmem) as *mut u16;
            if !dst.is_null() {
                std::ptr::copy_nonoverlapping(w.as_ptr(), dst, w.len());
                GlobalUnlock(hmem);
                let _ = SetClipboardData(CF_UNICODETEXT, hmem);
            } else {
                GlobalFree(hmem);
            }
        }
        CloseClipboard();
    }
}

fn choose_color_dialog(owner: HWND, current: u32) -> Option<u32> {
    static mut CUSTOM: [u32; 16] = [0; 16];
    unsafe {
        let hmod = LoadLibraryA(b"comdlg32.dll\0".as_ptr());
        if hmod == 0 {
            return None;
        }
        let fptr = GetProcAddress(hmod, b"ChooseColorW\0".as_ptr());
        if fptr == 0 {
            return None;
        }
        let f: extern "system" fn(*mut CHOOSECOLORW) -> i32 = std::mem::transmute(fptr);
        let mut cc: CHOOSECOLORW = zeroed();
        cc.l_struct_size = size_of::<CHOOSECOLORW>() as u32;
        cc.hwnd_owner = owner;
        cc.rgb_result = to_colorref(current);
        cc.lp_cust_colors = CUSTOM.as_mut_ptr();
        cc.flags = CC_RGBINIT | CC_FULLOPEN;
        if f(&mut cc) != 0 {
            let cr = cc.rgb_result;
            Some(rgb((cr & 0xFF) as u8, ((cr >> 8) & 0xFF) as u8, ((cr >> 16) & 0xFF) as u8))
        } else {
            None
        }
    }
}

#[repr(C)]
struct OPENFILENAMEW {
    l_struct_size: u32,
    hwnd_owner: HWND,
    h_instance: HINSTANCE,
    lpstr_filter: *const u16,
    lpstr_custom_filter: *mut u16,
    n_max_custom_filter: u32,
    n_filter_index: u32,
    lpstr_file: *mut u16,
    n_max_file: u32,
    lpstr_file_title: *mut u16,
    n_max_file_title: u32,
    lpstr_initial_dir: *const u16,
    lpstr_title: *const u16,
    flags: u32,
    n_file_offset: u16,
    n_file_extension: u16,
    lpstr_def_ext: *const u16,
    l_cust_data: isize,
    lpfn_hook: usize,
    lp_template_name: *const u16,
    pv_reserved: *mut std::ffi::c_void,
    dw_reserved: u32,
    flags_ex: u32,
}

const OFN_OVERWRITEPROMPT: u32 = 0x0000_0002;
const OFN_HIDEREADONLY: u32 = 0x0000_0004;
const OFN_NOCHANGEDIR: u32 = 0x0000_0008;
const OFN_PATHMUSTEXIST: u32 = 0x0000_0800;
const OFN_FILEMUSTEXIST: u32 = 0x0000_1000;
const OFN_EXPLORER: u32 = 0x0008_0000;

fn pick_backup_file_dialog(owner: HWND, save: bool) -> Option<PathBuf> {
    unsafe {
        let hmod = LoadLibraryA(b"comdlg32.dll\0".as_ptr());
        if hmod == 0 {
            return None;
        }
        let proc_name = if save {
            b"GetSaveFileNameW\0".as_ptr()
        } else {
            b"GetOpenFileNameW\0".as_ptr()
        };
        let fptr = GetProcAddress(hmod, proc_name);
        if fptr == 0 {
            return None;
        }
        let f: extern "system" fn(*mut OPENFILENAMEW) -> i32 = std::mem::transmute(fptr);

        let mut file_buf = vec![0u16; 1024];
        if save {
            let def_name = "searchify-backup.cfg";
            for (i, u) in def_name.encode_utf16().enumerate() {
                if i + 1 < file_buf.len() {
                    file_buf[i] = u;
                }
            }
        }
        let filter: Vec<u16> = "Searchify Backup (*.cfg)\0*.cfg\0All Files (*.*)\0*.*\0\0"
            .encode_utf16()
            .collect();
        let title = to_wide(if save { "Save Searchify Backup" } else { "Restore Searchify Backup" });
        let def_ext = to_wide("cfg");

        let mut ofn: OPENFILENAMEW = zeroed();
        ofn.l_struct_size = size_of::<OPENFILENAMEW>() as u32;
        ofn.hwnd_owner = owner;
        ofn.lpstr_filter = filter.as_ptr();
        ofn.n_filter_index = 1;
        ofn.lpstr_file = file_buf.as_mut_ptr();
        ofn.n_max_file = file_buf.len() as u32;
        ofn.lpstr_title = title.as_ptr();
        ofn.lpstr_def_ext = def_ext.as_ptr();
        ofn.flags = OFN_EXPLORER | OFN_NOCHANGEDIR | OFN_PATHMUSTEXIST | if save {
            OFN_OVERWRITEPROMPT
        } else {
            OFN_FILEMUSTEXIST | OFN_HIDEREADONLY
        };

        if f(&mut ofn) != 0 {
            let end = file_buf.iter().position(|&c| c == 0).unwrap_or(file_buf.len());
            let s = String::from_utf16_lossy(&file_buf[..end]);
            if s.trim().is_empty() {
                None
            } else {
                Some(PathBuf::from(s))
            }
        } else {
            None
        }
    }
}

fn pick_backup_save_path(owner: HWND) -> Option<PathBuf> {
    pick_backup_file_dialog(owner, true)
}

fn pick_backup_open_path(owner: HWND) -> Option<PathBuf> {
    pick_backup_file_dialog(owner, false)
}

// ---------- App Icon Generator (shared for Tray + Window) ----------

fn render_app_icon_rgba(size: u32) -> Vec<u8> {
    let s = size as usize;
    let mut bgra = vec![0u8; s * s * 4];
    let scale = size as f32 / 32.0;
    let center = (size as f32 - 1.0) * 0.5;
    let outer_r = 14.5 * scale;
    let ring_in = 13.2 * scale;
    let lens_c = 13.5 * scale;
    let lens_r = 6.0 * scale;
    let stroke_h = 1.35 * scale;
    let h_min = 17.0 * scale;
    let h_max = 23.0 * scale;

    for y in 0..s {
        for x in 0..s {
            let xf = x as f32;
            let yf = y as f32;
            let dx = xf - center;
            let dy = yf - center;
            let dist = (dx * dx + dy * dy).sqrt();
            let alpha = ((outer_r + 0.5 - dist).clamp(0.0, 1.0) * 255.0).round() as u8;
            if alpha == 0 {
                continue;
            }
            let (mut r, mut g, mut b) = if dist >= ring_in {
                (76u8, 76u8, 84u8)
            } else {
                (28u8, 28u8, 32u8)
            };
            let rdx = xf - lens_c;
            let rdy = yf - lens_c;
            let rdist = (rdx * rdx + rdy * rdy).sqrt();
            let on_ring = (rdist - lens_r).abs() < stroke_h;
            let on_handle =
                xf >= h_min && xf <= h_max && yf >= h_min && yf <= h_max && (xf - yf).abs() <= stroke_h;
            if on_ring || on_handle {
                r = 236;
                g = 236;
                b = 240;
            }
            let i = (y * s + x) * 4;
            bgra[i] = b;
            bgra[i + 1] = g;
            bgra[i + 2] = r;
            bgra[i + 3] = alpha;
        }
    }
    bgra
}

fn create_app_hicon(size: u32) -> HICON {
    let pixels = render_app_icon_rgba(size);
    unsafe {
        let hdc = GetDC(0);
        let mut bi: BITMAPINFO = zeroed();
        bi.bmi_header.bi_size = size_of::<BITMAPINFOHEADER>() as u32;
        bi.bmi_header.bi_width = size as i32;
        bi.bmi_header.bi_height = -(size as i32);
        bi.bmi_header.bi_planes = 1;
        bi.bmi_header.bi_bit_count = 32;
        bi.bmi_header.bi_compression = BI_RGB;
        let mut bits: *mut c_void = null_mut();
        let hbm_color = CreateDIBSection(hdc, &bi, DIB_RGB_COLORS, &mut bits, 0, 0);
        if !bits.is_null() && hbm_color != 0 {
            std::ptr::copy_nonoverlapping(pixels.as_ptr(), bits as *mut u8, pixels.len());
        }
        let hbm_mask = CreateBitmap(size as i32, size as i32, 1, 1, null());
        let ii = ICONINFO {
            f_icon: 1,
            x_hotspot: 0,
            y_hotspot: 0,
            hbm_mask,
            hbm_color,
        };
        let hicon = CreateIconIndirect(&ii);
        if hbm_mask != 0 {
            DeleteObject(hbm_mask);
        }
        if hbm_color != 0 {
            DeleteObject(hbm_color);
        }
        ReleaseDC(0, hdc);
        hicon
    }
}

// ---------- Enums & Settings ----------

#[derive(Clone, Copy, PartialEq, Eq)]
enum SearchEngine {
    DuckDuckGo,
    DuckDuckGoNoAi,
    Google,
    Brave,
    Startpage,
    Custom,
}
impl SearchEngine {
    const ALL: [SearchEngine; 6] = [
        SearchEngine::DuckDuckGo,
        SearchEngine::DuckDuckGoNoAi,
        SearchEngine::Google,
        SearchEngine::Brave,
        SearchEngine::Startpage,
        SearchEngine::Custom,
    ];
    fn id(self) -> &'static str {
        match self {
            SearchEngine::DuckDuckGo => "duckduckgo",
            SearchEngine::DuckDuckGoNoAi => "duckduckgo_noai",
            SearchEngine::Google => "google",
            SearchEngine::Brave => "brave",
            SearchEngine::Startpage => "startpage",
            SearchEngine::Custom => "custom",
        }
    }
    fn from_id(s: &str) -> Self {
        match s.trim().to_ascii_lowercase().as_str() {
            "duckduckgo_noai" | "duckduckgonoai" => SearchEngine::DuckDuckGoNoAi,
            "google" => SearchEngine::Google,
            "brave" => SearchEngine::Brave,
            "startpage" => SearchEngine::Startpage,
            "custom" => SearchEngine::Custom,
            _ => SearchEngine::DuckDuckGo,
        }
    }
    fn display_name(self) -> &'static str {
        match self {
            SearchEngine::DuckDuckGo => "DuckDuckGo",
            SearchEngine::DuckDuckGoNoAi => "DuckDuckGo (No AI)",
            SearchEngine::Google => "Google",
            SearchEngine::Brave => "Brave Search",
            SearchEngine::Startpage => "Startpage",
            SearchEngine::Custom => "Custom URL",
        }
    }
    fn description(self) -> &'static str {
        match self {
            SearchEngine::DuckDuckGo => "Private web search with no tracking.",
            SearchEngine::DuckDuckGoNoAi => "Clean DuckDuckGo results without AI answers.",
            SearchEngine::Google => "Standard Google web search.",
            SearchEngine::Brave => "Independent privacy-first search engine.",
            SearchEngine::Startpage => "Google results with DuckDuckGo-style privacy.",
            SearchEngine::Custom => "Use your own URL template with {query}.",
        }
    }
    fn placeholder(self) -> &'static str {
        match self {
            SearchEngine::DuckDuckGo | SearchEngine::DuckDuckGoNoAi => "Search DuckDuckGo",
            SearchEngine::Google => "Search Google",
            SearchEngine::Brave => "Search Brave",
            SearchEngine::Startpage => "Search Startpage",
            SearchEngine::Custom => "Search the web",
        }
    }
    fn url(self, encoded: &str, custom: &str) -> String {
        match self {
            SearchEngine::DuckDuckGo => format!("https://duckduckgo.com/?q={}", encoded),
            SearchEngine::DuckDuckGoNoAi => format!("https://noai.duckduckgo.com/?q={}", encoded),
            SearchEngine::Google => format!("https://www.google.com/search?q={}", encoded),
            SearchEngine::Brave => format!("https://search.brave.com/search?q={}", encoded),
            SearchEngine::Startpage => format!("https://www.startpage.com/sp/search?query={}", encoded),
            SearchEngine::Custom => {
                if custom.contains("{query}") {
                    custom.replace("{query}", encoded)
                } else if custom.trim().is_empty() {
                    format!("https://duckduckgo.com/?q={}", encoded)
                } else {
                    format!("{}{}", custom.trim(), encoded)
                }
            }
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum UiTheme {
    Dark,
    Light,
    System,
}
impl UiTheme {
    const ALL: [UiTheme; 3] = [UiTheme::Dark, UiTheme::Light, UiTheme::System];
    fn id(self) -> &'static str {
        match self {
            UiTheme::Dark => "dark",
            UiTheme::Light => "light",
            UiTheme::System => "system",
        }
    }
    fn from_id(s: &str) -> Self {
        match s.trim().to_ascii_lowercase().as_str() {
            "light" => UiTheme::Light,
            "system" | "auto" => UiTheme::System,
            _ => UiTheme::Dark,
        }
    }
    fn label(self) -> &'static str {
        match self {
            UiTheme::Dark => "Dark",
            UiTheme::Light => "Light",
            UiTheme::System => "System",
        }
    }
}

#[derive(Clone, Copy)]
struct UiPalette {
    is_light: bool,
    high_contrast: bool,
    sidebar_bg: u32,
    content_bg: u32,
    card_bg: u32,
    card_border: u32,
    divider: u32,
    input_bg: u32,
    input_border: u32,
    btn_sec_bg: u32,
    btn_sec_hover: u32,
    row_hover: u32,
    text_primary: u32,
    text_muted: u32,
    toggle_off: u32,
    accent: u32,
    accent_hover: u32,
    danger: u32,
    danger_hover: u32,
    menu_bg: u32,
    slider_track: u32,
}

impl UiPalette {
    fn for_mode(is_light: bool, high_contrast: bool, accent: u32) -> Self {
        let accent_hover = if is_light {
            lerp_rgb(accent, rgb(0, 0, 0), 0.14)
        } else {
            lerp_rgb(accent, rgb(255, 255, 255), 0.18)
        };
        if high_contrast {
            if is_light {
                Self {
                    is_light: true,
                    high_contrast: true,
                    sidebar_bg: rgb(245, 245, 248),
                    content_bg: rgb(255, 255, 255),
                    card_bg: rgb(255, 255, 255),
                    card_border: rgb(24, 24, 28),
                    divider: rgb(52, 52, 58),
                    input_bg: rgb(255, 255, 255),
                    input_border: rgb(20, 20, 24),
                    btn_sec_bg: rgb(236, 236, 242),
                    btn_sec_hover: rgb(216, 216, 224),
                    row_hover: rgb(232, 236, 248),
                    text_primary: rgb(0, 0, 0),
                    text_muted: rgb(36, 36, 44),
                    toggle_off: rgb(92, 92, 102),
                    accent,
                    accent_hover,
                    danger: rgb(186, 20, 20),
                    danger_hover: rgb(156, 12, 12),
                    menu_bg: rgb(255, 255, 255),
                    slider_track: rgb(104, 104, 114),
                }
            } else {
                Self {
                    is_light: false,
                    high_contrast: true,
                    sidebar_bg: rgb(0, 0, 0),
                    content_bg: rgb(8, 8, 10),
                    card_bg: rgb(14, 14, 18),
                    card_border: rgb(212, 212, 220),
                    divider: rgb(120, 120, 130),
                    input_bg: rgb(0, 0, 0),
                    input_border: rgb(220, 220, 228),
                    btn_sec_bg: rgb(28, 28, 34),
                    btn_sec_hover: rgb(50, 50, 60),
                    row_hover: rgb(30, 34, 46),
                    text_primary: rgb(255, 255, 255),
                    text_muted: rgb(220, 220, 228),
                    toggle_off: rgb(118, 118, 126),
                    accent,
                    accent_hover,
                    danger: rgb(255, 84, 84),
                    danger_hover: rgb(255, 112, 112),
                    menu_bg: rgb(6, 6, 8),
                    slider_track: rgb(120, 120, 130),
                }
            }
        } else if is_light {
            Self {
                is_light: true,
                high_contrast: false,
                sidebar_bg: rgb(238, 239, 243),
                content_bg: rgb(246, 246, 249),
                card_bg: rgb(255, 255, 255),
                card_border: rgb(218, 220, 226),
                divider: rgb(224, 226, 232),
                input_bg: rgb(255, 255, 255),
                input_border: rgb(206, 208, 216),
                btn_sec_bg: rgb(232, 233, 238),
                btn_sec_hover: rgb(218, 220, 228),
                row_hover: rgb(238, 240, 246),
                text_primary: rgb(22, 22, 26),
                text_muted: rgb(96, 98, 108),
                toggle_off: rgb(194, 196, 204),
                accent,
                accent_hover,
                danger: rgb(220, 52, 52),
                danger_hover: rgb(196, 38, 38),
                menu_bg: rgb(250, 250, 252),
                slider_track: rgb(204, 206, 214),
            }
        } else {
            Self {
                is_light: false,
                high_contrast: false,
                sidebar_bg: SIDEBAR_BG,
                content_bg: CONTENT_BG,
                card_bg: CARD_BG,
                card_border: CARD_BORDER,
                divider: DIVIDER_COL,
                input_bg: INPUT_BG,
                input_border: INPUT_BORDER,
                btn_sec_bg: BTN_SEC_BG,
                btn_sec_hover: BTN_SEC_HOVER,
                row_hover: rgb(48, 48, 52),
                text_primary: TEXT_PRIMARY,
                text_muted: TEXT_MUTED,
                toggle_off: TOGGLE_OFF,
                accent,
                accent_hover,
                danger: DANGER_RED,
                danger_hover: rgb(246, 86, 86),
                menu_bg: MENU_BG,
                slider_track: rgb(64, 64, 68),
            }
        }
    }
}

fn detect_windows_light_theme() -> bool {
    let sub = to_wide("Software\\Microsoft\\Windows\\CurrentVersion\\Themes\\Personalize");
    let val = to_wide("AppsUseLightTheme");
    let mut hkey: HKEY = 0;
    unsafe {
        if RegOpenKeyExW(HKEY_CURRENT_USER, sub.as_ptr(), 0, KEY_READ | KEY_WOW64_64KEY, &mut hkey) != 0 {
            return false;
        }
        let mut data: u32 = 0;
        let mut cb: u32 = 4;
        let mut ty: u32 = 0;
        let rc = RegQueryValueExW(
            hkey,
            val.as_ptr(),
            null_mut(),
            &mut ty,
            &mut data as *mut u32 as *mut u8,
            &mut cb,
        );
        RegCloseKey(hkey);
        rc == 0 && ty == REG_DWORD && data != 0
    }
}

fn detect_windows_high_contrast() -> bool {
    let mut hc = HIGHCONTRASTW {
        cb_size: size_of::<HIGHCONTRASTW>() as u32,
        dw_flags: 0,
        lpsz_default_scheme: null_mut(),
    };
    let ok = unsafe {
        SystemParametersInfoW(
            SPI_GETHIGHCONTRAST,
            hc.cb_size,
            &mut hc as *mut HIGHCONTRASTW as *mut c_void,
            0,
        )
    };
    ok != 0 && (hc.dw_flags & HCF_HIGHCONTRASTON) != 0
}

fn detect_windows_reduced_motion() -> bool {
    let mut anim_on: i32 = 1;
    let ok = unsafe {
        SystemParametersInfoW(
            SPI_GETCLIENTAREAANIMATION,
            0,
            &mut anim_on as *mut i32 as *mut c_void,
            0,
        )
    };
    ok != 0 && anim_on == 0
}

fn resolve_ui_is_light(theme: UiTheme) -> bool {
    match theme {
        UiTheme::Dark => false,
        UiTheme::Light => true,
        UiTheme::System => detect_windows_light_theme(),
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum ThemePreset {
    DarkCharcoal,
    MidnightOled,
    FrostedSlate,
    Light,
    Custom,
}
impl ThemePreset {
    const ALL: [ThemePreset; 5] = [
        ThemePreset::DarkCharcoal,
        ThemePreset::MidnightOled,
        ThemePreset::FrostedSlate,
        ThemePreset::Light,
        ThemePreset::Custom,
    ];
    fn id(self) -> &'static str {
        match self {
            ThemePreset::DarkCharcoal => "dark_charcoal",
            ThemePreset::MidnightOled => "midnight_oled",
            ThemePreset::FrostedSlate => "frosted_slate",
            ThemePreset::Light => "light",
            ThemePreset::Custom => "custom",
        }
    }
    fn from_id(s: &str) -> Self {
        match s.trim().to_ascii_lowercase().as_str() {
            "midnight_oled" | "midnightoled" => ThemePreset::MidnightOled,
            "frosted_slate" | "frostedslate" => ThemePreset::FrostedSlate,
            "light" => ThemePreset::Light,
            "custom" => ThemePreset::Custom,
            _ => ThemePreset::DarkCharcoal,
        }
    }
    fn label(self) -> &'static str {
        match self {
            ThemePreset::DarkCharcoal => "Dark Charcoal",
            ThemePreset::MidnightOled => "Midnight OLED",
            ThemePreset::FrostedSlate => "Frosted Slate",
            ThemePreset::Light => "Light",
            ThemePreset::Custom => "Custom Colors",
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum AppearanceStyle {
    Classic,
    LiquidGlass,
}
impl AppearanceStyle {
    const ALL: [AppearanceStyle; 2] = [AppearanceStyle::Classic, AppearanceStyle::LiquidGlass];
    fn id(self) -> &'static str {
        match self {
            AppearanceStyle::Classic => "classic",
            AppearanceStyle::LiquidGlass => "liquid_glass",
        }
    }
    fn from_id(s: &str) -> Self {
        match s.trim().to_ascii_lowercase().as_str() {
            "liquid_glass" | "liquidglass" | "glass" => AppearanceStyle::LiquidGlass,
            _ => AppearanceStyle::Classic,
        }
    }
    fn label(self) -> &'static str {
        match self {
            AppearanceStyle::Classic => "Classic",
            AppearanceStyle::LiquidGlass => "Liquid Glass",
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum WindowLayer {
    DesktopOnly,
    Normal,
    AlwaysOnTop,
}
impl WindowLayer {
    const ALL: [WindowLayer; 3] = [
        WindowLayer::DesktopOnly,
        WindowLayer::Normal,
        WindowLayer::AlwaysOnTop,
    ];
    fn id(self) -> &'static str {
        match self {
            WindowLayer::DesktopOnly => "desktop_only",
            WindowLayer::Normal => "normal",
            WindowLayer::AlwaysOnTop => "always_on_top",
        }
    }
    fn from_id(s: &str) -> Self {
        match s.trim().to_ascii_lowercase().as_str() {
            "normal" => WindowLayer::Normal,
            "always_on_top" | "alwaysontop" => WindowLayer::AlwaysOnTop,
            _ => WindowLayer::DesktopOnly,
        }
    }
    fn label(self) -> &'static str {
        match self {
            WindowLayer::DesktopOnly => "Desktop Only (Behind Apps)",
            WindowLayer::Normal => "Normal Window",
            WindowLayer::AlwaysOnTop => "Always On Top",
        }
    }
    fn description(self) -> &'static str {
        match self {
            WindowLayer::DesktopOnly => "Stays behind open apps like a native desktop widget.",
            WindowLayer::Normal => "Behaves like a regular window in your Alt+Tab order.",
            WindowLayer::AlwaysOnTop => "Floats above all other windows at all times.",
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum AnimStyle {
    Fluid,
    Bouncy,
    Snappy,
    Off,
}
impl AnimStyle {
    const ALL: [AnimStyle; 4] = [AnimStyle::Fluid, AnimStyle::Bouncy, AnimStyle::Snappy, AnimStyle::Off];
    fn id(self) -> &'static str {
        match self {
            AnimStyle::Fluid => "fluid",
            AnimStyle::Bouncy => "bouncy",
            AnimStyle::Snappy => "snappy",
            AnimStyle::Off => "off",
        }
    }
    fn from_id(s: &str) -> Self {
        match s.trim().to_ascii_lowercase().as_str() {
            "bouncy" => AnimStyle::Bouncy,
            "snappy" => AnimStyle::Snappy,
            "off" | "none" => AnimStyle::Off,
            _ => AnimStyle::Fluid,
        }
    }
    fn label(self) -> &'static str {
        match self {
            AnimStyle::Fluid => "Fluid",
            AnimStyle::Bouncy => "Bouncy",
            AnimStyle::Snappy => "Snappy",
            AnimStyle::Off => "Off",
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum TypingAnimStyle {
    WavePulse,
    KeystrokeSpark,
    SmoothCaret,
    Combined,
}
impl TypingAnimStyle {
    const ALL: [TypingAnimStyle; 4] = [
        TypingAnimStyle::WavePulse,
        TypingAnimStyle::KeystrokeSpark,
        TypingAnimStyle::SmoothCaret,
        TypingAnimStyle::Combined,
    ];
    fn id(self) -> &'static str {
        match self {
            TypingAnimStyle::WavePulse => "wave_pulse",
            TypingAnimStyle::KeystrokeSpark => "keystroke_spark",
            TypingAnimStyle::SmoothCaret => "smooth_caret",
            TypingAnimStyle::Combined => "combined",
        }
    }
    fn from_id(s: &str) -> Self {
        match s.trim().to_ascii_lowercase().as_str() {
            "keystroke_spark" | "keystrokespark" => TypingAnimStyle::KeystrokeSpark,
            "smooth_caret" | "smoothcaret" => TypingAnimStyle::SmoothCaret,
            "combined" => TypingAnimStyle::Combined,
            _ => TypingAnimStyle::WavePulse,
        }
    }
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
            TypingAnimStyle::SmoothCaret => "Spring-gliding accent bar tracks your text end.",
            TypingAnimStyle::Combined => "Smooth caret, pulsing wave bar, and keystroke sparks.",
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum TypingBarPos {
    Bottom,
    Top,
    FullBorder,
}
impl TypingBarPos {
    const ALL: [TypingBarPos; 3] = [TypingBarPos::Bottom, TypingBarPos::Top, TypingBarPos::FullBorder];
    fn id(self) -> &'static str {
        match self {
            TypingBarPos::Bottom => "bottom",
            TypingBarPos::Top => "top",
            TypingBarPos::FullBorder => "border",
        }
    }
    fn from_id(s: &str) -> Self {
        match s.trim().to_ascii_lowercase().as_str() {
            "top" => TypingBarPos::Top,
            "border" | "fullborder" | "full_border" => TypingBarPos::FullBorder,
            _ => TypingBarPos::Bottom,
        }
    }
    fn label(self) -> &'static str {
        match self {
            TypingBarPos::Bottom => "Bottom",
            TypingBarPos::Top => "Top",
            TypingBarPos::FullBorder => "Border",
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum TextAlign {
    Left,
    Center,
}
#[derive(Clone, Copy, PartialEq, Eq)]
enum FontChoice {
    Sans,
    Mono,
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
    const ALL: [SettingsTab; 6] = [
        SettingsTab::General,
        SettingsTab::SearchEngine,
        SettingsTab::Appearance,
        SettingsTab::Animations,
        SettingsTab::Position,
        SettingsTab::Advanced,
    ];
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
    fn badge_color(self) -> u32 {
        match self {
            SettingsTab::General => rgb(122, 122, 128),
            SettingsTab::SearchEngine => ACCENT_BLUE,
            SettingsTab::Appearance => rgb(94, 92, 230),
            SettingsTab::Animations => rgb(255, 55, 95),
            SettingsTab::Position => rgb(255, 159, 10),
            SettingsTab::Advanced => rgb(142, 142, 147),
        }
    }
}

// ---------- Feature 2: Configurable Global Hotkey (Message-Only Window) ----------

mod hotkey {
    use super::*;

    #[derive(Clone, Copy, PartialEq, Eq)]
    pub struct HotkeyCombo {
        pub mods: u32,
        pub vk: u32,
    }

    pub struct HotkeyPreset {
        pub label: &'static str,
        pub combo_str: &'static str,
        pub note: &'static str,
        pub is_warning: bool,
    }

    // Forbidden presets intentionally omitted: Ctrl+Space (IME), Win+Space (language), Ctrl+Alt+Del (OS SAS)
    pub const PRESETS: [HotkeyPreset; 4] = [
        HotkeyPreset {
            label: "Ctrl+Alt+Space",
            combo_str: "Ctrl+Alt+Space",
            note: "Default · free on stock Windows",
            is_warning: false,
        },
        HotkeyPreset {
            label: "Alt+Space",
            combo_str: "Alt+Space",
            note: "Warning: overrides window menu & clashes with PowerToys Run",
            is_warning: true,
        },
        HotkeyPreset {
            label: "Alt+`",
            combo_str: "Alt+`",
            note: "Warning: backtick key moves on non-US layouts",
            is_warning: true,
        },
        HotkeyPreset {
            label: "Caps Lock",
            combo_str: "CapsLock",
            note: "Warning: replaces the Caps Lock toggle function",
            is_warning: true,
        },
    ];

    impl Default for HotkeyCombo {
        fn default() -> Self {
            Self {
                mods: MOD_CONTROL | MOD_ALT,
                vk: VK_SPACE,
            }
        }
    }

    impl HotkeyCombo {
        pub fn is_forbidden(mods: u32, vk: u32) -> bool {
            // Ctrl+Alt+Del is always reserved by Windows SAS
            (mods & MOD_CONTROL) != 0 && (mods & MOD_ALT) != 0 && vk == VK_DELETE as u32
        }

        pub fn parse(s: &str) -> Option<Self> {
            let trimmed = s.trim();
            if trimmed.is_empty() {
                return None;
            }
            let mut mods = 0u32;
            let mut vk: Option<u32> = None;
            for part in trimmed.split('+') {
                let p = part.trim().to_ascii_lowercase();
                match p.as_str() {
                    "ctrl" | "control" => mods |= MOD_CONTROL,
                    "alt" => mods |= MOD_ALT,
                    "shift" => mods |= MOD_SHIFT,
                    "win" | "super" | "meta" => mods |= MOD_WIN,
                    "space" => vk = Some(VK_SPACE),
                    "`" | "backtick" | "grave" | "tilde" | "oem_3" => vk = Some(VK_OEM_3),
                    "capslock" | "caps" | "caps lock" => vk = Some(VK_CAPITAL),
                    "tab" => vk = Some(VK_TAB as u32),
                    "enter" | "return" => vk = Some(VK_RETURN as u32),
                    "esc" | "escape" => vk = Some(VK_ESCAPE as u32),
                    "up" => vk = Some(VK_UP as u32),
                    "down" => vk = Some(VK_DOWN as u32),
                    "left" => vk = Some(VK_LEFT as u32),
                    "right" => vk = Some(VK_RIGHT as u32),
                    "home" => vk = Some(VK_HOME as u32),
                    "end" => vk = Some(VK_END as u32),
                    "del" | "delete" => vk = Some(VK_DELETE as u32),
                    "ins" | "insert" => vk = Some(0x2D),
                    "pgup" => vk = Some(0x21),
                    "pgdn" => vk = Some(0x22),
                    ";" | "semicolon" => vk = Some(0xBA),
                    "/" | "slash" => vk = Some(0xBF),
                    "\\" | "backslash" => vk = Some(0xDC),
                    "[" => vk = Some(0xDB),
                    "]" => vk = Some(0xDD),
                    "-" | "minus" => vk = Some(0xBD),
                    "=" | "equal" => vk = Some(0xBB),
                    "," | "comma" => vk = Some(0xBC),
                    "." | "period" => vk = Some(0xBE),
                    "'" | "quote" => vk = Some(0xDE),
                    k if k.starts_with('f') && k.len() <= 3 => {
                        let n: u32 = k[1..].parse().ok()?;
                        if (1..=24).contains(&n) {
                            vk = Some(0x70 + (n - 1));
                        } else {
                            return None;
                        }
                    }
                    k if k.len() == 1 => {
                        let b = k.as_bytes()[0];
                        if b.is_ascii_alphabetic() {
                            vk = Some(b.to_ascii_uppercase() as u32);
                        } else if b.is_ascii_digit() {
                            vk = Some(b as u32);
                        } else {
                            return None;
                        }
                    }
                    _ => return None,
                }
            }
            let key = vk?;
            if Self::is_forbidden(mods, key) {
                return None;
            }
            Some(Self { mods, vk: key })
        }

        pub fn format_display(&self) -> String {
            let mut parts: Vec<String> = Vec::with_capacity(5);
            if (self.mods & MOD_CONTROL) != 0 {
                parts.push("Ctrl".to_string());
            }
            if (self.mods & MOD_ALT) != 0 {
                parts.push("Alt".to_string());
            }
            if (self.mods & MOD_SHIFT) != 0 {
                parts.push("Shift".to_string());
            }
            if (self.mods & MOD_WIN) != 0 {
                parts.push("Win".to_string());
            }
            parts.push(vk_display_name(self.vk));
            parts.join("+")
        }

        pub fn format_config(&self) -> String {
            if self.mods == 0 && self.vk == VK_CAPITAL {
                "CapsLock".to_string()
            } else {
                self.format_display()
            }
        }
    }

    pub fn vk_display_name(vk: u32) -> String {
        match vk {
            VK_SPACE => "Space".to_string(),
            VK_OEM_3 => "`".to_string(),
            VK_CAPITAL => "Caps Lock".to_string(),
            x if x == VK_TAB as u32 => "Tab".to_string(),
            x if x == VK_RETURN as u32 => "Enter".to_string(),
            x if x == VK_ESCAPE as u32 => "Esc".to_string(),
            x if x == VK_UP as u32 => "Up".to_string(),
            x if x == VK_DOWN as u32 => "Down".to_string(),
            x if x == VK_LEFT as u32 => "Left".to_string(),
            x if x == VK_RIGHT as u32 => "Right".to_string(),
            x if x == VK_HOME as u32 => "Home".to_string(),
            x if x == VK_END as u32 => "End".to_string(),
            x if x == VK_DELETE as u32 => "Delete".to_string(),
            0x2D => "Insert".to_string(),
            0x21 => "PgUp".to_string(),
            0x22 => "PgDn".to_string(),
            0xBA => ";".to_string(),
            0xBF => "/".to_string(),
            0xDC => "\\".to_string(),
            0xDB => "[".to_string(),
            0xDD => "]".to_string(),
            0xBD => "-".to_string(),
            0xBB => "=".to_string(),
            0xBC => ",".to_string(),
            0xBE => ".".to_string(),
            0xDE => "'".to_string(),
            0x70..=0x87 => format!("F{}", vk - 0x70 + 1),
            0x30..=0x39 | 0x41..=0x5A => (vk as u8 as char).to_string(),
            _ => format!("VK_{:02X}", vk),
        }
    }

    pub fn is_modifier_vk(vk: u32) -> bool {
        matches!(
            vk,
            0x10 | 0x11 | 0x12 | 0x5B | 0x5C | 0xA0 | 0xA1 | 0xA2 | 0xA3 | 0xA4 | 0xA5
        )
    }

    pub fn current_mods() -> u32 {
        unsafe {
            let mut m = 0u32;
            if (GetKeyState(VK_CONTROL) as u16 & 0x8000) != 0 {
                m |= MOD_CONTROL;
            }
            if (GetKeyState(VK_MENU) as u16 & 0x8000) != 0 {
                m |= MOD_ALT;
            }
            if (GetKeyState(VK_SHIFT) as u16 & 0x8000) != 0 {
                m |= MOD_SHIFT;
            }
            if (GetKeyState(VK_LWIN) as u16 & 0x8000) != 0
                || (GetKeyState(VK_RWIN) as u16 & 0x8000) != 0
            {
                m |= MOD_WIN;
            }
            m
        }
    }

    pub unsafe extern "system" fn hotkey_wndproc(
        hwnd: HWND,
        msg: u32,
        wparam: WPARAM,
        lparam: LPARAM,
    ) -> LRESULT {
        if msg == WM_HOTKEY && wparam as i32 == HOTKEY_SUMMON_ID {
            with_app(|app| app.toggle_summon_pill());
            return 0;
        }
        DefWindowProcW(hwnd, msg, wparam, lparam)
    }
}

// ---------- Feature 3: Optional Live Quick Calculator (Safe Recursive Descent) ----------

mod calc {
    pub const MAX_CALC_LEN: usize = 128;
    const MAX_CALC_DEPTH: usize = 32;

    #[derive(Clone, PartialEq, Eq)]
    pub enum CalcState {
        None,
        Value(String),
        Error(&'static str),
    }

    #[derive(Clone, Copy, PartialEq, Eq)]
    enum CalcErr {
        NotMath,
        Incomplete,
        Syntax,
        DivZero,
        Domain,
        TooDeep,
    }

    struct Parser<'a> {
        bytes: &'a [u8],
        pos: usize,
        depth: usize,
        saw_op_or_fn: bool,
        saw_const: bool,
        saw_digit: bool,
    }

    impl<'a> Parser<'a> {
        fn new(s: &'a str) -> Self {
            Self {
                bytes: s.as_bytes(),
                pos: 0,
                depth: 0,
                saw_op_or_fn: false,
                saw_const: false,
                saw_digit: false,
            }
        }

        fn skip_ws(&mut self) {
            while self.pos < self.bytes.len() && self.bytes[self.pos].is_ascii_whitespace() {
                self.pos += 1;
            }
        }

        fn peek(&self) -> Option<u8> {
            self.bytes.get(self.pos).copied()
        }

        fn parse_expr(&mut self) -> Result<f64, CalcErr> {
            let mut val = self.parse_term()?;
            loop {
                self.skip_ws();
                match self.peek() {
                    Some(b'+') => {
                        self.pos += 1;
                        self.saw_op_or_fn = true;
                        val += self.parse_term()?;
                    }
                    Some(b'-') => {
                        self.pos += 1;
                        self.saw_op_or_fn = true;
                        val -= self.parse_term()?;
                    }
                    _ => break,
                }
            }
            Ok(val)
        }

        fn parse_term(&mut self) -> Result<f64, CalcErr> {
            let mut val = self.parse_unary()?;
            loop {
                self.skip_ws();
                match self.peek() {
                    Some(b'*') => {
                        self.pos += 1;
                        self.saw_op_or_fn = true;
                        val *= self.parse_unary()?;
                    }
                    Some(b'/') => {
                        self.pos += 1;
                        self.saw_op_or_fn = true;
                        let rhs = self.parse_unary()?;
                        if rhs == 0.0 {
                            return Err(CalcErr::DivZero);
                        }
                        val /= rhs;
                    }
                    Some(b'%') => {
                        self.pos += 1;
                        self.saw_op_or_fn = true;
                        let rhs = self.parse_unary()?;
                        if rhs == 0.0 {
                            return Err(CalcErr::DivZero);
                        }
                        val %= rhs;
                    }
                    _ => break,
                }
            }
            Ok(val)
        }

        fn parse_unary(&mut self) -> Result<f64, CalcErr> {
            self.skip_ws();
            if self.depth >= MAX_CALC_DEPTH {
                return Err(CalcErr::TooDeep);
            }
            match self.peek() {
                Some(b'-') => {
                    self.pos += 1;
                    self.saw_op_or_fn = true;
                    self.depth += 1;
                    let r = self.parse_unary();
                    self.depth -= 1;
                    r.map(|v| -v)
                }
                Some(b'+') => {
                    self.pos += 1;
                    self.saw_op_or_fn = true;
                    self.depth += 1;
                    let r = self.parse_unary();
                    self.depth -= 1;
                    r
                }
                _ => self.parse_power(),
            }
        }

        fn parse_power(&mut self) -> Result<f64, CalcErr> {
            let base = self.parse_primary()?;
            self.skip_ws();
            if self.peek() == Some(b'^') {
                self.pos += 1;
                self.saw_op_or_fn = true;
                self.depth += 1;
                let exp = self.parse_unary();
                self.depth -= 1;
                let exp = exp?;
                let res = base.powf(exp);
                if !res.is_finite() {
                    return Err(CalcErr::Domain);
                }
                return Ok(res);
            }
            Ok(base)
        }

        fn parse_primary(&mut self) -> Result<f64, CalcErr> {
            self.skip_ws();
            let b = match self.peek() {
                Some(c) => c,
                None => return Err(CalcErr::Incomplete),
            };
            if b == b'(' {
                if self.depth >= MAX_CALC_DEPTH {
                    return Err(CalcErr::TooDeep);
                }
                self.pos += 1;
                self.saw_op_or_fn = true;
                self.depth += 1;
                let v = self.parse_expr();
                self.depth -= 1;
                let v = v?;
                self.skip_ws();
                if self.peek() == Some(b')') {
                    self.pos += 1;
                    return Ok(v);
                }
                return Err(CalcErr::Incomplete);
            }
            if b.is_ascii_digit() || b == b'.' {
                return self.parse_number();
            }
            if b.is_ascii_alphabetic() {
                return self.parse_ident();
            }
            Err(CalcErr::Syntax)
        }

        fn parse_number(&mut self) -> Result<f64, CalcErr> {
            let start = self.pos;
            let mut dots = 0u32;
            let mut digits = 0u32;
            while let Some(c) = self.peek() {
                if c.is_ascii_digit() {
                    digits += 1;
                    self.pos += 1;
                } else if c == b'.' {
                    dots += 1;
                    if dots > 1 {
                        return Err(CalcErr::Syntax);
                    }
                    self.pos += 1;
                } else {
                    break;
                }
            }
            if digits == 0 {
                return Err(CalcErr::NotMath);
            }
            self.saw_digit = true;
            let s = std::str::from_utf8(&self.bytes[start..self.pos]).map_err(|_| CalcErr::Syntax)?;
            let v = s.parse::<f64>().map_err(|_| CalcErr::Syntax)?;
            if !v.is_finite() {
                return Err(CalcErr::Domain);
            }
            Ok(v)
        }

        fn parse_ident(&mut self) -> Result<f64, CalcErr> {
            let start = self.pos;
            while let Some(c) = self.peek() {
                if c.is_ascii_alphabetic() {
                    self.pos += 1;
                } else {
                    break;
                }
            }
            let raw = std::str::from_utf8(&self.bytes[start..self.pos]).map_err(|_| CalcErr::NotMath)?;
            let name = raw.to_ascii_lowercase();
            self.skip_ws();
            if self.peek() == Some(b'(') {
                let is_known_fn = matches!(
                    name.as_str(),
                    "sqrt" | "abs" | "round" | "min" | "max" | "sin" | "cos" | "tan" | "log" | "ln"
                );
                if !is_known_fn {
                    return Err(CalcErr::NotMath);
                }
                if self.depth >= MAX_CALC_DEPTH {
                    return Err(CalcErr::TooDeep);
                }
                self.saw_op_or_fn = true;
                self.pos += 1;
                self.depth += 1;
                let mut args: Vec<f64> = Vec::with_capacity(2);
                self.skip_ws();
                if self.peek() == Some(b')') {
                    self.depth -= 1;
                    return Err(CalcErr::Incomplete);
                }
                loop {
                    match self.parse_expr() {
                        Ok(a) => args.push(a),
                        Err(e) => {
                            self.depth -= 1;
                            return Err(e);
                        }
                    }
                    self.skip_ws();
                    if self.peek() == Some(b',') {
                        self.pos += 1;
                        if args.len() >= 2 {
                            self.depth -= 1;
                            return Err(CalcErr::Syntax);
                        }
                        continue;
                    }
                    break;
                }
                self.depth -= 1;
                if self.peek() != Some(b')') {
                    return Err(CalcErr::Incomplete);
                }
                self.pos += 1;
                let res = match name.as_str() {
                    "sqrt" if args.len() == 1 => {
                        if args[0] < 0.0 {
                            return Err(CalcErr::Domain);
                        }
                        args[0].sqrt()
                    }
                    "abs" if args.len() == 1 => args[0].abs(),
                    "round" if args.len() == 1 => args[0].round(),
                    "sin" if args.len() == 1 => args[0].sin(),
                    "cos" if args.len() == 1 => args[0].cos(),
                    "tan" if args.len() == 1 => args[0].tan(),
                    "log" if args.len() == 1 => {
                        if args[0] <= 0.0 {
                            return Err(CalcErr::Domain);
                        }
                        args[0].log10()
                    }
                    "ln" if args.len() == 1 => {
                        if args[0] <= 0.0 {
                            return Err(CalcErr::Domain);
                        }
                        args[0].ln()
                    }
                    "min" if args.len() == 2 => args[0].min(args[1]),
                    "max" if args.len() == 2 => args[0].max(args[1]),
                    _ => return Err(CalcErr::Syntax),
                };
                if !res.is_finite() {
                    return Err(CalcErr::Domain);
                }
                return Ok(res);
            }
            match name.as_str() {
                "pi" => {
                    self.saw_const = true;
                    Ok(std::f64::consts::PI)
                }
                "e" => {
                    self.saw_const = true;
                    Ok(std::f64::consts::E)
                }
                _ => Err(CalcErr::NotMath),
            }
        }
    }

    fn looks_like_broken_math(s: &str) -> bool {
        let low = s.to_ascii_lowercase();
        let has_digit = low.bytes().any(|b| b.is_ascii_digit());
        let has_op = low.bytes().any(|b| matches!(b, b'+' | b'-' | b'*' | b'/' | b'^' | b'%'));
        let has_paren = low.bytes().any(|b| b == b'(' || b == b')');
        let has_alpha = low.bytes().any(|b| b.is_ascii_alphabetic());
        let has_fn = ["sqrt(", "abs(", "round(", "min(", "max(", "sin(", "cos(", "tan(", "log(", "ln("]
            .iter()
            .any(|p| low.contains(p));
        // Avoid flagging URLs/paths/plain words/dates like "2026-01-01" or "foo-bar"
        if low.contains("://") || low.contains("www.") || low.contains('\\') {
            return false;
        }
        if has_fn {
            return true;
        }
        // Reject arbitrary words mixed with operators (e.g. "c++", "node-js")
        if has_alpha && !has_digit {
            return false;
        }
        has_digit && (has_op || has_paren)
    }

    fn add_thousands_sep(int_part: &str) -> String {
        let (neg, digits) = match int_part.strip_prefix('-') {
            Some(rest) => (true, rest),
            None => (false, int_part),
        };
        if digits.len() <= 3 {
            return int_part.to_string();
        }
        let mut out = String::with_capacity(int_part.len() + digits.len() / 3);
        if neg {
            out.push('-');
        }
        for (i, ch) in digits.chars().enumerate() {
            if i > 0 && (digits.len() - i) % 3 == 0 {
                out.push(',');
            }
            out.push(ch);
        }
        out
    }

    pub fn format_number(raw: f64) -> String {
        if !raw.is_finite() {
            return "Error".to_string();
        }
        let v = if raw.abs() < 1e-12 { 0.0 } else { raw };
        let abs = v.abs();
        if abs >= 1e12 || (v != 0.0 && abs < 1e-9) {
            let s = format!("{:.9e}", v);
            if let Some((mant, exp)) = s.split_once('e') {
                let m = mant.trim_end_matches('0').trim_end_matches('.');
                return format!("{}e{}", m, exp);
            }
            return s;
        }
        // Round to 10 significant digits to eliminate 0.1+0.2 noise & sin(pi) leftovers
        let dec_places = if abs >= 1.0 {
            let int_digits = abs.log10().floor() as i32 + 1;
            (10 - int_digits).clamp(0, 9) as usize
        } else {
            9usize
        };
        let s = format!("{:.*}", dec_places, v);
        let cleaned = if s.contains('.') {
            s.trim_end_matches('0').trim_end_matches('.').to_string()
        } else {
            s
        };
        let cleaned = if cleaned == "-0" { "0".to_string() } else { cleaned };
        if let Some((ip, fp)) = cleaned.split_once('.') {
            format!("{}.{}", add_thousands_sep(ip), fp)
        } else {
            add_thousands_sep(&cleaned)
        }
    }

    pub fn evaluate(input: &str) -> CalcState {
        let trimmed = input.trim();
        if trimmed.is_empty() || trimmed.len() > MAX_CALC_LEN {
            return CalcState::None;
        }
        let mut p = Parser::new(trimmed);
        match p.parse_expr() {
            Ok(val) => {
                p.skip_ws();
                if p.pos != p.bytes.len() {
                    if looks_like_broken_math(trimmed) {
                        return CalcState::Error("Syntax");
                    }
                    return CalcState::None;
                }
                // Bare numbers (e.g. "2026") should remain normal search queries
                if !p.saw_op_or_fn && !p.saw_const {
                    return CalcState::None;
                }
                if !val.is_finite() {
                    return CalcState::Error("Error");
                }
                CalcState::Value(format_number(val))
            }
            Err(CalcErr::DivZero) => CalcState::Error("Div by 0"),
            Err(CalcErr::Domain) => CalcState::Error("Math err"),
            Err(CalcErr::TooDeep) => CalcState::Error("Too deep"),
            Err(CalcErr::Incomplete) => {
                if looks_like_broken_math(trimmed) {
                    CalcState::Error("Incomplete")
                } else {
                    CalcState::None
                }
            }
            Err(CalcErr::Syntax) => {
                if looks_like_broken_math(trimmed) {
                    CalcState::Error("Error")
                } else {
                    CalcState::None
                }
            }
            Err(CalcErr::NotMath) => CalcState::None,
        }
    }
}

// ---------- Desktop Layer Positioning & Win+D Foreground Hook ----------

mod desktop_layer {
    use super::*;

    pub const WORK_AREA_MARGIN_LOGICAL: f32 = 16.0;

    /// Primary monitor work area in physical pixels (excludes taskbar).
    pub fn primary_work_area() -> RECT {
        let mut rc = RECT::default();
        let ok = unsafe {
            SystemParametersInfoW(
                SPI_GETWORKAREA,
                0,
                &mut rc as *mut RECT as *mut c_void,
                0,
            )
        };
        if ok != 0 && rc.right > rc.left && rc.bottom > rc.top {
            rc
        } else {
            let (sw, sh) = primary_screen_size();
            RECT {
                left: 0,
                top: 0,
                right: sw,
                bottom: sh,
            }
        }
    }

    /// Bottom-left anchor inside the primary monitor's work area with DPI-scaled margin.
    pub fn bottom_left_work_area_pos(pw: i32, ph: i32, dpi: f32) -> (i32, i32) {
        let wa = primary_work_area();
        let margin = (WORK_AREA_MARGIN_LOGICAL * dpi).round().max(0.0) as i32;
        let x = (wa.left + margin).clamp(wa.left, (wa.right - pw).max(wa.left));
        let y = (wa.bottom - margin - ph).clamp(wa.top, (wa.bottom - ph).max(wa.top));
        (x, y)
    }

    pub fn is_desktop_window(hwnd: HWND) -> bool {
        if hwnd == 0 {
            return false;
        }
        let mut buf = [0u16; 64];
        let n = unsafe { win32_ext::GetClassNameW(hwnd, buf.as_mut_ptr(), buf.len() as i32) };
        if n <= 0 {
            return false;
        }
        let cls = String::from_utf16_lossy(&buf[..n as usize]);
        cls == "Progman" || cls == "WorkerW"
    }

    /// Out-of-context EVENT_SYSTEM_FOREGROUND callback.
    /// Returns immediately for every non-desktop window (zero work during normal switching).
    pub unsafe extern "system" fn fg_event_proc(
        _hook: isize,
        event: u32,
        hwnd: HWND,
        id_object: i32,
        id_child: i32,
        _thread: u32,
        _time: u32,
    ) {
        if event != EVENT_SYSTEM_FOREGROUND || id_object != OBJID_WINDOW || id_child != CHILDID_SELF {
            return;
        }
        if !is_desktop_window(hwnd) {
            return;
        }
        with_app(|app| app.on_desktop_foreground());
    }
}

#[derive(Clone)]
struct Settings {
    engine: SearchEngine,
    custom_engine_url: String,
    use_custom_label: bool,
    custom_label: String,

    appearance_style: AppearanceStyle,
    blur_enabled: bool,
    blur_intensity: f32,

    theme_preset: ThemePreset,
    custom_bg: u32,
    custom_text: u32,
    custom_hint: u32,
    custom_border: u32,
    accent_color: u32,
    tint_icons_accent: bool,
    text_align: TextAlign,
    font_choice: FontChoice,
    show_clear_button: bool,
    show_enter_hint: bool,
    idle_opacity_mult: f32,

    opacity: u8,
    corner_radius: f32,
    width: f32,
    height: f32,
    font_size: f32,
    padding_x: f32,
    show_border: bool,
    border_width: f32,
    show_search_icon: bool,
    show_submit_arrow: bool,

    animations_enabled: bool,
    anim_style: AnimStyle,
    anim_speed: f32,
    hover_glow: bool,
    focus_glow: bool,
    submit_bounce: bool,
    icon_animations: bool,
    typing_anim_enabled: bool,
    typing_anim_style: TypingAnimStyle,
    typing_bar_pos: TypingBarPos,
    typing_anim_color: u32,
    typing_bar_thickness: f32,
    typing_glow_intensity: f32,

    window_layer: WindowLayer,
    keep_visible_win_d: bool,
    locked: bool,
    remember_position: bool,
    show_in_taskbar: bool,
    pos_x: Option<i32>,
    pos_y: Option<i32>,
    pos_dpi_scale: f32,

    launch_at_login: bool,
    desktop_shortcut: bool,
    fast_startup: bool,
    admin_startup_priority: bool,
    high_priority: bool,
    sleep_when_idle: bool,
    sleep_after_secs: u32,

    clear_after_search: bool,
    refocus_after_search: bool,
    open_direct_urls: bool,

    auto_update: bool,
    auto_install_updates: bool,

    // Optional inline search results (disabled by default for ~0 KB overhead)
    search_results_enabled: bool,
    results_apps: bool,
    results_files: bool,
    results_settings: bool,
    results_web: bool,

    // Optional global summon hotkey (Ctrl+Alt+Space default)
    hotkey_enabled: bool,
    hotkey_str: String,

    // Optional live quick calculator (default on)
    calc_enabled: bool,

    // Starter menu, app-wide theme, HiDPI scale & accessibility
    starter_completed: bool,
    ui_theme: UiTheme,
    ui_scale: f32,
    high_contrast: bool,
    reduced_motion: bool,
    focus_ring_bold: bool,
    large_targets: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            engine: SearchEngine::DuckDuckGo,
            custom_engine_url: "https://duckduckgo.com/?q={query}".to_string(),
            use_custom_label: false,
            custom_label: String::new(),
            appearance_style: AppearanceStyle::Classic,
            blur_enabled: false,
            blur_intensity: 0.65,
            theme_preset: ThemePreset::DarkCharcoal,
            custom_bg: rgb(28, 28, 30),
            custom_text: rgb(242, 242, 247),
            custom_hint: rgb(152, 152, 159),
            custom_border: rgb(68, 68, 72),
            accent_color: ACCENT_BLUE,
            tint_icons_accent: false,
            text_align: TextAlign::Left,
            font_choice: FontChoice::Sans,
            show_clear_button: true,
            show_enter_hint: false,
            idle_opacity_mult: 1.0,
            opacity: 245,
            corner_radius: 22.0,
            width: 420.0,
            height: 48.0,
            font_size: 16.0,
            padding_x: 16.0,
            show_border: true,
            border_width: 1.0,
            show_search_icon: true,
            show_submit_arrow: true,
            animations_enabled: true,
            anim_style: AnimStyle::Fluid,
            anim_speed: 1.0,
            hover_glow: true,
            focus_glow: true,
            submit_bounce: true,
            icon_animations: true,
            typing_anim_enabled: false,
            typing_anim_style: TypingAnimStyle::WavePulse,
            typing_bar_pos: TypingBarPos::Bottom,
            typing_anim_color: ACCENT_BLUE,
            typing_bar_thickness: 2.2,
            typing_glow_intensity: 0.7,
            window_layer: WindowLayer::DesktopOnly,
            keep_visible_win_d: true,
            locked: false,
            remember_position: true,
            show_in_taskbar: false,
            pos_x: None,
            pos_y: None,
            pos_dpi_scale: 1.0,
            launch_at_login: false,
            desktop_shortcut: false,
            fast_startup: true,
            admin_startup_priority: false,
            high_priority: false,
            sleep_when_idle: true,
            sleep_after_secs: 5,
            clear_after_search: true,
            refocus_after_search: true,
            open_direct_urls: true,
            auto_update: true,
            auto_install_updates: true,
            search_results_enabled: false,
            results_apps: true,
            results_files: true,
            results_settings: true,
            results_web: true,
            hotkey_enabled: true,
            hotkey_str: "Ctrl+Alt+Space".to_string(),
            calc_enabled: true,
            starter_completed: false,
            ui_theme: UiTheme::Dark,
            ui_scale: 1.0,
            high_contrast: false,
            reduced_motion: false,
            focus_ring_bold: false,
            large_targets: false,
        }
    }
}

impl Settings {
    fn active_placeholder(&self) -> &str {
        if self.use_custom_label {
            let t = self.custom_label.trim();
            if !t.is_empty() {
                return t;
            }
        }
        self.engine.placeholder()
    }
    fn colors(&self) -> (u32, u32, u32, u32) {
        match self.theme_preset {
            ThemePreset::DarkCharcoal => (rgb(28, 28, 30), rgb(242, 242, 247), rgb(152, 152, 159), rgb(68, 68, 72)),
            ThemePreset::MidnightOled => (rgb(6, 6, 8), rgb(245, 245, 248), rgb(138, 138, 146), rgb(44, 44, 48)),
            ThemePreset::FrostedSlate => (rgb(44, 48, 58), rgb(244, 246, 252), rgb(172, 178, 192), rgb(92, 98, 114)),
            ThemePreset::Light => (rgb(246, 246, 248), rgb(24, 24, 28), rgb(118, 118, 126), rgb(206, 206, 214)),
            ThemePreset::Custom => (self.custom_bg, self.custom_text, self.custom_hint, self.custom_border),
        }
    }
    fn clamp_all(&mut self) {
        self.opacity = self.opacity.clamp(80, 255);
        self.width = self.width.clamp(220.0, 680.0);
        self.height = self.height.clamp(36.0, 80.0);
        self.corner_radius = self.corner_radius.clamp(0.0, self.height * 0.5);
        self.font_size = self.font_size.clamp(11.0, 24.0);
        self.padding_x = self.padding_x.clamp(8.0, 32.0);
        self.border_width = self.border_width.clamp(0.5, 3.0);
        self.sleep_after_secs = self.sleep_after_secs.clamp(5, 120);
        self.anim_speed = self.anim_speed.clamp(0.4, 2.2);
        self.typing_bar_thickness = self.typing_bar_thickness.clamp(1.0, 5.0);
        self.typing_glow_intensity = self.typing_glow_intensity.clamp(0.0, 1.0);
        self.blur_intensity = self.blur_intensity.clamp(0.0, 1.0);
        self.idle_opacity_mult = self.idle_opacity_mult.clamp(0.25, 1.0);
        self.ui_scale = if self.ui_scale.is_finite() { self.ui_scale.clamp(0.85, 1.75) } else { 1.0 };
        if self.pos_dpi_scale <= 0.1 || !self.pos_dpi_scale.is_finite() {
            self.pos_dpi_scale = 1.0;
        }
    }
    /// Derived effective blur state so degenerate 0% intensity or High Contrast behaves identically to blur OFF.
    #[inline]
    fn effective_blur(&self) -> bool {
        !self.high_contrast && self.blur_enabled && self.blur_intensity.is_finite() && self.blur_intensity > 0.01
    }
    #[inline]
    fn effective_animations(&self) -> bool {
        self.animations_enabled && !self.reduced_motion
    }
    fn is_ui_light(&self) -> bool {
        resolve_ui_is_light(self.ui_theme)
    }
    fn ui_palette(&self) -> UiPalette {
        UiPalette::for_mode(self.is_ui_light(), self.high_contrast, self.accent_color)
    }
}

// ---------- Ultra-Light Config Store (searchify.cfg + one-time settings.json import) ----------

fn exe_dir() -> PathBuf {
    std::env::current_exe()
        .ok()
        .and_then(|p| p.parent().map(|d| d.to_path_buf()))
        .unwrap_or_else(|| PathBuf::from("."))
}
fn config_path() -> PathBuf {
    exe_dir().join("searchify.cfg")
}
fn legacy_json_path() -> PathBuf {
    exe_dir().join("settings.json")
}
fn log_path() -> PathBuf {
    exe_dir().join("searchify.log")
}
fn log_diag(msg: &str) {
    let p = log_path();
    let truncate = fs::metadata(&p).map(|m| m.len() > 65_536).unwrap_or(false);
    let mut opts = fs::OpenOptions::new();
    opts.create(true).write(true);
    if truncate {
        opts.truncate(true);
    } else {
        opts.append(true);
    }
    if let Ok(mut f) = opts.open(&p) {
        let secs = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_secs())
            .unwrap_or(0);
        let _ = writeln!(f, "[{}] {}", secs, msg);
    }
}

fn parse_bool(v: &str) -> bool {
    matches!(v.trim(), "1" | "true" | "True" | "TRUE")
}
fn parse_hex_rgb(v: &str) -> Option<u32> {
    let t = v.trim().trim_start_matches('#');
    if t.len() == 6 {
        u32::from_str_radix(t, 16).ok()
    } else {
        None
    }
}
fn fmt_hex_rgb(c: u32) -> String {
    format!("{:02X}{:02X}{:02X}", rr(c), gg(c), bb(c))
}

fn parse_bool_strict(v: &str) -> Option<bool> {
    match v.trim().to_ascii_lowercase().as_str() {
        "1" | "true" | "yes" => Some(true),
        "0" | "false" | "no" => Some(false),
        _ => None,
    }
}

fn config_file_stamp() -> Option<(u64, u64)> {
    let meta = fs::metadata(config_path()).ok()?;
    let len = meta.len();
    let mtime = meta
        .modified()
        .ok()
        .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
        .map(|d| d.as_secs().wrapping_mul(1_000_000_000).wrapping_add(d.subsec_nanos() as u64))
        .unwrap_or(0);
    Some((mtime, len))
}

static LAST_SAVED_CFG_STAMP: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
static LAST_CFG_WARNINGS: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);

fn pack_stamp(s: Option<(u64, u64)>) -> u64 {
    match s {
        Some((t, l)) => t ^ l.rotate_left(17),
        None => 0,
    }
}

fn apply_kv_validated(s: &mut Settings, k: &str, v: &str, line_no: usize, warnings: &mut Vec<String>) {
    let vt = v.trim();
    macro_rules! warn_cfg {
        ($($arg:tt)*) => {
            warnings.push(format!("config line {} ({}): {}", line_no, k, format!($($arg)*)))
        };
    }
    macro_rules! parse_b {
        ($cur:expr) => {{
            if let Some(b) = parse_bool_strict(vt) {
                $cur = b;
            } else {
                warn_cfg!("invalid bool '{}', keeping default {}", vt, $cur);
            }
        }};
    }
    macro_rules! parse_f {
        ($cur:expr, $lo:expr, $hi:expr) => {{
            match vt.parse::<f32>() {
                Ok(x) if x.is_finite() => {
                    let c = x.clamp($lo, $hi);
                    if (c - x).abs() > 0.0001 {
                        warn_cfg!("value {} out of range [{}..{}], clamped to {}", x, $lo, $hi, c);
                    }
                    $cur = c;
                }
                _ => {
                    warn_cfg!("invalid float '{}', keeping default {}", vt, $cur);
                }
            }
        }};
    }
    macro_rules! parse_u {
        ($cur:expr, $ty:ty, $lo:expr, $hi:expr) => {{
            match vt.parse::<$ty>() {
                Ok(x) => {
                    let c = x.clamp($lo, $hi);
                    if c != x {
                        warn_cfg!("value {} out of range [{}..{}], clamped to {}", x, $lo, $hi, c);
                    }
                    $cur = c;
                }
                _ => {
                    warn_cfg!("invalid integer '{}', keeping default {}", vt, $cur);
                }
            }
        }};
    }
    macro_rules! parse_hex {
        ($cur:expr) => {{
            if let Some(c) = parse_hex_rgb(vt) {
                $cur = c;
            } else {
                warn_cfg!("invalid hex RGB '{}', keeping #{}", vt, fmt_hex_rgb($cur));
            }
        }};
    }
    macro_rules! parse_enum {
        ($valid:expr, $fallback:expr, $dst:expr, $conv:expr) => {{
            let low = vt.to_ascii_lowercase();
            if !$valid.iter().any(|&id| id == low) {
                warn_cfg!("unknown enum value '{}', falling back to '{}'", vt, $fallback);
            }
            $dst = $conv(vt);
        }};
    }

    match k {
        "engine" => {
            let valid = ["duckduckgo", "duckduckgo_noai", "duckduckgonoai", "google", "brave", "startpage", "custom"];
            parse_enum!(valid, "duckduckgo", s.engine, SearchEngine::from_id);
        }
        "custom_engine_url" => s.custom_engine_url = v.replace(['\r', '\n'], ""),
        "use_custom_label" => parse_b!(s.use_custom_label),
        "custom_label" => s.custom_label = v.replace(['\r', '\n'], ""),
        "appearance_style" => {
            let valid = ["classic", "liquid_glass", "liquidglass", "glass"];
            parse_enum!(valid, "classic", s.appearance_style, AppearanceStyle::from_id);
        }
        "blur_enabled" => parse_b!(s.blur_enabled),
        "blur_intensity" => parse_f!(s.blur_intensity, 0.0, 1.0),
        "theme_preset" => {
            let valid = ["dark_charcoal", "midnight_oled", "midnightoled", "frosted_slate", "frostedslate", "light", "custom"];
            parse_enum!(valid, "dark_charcoal", s.theme_preset, ThemePreset::from_id);
        }
        "custom_bg" => parse_hex!(s.custom_bg),
        "custom_text" => parse_hex!(s.custom_text),
        "custom_hint" => parse_hex!(s.custom_hint),
        "custom_border" => parse_hex!(s.custom_border),
        "accent_color" => parse_hex!(s.accent_color),
        "tint_icons_accent" => parse_b!(s.tint_icons_accent),
        "text_align" => match vt.to_ascii_lowercase().as_str() {
            "center" => s.text_align = TextAlign::Center,
            "left" => s.text_align = TextAlign::Left,
            _ => {
                warn_cfg!("unknown text_align '{}', falling back to 'left'", vt);
                s.text_align = TextAlign::Left;
            }
        },
        "font_choice" => match vt.to_ascii_lowercase().as_str() {
            "mono" => s.font_choice = FontChoice::Mono,
            "sans" => s.font_choice = FontChoice::Sans,
            _ => {
                warn_cfg!("unknown font_choice '{}', falling back to 'sans'", vt);
                s.font_choice = FontChoice::Sans;
            }
        },
        "show_clear_button" => parse_b!(s.show_clear_button),
        "show_enter_hint" => parse_b!(s.show_enter_hint),
        "idle_opacity_mult" => parse_f!(s.idle_opacity_mult, 0.25, 1.0),
        "opacity" => parse_u!(s.opacity, u8, 80, 255),
        "corner_radius" => parse_f!(s.corner_radius, 0.0, 40.0),
        "width" => parse_f!(s.width, 220.0, 680.0),
        "height" => parse_f!(s.height, 36.0, 80.0),
        "font_size" => parse_f!(s.font_size, 11.0, 24.0),
        "padding_x" => parse_f!(s.padding_x, 8.0, 32.0),
        "show_border" => parse_b!(s.show_border),
        "border_width" => parse_f!(s.border_width, 0.5, 3.0),
        "show_search_icon" => parse_b!(s.show_search_icon),
        "show_submit_arrow" => parse_b!(s.show_submit_arrow),
        "animations_enabled" => parse_b!(s.animations_enabled),
        "anim_style" => {
            let valid = ["fluid", "bouncy", "snappy", "off", "none"];
            parse_enum!(valid, "fluid", s.anim_style, AnimStyle::from_id);
        }
        "anim_speed" => parse_f!(s.anim_speed, 0.4, 2.2),
        "hover_glow" => parse_b!(s.hover_glow),
        "focus_glow" => parse_b!(s.focus_glow),
        "submit_bounce" => parse_b!(s.submit_bounce),
        "icon_animations" => parse_b!(s.icon_animations),
        "typing_anim_enabled" => parse_b!(s.typing_anim_enabled),
        "typing_anim_style" => {
            let valid = ["wave_pulse", "keystroke_spark", "keystrokespark", "smooth_caret", "smoothcaret", "combined"];
            parse_enum!(valid, "wave_pulse", s.typing_anim_style, TypingAnimStyle::from_id);
        }
        "typing_bar_pos" => {
            let valid = ["bottom", "top", "border", "fullborder", "full_border"];
            parse_enum!(valid, "bottom", s.typing_bar_pos, TypingBarPos::from_id);
        }
        "typing_anim_color" => parse_hex!(s.typing_anim_color),
        "typing_bar_thickness" => parse_f!(s.typing_bar_thickness, 1.0, 5.0),
        "typing_glow_intensity" => parse_f!(s.typing_glow_intensity, 0.0, 1.0),
        "window_layer" => {
            let valid = ["desktop_only", "normal", "always_on_top", "alwaysontop"];
            parse_enum!(valid, "desktop_only", s.window_layer, WindowLayer::from_id);
        }
        "keep_visible_win_d" => parse_b!(s.keep_visible_win_d),
        "locked" => parse_b!(s.locked),
        "remember_position" => parse_b!(s.remember_position),
        "show_in_taskbar" => parse_b!(s.show_in_taskbar),
        "pos_x" => {
            if vt.is_empty() {
                s.pos_x = None;
            } else if let Ok(x) = vt.parse::<i32>() {
                s.pos_x = Some(x);
            } else {
                warn_cfg!("invalid pos_x '{}', ignoring", vt);
            }
        }
        "pos_y" => {
            if vt.is_empty() {
                s.pos_y = None;
            } else if let Ok(y) = vt.parse::<i32>() {
                s.pos_y = Some(y);
            } else {
                warn_cfg!("invalid pos_y '{}', ignoring", vt);
            }
        }
        "pos_dpi_scale" => parse_f!(s.pos_dpi_scale, 0.5, 4.0),
        "launch_at_login" => parse_b!(s.launch_at_login),
        "desktop_shortcut" => parse_b!(s.desktop_shortcut),
        "fast_startup" => parse_b!(s.fast_startup),
        "admin_startup_priority" => parse_b!(s.admin_startup_priority),
        "high_priority" => parse_b!(s.high_priority),
        "sleep_when_idle" => parse_b!(s.sleep_when_idle),
        "sleep_after_secs" => parse_u!(s.sleep_after_secs, u32, 5, 120),
        "clear_after_search" => parse_b!(s.clear_after_search),
        "refocus_after_search" => parse_b!(s.refocus_after_search),
        "open_direct_urls" => parse_b!(s.open_direct_urls),
        "auto_update" => parse_b!(s.auto_update),
        "auto_install_updates" => parse_b!(s.auto_install_updates),
        "search_results_enabled" => parse_b!(s.search_results_enabled),
        "results_apps" => parse_b!(s.results_apps),
        "results_files" => parse_b!(s.results_files),
        "results_settings" => parse_b!(s.results_settings),
        "results_web" => parse_b!(s.results_web),
        "hotkey_enabled" => parse_b!(s.hotkey_enabled),
        "hotkey" => {
            let clean = vt.replace(['\r', '\n'], "");
            if hotkey::HotkeyCombo::parse(&clean).is_some() {
                s.hotkey_str = clean;
            } else {
                warn_cfg!("invalid hotkey '{}', keeping '{}'", vt, s.hotkey_str);
            }
        }
        "calc_enabled" => parse_b!(s.calc_enabled),
        "starter_completed" => parse_b!(s.starter_completed),
        "ui_theme" => {
            let valid = ["dark", "light", "system", "auto"];
            parse_enum!(valid, "dark", s.ui_theme, UiTheme::from_id);
        }
        "ui_scale" => parse_f!(s.ui_scale, 0.85, 1.75),
        "high_contrast" => parse_b!(s.high_contrast),
        "reduced_motion" => parse_b!(s.reduced_motion),
        "focus_ring_bold" => parse_b!(s.focus_ring_bold),
        "large_targets" => parse_b!(s.large_targets),
        other => {
            warn_cfg!("unknown key '{}' ignored", other);
        }
    }
}

fn apply_kv(s: &mut Settings, k: &str, v: &str) {
    let mut ignored = Vec::new();
    apply_kv_validated(s, k, v, 0, &mut ignored);
}

fn parse_settings_validated(text: &str) -> (Settings, Vec<String>) {
    let mut s = Settings::default();
    let mut warnings = Vec::new();
    for (idx, raw_line) in text.lines().enumerate() {
        let line_no = idx + 1;
        let line = raw_line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        if let Some((k, v)) = line.split_once('=') {
            let key = k.trim();
            if key.is_empty() {
                warnings.push(format!("config line {}: empty key ignored", line_no));
            } else {
                apply_kv_validated(&mut s, key, v, line_no, &mut warnings);
            }
        } else {
            warnings.push(format!("config line {}: missing '=' separator, ignored", line_no));
        }
    }
    let max_r = s.height * 0.5;
    if s.corner_radius > max_r {
        warnings.push(format!(
            "config clamp (corner_radius): {:.1} exceeds height/2 ({:.1}), clamped",
            s.corner_radius, max_r
        ));
    }
    // Upgrade safety: if an existing config file has >2 keys (not a bare installer stub) and omits
    // starter_completed, mark it completed so existing users are never ambushed on update.
    let has_starter_key = text.lines().any(|l| l.trim_start().starts_with("starter_completed="));
    let key_count = text.lines().filter(|l| {
        let t = l.trim();
        !t.is_empty() && !t.starts_with('#') && t.contains('=')
    }).count();
    if !has_starter_key && key_count > 3 {
        s.starter_completed = true;
    }
    s.clamp_all();
    (s, warnings)
}

fn json_find_raw<'a>(json: &'a str, key: &str) -> Option<&'a str> {
    let needle = format!("\"{}\"", key);
    let idx = json.find(&needle)?;
    let after = json[idx + needle.len()..].trim_start();
    let rest = after.strip_prefix(':')?.trim_start();
    Some(rest)
}
fn json_str_val(json: &str, key: &str) -> Option<String> {
    let rest = json_find_raw(json, key)?;
    let rest = rest.strip_prefix('"')?;
    let mut out = String::new();
    let mut chars = rest.chars();
    while let Some(c) = chars.next() {
        if c == '"' {
            return Some(out);
        } else if c == '\\' {
            if let Some(n) = chars.next() {
                match n {
                    'n' => out.push('\n'),
                    'r' => out.push('\r'),
                    't' => out.push('\t'),
                    _ => out.push(n),
                }
            }
        } else {
            out.push(c);
        }
    }
    None
}
fn json_num_or_bool(json: &str, key: &str) -> Option<String> {
    let rest = json_find_raw(json, key)?;
    if rest.starts_with("null") {
        return None;
    }
    let end = rest.find(|c: char| matches!(c, ',' | '}' | ']' | '\n' | '\r' | ' ')).unwrap_or(rest.len());
    let tok = rest[..end].trim();
    if tok.is_empty() { None } else { Some(tok.to_string()) }
}
fn json_rgb_arr(json: &str, key: &str) -> Option<u32> {
    let rest = json_find_raw(json, key)?.strip_prefix('[')?;
    let end = rest.find(']')?;
    let mut it = rest[..end].split(',').filter_map(|p| p.trim().parse::<u8>().ok());
    Some(rgb(it.next()?, it.next()?, it.next()?))
}

fn migrate_legacy_json(path: &Path) -> Option<Settings> {
    let text = fs::read_to_string(path).ok()?;
    let mut s = Settings::default();
    for k in [
        "engine", "custom_engine_url", "custom_label", "theme_preset",
        "text_align", "font_choice", "anim_style", "typing_anim_style",
        "typing_bar_pos", "window_layer",
    ] {
        if let Some(v) = json_str_val(&text, k) {
            apply_kv(&mut s, k, &v);
        }
    }
    for k in [
        "use_custom_label", "tint_icons_accent", "show_clear_button", "show_enter_hint",
        "idle_opacity_mult", "opacity", "corner_radius", "width", "height", "font_size",
        "padding_x", "show_border", "border_width", "show_search_icon", "show_submit_arrow",
        "animations_enabled", "anim_speed", "hover_glow", "focus_glow", "submit_bounce",
        "icon_animations", "typing_anim_enabled", "typing_bar_thickness", "typing_glow_intensity",
        "keep_visible_win_d", "locked", "remember_position", "show_in_taskbar",
        "pos_x", "pos_y", "pos_dpi_scale", "launch_at_login", "fast_startup",
        "admin_startup_priority", "high_priority", "sleep_when_idle", "sleep_after_secs",
        "clear_after_search", "refocus_after_search", "open_direct_urls",
        "auto_update", "auto_install_updates",
    ] {
        if let Some(v) = json_num_or_bool(&text, k) {
            apply_kv(&mut s, k, &v);
        }
    }
    for (k, dst) in [
        ("custom_bg", &mut s.custom_bg),
        ("custom_text", &mut s.custom_text),
        ("custom_hint", &mut s.custom_hint),
        ("custom_border", &mut s.custom_border),
        ("accent_color", &mut s.accent_color),
        ("typing_anim_color", &mut s.typing_anim_color),
    ] {
        if let Some(c) = json_rgb_arr(&text, k) {
            *dst = c;
        }
    }
    s.clamp_all();
    Some(s)
}

fn load_settings() -> Settings {
    let cfg = config_path();
    if let Ok(text) = fs::read_to_string(&cfg) {
        let (s, warnings) = parse_settings_validated(&text);
        LAST_CFG_WARNINGS.store(warnings.len(), Ordering::Relaxed);
        for w in &warnings {
            log_diag(w);
        }
        LAST_SAVED_CFG_STAMP.store(pack_stamp(config_file_stamp()), Ordering::Relaxed);
        return s;
    }
    let legacy = legacy_json_path();
    if legacy.exists() {
        if let Some(s) = migrate_legacy_json(&legacy) {
            save_settings(&s);
            return s;
        }
    }
    LAST_SAVED_CFG_STAMP.store(pack_stamp(config_file_stamp()), Ordering::Relaxed);
    Settings::default()
}

fn save_settings(s: &Settings) {
    let b = |x: bool| if x { '1' } else { '0' };
    let mut out = String::with_capacity(768);
    let _ = std::fmt::Write::write_fmt(
        &mut out,
        format_args!(
            "engine={}\ncustom_engine_url={}\nuse_custom_label={}\ncustom_label={}\n\
appearance_style={}\nblur_enabled={}\nblur_intensity={:.2}\n\
theme_preset={}\ncustom_bg={}\ncustom_text={}\ncustom_hint={}\ncustom_border={}\n\
accent_color={}\ntint_icons_accent={}\ntext_align={}\nfont_choice={}\n\
show_clear_button={}\nshow_enter_hint={}\nidle_opacity_mult={:.2}\n\
opacity={}\ncorner_radius={:.1}\nwidth={:.0}\nheight={:.0}\nfont_size={:.1}\npadding_x={:.0}\n\
show_border={}\nborder_width={:.1}\nshow_search_icon={}\nshow_submit_arrow={}\n\
animations_enabled={}\nanim_style={}\nanim_speed={:.2}\nhover_glow={}\nfocus_glow={}\n\
submit_bounce={}\nicon_animations={}\ntyping_anim_enabled={}\ntyping_anim_style={}\n\
typing_bar_pos={}\ntyping_anim_color={}\ntyping_bar_thickness={:.1}\ntyping_glow_intensity={:.2}\n\
window_layer={}\nkeep_visible_win_d={}\nlocked={}\nremember_position={}\nshow_in_taskbar={}\n\
pos_x={}\npos_y={}\npos_dpi_scale={:.3}\n\
launch_at_login={}\ndesktop_shortcut={}\nfast_startup={}\nadmin_startup_priority={}\nhigh_priority={}\n\
sleep_when_idle={}\nsleep_after_secs={}\n\
clear_after_search={}\nrefocus_after_search={}\nopen_direct_urls={}\n\
auto_update={}\nauto_install_updates={}\n\
search_results_enabled={}\nresults_apps={}\nresults_files={}\nresults_settings={}\nresults_web={}\n\
hotkey_enabled={}\nhotkey={}\ncalc_enabled={}\n\
starter_completed={}\nui_theme={}\nui_scale={:.2}\n\
high_contrast={}\nreduced_motion={}\nfocus_ring_bold={}\nlarge_targets={}\n",
            s.engine.id(),
            s.custom_engine_url.replace(['\r', '\n'], ""),
            b(s.use_custom_label),
            s.custom_label.replace(['\r', '\n'], ""),
            s.appearance_style.id(),
            b(s.blur_enabled),
            s.blur_intensity,
            s.theme_preset.id(),
            fmt_hex_rgb(s.custom_bg),
            fmt_hex_rgb(s.custom_text),
            fmt_hex_rgb(s.custom_hint),
            fmt_hex_rgb(s.custom_border),
            fmt_hex_rgb(s.accent_color),
            b(s.tint_icons_accent),
            if s.text_align == TextAlign::Center { "center" } else { "left" },
            if s.font_choice == FontChoice::Mono { "mono" } else { "sans" },
            b(s.show_clear_button),
            b(s.show_enter_hint),
            s.idle_opacity_mult,
            s.opacity,
            s.corner_radius,
            s.width,
            s.height,
            s.font_size,
            s.padding_x,
            b(s.show_border),
            s.border_width,
            b(s.show_search_icon),
            b(s.show_submit_arrow),
            b(s.animations_enabled),
            s.anim_style.id(),
            s.anim_speed,
            b(s.hover_glow),
            b(s.focus_glow),
            b(s.submit_bounce),
            b(s.icon_animations),
            b(s.typing_anim_enabled),
            s.typing_anim_style.id(),
            s.typing_bar_pos.id(),
            fmt_hex_rgb(s.typing_anim_color),
            s.typing_bar_thickness,
            s.typing_glow_intensity,
            s.window_layer.id(),
            b(s.keep_visible_win_d),
            b(s.locked),
            b(s.remember_position),
            b(s.show_in_taskbar),
            s.pos_x.map(|v| v.to_string()).unwrap_or_default(),
            s.pos_y.map(|v| v.to_string()).unwrap_or_default(),
            s.pos_dpi_scale,
            b(s.launch_at_login),
            b(s.desktop_shortcut),
            b(s.fast_startup),
            b(s.admin_startup_priority),
            b(s.high_priority),
            b(s.sleep_when_idle),
            s.sleep_after_secs,
            b(s.clear_after_search),
            b(s.refocus_after_search),
            b(s.open_direct_urls),
            b(s.auto_update),
            b(s.auto_install_updates),
            b(s.search_results_enabled),
            b(s.results_apps),
            b(s.results_files),
            b(s.results_settings),
            b(s.results_web),
            b(s.hotkey_enabled),
            s.hotkey_str.replace(['\r', '\n'], ""),
            b(s.calc_enabled),
            b(s.starter_completed),
            s.ui_theme.id(),
            s.ui_scale,
            b(s.high_contrast),
            b(s.reduced_motion),
            b(s.focus_ring_bold),
            b(s.large_targets),
        ),
    );
    let _ = fs::write(config_path(), out);
    LAST_SAVED_CFG_STAMP.store(pack_stamp(config_file_stamp()), Ordering::Relaxed);
}

// ---------- Lightweight Spring Physics ----------

#[derive(Clone, Copy)]
struct Spring {
    value: f32,
    vel: f32,
}
impl Spring {
    const fn new(v: f32) -> Self {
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
            AnimStyle::Off => {
                self.value = target;
                self.vel = 0.0;
                false
            }
            AnimStyle::Snappy => {
                self.value += (target - self.value) * (1.0 - (-28.0 * dt).exp());
                self.vel = 0.0;
                if (target - self.value).abs() < 0.002 {
                    self.value = target;
                    false
                } else {
                    true
                }
            }
            AnimStyle::Fluid => {
                self.value += (target - self.value) * (1.0 - (-14.0 * dt).exp());
                self.vel = 0.0;
                if (target - self.value).abs() < 0.002 {
                    self.value = target;
                    false
                } else {
                    true
                }
            }
            AnimStyle::Bouncy => {
                let accel = (target - self.value) * 240.0 - self.vel * 15.5;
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

// ---------- Startup Manager (Real HKLM/HKCU Run Keys) ----------

mod win_startup {
    use super::*;

    const RUN_KEY: &str = "Software\\Microsoft\\Windows\\CurrentVersion\\Run";
    const APPROVED_KEY: &str = "Software\\Microsoft\\Windows\\CurrentVersion\\Explorer\\StartupApproved\\Run";
    const SERIALIZE_KEY: &str = "Software\\Microsoft\\Windows\\CurrentVersion\\Explorer\\Serialize";

    fn disable_delay(root: HKEY) -> bool {
        let sub = to_wide(SERIALIZE_KEY);
        let mut hkey: HKEY = 0;
        let ok = unsafe {
            RegCreateKeyExW(root, sub.as_ptr(), 0, null(), REG_OPTION_NON_VOLATILE, KEY_SET_VALUE | KEY_WOW64_64KEY, null(), &mut hkey, null_mut()) == 0
        };
        if !ok {
            return false;
        }
        let zero: u32 = 0;
        let n1 = to_wide("StartupDelayInMSec");
        let n2 = to_wide("WaitForIdleState");
        unsafe {
            let r1 = RegSetValueExW(hkey, n1.as_ptr(), 0, REG_DWORD, &zero as *const u32 as *const u8, 4);
            let _ = RegSetValueExW(hkey, n2.as_ptr(), 0, REG_DWORD, &zero as *const u32 as *const u8, 4);
            RegCloseKey(hkey);
            r1 == 0
        }
    }

    fn set_run_key(root: HKEY, exe_path: &str) -> bool {
        let sub = to_wide(RUN_KEY);
        let mut hkey: HKEY = 0;
        if unsafe { RegOpenKeyExW(root, sub.as_ptr(), 0, KEY_SET_VALUE | KEY_WOW64_64KEY, &mut hkey) } != 0 {
            return false;
        }
        let name = to_wide(STARTUP_REG_VALUE);
        let val = to_wide(&format!("\"{}\"", exe_path));
        let ok = unsafe {
            let r = RegSetValueExW(hkey, name.as_ptr(), 0, REG_SZ, val.as_ptr() as *const u8, (val.len() * 2) as u32);
            RegCloseKey(hkey);
            r == 0
        };
        ok
    }

    fn remove_val(root: HKEY, key_path: &str, name: &str) {
        let sub = to_wide(key_path);
        let mut hkey: HKEY = 0;
        if unsafe { RegOpenKeyExW(root, sub.as_ptr(), 0, KEY_SET_VALUE | KEY_WOW64_64KEY, &mut hkey) } == 0 {
            let vn = to_wide(name);
            unsafe {
                let _ = RegDeleteValueW(hkey, vn.as_ptr());
                RegCloseKey(hkey);
            }
        }
    }

    fn delete_task(name: &str) {
        let mut cmd = Command::new("schtasks");
        cmd.args(["/Delete", "/TN", name, "/F"])
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null());
        #[cfg(windows)]
        cmd.creation_flags(CREATE_NO_WINDOW);
        if let Err(e) = cmd.status() {
            log_diag(&format!("schtasks delete '{}' skipped/failed: {}", name, e));
        }
    }

    pub fn remove_all_run_values() {
        remove_val(HKEY_CURRENT_USER, RUN_KEY, OLD_STARTUP_NAME);
        remove_val(HKEY_LOCAL_MACHINE, RUN_KEY, OLD_STARTUP_NAME);
        remove_val(HKEY_CURRENT_USER, RUN_KEY, STARTUP_REG_VALUE);
        remove_val(HKEY_CURRENT_USER, APPROVED_KEY, STARTUP_REG_VALUE);
        remove_val(HKEY_LOCAL_MACHINE, RUN_KEY, STARTUP_REG_VALUE);
        remove_val(HKEY_LOCAL_MACHINE, APPROVED_KEY, STARTUP_REG_VALUE);
        delete_task(OLD_STARTUP_NAME);
        delete_task(STARTUP_TASK_NAME);
    }

    pub fn apply(enabled: bool, fast_startup: bool, admin_priority: bool) -> (bool, String) {
        remove_val(HKEY_CURRENT_USER, RUN_KEY, OLD_STARTUP_NAME);
        remove_val(HKEY_LOCAL_MACHINE, RUN_KEY, OLD_STARTUP_NAME);
        delete_task(OLD_STARTUP_NAME);
        delete_task(STARTUP_TASK_NAME);

        if !enabled {
            remove_val(HKEY_CURRENT_USER, RUN_KEY, STARTUP_REG_VALUE);
            remove_val(HKEY_CURRENT_USER, APPROVED_KEY, STARTUP_REG_VALUE);
            remove_val(HKEY_LOCAL_MACHINE, RUN_KEY, STARTUP_REG_VALUE);
            remove_val(HKEY_LOCAL_MACHINE, APPROVED_KEY, STARTUP_REG_VALUE);
            return (true, "Startup launch disabled.".to_string());
        }

        let installed = installer::installed_exe_path();
        let exe = if installed.is_file() {
            installed.to_string_lossy().to_string()
        } else {
            match std::env::current_exe() {
                Ok(p) => p.to_string_lossy().to_string(),
                Err(_) => return (false, "Failed to find Searchify.exe path.".to_string()),
            }
        };

        if admin_priority {
            let _ = disable_delay(HKEY_LOCAL_MACHINE);
            let _ = disable_delay(HKEY_CURRENT_USER);
            if set_run_key(HKEY_LOCAL_MACHINE, &exe) {
                remove_val(HKEY_LOCAL_MACHINE, APPROVED_KEY, STARTUP_REG_VALUE);
                remove_val(HKEY_CURRENT_USER, RUN_KEY, STARTUP_REG_VALUE);
                (true, "Enabled via HKLM Run (launches before user apps).".to_string())
            } else {
                (false, "Needs administrator access: right-click searchify.exe and run as administrator once.".to_string())
            }
        } else if fast_startup {
            remove_val(HKEY_LOCAL_MACHINE, RUN_KEY, STARTUP_REG_VALUE);
            let _ = disable_delay(HKEY_CURRENT_USER);
            if set_run_key(HKEY_CURRENT_USER, &exe) {
                remove_val(HKEY_CURRENT_USER, APPROVED_KEY, STARTUP_REG_VALUE);
                (true, "Fast startup enabled (HKCU Run + zero Explorer delay).".to_string())
            } else {
                (false, "Failed to write HKCU Run startup entry.".to_string())
            }
        } else {
            remove_val(HKEY_LOCAL_MACHINE, RUN_KEY, STARTUP_REG_VALUE);
            if set_run_key(HKEY_CURRENT_USER, &exe) {
                remove_val(HKEY_CURRENT_USER, APPROVED_KEY, STARTUP_REG_VALUE);
                (true, "Startup enabled via HKCU Run.".to_string())
            } else {
                (false, "Failed to write HKCU Run startup entry.".to_string())
            }
        }
    }
}

// ---------- Zero-Dep Auto-Updater (curl.exe + kercix1/searchify) ----------

// ---------- Diagnostics & Bug Report Bundle (--diag & Settings button) ----------

mod diagnostics {
    use super::*;

    #[repr(C)]
    struct OSVERSIONINFOW {
        dw_os_version_info_size: u32,
        dw_major_version: u32,
        dw_minor_version: u32,
        dw_build_number: u32,
        dw_platform_id: u32,
        sz_csd_version: [u16; 128],
    }

    #[repr(C)]
    struct MONITORINFO {
        cb_size: u32,
        rc_monitor: RECT,
        rc_work: RECT,
        dw_flags: u32,
    }

    #[link(name = "dwmapi")]
    extern "system" {
        fn DwmIsCompositionEnabled(pf_enabled: *mut i32) -> i32;
        fn DwmGetWindowAttribute(
            hwnd: HWND,
            dwattribute: u32,
            pvattribute: *mut c_void,
            cbattribute: u32,
        ) -> i32;
    }

    #[link(name = "user32")]
    extern "system" {
        fn EnumDisplayMonitors(
            hdc: HDC,
            lprc_clip: *const RECT,
            lpfn_enum: extern "system" fn(isize, HDC, *mut RECT, LPARAM) -> i32,
            dw_data: LPARAM,
        ) -> i32;
        fn GetMonitorInfoW(hmonitor: isize, lpmi: *mut MONITORINFO) -> i32;
    }

    type RtlGetVersionFn = unsafe extern "system" fn(*mut OSVERSIONINFOW) -> i32;

    fn nt_windows_build() -> String {
        unsafe {
            let m = LoadLibraryA(b"ntdll.dll\0".as_ptr());
            if m != 0 {
                let p = GetProcAddress(m, b"RtlGetVersion\0".as_ptr());
                if p != 0 {
                    let rtl: RtlGetVersionFn = std::mem::transmute(p);
                    let mut info: OSVERSIONINFOW = zeroed();
                    info.dw_os_version_info_size = size_of::<OSVERSIONINFOW>() as u32;
                    if rtl(&mut info) == 0 {
                        let name = if info.dw_major_version == 10 && info.dw_build_number >= 22000 {
                            "Windows 11"
                        } else if info.dw_major_version == 10 {
                            "Windows 10"
                        } else {
                            "Windows"
                        };
                        return format!(
                            "{} ({}.{} build {}, platform {})",
                            name,
                            info.dw_major_version,
                            info.dw_minor_version,
                            info.dw_build_number,
                            info.dw_platform_id
                        );
                    }
                }
            }
        }
        "unavailable".to_string()
    }

    fn dwm_composition_state() -> (i32, bool) {
        let mut enabled: i32 = 0;
        let hr = unsafe { DwmIsCompositionEnabled(&mut enabled) };
        (hr, enabled != 0)
    }

    fn dwm_get_u32(hwnd: HWND, attr: u32) -> (i32, u32) {
        let mut val: u32 = 0;
        let hr = unsafe { DwmGetWindowAttribute(hwnd, attr, &mut val as *mut u32 as *mut c_void, 4) };
        (hr, val)
    }

    extern "system" fn monitor_enum_cb(hmon: isize, _hdc: HDC, _rc: *mut RECT, lparam: LPARAM) -> i32 {
        unsafe {
            let out = &mut *(lparam as *mut Vec<String>);
            let mut mi: MONITORINFO = zeroed();
            mi.cb_size = size_of::<MONITORINFO>() as u32;
            if GetMonitorInfoW(hmon, &mut mi) != 0 {
                let primary = (mi.dw_flags & 1) != 0;
                out.push(format!(
                    "  monitor[{}]{}: rect=({}, {}, {}, {}) size={}x{} work=({}, {}, {}, {})",
                    out.len(),
                    if primary { " [PRIMARY]" } else { "" },
                    mi.rc_monitor.left,
                    mi.rc_monitor.top,
                    mi.rc_monitor.right,
                    mi.rc_monitor.bottom,
                    mi.rc_monitor.right - mi.rc_monitor.left,
                    mi.rc_monitor.bottom - mi.rc_monitor.top,
                    mi.rc_work.left,
                    mi.rc_work.top,
                    mi.rc_work.right,
                    mi.rc_work.bottom
                ));
            }
        }
        1
    }

    fn enum_monitors_info() -> Vec<String> {
        let mut list: Vec<String> = Vec::new();
        unsafe {
            let _ = EnumDisplayMonitors(0, null(), monitor_enum_cb, &mut list as *mut Vec<String> as LPARAM);
        }
        list
    }

    fn describe_hwnd(label: &str, hwnd: HWND) -> String {
        if hwnd == 0 || unsafe { win32_ext::IsWindow(hwnd) } == 0 {
            return format!("  {}: <none>", label);
        }
        unsafe {
            let style = get_window_long_ptr(hwnd, GWL_STYLE) as u32;
            let ex_style = get_window_long_ptr(hwnd, GWL_EXSTYLE) as u32;
            let vis = win32_ext::IsWindowVisible(hwnd) != 0;
            let iconic = IsIconic(hwnd) != 0;
            let dpi = GetDpiForWindow(hwnd);
            let mut wr = RECT::default();
            let _ = GetWindowRect(hwnd, &mut wr);
            let (hr_ncrp, v_ncrp) = dwm_get_u32(hwnd, 2); // DWMWA_NCRENDERING_POLICY
            let (hr_trans, v_trans) = dwm_get_u32(hwnd, DWMWA_TRANSITIONS_FORCEDISABLED);
            let (hr_peek, v_peek) = dwm_get_u32(hwnd, DWMWA_EXCLUDED_FROM_PEEK);
            let (hr_corner, v_corner) = dwm_get_u32(hwnd, DWMWA_WINDOW_CORNER_PREFERENCE);
            let (hr_border, v_border) = dwm_get_u32(hwnd, DWMWA_BORDER_COLOR);
            format!(
                "  {}: hwnd=0x{:X} vis={} iconic={} dpi={} rect=({},{},{},{}) [{}x{}]\n\
                 \x20   style=0x{:08X} ex_style=0x{:08X}\n\
                 \x20   DWM NCRP=(hr=0x{:08X}, val={}) TRANS=(hr=0x{:08X}, val={}) PEEK=(hr=0x{:08X}, val={}) CORNER=(hr=0x{:08X}, val={}) BORDER=(hr=0x{:08X}, val=0x{:08X})",
                label,
                hwnd,
                vis,
                iconic,
                dpi,
                wr.left,
                wr.top,
                wr.right,
                wr.bottom,
                wr.right - wr.left,
                wr.bottom - wr.top,
                style,
                ex_style,
                hr_ncrp as u32,
                v_ncrp,
                hr_trans as u32,
                v_trans,
                hr_peek as u32,
                v_peek,
                hr_corner as u32,
                v_corner,
                hr_border as u32,
                v_border,
            )
        }
    }

    pub fn build_report(app: Option<&App>, settings: &Settings) -> String {
        let mut out = String::with_capacity(2048);
        let (hr_comp, comp_on) = dwm_composition_state();
        let (bg, tx, hi, br) = settings.colors();
        let exe = std::env::current_exe()
            .map(|p| p.to_string_lossy().to_string())
            .unwrap_or_else(|_| "<unknown>".to_string());
        let cfg_stamp = config_file_stamp()
            .map(|(t, l)| format!("mtime_ns={} bytes={}", t, l))
            .unwrap_or_else(|| "<missing>".to_string());
        let monitors = enum_monitors_info();
        let secs = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_secs())
            .unwrap_or(0);

        let _ = std::fmt::Write::write_fmt(
            &mut out,
            format_args!(
                "=== {} {} ({}) Diagnostic Snapshot ===\n\
timestamp_unix: {}\n\
os: {}\n\
exe: {}\n\
config: {} ({})\n\
config_warnings: {}\n\
log: {}\n\
dwm_composition: enabled={} (hr=0x{:08X})\n\
primary_screen: {}x{}\n\
monitors ({}):\n{}\n\
\n[Active Theme & Blur Config]\n\
  appearance_style: {}\n\
  theme_preset: {}\n\
  colors: bg=#{} text=#{} hint=#{} border=#{} accent=#{}\n\
  blur_enabled: {}\n\
  blur_intensity: {:.2}\n\
  eff_blur (effective): {}\n\
  opacity: {} (idle_mult={:.2})\n\
  size: {:.0}x{:.0} radius={:.1}\n\
  window_layer: {}\n\
  keep_visible_win_d: {}\n\
  show_in_taskbar: {}\n\
  search_results_enabled: {}\n\
  auto_update: {} (auto_install={})\n",
                APP_NAME,
                APP_VERSION_LABEL,
                APP_VERSION,
                secs,
                nt_windows_build(),
                exe,
                config_path().to_string_lossy(),
                cfg_stamp,
                LAST_CFG_WARNINGS.load(Ordering::Relaxed),
                log_path().to_string_lossy(),
                comp_on,
                hr_comp as u32,
                primary_screen_size().0,
                primary_screen_size().1,
                monitors.len(),
                if monitors.is_empty() { "  <none>".to_string() } else { monitors.join("\n") },
                settings.appearance_style.id(),
                settings.theme_preset.id(),
                fmt_hex_rgb(bg),
                fmt_hex_rgb(tx),
                fmt_hex_rgb(hi),
                fmt_hex_rgb(br),
                fmt_hex_rgb(settings.accent_color),
                settings.blur_enabled,
                settings.blur_intensity,
                settings.effective_blur(),
                settings.opacity,
                settings.idle_opacity_mult,
                settings.width,
                settings.height,
                settings.corner_radius,
                settings.window_layer.id(),
                settings.keep_visible_win_d,
                settings.show_in_taskbar,
                settings.search_results_enabled,
                settings.auto_update,
                settings.auto_install_updates,
            ),
        );

        out.push_str("\n[Window & DWM State]\n");
        if let Some(a) = app {
            let _ = std::fmt::Write::write_fmt(
                &mut out,
                format_args!("  widget_dpi: {:.3} settings_dpi: {:.3} menu_dpi: {:.3}\n", a.widget_dpi, a.settings_dpi, a.menu_dpi),
            );
            out.push_str(&describe_hwnd("widget_hwnd", a.widget_hwnd));
            out.push('\n');
            out.push_str(&describe_hwnd("widget_blur_hwnd", a.widget_blur_hwnd));
            out.push('\n');
            out.push_str(&describe_hwnd("menu_hwnd", a.menu_hwnd));
            out.push('\n');
            out.push_str(&describe_hwnd("menu_blur_hwnd", a.menu_blur_hwnd));
            out.push('\n');
            out.push_str(&describe_hwnd("settings_hwnd", a.settings_hwnd));
            out.push('\n');
        } else {
            out.push_str("  <headless --diag invocation: no live GUI windows created>\n");
        }
        out
    }

    pub fn write_report_to(path: &Path, report: &str) -> Result<(), String> {
        fs::write(path, report).map_err(|e| format!("Failed to write diagnostics: {}", e))
    }

    pub fn default_report_path() -> PathBuf {
        exe_dir().join("searchify_diag.txt")
    }
}

// ---------- Pure-Rust SHA-256 (FIPS 180-4, zero external crates) ----------

fn sha256_hex(data: &[u8]) -> String {
    const K: [u32; 64] = [
        0x428a2f98, 0x71374491, 0xb5c0fbcf, 0xe9b5dba5, 0x3956c25b, 0x59f111f1, 0x923f82a4, 0xab1c5ed5,
        0xd807aa98, 0x12835b01, 0x243185be, 0x550c7dc3, 0x72be5d74, 0x80deb1fe, 0x9bdc06a7, 0xc19bf174,
        0xe49b69c1, 0xefbe4786, 0x0fc19dc6, 0x240ca1cc, 0x2de92c6f, 0x4a7484aa, 0x5cb0a9dc, 0x76f988da,
        0x983e5152, 0xa831c66d, 0xb00327c8, 0xbf597fc7, 0xc6e00bf3, 0xd5a79147, 0x06ca6351, 0x14292967,
        0x27b70a85, 0x2e1b2138, 0x4d2c6dfc, 0x53380d13, 0x650a7354, 0x766a0abb, 0x81c2c92e, 0x92722c85,
        0xa2bfe8a1, 0xa81a664b, 0xc24b8b70, 0xc76c51a3, 0xd192e819, 0xd6990624, 0xf40e3585, 0x106aa070,
        0x19a4c116, 0x1e376c08, 0x2748774c, 0x34b0bcb5, 0x391c0cb3, 0x4ed8aa4a, 0x5b9cca4f, 0x682e6ff3,
        0x748f82ee, 0x78a5636f, 0x84c87814, 0x8cc70208, 0x90befffa, 0xa4506ceb, 0xbef9a3f7, 0xc67178f2,
    ];
    let mut h: [u32; 8] = [
        0x6a09e667, 0xbb67ae85, 0x3c6ef372, 0xa54ff53a,
        0x510e527f, 0x9b05688c, 0x1f83d9ab, 0x5be0cd19,
    ];
    let bit_len = (data.len() as u64).wrapping_mul(8);
    let mut msg = Vec::with_capacity(data.len() + 72);
    msg.extend_from_slice(data);
    msg.push(0x80);
    while (msg.len() % 64) != 56 {
        msg.push(0);
    }
    msg.extend_from_slice(&bit_len.to_be_bytes());

    let mut w = [0u32; 64];
    for chunk in msg.chunks_exact(64) {
        for i in 0..16 {
            let o = i * 4;
            w[i] = u32::from_be_bytes([chunk[o], chunk[o + 1], chunk[o + 2], chunk[o + 3]]);
        }
        for i in 16..64 {
            let s0 = w[i - 15].rotate_right(7) ^ w[i - 15].rotate_right(18) ^ (w[i - 15] >> 3);
            let s1 = w[i - 2].rotate_right(17) ^ w[i - 2].rotate_right(19) ^ (w[i - 2] >> 10);
            w[i] = w[i - 16].wrapping_add(s0).wrapping_add(w[i - 7]).wrapping_add(s1);
        }
        let mut a = h[0];
        let mut b = h[1];
        let mut c = h[2];
        let mut d = h[3];
        let mut e = h[4];
        let mut f = h[5];
        let mut g = h[6];
        let mut hh = h[7];
        for i in 0..64 {
            let s1 = e.rotate_right(6) ^ e.rotate_right(11) ^ e.rotate_right(25);
            let ch = (e & f) ^ ((!e) & g);
            let t1 = hh.wrapping_add(s1).wrapping_add(ch).wrapping_add(K[i]).wrapping_add(w[i]);
            let s0 = a.rotate_right(2) ^ a.rotate_right(13) ^ a.rotate_right(22);
            let maj = (a & b) ^ (a & c) ^ (b & c);
            let t2 = s0.wrapping_add(maj);
            hh = g;
            g = f;
            f = e;
            e = d.wrapping_add(t1);
            d = c;
            c = b;
            b = a;
            a = t1.wrapping_add(t2);
        }
        h[0] = h[0].wrapping_add(a);
        h[1] = h[1].wrapping_add(b);
        h[2] = h[2].wrapping_add(c);
        h[3] = h[3].wrapping_add(d);
        h[4] = h[4].wrapping_add(e);
        h[5] = h[5].wrapping_add(f);
        h[6] = h[6].wrapping_add(g);
        h[7] = h[7].wrapping_add(hh);
    }
    let mut hex = String::with_capacity(64);
    for word in h {
        let _ = std::fmt::Write::write_fmt(&mut hex, format_args!("{:08x}", word));
    }
    hex
}

// ---------- Zero-Dep Portable Self-Installer / Updater / Uninstaller ----------

mod installer {
    use super::*;

    pub const MUTEX_NAME: &str = "Local\\Searchify.SingleInstance";
    pub const QUIT_EVENT_NAME: &str = "Local\\Searchify.Quit";
    const UNINSTALL_SUBKEY: &str = "Software\\Microsoft\\Windows\\CurrentVersion\\Uninstall\\Searchify";
    const INSTALLED_EXE_NAME: &str = "Searchify.exe";
    const OLD_EXE_NAME: &str = "Searchify.exe.old";
    const VERSION_FILE_NAME: &str = "version.txt";

    #[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
    pub struct SemVer {
        pub major: u32,
        pub minor: u32,
        pub patch: u32,
    }

    impl SemVer {
        pub fn parse(raw: &str) -> Option<Self> {
            let core = raw
                .trim()
                .trim_start_matches(['v', 'V'])
                .split(['-', '+'])
                .next()
                .unwrap_or("")
                .trim();
            if core.is_empty() {
                return None;
            }
            let mut it = core.split('.');
            let major = it.next()?.parse::<u32>().ok()?;
            let minor = match it.next() {
                Some(p) if !p.is_empty() => p.parse::<u32>().ok()?,
                _ => 0,
            };
            let patch = match it.next() {
                Some(p) if !p.is_empty() => p.parse::<u32>().ok()?,
                _ => 0,
            };
            Some(Self { major, minor, patch })
        }

        pub fn display(self) -> String {
            format!("{}.{}.{}", self.major, self.minor, self.patch)
        }
    }

    pub fn install_dir() -> PathBuf {
        if let Ok(local) = std::env::var("LOCALAPPDATA") {
            let t = local.trim();
            if !t.is_empty() {
                return PathBuf::from(t).join("Programs").join("Searchify");
            }
        }
        exe_dir()
    }

    pub fn installed_exe_path() -> PathBuf {
        install_dir().join(INSTALLED_EXE_NAME)
    }

    pub fn old_exe_path() -> PathBuf {
        install_dir().join(OLD_EXE_NAME)
    }

    pub fn version_file_path() -> PathBuf {
        install_dir().join(VERSION_FILE_NAME)
    }

    pub fn start_menu_shortcut_path() -> Option<PathBuf> {
        let appdata = std::env::var("APPDATA").ok()?;
        let t = appdata.trim();
        if t.is_empty() {
            return None;
        }
        Some(
            PathBuf::from(t)
                .join("Microsoft")
                .join("Windows")
                .join("Start Menu")
                .join("Programs")
                .join("Searchify.lnk"),
        )
    }

    pub fn desktop_shortcut_path() -> Option<PathBuf> {
        let prof = std::env::var("USERPROFILE").ok()?;
        let t = prof.trim();
        if t.is_empty() {
            return None;
        }
        Some(PathBuf::from(t).join("Desktop").join("Searchify.lnk"))
    }

    pub fn self_exe_path() -> Option<PathBuf> {
        let mut cap = 260usize;
        loop {
            let mut buf = vec![0u16; cap];
            let n = unsafe { GetModuleFileNameW(0, buf.as_mut_ptr(), cap as u32) } as usize;
            if n == 0 {
                return std::env::current_exe().ok();
            }
            if n < cap.saturating_sub(1) {
                return Some(PathBuf::from(String::from_utf16_lossy(&buf[..n])));
            }
            if cap >= 32_768 {
                return Some(PathBuf::from(String::from_utf16_lossy(&buf[..n])));
            }
            cap *= 2;
        }
    }

    fn normalize_path_key(p: &Path) -> String {
        let mut s = p.to_string_lossy().replace('/', "\\");
        if let Some(stripped) = s.strip_prefix("\\\\?\\") {
            s = stripped.to_string();
        }
        while s.ends_with('\\') && s.len() > 3 {
            s.pop();
        }
        s.to_lowercase()
    }

    pub fn same_windows_path(a: &Path, b: &Path) -> bool {
        normalize_path_key(a) == normalize_path_key(b)
    }

    pub fn msg_box(title: &str, body: &str, flags: u32) -> i32 {
        let t = to_wide(title);
        let b = to_wide(body);
        unsafe { MessageBoxW(0, b.as_ptr(), t.as_ptr(), flags) }
    }

    /// Holds the named single-instance mutex and the Local\Searchify.Quit event handle.
    pub struct SingleInstanceGuard {
        mutex: HANDLE,
        pub quit_event: HANDLE,
    }

    impl SingleInstanceGuard {
        /// Returns None if another installed instance already owns Local\Searchify.SingleInstance.
        pub fn acquire() -> Option<Self> {
            let mname = to_wide(MUTEX_NAME);
            let mutex = unsafe { CreateMutexW(null(), 1, mname.as_ptr()) };
            if mutex == 0 {
                return None;
            }
            let last_err = unsafe { GetLastError() };
            if last_err == ERROR_ALREADY_EXISTS {
                unsafe {
                    let _ = CloseHandle(mutex);
                }
                return None;
            }
            let ename = to_wide(QUIT_EVENT_NAME);
            let quit_event = unsafe { CreateEventW(null(), 1, 0, ename.as_ptr()) };
            Some(Self { mutex, quit_event })
        }
    }

    impl Drop for SingleInstanceGuard {
        fn drop(&mut self) {
            unsafe {
                if self.quit_event != 0 {
                    let _ = CloseHandle(self.quit_event);
                    self.quit_event = 0;
                }
                if self.mutex != 0 {
                    let _ = ReleaseMutex(self.mutex);
                    let _ = CloseHandle(self.mutex);
                    self.mutex = 0;
                }
            }
        }
    }

    fn terminate_installed_processes(target_exe: &Path) {
        let my_pid = unsafe { GetCurrentProcessId() };
        let snap = unsafe { CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) };
        if snap == 0 || snap == INVALID_HANDLE_VALUE {
            return;
        }
        let mut pe: PROCESSENTRY32W = unsafe { zeroed() };
        pe.dw_size = size_of::<PROCESSENTRY32W>() as u32;
        if unsafe { Process32FirstW(snap, &mut pe) } != 0 {
            loop {
                let pid = pe.th32_process_id;
                if pid != 0 && pid != my_pid {
                    let hproc = unsafe {
                        OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION | PROCESS_TERMINATE | SYNCHRONIZE, 0, pid)
                    };
                    if hproc != 0 {
                        let mut buf = [0u16; 1024];
                        let mut sz = buf.len() as u32;
                        let matched = if unsafe { QueryFullProcessImageNameW(hproc, 0, buf.as_mut_ptr(), &mut sz) } != 0 && sz > 0 {
                            let img = PathBuf::from(String::from_utf16_lossy(&buf[..sz as usize]));
                            same_windows_path(&img, target_exe)
                        } else {
                            false
                        };
                        if matched {
                            unsafe {
                                let _ = TerminateProcess(hproc, 0);
                                let _ = WaitForSingleObject(hproc, 1500);
                            }
                        }
                        unsafe {
                            let _ = CloseHandle(hproc);
                        }
                    }
                }
                if unsafe { Process32NextW(snap, &mut pe) } == 0 {
                    break;
                }
            }
        }
        unsafe {
            let _ = CloseHandle(snap);
        }
    }

    /// Signals Local\Searchify.Quit, waits up to `timeout_ms` for the single-instance mutex
    /// to be released, and falls back to TerminateProcess on our own installed exe if still alive.
    pub fn signal_quit_and_wait(timeout_ms: u32) {
        let ename = to_wide(QUIT_EVENT_NAME);
        let ev = unsafe { OpenEventW(EVENT_MODIFY_STATE, 0, ename.as_ptr()) };
        if ev != 0 {
            unsafe {
                let _ = SetEvent(ev);
                let _ = CloseHandle(ev);
            }
        }

        let mname = to_wide(MUTEX_NAME);
        let hm = unsafe { OpenMutexW(SYNCHRONIZE, 0, mname.as_ptr()) };
        let mut timed_out = false;
        if hm != 0 {
            let wr = unsafe { WaitForSingleObject(hm, timeout_ms) };
            if wr == WAIT_OBJECT_0 || wr == WAIT_ABANDONED {
                unsafe {
                    let _ = ReleaseMutex(hm);
                }
            } else if wr == WAIT_TIMEOUT {
                timed_out = true;
            }
            unsafe {
                let _ = CloseHandle(hm);
            }
        }
        if timed_out || hm == 0 {
            // Confirm no orphaned Searchify.exe from the install dir is still locking the binary
            terminate_installed_processes(&installed_exe_path());
        }
    }

    // ---- Pure Win32 COM Shortcut Creation (IShellLinkW + IPersistFile, lazy ole32.dll) ----

    #[repr(C)]
    #[derive(Clone, Copy)]
    struct Guid {
        data1: u32,
        data2: u16,
        data3: u16,
        data4: [u8; 8],
    }

    const CLSID_SHELL_LINK: Guid = Guid {
        data1: 0x0002_1401,
        data2: 0x0000,
        data3: 0x0000,
        data4: [0xC0, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x46],
    };
    const IID_ISHELL_LINK_W: Guid = Guid {
        data1: 0x0002_14F9,
        data2: 0x0000,
        data3: 0x0000,
        data4: [0xC0, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x46],
    };
    const IID_IPERSIST_FILE: Guid = Guid {
        data1: 0x0000_010B,
        data2: 0x0000,
        data3: 0x0000,
        data4: [0xC0, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x46],
    };
    const COINIT_APARTMENTTHREADED: u32 = 0x2;
    const CLSCTX_INPROC_SERVER: u32 = 0x1;

    #[repr(C)]
    struct IShellLinkWVtbl {
        query_interface: unsafe extern "system" fn(*mut c_void, *const Guid, *mut *mut c_void) -> i32,
        add_ref: unsafe extern "system" fn(*mut c_void) -> u32,
        release: unsafe extern "system" fn(*mut c_void) -> u32,
        get_path: usize,
        get_id_list: usize,
        set_id_list: usize,
        get_description: usize,
        set_description: unsafe extern "system" fn(*mut c_void, *const u16) -> i32,
        get_working_directory: usize,
        set_working_directory: unsafe extern "system" fn(*mut c_void, *const u16) -> i32,
        get_arguments: usize,
        set_arguments: usize,
        get_hotkey: usize,
        set_hotkey: usize,
        get_show_cmd: usize,
        set_show_cmd: usize,
        get_icon_location: usize,
        set_icon_location: unsafe extern "system" fn(*mut c_void, *const u16, i32) -> i32,
        set_relative_path: usize,
        resolve: usize,
        set_path: unsafe extern "system" fn(*mut c_void, *const u16) -> i32,
    }

    #[repr(C)]
    struct IPersistFileVtbl {
        query_interface: unsafe extern "system" fn(*mut c_void, *const Guid, *mut *mut c_void) -> i32,
        add_ref: unsafe extern "system" fn(*mut c_void) -> u32,
        release: unsafe extern "system" fn(*mut c_void) -> u32,
        get_class_id: usize,
        is_dirty: usize,
        load: usize,
        save: unsafe extern "system" fn(*mut c_void, *const u16, i32) -> i32,
    }

    struct ComPtr {
        ptr: *mut c_void,
        release_fn: unsafe extern "system" fn(*mut c_void) -> u32,
    }
    impl Drop for ComPtr {
        fn drop(&mut self) {
            if !self.ptr.is_null() {
                unsafe {
                    (self.release_fn)(self.ptr);
                }
                self.ptr = null_mut();
            }
        }
    }

    pub fn create_shortcut(lnk_path: &Path, target_exe: &Path, description: &str) -> Result<(), String> {
        if let Some(parent) = lnk_path.parent() {
            let _ = fs::create_dir_all(parent);
        }
        unsafe {
            let ole = LoadLibraryA(b"ole32.dll\0".as_ptr());
            if ole == 0 {
                return Err("Could not load ole32.dll.".to_string());
            }
            let p_init = GetProcAddress(ole, b"CoInitializeEx\0".as_ptr());
            let p_uninit = GetProcAddress(ole, b"CoUninitialize\0".as_ptr());
            let p_create = GetProcAddress(ole, b"CoCreateInstance\0".as_ptr());
            if p_init == 0 || p_uninit == 0 || p_create == 0 {
                return Err("Missing COM exports in ole32.dll.".to_string());
            }
            let co_init: extern "system" fn(*mut c_void, u32) -> i32 = std::mem::transmute(p_init);
            let co_uninit: extern "system" fn() = std::mem::transmute(p_uninit);
            let co_create: extern "system" fn(*const Guid, *mut c_void, u32, *const Guid, *mut *mut c_void) -> i32 =
                std::mem::transmute(p_create);

            let hr_init = co_init(null_mut(), COINIT_APARTMENTTHREADED);
            struct CoGuard {
                active: bool,
                uninit: extern "system" fn(),
            }
            impl Drop for CoGuard {
                fn drop(&mut self) {
                    if self.active {
                        (self.uninit)();
                    }
                }
            }
            let _co = CoGuard {
                active: hr_init == 0 || hr_init == 1,
                uninit: co_uninit,
            };

            let mut sl_raw: *mut c_void = null_mut();
            let hr = co_create(
                &CLSID_SHELL_LINK,
                null_mut(),
                CLSCTX_INPROC_SERVER,
                &IID_ISHELL_LINK_W,
                &mut sl_raw,
            );
            if hr < 0 || sl_raw.is_null() {
                return Err(format!("CoCreateInstance(ShellLink) failed: 0x{:08X}", hr as u32));
            }
            let sl_vtbl = *(sl_raw as *mut *const IShellLinkWVtbl);
            let _sl = ComPtr {
                ptr: sl_raw,
                release_fn: (*sl_vtbl).release,
            };

            let target_w = to_wide(&target_exe.to_string_lossy());
            let work_dir = target_exe
                .parent()
                .map(|p| p.to_string_lossy().to_string())
                .unwrap_or_default();
            let work_w = to_wide(&work_dir);
            let desc_w = to_wide(description);

            let _ = ((*sl_vtbl).set_path)(sl_raw, target_w.as_ptr());
            let _ = ((*sl_vtbl).set_working_directory)(sl_raw, work_w.as_ptr());
            let _ = ((*sl_vtbl).set_description)(sl_raw, desc_w.as_ptr());
            let _ = ((*sl_vtbl).set_icon_location)(sl_raw, target_w.as_ptr(), 0);

            let mut pf_raw: *mut c_void = null_mut();
            let hr_qi = ((*sl_vtbl).query_interface)(sl_raw, &IID_IPERSIST_FILE, &mut pf_raw);
            if hr_qi < 0 || pf_raw.is_null() {
                return Err(format!("QueryInterface(IPersistFile) failed: 0x{:08X}", hr_qi as u32));
            }
            let pf_vtbl = *(pf_raw as *mut *const IPersistFileVtbl);
            let _pf = ComPtr {
                ptr: pf_raw,
                release_fn: (*pf_vtbl).release,
            };

            let lnk_w = to_wide(&lnk_path.to_string_lossy());
            let hr_save = ((*pf_vtbl).save)(pf_raw, lnk_w.as_ptr(), 1);
            if hr_save < 0 {
                return Err(format!("IPersistFile::Save failed: 0x{:08X}", hr_save as u32));
            }
            Ok(())
        }
    }

    pub fn sync_desktop_shortcut(enabled: bool) -> (bool, String) {
        let Some(lnk) = desktop_shortcut_path() else {
            return (false, "Could not locate Desktop folder.".to_string());
        };
        if !enabled {
            let _ = fs::remove_file(&lnk);
            return (true, "Desktop shortcut removed.".to_string());
        }
        let installed = installed_exe_path();
        let target = if installed.is_file() {
            installed
        } else {
            match self_exe_path() {
                Some(p) => p,
                None => return (false, "Could not determine Searchify.exe path.".to_string()),
            }
        };
        match create_shortcut(&lnk, &target, "Searchify Desktop Search Widget") {
            Ok(()) => (true, "Desktop shortcut created.".to_string()),
            Err(e) => (false, e),
        }
    }

    // ---- HKCU Add/Remove Programs Registration ----

    pub fn write_uninstall_registry(exe_path: &Path, version: &str) -> Result<(), String> {
        let sub = to_wide(UNINSTALL_SUBKEY);
        let mut hkey: HKEY = 0;
        let rc = unsafe {
            RegCreateKeyExW(
                HKEY_CURRENT_USER,
                sub.as_ptr(),
                0,
                null(),
                REG_OPTION_NON_VOLATILE,
                KEY_SET_VALUE | KEY_WOW64_64KEY,
                null(),
                &mut hkey,
                null_mut(),
            )
        };
        if rc != 0 || hkey == 0 {
            return Err(format!("RegCreateKeyExW(Uninstall) failed: {}", rc));
        }
        let set_sz = |name: &str, value: &str| {
            let n = to_wide(name);
            let v = to_wide(value);
            unsafe {
                let _ = RegSetValueExW(
                    hkey,
                    n.as_ptr(),
                    0,
                    REG_SZ,
                    v.as_ptr() as *const u8,
                    (v.len() * 2) as u32,
                );
            }
        };
        let set_dword = |name: &str, value: u32| {
            let n = to_wide(name);
            unsafe {
                let _ = RegSetValueExW(hkey, n.as_ptr(), 0, REG_DWORD, &value as *const u32 as *const u8, 4);
            }
        };
        let dir_str = exe_path
            .parent()
            .map(|d| d.to_string_lossy().to_string())
            .unwrap_or_else(|| install_dir().to_string_lossy().to_string());
        let exe_str = exe_path.to_string_lossy().to_string();
        let size_kb = fs::metadata(exe_path)
            .map(|m| (m.len() / 1024).max(1) as u32)
            .unwrap_or(512);

        set_sz("DisplayName", APP_NAME);
        set_sz("DisplayVersion", version);
        set_sz("InstallLocation", &dir_str);
        set_sz("DisplayIcon", &format!("{},0", exe_str));
        set_sz("UninstallString", &format!("\"{}\" --uninstall", exe_str));
        set_dword("EstimatedSize", size_kb);
        set_dword("NoModify", 1);
        set_dword("NoRepair", 1);

        unsafe {
            let _ = RegCloseKey(hkey);
        }
        Ok(())
    }

    pub fn remove_uninstall_registry() {
        let sub = to_wide(UNINSTALL_SUBKEY);
        unsafe {
            let rc = RegDeleteTreeW(HKEY_CURRENT_USER, sub.as_ptr());
            if rc != 0 {
                let _ = RegDeleteKeyW(HKEY_CURRENT_USER, sub.as_ptr());
            }
        }
    }

    pub fn cleanup_old_exe() {
        let _ = fs::remove_file(old_exe_path());
        let _ = fs::remove_file(install_dir().join("searchify_update.ok"));
        let _ = fs::remove_file(exe_dir().join("searchify_update.ok"));
        // Remove any leftover staged updater binaries from %TEMP%
        let tmp = std::env::temp_dir();
        if let Ok(rd) = fs::read_dir(&tmp) {
            for ent in rd.flatten() {
                let name = ent.file_name().to_string_lossy().to_ascii_lowercase();
                if name.starts_with("searchify-update-") && name.ends_with(".exe") {
                    let _ = fs::remove_file(ent.path());
                }
            }
        }
    }

    fn spawn_exe(exe: &Path, args: &[&str]) -> Result<(), String> {
        let mut cmd = Command::new(exe);
        cmd.args(args)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null());
        #[cfg(windows)]
        cmd.creation_flags(CREATE_NO_WINDOW);
        cmd.spawn().map_err(|e| format!("Failed to launch {}: {}", exe.display(), e))?;
        Ok(())
    }

    fn apply_install_choices(desktop_shortcut: bool, launch_at_login: bool) {
        let cfg_p = install_dir().join("searchify.cfg");
        if cfg_p.exists() {
            if let Ok(text) = fs::read_to_string(&cfg_p) {
                let mut found_desk = false;
                let mut found_login = false;
                let mut out = String::with_capacity(text.len() + 64);
                for line in text.lines() {
                    let t = line.trim();
                    if t.starts_with("desktop_shortcut=") {
                        out.push_str(&format!("desktop_shortcut={}\n", if desktop_shortcut { '1' } else { '0' }));
                        found_desk = true;
                    } else if t.starts_with("launch_at_login=") {
                        out.push_str(&format!("launch_at_login={}\n", if launch_at_login { '1' } else { '0' }));
                        found_login = true;
                    } else {
                        out.push_str(line);
                        out.push('\n');
                    }
                }
                if !found_desk {
                    out.push_str(&format!("desktop_shortcut={}\n", if desktop_shortcut { '1' } else { '0' }));
                }
                if !found_login {
                    out.push_str(&format!("launch_at_login={}\n", if launch_at_login { '1' } else { '0' }));
                }
                let _ = fs::write(&cfg_p, out);
            }
        } else {
            let mut s = Settings::default();
            s.desktop_shortcut = desktop_shortcut;
            s.launch_at_login = launch_at_login;
            // Temporarily write to the target install dir without touching any portable cfg next to Downloads
            let b = |x: bool| if x { '1' } else { '0' };
            let out = format!(
                "desktop_shortcut={}\nlaunch_at_login={}\n",
                b(s.desktop_shortcut),
                b(s.launch_at_login),
            );
            let _ = fs::write(&cfg_p, out);
        }
    }

    fn perform_first_install(self_exe: &Path, start_menu: bool, desktop: bool, launch_on_login: bool) -> ! {
        let dir = install_dir();
        let target = installed_exe_path();
        if let Err(e) = fs::create_dir_all(&dir) {
            msg_box(
                APP_NAME,
                &format!("Could not create install folder:\n{}\n\n{}", dir.display(), e),
                MB_OK | MB_ICONERROR,
            );
            std::process::exit(1);
        }
        if let Err(e) = fs::copy(self_exe, &target) {
            msg_box(
                APP_NAME,
                &format!("Could not install Searchify.exe:\n{}", e),
                MB_OK | MB_ICONERROR,
            );
            std::process::exit(1);
        }
        let _ = fs::write(version_file_path(), APP_VERSION);
        if start_menu {
            if let Some(lnk) = start_menu_shortcut_path() {
                let _ = create_shortcut(&lnk, &target, "Searchify Desktop Search Widget");
            }
        }
        if desktop {
            if let Some(lnk) = desktop_shortcut_path() {
                let _ = create_shortcut(&lnk, &target, "Searchify Desktop Search Widget");
            }
        }
        if launch_on_login {
            let _ = win_startup::apply(true, true, false);
        }
        apply_install_choices(desktop, launch_on_login);
        let _ = write_uninstall_registry(&target, APP_VERSION);
        if let Err(e) = spawn_exe(&target, &[]) {
            msg_box(APP_NAME, &e, MB_OK | MB_ICONERROR);
            std::process::exit(1);
        }
        std::process::exit(0);
    }

    fn perform_update(src_exe: &Path) -> ! {
        let dir = install_dir();
        let target = installed_exe_path();
        let old = old_exe_path();
        let _ = fs::create_dir_all(&dir);

        // Stop any running installed instance gracefully (3s timeout, TerminateProcess fallback)
        signal_quit_and_wait(3000);

        let _ = fs::remove_file(&old);

        // Rename current installed binary -> Searchify.exe.old (short retries for AV/OS handle release)
        let mut moved_old = false;
        if target.exists() {
            for attempt in 0..8 {
                match fs::rename(&target, &old) {
                    Ok(()) => {
                        moved_old = true;
                        break;
                    }
                    Err(_) if attempt < 7 => {
                        terminate_installed_processes(&target);
                        thread::sleep(Duration::from_millis(120));
                    }
                    Err(e) => {
                        msg_box(
                            APP_NAME,
                            &format!("Could not replace the installed Searchify.exe:\n{}", e),
                            MB_OK | MB_ICONERROR,
                        );
                        std::process::exit(1);
                    }
                }
            }
        }

        // Move new binary into place (cross-volume fallback to copy)
        let placed = fs::rename(src_exe, &target).is_ok() || fs::copy(src_exe, &target).is_ok();
        if !placed {
            if moved_old {
                let _ = fs::rename(&old, &target);
            }
            msg_box(
                APP_NAME,
                "Could not write the new Searchify.exe. Your previous installation was kept intact.",
                MB_OK | MB_ICONERROR,
            );
            std::process::exit(1);
        }

        // Keep user settings completely untouched; only update version.txt and shell metadata
        let _ = fs::write(version_file_path(), APP_VERSION);
        if let Some(lnk) = start_menu_shortcut_path() {
            if !lnk.exists() {
                let _ = create_shortcut(&lnk, &target, "Searchify Desktop Search Widget");
            }
        }
        let _ = write_uninstall_registry(&target, APP_VERSION);

        let flag = format!("--updated-to={}", APP_VERSION);
        if let Err(e) = spawn_exe(&target, &[&flag]) {
            msg_box(APP_NAME, &e, MB_OK | MB_ICONERROR);
            std::process::exit(1);
        }
        std::process::exit(0);
    }

    pub enum StartupOutcome {
        ContinueInstalled { updated_to: Option<String> },
        ContinuePortable,
    }

    pub fn startup_decision(args: &[String]) -> StartupOutcome {
        if args.iter().any(|a| a == "--portable") {
            return StartupOutcome::ContinuePortable;
        }
        let silent_apply = args.iter().any(|a| a == "--apply-update");
        let updated_to = args
            .iter()
            .find_map(|a| a.strip_prefix("--updated-to="))
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty());

        let Some(self_exe) = self_exe_path() else {
            return StartupOutcome::ContinuePortable;
        };
        let target = installed_exe_path();
        if same_windows_path(&self_exe, &target) {
            cleanup_old_exe();
            return StartupOutcome::ContinueInstalled { updated_to };
        }

        // Different path -> downloaded/portable copy. One file read + semver compare (no network/timers).
        let installed_ver_opt = fs::read_to_string(version_file_path())
            .ok()
            .and_then(|txt| {
                let raw = txt.trim().to_string();
                SemVer::parse(&raw).map(|v| (raw, v))
            });

        enable_dpi_awareness();
        let Some((inst_raw, inst_ver)) = installed_ver_opt else {
            if silent_apply {
                perform_first_install(&self_exe, true, false, false);
            }
            let res = installer_ui::show(installer_ui::SetupMode::Install {
                new_ver: APP_VERSION.to_string(),
            });
            if !res.accepted {
                std::process::exit(0);
            }
            // Start Menu shortcut is added automatically; no desktop shortcut; startup toggle defaults ON.
            perform_first_install(&self_exe, true, false, res.opt_login);
        };

        let shown = inst_raw.trim_start_matches(['v', 'V']).to_string();
        let self_ver = SemVer::parse(APP_VERSION).unwrap_or(SemVer { major: 0, minor: 0, patch: 0 });
        match self_ver.cmp(&inst_ver) {
            std::cmp::Ordering::Greater => {
                if !silent_apply {
                    let res = installer_ui::show(installer_ui::SetupMode::Update {
                        old_ver: shown,
                        new_ver: APP_VERSION.to_string(),
                    });
                    if !res.accepted {
                        std::process::exit(0);
                    }
                }
                perform_update(&self_exe);
            }
            std::cmp::Ordering::Equal => {
                let _ = installer_ui::show(installer_ui::SetupMode::AlreadyCurrent {
                    version: shown,
                });
                std::process::exit(0);
            }
            std::cmp::Ordering::Less => {
                let _ = installer_ui::show(installer_ui::SetupMode::Older {
                    installed_ver: shown,
                });
                std::process::exit(0);
            }
        }
    }

    pub fn run_uninstall() -> ! {
        enable_dpi_awareness();
        let installed_ver = fs::read_to_string(version_file_path())
            .ok()
            .map(|s| s.trim().trim_start_matches(['v', 'V']).to_string())
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| APP_VERSION.to_string());

        let res = installer_ui::show(installer_ui::SetupMode::Uninstall {
            version: installed_ver,
        });
        if !res.accepted {
            std::process::exit(0);
        }
        let del_settings = res.opt_delete_data;

        signal_quit_and_wait(3000);

        if let Some(lnk) = start_menu_shortcut_path() {
            let _ = fs::remove_file(lnk);
        }
        if let Some(lnk) = desktop_shortcut_path() {
            let _ = fs::remove_file(lnk);
        }
        win_startup::remove_all_run_values();
        remove_uninstall_registry();

        let dir = install_dir();
        let target = installed_exe_path();
        let _ = fs::remove_file(old_exe_path());
        let _ = fs::remove_file(version_file_path());
        let _ = fs::remove_file(dir.join("searchify_update.ok"));
        if del_settings {
            let _ = fs::remove_file(dir.join("searchify.cfg"));
            let _ = fs::remove_file(dir.join("settings.json"));
            let _ = fs::remove_file(dir.join("searchify.log"));
            let _ = fs::remove_file(dir.join("searchify_diag.txt"));
        }

        let self_is_installed = self_exe_path()
            .map(|p| same_windows_path(&p, &target))
            .unwrap_or(false);

        if self_is_installed {
            // Delay delete of our own running image and attempt rmdir (succeeds only when empty).
            let cmd_line = format!(
                "ping -n 2 127.0.0.1 >nul & del /F /Q \"{}\" >nul 2>&1 & rmdir \"{}\" >nul 2>&1",
                target.to_string_lossy(),
                dir.to_string_lossy()
            );
            let mut cmd = Command::new("cmd");
            cmd.args(["/C", &cmd_line])
                .stdin(Stdio::null())
                .stdout(Stdio::null())
                .stderr(Stdio::null());
            #[cfg(windows)]
            cmd.creation_flags(CREATE_NO_WINDOW);
            let _ = cmd.spawn();
        } else {
            let _ = fs::remove_file(&target);
            let _ = fs::remove_dir(&dir);
        }
        std::process::exit(0);
    }
}

// ---------- Polished Dark Owner-Drawn Installation Menu (Matches Settings Theme) ----------

mod installer_ui {
    use super::*;

    const SETUP_CLASS: &str = "SearchifySetupClass";
    const STATUS_GREEN: u32 = rgb(52, 199, 89);
    const STATUS_AMBER: u32 = rgb(255, 168, 60);
    const DANGER_RED_HOVER: u32 = rgb(246, 86, 86);

    pub enum SetupMode {
        Install { new_ver: String },
        Update { old_ver: String, new_ver: String },
        AlreadyCurrent { version: String },
        Older { installed_ver: String },
        Uninstall { version: String },
    }

    pub struct SetupResult {
        pub accepted: bool,
        pub opt_login: bool,
        pub opt_delete_data: bool,
    }

    impl Default for SetupResult {
        fn default() -> Self {
            Self {
                accepted: false,
                opt_login: true,
                opt_delete_data: false,
            }
        }
    }

    #[derive(Clone, Copy, PartialEq)]
    enum HitAction {
        Close,
        Cancel,
        Primary,
        ToggleLogin,
        ToggleDeleteData,
    }

    struct SetupHit {
        x: f32,
        y: f32,
        w: f32,
        h: f32,
        action: HitAction,
    }

    impl SetupHit {
        fn contains(&self, px: f32, py: f32) -> bool {
            px >= self.x && px <= self.x + self.w && py >= self.y && py <= self.y + self.h
        }
    }

    struct SetupFonts {
        title: HFONT,
        heading: HFONT,
        body: HFONT,
        body_bold: HFONT,
        small: HFONT,
    }

    impl SetupFonts {
        fn create(dpi: f32) -> Self {
            let px = |v: f32| (v * dpi).round() as i32;
            Self {
                title: win32_ext::make_font("Segoe UI", px(17.5), 600, true),
                heading: win32_ext::make_font("Segoe UI", px(14.5), 600, true),
                body: win32_ext::make_font("Segoe UI", px(13.0), 400, true),
                body_bold: win32_ext::make_font("Segoe UI", px(13.0), 600, true),
                small: win32_ext::make_font("Segoe UI", px(12.0), 400, true),
            }
        }
        fn destroy(&mut self) {
            win32_ext::delete_font(&mut self.title);
            win32_ext::delete_font(&mut self.heading);
            win32_ext::delete_font(&mut self.body);
            win32_ext::delete_font(&mut self.body_bold);
            win32_ext::delete_font(&mut self.small);
        }
    }

    struct SetupState {
        mode: SetupMode,
        result: SetupResult,
        hwnd: HWND,
        canvas: Canvas,
        fonts: SetupFonts,
        dpi: f32,
        hits: Vec<SetupHit>,
        hover: Option<HitAction>,
        tracking_leave: bool,
        done: bool,
    }

    thread_local! {
        static SETUP_STATE: RefCell<Option<SetupState>> = const { RefCell::new(None) };
    }

    fn with_setup<R>(f: impl FnOnce(&mut SetupState) -> R) -> Option<R> {
        SETUP_STATE.with(|c| c.try_borrow_mut().ok()?.as_mut().map(f))
    }

    fn logical_size(mode: &SetupMode) -> (f32, f32) {
        match mode {
            SetupMode::Install { .. } => (432.0, 286.0),
            SetupMode::Update { .. } => (432.0, 292.0),
            SetupMode::AlreadyCurrent { .. } => (416.0, 250.0),
            SetupMode::Older { .. } => (416.0, 258.0),
            SetupMode::Uninstall { .. } => (432.0, 286.0),
        }
    }

    fn draw_pill_badge(canvas: &mut Canvas, font: HFONT, x: f32, y: f32, h: f32, text: &str, bg: u32, fg: u32, border: u32, dpi: f32) -> f32 {
        let (tw, _) = canvas.measure_text(font, text);
        let w = tw as f32 + 18.0 * dpi;
        canvas.fill_round_rect(x, y, w, h, h * 0.5, bg, 1.0);
        canvas.stroke_round_rect(x, y, w, h, h * 0.5, 1.0, border, 1.0);
        canvas.draw_text_opaque(x.round() as i32, y.round() as i32, w.round() as i32, h.round() as i32, text, font, fg, DT_CENTER | DT_VCENTER | DT_SINGLELINE);
        w
    }

    fn render_setup(st: &mut SetupState, hdc_dst: HDC) {
        let mut rc = RECT::default();
        unsafe { GetClientRect(st.hwnd, &mut rc) };
        let cw = (rc.right - rc.left).max(1);
        let ch = (rc.bottom - rc.top).max(1);
        if !st.canvas.ensure(cw, ch) {
            return;
        }
        let dpi = st.dpi;
        let s = |v: f32| v * dpi;
        let w = cw as f32;
        let h = ch as f32;
        let pad_x = s(22.0);
        let content_w = w - pad_x * 2.0;

        st.hits.clear();

        st.canvas.fill_opaque(CONTENT_BG);
        st.canvas.stroke_round_rect(0.5, 0.5, w - 1.0, h - 1.0, s(8.0), 1.0, rgb(58, 58, 62), 0.7);

        // Simple clean header
        let hdr_h = s(54.0);
        st.canvas.fill_rect(0.0, 0.0, w, hdr_h, SIDEBAR_BG, 1.0);
        st.canvas.fill_rect(0.0, hdr_h - 1.0, w, 1.0, DIVIDER_COL, 1.0);

        let ic_cx = pad_x + s(14.0);
        let ic_cy = hdr_h * 0.5;
        let badge_ring = match st.mode {
            SetupMode::Uninstall { .. } => rgb(130, 56, 56),
            SetupMode::AlreadyCurrent { .. } => rgb(52, 130, 78),
            SetupMode::Older { .. } => rgb(156, 114, 52),
            _ => rgb(76, 76, 84),
        };
        st.canvas.fill_circle(ic_cx, ic_cy, s(14.0), rgb(28, 28, 32), 1.0);
        st.canvas.stroke_circle(ic_cx, ic_cy, s(14.0), 1.25, badge_ring, 1.0);
        st.canvas.icon_search(ic_cx, ic_cy, s(14.5), rgb(236, 236, 240), 1.0);

        let hdr_title = "Searchify";
        let (title_w, _) = st.canvas.measure_text(st.fonts.heading, hdr_title);
        let tx = pad_x + s(38.0);
        st.canvas.draw_text_opaque(
            tx as i32,
            0,
            title_w + s(8.0) as i32,
            hdr_h as i32,
            hdr_title,
            st.fonts.heading,
            TEXT_PRIMARY,
            DT_LEFT | DT_VCENTER | DT_SINGLELINE,
        );

        let ver_badge = match &st.mode {
            SetupMode::Install { new_ver } => format!("v{}", new_ver),
            SetupMode::Update { new_ver, .. } => format!("v{}", new_ver),
            SetupMode::AlreadyCurrent { version } => format!("v{}", version),
            SetupMode::Older { installed_ver } => format!("v{}", installed_ver),
            SetupMode::Uninstall { version } => format!("v{}", version),
        };
        let (b_bg, b_fg, b_br) = match st.mode {
            SetupMode::Uninstall { .. } => (rgb(62, 34, 34), rgb(255, 168, 168), rgb(110, 48, 48)),
            SetupMode::AlreadyCurrent { .. } => (rgb(28, 54, 36), rgb(118, 228, 146), rgb(44, 102, 60)),
            SetupMode::Older { .. } => (rgb(60, 46, 26), rgb(255, 200, 118), rgb(118, 86, 40)),
            _ => (rgb(26, 46, 72), rgb(138, 198, 255), rgb(46, 92, 148)),
        };
        let bh_pill = s(22.0);
        draw_pill_badge(
            &mut st.canvas,
            st.fonts.small,
            tx + title_w as f32 + s(12.0),
            (hdr_h - bh_pill) * 0.5,
            bh_pill,
            &ver_badge,
            b_bg,
            b_fg,
            b_br,
            dpi,
        );

        let cls_w = s(46.0);
        let cls_x = w - cls_w;
        if st.hover == Some(HitAction::Close) {
            st.canvas.fill_rect(cls_x, 1.0, cls_w - 1.0, hdr_h - 2.0, DANGER_RED, 1.0);
        }
        st.canvas.icon_clear(cls_x + cls_w * 0.5, ic_cy, s(16.0), rgb(255, 255, 255), if st.hover == Some(HitAction::Close) { 1.0 } else { 0.85 });
        st.hits.push(SetupHit { x: cls_x, y: 0.0, w: cls_w, h: hdr_h, action: HitAction::Close });

        // Footer bar
        let footer_h = s(64.0);
        let footer_y = h - footer_h;
        st.canvas.fill_rect(0.0, footer_y, w, footer_h, SIDEBAR_BG, 1.0);
        st.canvas.fill_rect(0.0, footer_y, w, 1.0, DIVIDER_COL, 1.0);

        let draw_card = |canvas: &mut Canvas, y: f32, ch_card: f32| {
            canvas.fill_round_rect(pad_x, y, content_w, ch_card, s(10.0), CARD_BG, 1.0);
            canvas.stroke_round_rect(pad_x, y, content_w, ch_card, s(10.0), 1.0, CARD_BORDER, 1.0);
        };

        let mut y = hdr_h + s(24.0);

        match &st.mode {
            SetupMode::Install { .. } => {
                st.canvas.draw_text_opaque(
                    pad_x as i32, y as i32, content_w as i32, s(26.0) as i32,
                    "Install Searchify",
                    st.fonts.title, TEXT_PRIMARY, DT_LEFT | DT_VCENTER | DT_SINGLELINE,
                );
                y += s(28.0);
                st.canvas.draw_text_opaque(
                    pad_x as i32, y as i32, content_w as i32, s(20.0) as i32,
                    "Ready to use in just a second.",
                    st.fonts.small, TEXT_MUTED, DT_LEFT | DT_VCENTER | DT_SINGLELINE,
                );
                y += s(34.0);

                // Single simple consumer toggle: Start with Windows (ticked ON by default)
                let row_h = s(58.0);
                draw_card(&mut st.canvas, y, row_h);
                if st.hover == Some(HitAction::ToggleLogin) {
                    st.canvas.fill_round_rect(pad_x + s(2.0), y + s(2.0), content_w - s(4.0), row_h - s(4.0), s(8.0), rgb(48, 48, 52), 1.0);
                }
                let tw = s(40.0);
                let th = s(22.0);
                st.canvas.draw_text_opaque(
                    (pad_x + s(16.0)) as i32, (y + s(10.0)) as i32, (content_w - s(80.0)) as i32, s(18.0) as i32,
                    "Start with Windows", st.fonts.body_bold, TEXT_PRIMARY, DT_LEFT | DT_VCENTER | DT_SINGLELINE,
                );
                st.canvas.draw_text_opaque(
                    (pad_x + s(16.0)) as i32, (y + s(30.0)) as i32, (content_w - s(80.0)) as i32, s(18.0) as i32,
                    "Ready whenever you sign in", st.fonts.small, TEXT_MUTED, DT_LEFT | DT_VCENTER | DT_SINGLELINE,
                );
                st.canvas.draw_toggle(pad_x + content_w - s(16.0) - tw, y + (row_h - th) * 0.5, tw, th, st.result.opt_login, ACCENT_BLUE);
                st.hits.push(SetupHit { x: pad_x, y, w: content_w, h: row_h, action: HitAction::ToggleLogin });
            }
            SetupMode::Update { old_ver, new_ver } => {
                st.canvas.draw_text_opaque(
                    pad_x as i32, y as i32, content_w as i32, s(26.0) as i32,
                    "Update ready",
                    st.fonts.title, TEXT_PRIMARY, DT_LEFT | DT_VCENTER | DT_SINGLELINE,
                );
                y += s(28.0);
                st.canvas.draw_text_opaque(
                    pad_x as i32, y as i32, content_w as i32, s(20.0) as i32,
                    "Your settings will stay just as you left them.",
                    st.fonts.small, TEXT_MUTED, DT_LEFT | DT_VCENTER | DT_SINGLELINE,
                );
                y += s(34.0);

                let ver_card_h = s(64.0);
                draw_card(&mut st.canvas, y, ver_card_h);
                let pill_h = s(28.0);
                let py = y + (ver_card_h - pill_h) * 0.5;
                let w_old = draw_pill_badge(&mut st.canvas, st.fonts.body_bold, pad_x + s(18.0), py, pill_h, &format!("v{}", old_ver), rgb(52, 52, 56), TEXT_MUTED, CARD_BORDER, dpi);
                let ax = pad_x + s(18.0) + w_old + s(12.0);
                st.canvas.draw_text_opaque(ax as i32, py as i32, s(22.0) as i32, pill_h as i32, "→", st.fonts.heading, TEXT_MUTED, DT_CENTER | DT_VCENTER | DT_SINGLELINE);
                draw_pill_badge(&mut st.canvas, st.fonts.body_bold, ax + s(32.0), py, pill_h, &format!("v{}", new_ver), rgb(26, 48, 76), rgb(146, 202, 255), rgb(48, 98, 160), dpi);
                st.canvas.draw_text_opaque(
                    (pad_x + content_w - s(110.0)) as i32, y as i32, s(96.0) as i32, ver_card_h as i32,
                    "New version", st.fonts.small, STATUS_GREEN, DT_RIGHT | DT_VCENTER | DT_SINGLELINE,
                );
            }
            SetupMode::AlreadyCurrent { version } => {
                let card_h = s(84.0);
                draw_card(&mut st.canvas, y, card_h);
                st.canvas.fill_circle(pad_x + s(30.0), y + card_h * 0.5, s(16.0), rgb(26, 56, 36), 1.0);
                st.canvas.stroke_circle(pad_x + s(30.0), y + card_h * 0.5, s(16.0), 1.4, STATUS_GREEN, 1.0);
                st.canvas.icon_check(pad_x + s(30.0), y + card_h * 0.5, s(16.0), STATUS_GREEN, 1.0);
                st.canvas.draw_text_opaque(
                    (pad_x + s(58.0)) as i32, (y + s(18.0)) as i32, (content_w - s(74.0)) as i32, s(24.0) as i32,
                    "You're up to date", st.fonts.title, TEXT_PRIMARY, DT_LEFT | DT_VCENTER | DT_SINGLELINE,
                );
                st.canvas.draw_text_opaque(
                    (pad_x + s(58.0)) as i32, (y + s(44.0)) as i32, (content_w - s(74.0)) as i32, s(20.0) as i32,
                    &format!("Searchify v{} is already installed.", version),
                    st.fonts.small, TEXT_MUTED, DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS,
                );
            }
            SetupMode::Older { installed_ver } => {
                let card_h = s(92.0);
                draw_card(&mut st.canvas, y, card_h);
                st.canvas.fill_circle(pad_x + s(30.0), y + card_h * 0.5, s(16.0), rgb(60, 44, 24), 1.0);
                st.canvas.stroke_circle(pad_x + s(30.0), y + card_h * 0.5, s(16.0), 1.4, STATUS_AMBER, 1.0);
                st.canvas.draw_text_opaque(
                    (pad_x + s(14.0)) as i32, (y + card_h * 0.5 - s(14.0)) as i32, s(32.0) as i32, s(28.0) as i32,
                    "!", st.fonts.title, STATUS_AMBER, DT_CENTER | DT_VCENTER | DT_SINGLELINE,
                );
                st.canvas.draw_text_opaque(
                    (pad_x + s(58.0)) as i32, (y + s(16.0)) as i32, (content_w - s(74.0)) as i32, s(22.0) as i32,
                    "Newer version installed",
                    st.fonts.heading, TEXT_PRIMARY, DT_LEFT | DT_VCENTER | DT_SINGLELINE,
                );
                st.canvas.draw_text_opaque(
                    (pad_x + s(58.0)) as i32, (y + s(42.0)) as i32, (content_w - s(74.0)) as i32, s(34.0) as i32,
                    &format!("A newer version (v{}) is already on this PC.", installed_ver),
                    st.fonts.small, TEXT_MUTED, DT_LEFT | DT_WORDBREAK,
                );
            }
            SetupMode::Uninstall { .. } => {
                st.canvas.draw_text_opaque(
                    pad_x as i32, y as i32, content_w as i32, s(26.0) as i32,
                    "Remove Searchify?",
                    st.fonts.title, TEXT_PRIMARY, DT_LEFT | DT_VCENTER | DT_SINGLELINE,
                );
                y += s(28.0);
                st.canvas.draw_text_opaque(
                    pad_x as i32, y as i32, content_w as i32, s(20.0) as i32,
                    "This will remove Searchify from your PC.",
                    st.fonts.small, TEXT_MUTED, DT_LEFT | DT_VCENTER | DT_SINGLELINE,
                );
                y += s(34.0);

                let row_h = s(58.0);
                draw_card(&mut st.canvas, y, row_h);
                if st.hover == Some(HitAction::ToggleDeleteData) {
                    st.canvas.fill_round_rect(pad_x + s(2.0), y + s(2.0), content_w - s(4.0), row_h - s(4.0), s(8.0), rgb(48, 48, 52), 1.0);
                }
                let tw = s(40.0);
                let th = s(22.0);
                st.canvas.draw_text_opaque(
                    (pad_x + s(16.0)) as i32, (y + s(10.0)) as i32, (content_w - s(80.0)) as i32, s(18.0) as i32,
                    "Also remove my saved settings", st.fonts.body_bold, TEXT_PRIMARY, DT_LEFT | DT_VCENTER | DT_SINGLELINE,
                );
                st.canvas.draw_text_opaque(
                    (pad_x + s(16.0)) as i32, (y + s(30.0)) as i32, (content_w - s(80.0)) as i32, s(18.0) as i32,
                    "Leave off if you might install it again",
                    st.fonts.small, TEXT_MUTED, DT_LEFT | DT_VCENTER | DT_SINGLELINE,
                );
                st.canvas.draw_toggle(pad_x + content_w - s(16.0) - tw, y + (row_h - th) * 0.5, tw, th, st.result.opt_delete_data, DANGER_RED);
                st.hits.push(SetupHit { x: pad_x, y, w: content_w, h: row_h, action: HitAction::ToggleDeleteData });
            }
        }

        // Footer buttons
        let btn_h = s(34.0);
        let btn_y = footer_y + (footer_h - btn_h) * 0.5;
        let (has_cancel, primary_label, primary_w, is_danger) = match st.mode {
            SetupMode::Install { .. } => (true, "Install", s(112.0), false),
            SetupMode::Update { .. } => (true, "Update", s(112.0), false),
            SetupMode::AlreadyCurrent { .. } => (false, "Close", s(96.0), false),
            SetupMode::Older { .. } => (false, "OK", s(88.0), false),
            SetupMode::Uninstall { .. } => (true, "Uninstall", s(112.0), true),
        };

        let px = w - pad_x - primary_w;
        let p_col = if is_danger {
            if st.hover == Some(HitAction::Primary) { DANGER_RED_HOVER } else { DANGER_RED }
        } else if st.hover == Some(HitAction::Primary) {
            ACCENT_BLUE_HOVER
        } else {
            ACCENT_BLUE
        };
        st.canvas.fill_round_rect(px, btn_y, primary_w, btn_h, s(8.0), p_col, 1.0);
        st.canvas.draw_text_opaque(
            px as i32, btn_y as i32, primary_w as i32, btn_h as i32,
            primary_label, st.fonts.body_bold, rgb(255, 255, 255), DT_CENTER | DT_VCENTER | DT_SINGLELINE,
        );
        st.hits.push(SetupHit { x: px, y: btn_y, w: primary_w, h: btn_h, action: HitAction::Primary });

        if has_cancel {
            let cw_btn = s(86.0);
            let cx = px - s(10.0) - cw_btn;
            let c_bg = if st.hover == Some(HitAction::Cancel) { BTN_SEC_HOVER } else { BTN_SEC_BG };
            st.canvas.fill_round_rect(cx, btn_y, cw_btn, btn_h, s(8.0), c_bg, 1.0);
            st.canvas.stroke_round_rect(cx, btn_y, cw_btn, btn_h, s(8.0), 1.0, CARD_BORDER, 1.0);
            st.canvas.draw_text_opaque(
                cx as i32, btn_y as i32, cw_btn as i32, btn_h as i32,
                "Cancel", st.fonts.body, TEXT_PRIMARY, DT_CENTER | DT_VCENTER | DT_SINGLELINE,
            );
            st.hits.push(SetupHit { x: cx, y: btn_y, w: cw_btn, h: btn_h, action: HitAction::Cancel });
        }

        unsafe {
            BitBlt(hdc_dst, 0, 0, cw, ch, st.canvas.hdc, 0, 0, SRCCOPY);
        }
    }

    fn repaint(hwnd: HWND) {
        unsafe {
            InvalidateRect(hwnd, null(), 0);
        }
    }

    fn handle_action(st: &mut SetupState, act: HitAction) {
        match act {
            HitAction::Close | HitAction::Cancel => {
                st.result.accepted = false;
                st.done = true;
                unsafe { PostQuitMessage(0); }
            }
            HitAction::Primary => {
                st.result.accepted = matches!(
                    st.mode,
                    SetupMode::Install { .. } | SetupMode::Update { .. } | SetupMode::Uninstall { .. }
                );
                st.done = true;
                unsafe { PostQuitMessage(0); }
            }
            HitAction::ToggleLogin => {
                st.result.opt_login = !st.result.opt_login;
                repaint(st.hwnd);
            }
            HitAction::ToggleDeleteData => {
                st.result.opt_delete_data = !st.result.opt_delete_data;
                repaint(st.hwnd);
            }
        }
    }

    unsafe extern "system" fn setup_wndproc(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
        match msg {
            WM_ERASEBKGND => 1,
            WM_NCHITTEST => {
                let mut pt = POINT {
                    x: (lparam & 0xFFFF) as i16 as i32,
                    y: ((lparam >> 16) & 0xFFFF) as i16 as i32,
                };
                ScreenToClient(hwnd, &mut pt);
                let mut drag = false;
                with_setup(|st| {
                    let hdr_h = (56.0 * st.dpi).round() as i32;
                    if pt.y >= 0 && pt.y < hdr_h {
                        let on_btn = st.hits.iter().any(|h| h.contains(pt.x as f32, pt.y as f32));
                        if !on_btn {
                            drag = true;
                        }
                    }
                });
                if drag { 2 /* HTCAPTION */ } else { HTCLIENT }
            }
            WM_SETCURSOR => {
                let is_hand = with_setup(|st| st.hover.is_some()).unwrap_or(false);
                if (lparam & 0xFFFF) as isize == HTCLIENT && is_hand {
                    SetCursor(LoadCursorW(0, IDC_HAND as *const u16));
                    return 1;
                }
                DefWindowProcW(hwnd, msg, wparam, lparam)
            }
            WM_MOUSEMOVE => {
                let (mx, my) = get_mouse_lparam(lparam);
                with_setup(|st| {
                    if !st.tracking_leave {
                        let mut tme = TRACKMOUSEEVENT {
                            cb_size: size_of::<TRACKMOUSEEVENT>() as u32,
                            dw_flags: TME_LEAVE,
                            hwnd_track: hwnd,
                            dw_hover_time: 0,
                        };
                        let _ = TrackMouseEvent(&mut tme);
                        st.tracking_leave = true;
                    }
                    let new_hov = st.hits.iter().find(|h| h.contains(mx as f32, my as f32)).map(|h| h.action);
                    if new_hov != st.hover {
                        st.hover = new_hov;
                        repaint(hwnd);
                    }
                });
                0
            }
            WM_MOUSELEAVE => {
                with_setup(|st| {
                    st.tracking_leave = false;
                    if st.hover.take().is_some() {
                        repaint(hwnd);
                    }
                });
                0
            }
            WM_LBUTTONUP => {
                let (mx, my) = get_mouse_lparam(lparam);
                with_setup(|st| {
                    if let Some(act) = st.hits.iter().find(|h| h.contains(mx as f32, my as f32)).map(|h| h.action) {
                        handle_action(st, act);
                    }
                });
                0
            }
            WM_KEYDOWN => {
                match wparam {
                    VK_ESCAPE => {
                        with_setup(|st| handle_action(st, HitAction::Cancel));
                    }
                    VK_RETURN => {
                        with_setup(|st| handle_action(st, HitAction::Primary));
                    }
                    _ => {}
                }
                0
            }
            WM_PAINT => {
                let mut ps: PAINTSTRUCT = zeroed();
                let hdc = BeginPaint(hwnd, &mut ps);
                with_setup(|st| render_setup(st, hdc));
                EndPaint(hwnd, &ps);
                0
            }
            WM_CLOSE => {
                with_setup(|st| handle_action(st, HitAction::Close));
                0
            }
            _ => DefWindowProcW(hwnd, msg, wparam, lparam),
        }
    }

    pub fn show(mode: SetupMode) -> SetupResult {
        enable_dark_mode_menus();
        let hinst = unsafe { GetModuleHandleW(null()) };
        let icon_lg = create_app_hicon(32);
        let icon_sm = create_app_hicon(16);
        register_class(hinst, SETUP_CLASS, Some(setup_wndproc), icon_lg, icon_sm);

        let (lw, lh) = logical_size(&mode);
        let init_dpi = dpi_scale(0);
        let pw = (lw * init_dpi).round() as i32;
        let ph = (lh * init_dpi).round() as i32;
        let wa = desktop_layer::primary_work_area();
        let x = wa.left + ((wa.right - wa.left) - pw) / 2;
        let y = wa.top + ((wa.bottom - wa.top) - ph) / 2;

        let cls = to_wide(SETUP_CLASS);
        let title = to_wide(match mode {
            SetupMode::Install { .. } => "Searchify Setup",
            SetupMode::Update { .. } => "Update Searchify",
            SetupMode::Uninstall { .. } => "Uninstall Searchify",
            _ => "Searchify",
        });

        let hwnd = unsafe {
            CreateWindowExW(
                WS_EX_APPWINDOW,
                cls.as_ptr(),
                title.as_ptr(),
                WS_POPUP | WS_SYSMENU | WS_MINIMIZEBOX,
                x,
                y,
                pw,
                ph,
                0,
                0,
                hinst,
                null_mut(),
            )
        };
        if hwnd == 0 {
            unsafe {
                if icon_sm != 0 {
                    DestroyIcon(icon_sm);
                }
                if icon_lg != 0 {
                    DestroyIcon(icon_lg);
                }
            }
            return SetupResult::default();
        }
        configure_dwm_settings_dark(hwnd);
        let real_dpi = dpi_scale(hwnd);
        if (real_dpi - init_dpi).abs() > 0.02 {
            let rw = (lw * real_dpi).round() as i32;
            let rh = (lh * real_dpi).round() as i32;
            let rx = wa.left + ((wa.right - wa.left) - rw) / 2;
            let ry = wa.top + ((wa.bottom - wa.top) - rh) / 2;
            unsafe {
                let _ = SetWindowPos(hwnd, 0, rx, ry, rw, rh, SWP_NOZORDER | SWP_NOACTIVATE);
            }
        }
        unsafe {
            SendMessageW(hwnd, WM_SETICON, ICON_BIG, icon_lg);
            SendMessageW(hwnd, WM_SETICON, ICON_SMALL, icon_sm);
        }

        let state = SetupState {
            mode,
            result: SetupResult::default(),
            hwnd,
            canvas: Canvas::empty(),
            fonts: SetupFonts::create(real_dpi),
            dpi: real_dpi,
            hits: Vec::with_capacity(8),
            hover: None,
            tracking_leave: false,
            done: false,
        };
        SETUP_STATE.with(|c| {
            *c.borrow_mut() = Some(state);
        });

        unsafe {
            ShowWindow(hwnd, SW_SHOWNORMAL);
            SetForegroundWindow(hwnd);
            SetFocus(hwnd);
            let mut msg: MSG = zeroed();
            while GetMessageW(&mut msg, 0, 0, 0) > 0 {
                TranslateMessage(&msg);
                DispatchMessageW(&msg);
            }
        }

        let out = SETUP_STATE.with(|c| {
            if let Some(mut st) = c.borrow_mut().take() {
                st.canvas.destroy();
                st.fonts.destroy();
                unsafe {
                    DestroyWindow(st.hwnd);
                }
                st.result
            } else {
                SetupResult::default()
            }
        });
        unsafe {
            if icon_sm != 0 {
                DestroyIcon(icon_sm);
            }
            if icon_lg != 0 {
                DestroyIcon(icon_lg);
            }
        }
        out
    }
}

// ---------- Interactive Starter Customization Menu (Theme, HiDPI & Accessibility) ----------

mod starter_ui {
    use super::*;

    const STARTER_CLASS: &str = "SearchifyStarterClass";
    const ACCENT_SWATCHES: [(u32, &str); 6] = [
        (rgb(10, 132, 255), "Blue"),
        (rgb(94, 92, 230), "Indigo"),
        (rgb(48, 209, 88), "Emerald"),
        (rgb(255, 159, 10), "Amber"),
        (rgb(255, 69, 96), "Rose"),
        (rgb(100, 210, 255), "Cyan"),
    ];

    #[derive(Clone, Copy, PartialEq, Eq)]
    enum Step {
        Theme,
        Display,
        Accessibility,
        QuickStart,
    }

    impl Step {
        const ALL: [Step; 4] = [Step::Theme, Step::Display, Step::Accessibility, Step::QuickStart];
        fn index(self) -> usize {
            match self {
                Step::Theme => 0,
                Step::Display => 1,
                Step::Accessibility => 2,
                Step::QuickStart => 3,
            }
        }
        fn label(self) -> &'static str {
            match self {
                Step::Theme => "Theme & Look",
                Step::Display => "Display & HiDPI",
                Step::Accessibility => "Accessibility",
                Step::QuickStart => "Quick Start",
            }
        }
        fn next(self) -> Option<Step> {
            match self {
                Step::Theme => Some(Step::Display),
                Step::Display => Some(Step::Accessibility),
                Step::Accessibility => Some(Step::QuickStart),
                Step::QuickStart => None,
            }
        }
        fn prev(self) -> Option<Step> {
            match self {
                Step::Theme => None,
                Step::Display => Some(Step::Theme),
                Step::Accessibility => Some(Step::Display),
                Step::QuickStart => Some(Step::Accessibility),
            }
        }
    }

    #[derive(Clone, Copy, PartialEq)]
    enum HitAction {
        Close,
        Skip,
        Back,
        Next,
        GoStep(Step),
        SetUiTheme(UiTheme),
        SetAppearance(AppearanceStyle),
        SetPillPreset(ThemePreset),
        SetAccent(u32),
        SetUiScale(f32),
        SetWidgetSize(u8), // 0=Compact, 1=Standard, 2=Large
        SetFont(FontChoice),
        SetFontSize(f32),
        SetCorner(f32),
        ToggleHighContrast,
        ToggleReducedMotion,
        ToggleBoldFocus,
        ToggleLargeTargets,
        ToggleEnterHint,
        SyncWinA11y,
        SetEngine(SearchEngine),
        ToggleHotkey,
        SetHotkeyPreset(usize),
        ToggleCalc,
        ToggleLaunchLogin,
    }

    struct StarterHit {
        x: f32,
        y: f32,
        w: f32,
        h: f32,
        action: HitAction,
    }

    impl StarterHit {
        fn contains(&self, px: f32, py: f32) -> bool {
            px >= self.x && px <= self.x + self.w && py >= self.y && py <= self.y + self.h
        }
    }

    struct StarterFonts {
        title: HFONT,
        heading: HFONT,
        body: HFONT,
        body_bold: HFONT,
        small: HFONT,
        small_bold: HFONT,
        mono_sm: HFONT,
    }

    impl StarterFonts {
        fn create(dpi: f32) -> Self {
            let px = |v: f32| (v * dpi).round().max(10.0) as i32;
            Self {
                title: win32_ext::make_font("Segoe UI", px(17.5), 600, true),
                heading: win32_ext::make_font("Segoe UI", px(14.5), 600, true),
                body: win32_ext::make_font("Segoe UI", px(12.5), 400, true),
                body_bold: win32_ext::make_font("Segoe UI", px(12.5), 600, true),
                small: win32_ext::make_font("Segoe UI", px(11.0), 400, true),
                small_bold: win32_ext::make_font("Segoe UI", px(11.0), 600, true),
                mono_sm: win32_ext::make_font("Consolas", px(11.0), 400, true),
            }
        }
        fn destroy(&mut self) {
            win32_ext::delete_font(&mut self.title);
            win32_ext::delete_font(&mut self.heading);
            win32_ext::delete_font(&mut self.body);
            win32_ext::delete_font(&mut self.body_bold);
            win32_ext::delete_font(&mut self.small);
            win32_ext::delete_font(&mut self.small_bold);
            win32_ext::delete_font(&mut self.mono_sm);
        }
    }

    struct StarterState {
        settings: Settings,
        original_login: bool,
        step: Step,
        hwnd: HWND,
        canvas: Canvas,
        fonts: StarterFonts,
        win_dpi: f32,
        eff_dpi: f32,
        hits: Vec<StarterHit>,
        hover: Option<HitAction>,
        tracking_leave: bool,
        status_msg: String,
        applied: bool,
    }

    thread_local! {
        static STARTER_STATE: RefCell<Option<StarterState>> = const { RefCell::new(None) };
    }

    fn with_starter<R>(f: impl FnOnce(&mut StarterState) -> R) -> Option<R> {
        STARTER_STATE.with(|c| c.try_borrow_mut().ok()?.as_mut().map(f))
    }

    fn compute_eff_dpi(win_dpi: f32, ui_scale: f32) -> f32 {
        (win_dpi * ui_scale.clamp(0.85, 1.35)).clamp(0.85, 2.25)
    }

    fn resize_for_dpi(st: &mut StarterState) {
        let new_eff = compute_eff_dpi(st.win_dpi, st.settings.ui_scale);
        if (new_eff - st.eff_dpi).abs() < 0.02 {
            return;
        }
        st.eff_dpi = new_eff;
        st.fonts.destroy();
        st.fonts = StarterFonts::create(st.eff_dpi);
        let wa = desktop_layer::primary_work_area();
        let max_w = (wa.right - wa.left - 32).max(520);
        let max_h = (wa.bottom - wa.top - 32).max(420);
        let pw = (684.0 * st.eff_dpi).round().min(max_w as f32) as i32;
        let ph = (512.0 * st.eff_dpi).round().min(max_h as f32) as i32;
        let mut rc = RECT::default();
        unsafe { GetWindowRect(st.hwnd, &mut rc) };
        let cx = (rc.left + rc.right) / 2;
        let cy = (rc.top + rc.bottom) / 2;
        let nx = (cx - pw / 2).clamp(wa.left + 8, (wa.right - pw - 8).max(wa.left + 8));
        let ny = (cy - ph / 2).clamp(wa.top + 8, (wa.bottom - ph - 8).max(wa.top + 8));
        unsafe {
            let _ = SetWindowPos(st.hwnd, 0, nx, ny, pw, ph, SWP_NOZORDER | SWP_NOACTIVATE);
        }
    }

    fn draw_toggle_pal(canvas: &mut Canvas, x: f32, y: f32, w: f32, h: f32, on: bool, p: &UiPalette) {
        let track = if on { p.accent } else { p.toggle_off };
        let r = h * 0.5;
        canvas.fill_round_rect(x, y, w, h, r, track, 1.0);
        if p.high_contrast {
            canvas.stroke_round_rect(x, y, w, h, r, 1.2, if on { rgb(255, 255, 255) } else { p.card_border }, 1.0);
        }
        let kr = (h - 4.0).max(4.0) * 0.5;
        let kx = if on { x + w - 2.0 - kr } else { x + 2.0 + kr };
        canvas.fill_circle(kx, y + h * 0.5, kr, rgb(252, 252, 254), 1.0);
    }

    fn draw_chip(
        canvas: &mut Canvas,
        font: HFONT,
        x: f32,
        y: f32,
        w: f32,
        h: f32,
        label: &str,
        selected: bool,
        hovered: bool,
        p: &UiPalette,
        dpi: f32,
    ) {
        let r = 7.0 * dpi;
        let bg = if selected {
            p.accent
        } else if hovered {
            p.btn_sec_hover
        } else {
            p.btn_sec_bg
        };
        canvas.fill_round_rect(x, y, w, h, r, bg, 1.0);
        if !selected || p.high_contrast {
            let bc = if selected { rgb(255, 255, 255) } else { p.card_border };
            canvas.stroke_round_rect(x, y, w, h, r, if p.high_contrast { 1.4 } else { 1.0 }, bc, 1.0);
        }
        let fg = if selected { rgb(255, 255, 255) } else { p.text_primary };
        canvas.draw_text_opaque(
            x.round() as i32,
            y.round() as i32,
            w.round() as i32,
            h.round() as i32,
            label,
            font,
            fg,
            DT_CENTER | DT_VCENTER | DT_SINGLELINE,
        );
    }

    fn draw_mini_theme_card(
        canvas: &mut Canvas,
        fonts: &StarterFonts,
        x: f32,
        y: f32,
        w: f32,
        h: f32,
        theme: UiTheme,
        selected: bool,
        hovered: bool,
        p: &UiPalette,
        dpi: f32,
    ) {
        let r = 10.0 * dpi;
        let bg = if hovered { p.row_hover } else { p.card_bg };
        canvas.fill_round_rect(x, y, w, h, r, bg, 1.0);
        let bw = if selected { 2.0 * dpi } else if p.high_contrast { 1.5 } else { 1.0 };
        let bc = if selected { p.accent } else { p.card_border };
        canvas.stroke_round_rect(x, y, w, h, r, bw, bc, 1.0);

        // Mini preview viewport inside card
        let vx = x + 9.0 * dpi;
        let vy = y + 9.0 * dpi;
        let vw = w - 18.0 * dpi;
        let vh = 46.0 * dpi;
        let vr = 6.0 * dpi;
        match theme {
            UiTheme::Dark => {
                canvas.fill_round_rect(vx, vy, vw, vh, vr, rgb(22, 24, 28), 1.0);
                canvas.fill_round_rect(vx + 8.0 * dpi, vy + 15.0 * dpi, vw - 16.0 * dpi, 16.0 * dpi, 8.0 * dpi, rgb(42, 44, 50), 1.0);
                canvas.stroke_round_rect(vx + 8.0 * dpi, vy + 15.0 * dpi, vw - 16.0 * dpi, 16.0 * dpi, 8.0 * dpi, 1.0, p.accent, 0.9);
            }
            UiTheme::Light => {
                canvas.fill_round_rect(vx, vy, vw, vh, vr, rgb(228, 232, 240), 1.0);
                canvas.fill_round_rect(vx + 8.0 * dpi, vy + 15.0 * dpi, vw - 16.0 * dpi, 16.0 * dpi, 8.0 * dpi, rgb(255, 255, 255), 1.0);
                canvas.stroke_round_rect(vx + 8.0 * dpi, vy + 15.0 * dpi, vw - 16.0 * dpi, 16.0 * dpi, 8.0 * dpi, 1.0, p.accent, 0.9);
            }
            UiTheme::System => {
                // Split dark / light preview
                canvas.fill_round_rect(vx, vy, vw, vh, vr, rgb(22, 24, 28), 1.0);
                canvas.fill_rect(vx + vw * 0.5, vy, vw * 0.5, vh, rgb(232, 236, 242), 1.0);
                canvas.stroke_round_rect(vx, vy, vw, vh, vr, 1.0, p.card_border, 0.8);
                canvas.fill_round_rect(vx + 8.0 * dpi, vy + 15.0 * dpi, vw - 16.0 * dpi, 16.0 * dpi, 8.0 * dpi, rgb(64, 70, 84), 0.95);
                canvas.stroke_round_rect(vx + 8.0 * dpi, vy + 15.0 * dpi, vw - 16.0 * dpi, 16.0 * dpi, 8.0 * dpi, 1.0, p.accent, 0.9);
            }
        }
        let lbl = match theme {
            UiTheme::Dark => "Dark",
            UiTheme::Light => "Light",
            UiTheme::System => "Match Windows",
        };
        canvas.draw_text_opaque(
            (x + 8.0 * dpi) as i32,
            (vy + vh + 5.0 * dpi) as i32,
            (w - 16.0 * dpi) as i32,
            (20.0 * dpi) as i32,
            lbl,
            if selected { fonts.small_bold } else { fonts.small },
            if selected { p.accent } else { p.text_primary },
            DT_CENTER | DT_VCENTER | DT_SINGLELINE,
        );
    }

    fn render_starter(st: &mut StarterState, hdc_dst: HDC) {
        let mut rc = RECT::default();
        unsafe { GetClientRect(st.hwnd, &mut rc) };
        let cw = (rc.right - rc.left).max(1);
        let ch = (rc.bottom - rc.top).max(1);
        if !st.canvas.ensure(cw, ch) {
            return;
        }
        let dpi = st.eff_dpi;
        let s = |v: f32| v * dpi;
        let w = cw as f32;
        let h = ch as f32;
        let p = st.settings.ui_palette();
        let border_w = if p.high_contrast { 1.6 } else { 1.0 };

        st.hits.clear();

        // Main surface
        st.canvas.fill_opaque(p.content_bg);

        // Header bar
        let hdr_h = s(54.0);
        st.canvas.fill_rect(0.0, 0.0, w, hdr_h, p.sidebar_bg, 1.0);
        st.canvas.fill_rect(0.0, hdr_h - 1.0, w, 1.0, p.divider, 1.0);

        // Left sidebar
        let sb_w = s(174.0);
        let footer_h = s(62.0);
        let footer_y = h - footer_h;
        st.canvas.fill_rect(0.0, hdr_h, sb_w, footer_y - hdr_h, p.sidebar_bg, 1.0);
        st.canvas.fill_rect(sb_w - 1.0, hdr_h, 1.0, footer_y - hdr_h, p.divider, 1.0);

        // Footer bar
        st.canvas.fill_rect(0.0, footer_y, w, footer_h, p.sidebar_bg, 1.0);
        st.canvas.fill_rect(0.0, footer_y, w, 1.0, p.divider, 1.0);

        // Subtle outer border
        st.canvas.stroke_round_rect(0.5, 0.5, w - 1.0, h - 1.0, s(8.0), border_w, p.card_border, 0.9);

        // Header badge & title
        let ic_cx = s(30.0);
        let ic_cy = hdr_h * 0.5;
        st.canvas.fill_circle(ic_cx, ic_cy, s(14.0), if p.is_light { rgb(255, 255, 255) } else { rgb(28, 28, 32) }, 1.0);
        st.canvas.stroke_circle(ic_cx, ic_cy, s(14.0), 1.25, p.card_border, 1.0);
        st.canvas.icon_search(ic_cx, ic_cy, s(14.5), if p.is_light { p.text_primary } else { rgb(236, 236, 240) }, 1.0);

        let title_txt = "Welcome to Searchify";
        let (tw_hdr, _) = st.canvas.measure_text(st.fonts.heading, title_txt);
        st.canvas.draw_text_opaque(
            s(52.0) as i32,
            0,
            tw_hdr + s(10.0) as i32,
            hdr_h as i32,
            title_txt,
            st.fonts.heading,
            p.text_primary,
            DT_LEFT | DT_VCENTER | DT_SINGLELINE,
        );
        // Version pill
        let (vw_b, _) = st.canvas.measure_text(st.fonts.small, APP_VERSION_LABEL);
        let vpill_w = vw_b as f32 + s(16.0);
        let vpill_h = s(21.0);
        let vpill_x = s(52.0) + tw_hdr as f32 + s(12.0);
        let vpill_y = (hdr_h - vpill_h) * 0.5;
        let vpill_bg = if p.is_light { lerp_rgb(p.accent, rgb(255, 255, 255), 0.86) } else { lerp_rgb(p.accent, rgb(18, 18, 22), 0.78) };
        st.canvas.fill_round_rect(vpill_x, vpill_y, vpill_w, vpill_h, vpill_h * 0.5, vpill_bg, 1.0);
        st.canvas.stroke_round_rect(vpill_x, vpill_y, vpill_w, vpill_h, vpill_h * 0.5, 1.0, p.accent, 0.45);
        st.canvas.draw_text_opaque(
            vpill_x as i32,
            vpill_y as i32,
            vpill_w as i32,
            vpill_h as i32,
            APP_VERSION_LABEL,
            st.fonts.small_bold,
            p.accent,
            DT_CENTER | DT_VCENTER | DT_SINGLELINE,
        );

        // Close button
        let cls_w = s(46.0);
        let cls_x = w - cls_w;
        let cls_hov = st.hover == Some(HitAction::Close);
        if cls_hov {
            st.canvas.fill_rect(cls_x, 1.0, cls_w - 1.0, hdr_h - 2.0, p.danger, 1.0);
        }
        st.canvas.icon_clear(
            cls_x + cls_w * 0.5,
            ic_cy,
            s(15.5),
            if cls_hov { rgb(255, 255, 255) } else { p.text_primary },
            if cls_hov { 1.0 } else { 0.85 },
        );
        st.hits.push(StarterHit { x: cls_x, y: 0.0, w: cls_w, h: hdr_h, action: HitAction::Close });

        // Sidebar step list
        let mut sy = hdr_h + s(16.0);
        let step_h = s(38.0);
        for step in Step::ALL {
            let active = st.step == step;
            let act = HitAction::GoStep(step);
            let hov = st.hover == Some(act);
            let sx = s(10.0);
            let sw = sb_w - s(20.0);
            if active {
                st.canvas.fill_round_rect(sx, sy, sw, step_h, s(8.0), p.accent, 1.0);
            } else if hov {
                st.canvas.fill_round_rect(sx, sy, sw, step_h, s(8.0), p.row_hover, 1.0);
            }
            // Step number circle
            let num_cx = sx + s(17.0);
            let num_cy = sy + step_h * 0.5;
            let completed = step.index() < st.step.index();
            let c_bg = if active {
                rgb(255, 255, 255)
            } else if completed {
                p.accent
            } else {
                p.btn_sec_bg
            };
            st.canvas.fill_circle(num_cx, num_cy, s(9.5), c_bg, if active { 0.25 } else { 1.0 });
            if completed && !active {
                st.canvas.icon_check(num_cx, num_cy, s(10.5), rgb(255, 255, 255), 1.0);
            } else {
                st.canvas.draw_text_opaque(
                    (num_cx - s(10.0)) as i32,
                    (num_cy - s(10.0)) as i32,
                    s(20.0) as i32,
                    s(20.0) as i32,
                    &format!("{}", step.index() + 1),
                    st.fonts.small_bold,
                    if active { rgb(255, 255, 255) } else { p.text_muted },
                    DT_CENTER | DT_VCENTER | DT_SINGLELINE,
                );
            }
            st.canvas.draw_text_opaque(
                (sx + s(34.0)) as i32,
                sy as i32,
                (sw - s(40.0)) as i32,
                step_h as i32,
                step.label(),
                if active { st.fonts.body_bold } else { st.fonts.body },
                if active { rgb(255, 255, 255) } else { p.text_primary },
                DT_LEFT | DT_VCENTER | DT_SINGLELINE,
            );
            st.hits.push(StarterHit { x: sx, y: sy, w: sw, h: step_h, action: act });
            sy += step_h + s(6.0);
        }

        // Content area
        let cx0 = sb_w + s(22.0);
        let cw_area = w - sb_w - s(44.0);
        let mut y = hdr_h + s(18.0);

        let draw_card = |canvas: &mut Canvas, cy: f32, ch_c: f32| {
            canvas.fill_round_rect(cx0, cy, cw_area, ch_c, s(10.0), p.card_bg, 1.0);
            canvas.stroke_round_rect(cx0, cy, cw_area, ch_c, s(10.0), border_w, p.card_border, 1.0);
        };

        match st.step {
            Step::Theme => {
                st.canvas.draw_text_opaque(cx0 as i32, y as i32, cw_area as i32, s(24.0) as i32, "Choose your theme & look", st.fonts.title, p.text_primary, DT_LEFT | DT_VCENTER | DT_SINGLELINE);
                y += s(24.0);
                st.canvas.draw_text_opaque(cx0 as i32, y as i32, cw_area as i32, s(18.0) as i32, "Switch between Dark, Light, or match Windows — previews update live.", st.fonts.small, p.text_muted, DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS);
                y += s(24.0);

                // Live pill preview card
                let prev_h = s(68.0);
                draw_card(&mut st.canvas, y, prev_h);
                let (pbg, ptxt, phint, pbdr) = st.settings.colors();
                let pw_mini = (cw_area - s(56.0)).min(s(360.0));
                let ph_mini = s(38.0);
                let px_m = cx0 + (cw_area - pw_mini) * 0.5;
                let py_m = y + (prev_h - ph_mini) * 0.5;
                let pr_m = (st.settings.corner_radius * dpi * 0.85).min(ph_mini * 0.5);
                if st.settings.appearance_style == AppearanceStyle::LiquidGlass && !st.settings.high_contrast {
                    st.canvas.fill_liquid_glass_panel(px_m, py_m, pw_mini, ph_mini, pr_m, dpi, pbg, 0.92, true, 0.6, 0.6, st.settings.accent_color);
                } else {
                    st.canvas.fill_round_rect(px_m, py_m, pw_mini, ph_mini, pr_m, pbg, 1.0);
                    let bw = if st.settings.focus_ring_bold { 2.4 * dpi } else if st.settings.high_contrast { 1.8 * dpi } else { 1.2 * dpi };
                    st.canvas.stroke_round_rect(px_m, py_m, pw_mini, ph_mini, pr_m, bw, if st.settings.focus_ring_bold { st.settings.accent_color } else { pbdr }, 1.0);
                }
                st.canvas.icon_search(px_m + s(20.0), py_m + ph_mini * 0.5, s(14.0), if st.settings.tint_icons_accent { st.settings.accent_color } else { phint }, 1.0);
                st.canvas.draw_text_opaque(
                    (px_m + s(38.0)) as i32, py_m as i32, (pw_mini - s(96.0)) as i32, ph_mini as i32,
                    "Search anything…   2+2", st.fonts.body, ptxt, DT_LEFT | DT_VCENTER | DT_SINGLELINE,
                );
                if st.settings.calc_enabled {
                    st.canvas.draw_text_opaque(
                        (px_m + pw_mini - s(56.0)) as i32, py_m as i32, s(42.0) as i32, ph_mini as i32,
                        "= 4", st.fonts.body_bold, phint, 0x0002 | DT_VCENTER | DT_SINGLELINE,
                    );
                }
                y += prev_h + s(14.0);

                // 3 Theme cards: Dark, Light, Match Windows
                let gap = s(10.0);
                let card_w = (cw_area - gap * 2.0) / 3.0;
                let card_h = s(86.0);
                for (i, th) in UiTheme::ALL.iter().enumerate() {
                    let tx = cx0 + (card_w + gap) * i as f32;
                    let act = HitAction::SetUiTheme(*th);
                    draw_mini_theme_card(&mut st.canvas, &st.fonts, tx, y, card_w, card_h, *th, st.settings.ui_theme == *th, st.hover == Some(act), &p, dpi);
                    st.hits.push(StarterHit { x: tx, y, w: card_w, h: card_h, action: act });
                }
                y += card_h + s(14.0);

                // Style + Pill Preset + Accent card
                let opt_h = s(126.0);
                draw_card(&mut st.canvas, y, opt_h);
                let row_h = s(42.0);
                // Row 1: Appearance Style
                st.canvas.draw_text_opaque((cx0 + s(14.0)) as i32, y as i32, s(120.0) as i32, row_h as i32, "Surface style", st.fonts.body_bold, p.text_primary, DT_LEFT | DT_VCENTER | DT_SINGLELINE);
                let mut bx = cx0 + cw_area - s(14.0) - s(196.0);
                for (lbl, st_val, cw_b) in [("Classic", AppearanceStyle::Classic, s(86.0)), ("Liquid Glass", AppearanceStyle::LiquidGlass, s(102.0))] {
                    let act = HitAction::SetAppearance(st_val);
                    draw_chip(&mut st.canvas, st.fonts.small_bold, bx, y + s(8.0), cw_b, s(26.0), lbl, st.settings.appearance_style == st_val, st.hover == Some(act), &p, dpi);
                    st.hits.push(StarterHit { x: bx, y: y + s(8.0), w: cw_b, h: s(26.0), action: act });
                    bx += cw_b + s(8.0);
                }
                st.canvas.fill_rect(cx0 + s(14.0), y + row_h, cw_area - s(28.0), 1.0, p.divider, 1.0);

                // Row 2: Pill Preset
                let r2 = y + row_h;
                st.canvas.draw_text_opaque((cx0 + s(14.0)) as i32, r2 as i32, s(110.0) as i32, row_h as i32, "Pill colors", st.fonts.body_bold, p.text_primary, DT_LEFT | DT_VCENTER | DT_SINGLELINE);
                let presets = [("Charcoal", ThemePreset::DarkCharcoal), ("OLED", ThemePreset::MidnightOled), ("Slate", ThemePreset::FrostedSlate), ("Light", ThemePreset::Light)];
                let p_chip_w = s(68.0);
                let p_start = cx0 + cw_area - s(14.0) - (p_chip_w * 4.0 + s(6.0) * 3.0);
                for (i, (lbl, pr)) in presets.iter().enumerate() {
                    let px = p_start + (p_chip_w + s(6.0)) * i as f32;
                    let act = HitAction::SetPillPreset(*pr);
                    draw_chip(&mut st.canvas, st.fonts.small, px, r2 + s(8.0), p_chip_w, s(26.0), lbl, st.settings.theme_preset == *pr, st.hover == Some(act), &p, dpi);
                    st.hits.push(StarterHit { x: px, y: r2 + s(8.0), w: p_chip_w, h: s(26.0), action: act });
                }
                st.canvas.fill_rect(cx0 + s(14.0), r2 + row_h, cw_area - s(28.0), 1.0, p.divider, 1.0);

                // Row 3: Accent Color Swatches
                let r3 = r2 + row_h;
                st.canvas.draw_text_opaque((cx0 + s(14.0)) as i32, r3 as i32, s(120.0) as i32, row_h as i32, "Accent color", st.fonts.body_bold, p.text_primary, DT_LEFT | DT_VCENTER | DT_SINGLELINE);
                let sw_sz = s(22.0);
                let sw_gap = s(10.0);
                let sw_start = cx0 + cw_area - s(14.0) - (sw_sz * ACCENT_SWATCHES.len() as f32 + sw_gap * (ACCENT_SWATCHES.len() - 1) as f32);
                for (i, (col, _)) in ACCENT_SWATCHES.iter().enumerate() {
                    let scx = sw_start + (sw_sz + sw_gap) * i as f32 + sw_sz * 0.5;
                    let scy = r3 + row_h * 0.5;
                    let act = HitAction::SetAccent(*col);
                    let sel = st.settings.accent_color == *col;
                    if sel {
                        st.canvas.stroke_circle(scx, scy, sw_sz * 0.5 + s(3.0), 1.8 * dpi, *col, 1.0);
                    } else if st.hover == Some(act) {
                        st.canvas.stroke_circle(scx, scy, sw_sz * 0.5 + s(2.5), 1.2 * dpi, p.text_muted, 0.7);
                    }
                    st.canvas.fill_circle(scx, scy, sw_sz * 0.5, *col, 1.0);
                    if sel {
                        st.canvas.icon_check(scx, scy, s(11.0), rgb(255, 255, 255), 1.0);
                    }
                    st.hits.push(StarterHit { x: scx - sw_sz * 0.65, y: scy - sw_sz * 0.65, w: sw_sz * 1.3, h: sw_sz * 1.3, action: act });
                }
            }
            Step::Display => {
                st.canvas.draw_text_opaque(cx0 as i32, y as i32, cw_area as i32, s(24.0) as i32, "Display & High-DPI Scaling", st.fonts.title, p.text_primary, DT_LEFT | DT_VCENTER | DT_SINGLELINE);
                y += s(24.0);
                st.canvas.draw_text_opaque(cx0 as i32, y as i32, cw_area as i32, s(18.0) as i32, "Crisp per-monitor DPI rendering plus an optional custom UI scale.", st.fonts.small, p.text_muted, DT_LEFT | DT_VCENTER | DT_SINGLELINE);
                y += s(26.0);

                // Live DPI readout banner
                let info_h = s(52.0);
                draw_card(&mut st.canvas, y, info_h);
                let mon_dpi = (st.win_dpi * 96.0).round() as i32;
                let mon_pct = (st.win_dpi * 100.0).round() as i32;
                let ui_pct = (st.settings.ui_scale * 100.0).round() as i32;
                let eff_pct = (st.win_dpi * st.settings.ui_scale * 100.0).round() as i32;
                st.canvas.draw_text_opaque(
                    (cx0 + s(16.0)) as i32, (y + s(8.0)) as i32, (cw_area - s(32.0)) as i32, s(18.0) as i32,
                    &format!("Detected display: {} DPI ({}%)", mon_dpi, mon_pct),
                    st.fonts.body_bold, p.text_primary, DT_LEFT | DT_VCENTER | DT_SINGLELINE,
                );
                st.canvas.draw_text_opaque(
                    (cx0 + s(16.0)) as i32, (y + s(27.0)) as i32, (cw_area - s(32.0)) as i32, s(16.0) as i32,
                    &format!("App UI scale: {}%  ·  Effective crisp scale: {}%", ui_pct, eff_pct),
                    st.fonts.mono_sm, p.accent, DT_LEFT | DT_VCENTER | DT_SINGLELINE,
                );
                y += info_h + s(14.0);

                // Scale & geometry card
                let row_h = s(48.0);
                draw_card(&mut st.canvas, y, row_h * 5.0);

                // Row 1: UI Scale presets
                st.canvas.draw_text_opaque((cx0 + s(14.0)) as i32, y as i32, s(120.0) as i32, row_h as i32, "UI scale", st.fonts.body_bold, p.text_primary, DT_LEFT | DT_VCENTER | DT_SINGLELINE);
                let scales: [(f32, &str); 5] = [(0.85, "85%"), (1.0, "100%"), (1.25, "125%"), (1.5, "150%"), (1.75, "175%")];
                let sc_w = s(52.0);
                let sc_start = cx0 + cw_area - s(14.0) - (sc_w * 5.0 + s(6.0) * 4.0);
                for (i, (val, lbl)) in scales.iter().enumerate() {
                    let bx = sc_start + (sc_w + s(6.0)) * i as f32;
                    let act = HitAction::SetUiScale(*val);
                    let sel = (st.settings.ui_scale - *val).abs() < 0.04;
                    draw_chip(&mut st.canvas, st.fonts.small_bold, bx, y + s(10.0), sc_w, s(28.0), lbl, sel, st.hover == Some(act), &p, dpi);
                    st.hits.push(StarterHit { x: bx, y: y + s(10.0), w: sc_w, h: s(28.0), action: act });
                }
                st.canvas.fill_rect(cx0 + s(14.0), y + row_h, cw_area - s(28.0), 1.0, p.divider, 1.0);

                // Row 2: Widget size
                let r2 = y + row_h;
                st.canvas.draw_text_opaque((cx0 + s(14.0)) as i32, r2 as i32, s(120.0) as i32, row_h as i32, "Widget size", st.fonts.body_bold, p.text_primary, DT_LEFT | DT_VCENTER | DT_SINGLELINE);
                let sizes = [(0u8, "Compact", 340.0f32), (1u8, "Standard", 420.0f32), (2u8, "Large", 520.0f32)];
                let sz_w = s(80.0);
                let sz_start = cx0 + cw_area - s(14.0) - (sz_w * 3.0 + s(6.0) * 2.0);
                for (i, (id, lbl, target_w)) in sizes.iter().enumerate() {
                    let bx = sz_start + (sz_w + s(6.0)) * i as f32;
                    let act = HitAction::SetWidgetSize(*id);
                    let sel = (st.settings.width - *target_w).abs() < 25.0;
                    draw_chip(&mut st.canvas, st.fonts.small_bold, bx, r2 + s(10.0), sz_w, s(28.0), lbl, sel, st.hover == Some(act), &p, dpi);
                    st.hits.push(StarterHit { x: bx, y: r2 + s(10.0), w: sz_w, h: s(28.0), action: act });
                }
                st.canvas.fill_rect(cx0 + s(14.0), r2 + row_h, cw_area - s(28.0), 1.0, p.divider, 1.0);

                // Row 3: Font Family
                let r3 = r2 + row_h;
                st.canvas.draw_text_opaque((cx0 + s(14.0)) as i32, r3 as i32, s(120.0) as i32, row_h as i32, "Font style", st.fonts.body_bold, p.text_primary, DT_LEFT | DT_VCENTER | DT_SINGLELINE);
                let f_opts = [("Sans (Segoe UI)", FontChoice::Sans, s(118.0)), ("Mono (Consolas)", FontChoice::Mono, s(118.0))];
                let mut fx = cx0 + cw_area - s(14.0) - s(244.0);
                for (lbl, fc, fw) in f_opts {
                    let act = HitAction::SetFont(fc);
                    draw_chip(&mut st.canvas, st.fonts.small_bold, fx, r3 + s(10.0), fw, s(28.0), lbl, st.settings.font_choice == fc, st.hover == Some(act), &p, dpi);
                    st.hits.push(StarterHit { x: fx, y: r3 + s(10.0), w: fw, h: s(28.0), action: act });
                    fx += fw + s(8.0);
                }
                st.canvas.fill_rect(cx0 + s(14.0), r3 + row_h, cw_area - s(28.0), 1.0, p.divider, 1.0);

                // Row 4: Font Size
                let r4 = r3 + row_h;
                st.canvas.draw_text_opaque((cx0 + s(14.0)) as i32, r4 as i32, s(120.0) as i32, row_h as i32, "Text size", st.fonts.body_bold, p.text_primary, DT_LEFT | DT_VCENTER | DT_SINGLELINE);
                let fs_opts = [(13.0f32, "13 px"), (16.0, "16 px"), (18.0, "18 px"), (21.0, "21 px")];
                let fs_w = s(60.0);
                let fs_start = cx0 + cw_area - s(14.0) - (fs_w * 4.0 + s(6.0) * 3.0);
                for (i, (val, lbl)) in fs_opts.iter().enumerate() {
                    let bx = fs_start + (fs_w + s(6.0)) * i as f32;
                    let act = HitAction::SetFontSize(*val);
                    let sel = (st.settings.font_size - *val).abs() < 1.0;
                    draw_chip(&mut st.canvas, st.fonts.small_bold, bx, r4 + s(10.0), fs_w, s(28.0), lbl, sel, st.hover == Some(act), &p, dpi);
                    st.hits.push(StarterHit { x: bx, y: r4 + s(10.0), w: fs_w, h: s(28.0), action: act });
                }
                st.canvas.fill_rect(cx0 + s(14.0), r4 + row_h, cw_area - s(28.0), 1.0, p.divider, 1.0);

                // Row 5: Corner Shape
                let r5 = r4 + row_h;
                st.canvas.draw_text_opaque((cx0 + s(14.0)) as i32, r5 as i32, s(120.0) as i32, row_h as i32, "Corner shape", st.fonts.body_bold, p.text_primary, DT_LEFT | DT_VCENTER | DT_SINGLELINE);
                let c_opts = [(4.0f32, "Sharp"), (12.0, "Rounded"), (24.0, "Pill")];
                let c_w = s(78.0);
                let c_start = cx0 + cw_area - s(14.0) - (c_w * 3.0 + s(6.0) * 2.0);
                for (i, (val, lbl)) in c_opts.iter().enumerate() {
                    let bx = c_start + (c_w + s(6.0)) * i as f32;
                    let act = HitAction::SetCorner(*val);
                    let sel = (st.settings.corner_radius - *val).abs() < 4.5;
                    draw_chip(&mut st.canvas, st.fonts.small_bold, bx, r5 + s(10.0), c_w, s(28.0), lbl, sel, st.hover == Some(act), &p, dpi);
                    st.hits.push(StarterHit { x: bx, y: r5 + s(10.0), w: c_w, h: s(28.0), action: act });
                }
            }
            Step::Accessibility => {
                st.canvas.draw_text_opaque(cx0 as i32, y as i32, cw_area as i32, s(24.0) as i32, "Accessibility", st.fonts.title, p.text_primary, DT_LEFT | DT_VCENTER | DT_SINGLELINE);
                y += s(24.0);
                st.canvas.draw_text_opaque(cx0 as i32, y as i32, cw_area as i32, s(18.0) as i32, "Optimize contrast, motion, focus visibility, and target sizes.", st.fonts.small, p.text_muted, DT_LEFT | DT_VCENTER | DT_SINGLELINE);
                y += s(26.0);

                let row_h = s(50.0);
                draw_card(&mut st.canvas, y, row_h * 5.0);
                let rows: [(&str, &str, bool, HitAction); 5] = [
                    ("High contrast mode", "Stronger borders, solid backgrounds, sharper text contrast", st.settings.high_contrast, HitAction::ToggleHighContrast),
                    ("Reduced motion", "Disable glows, bounces, icon motion, and typing animations", st.settings.reduced_motion, HitAction::ToggleReducedMotion),
                    ("Bold keyboard focus ring", "Thicker accent outline when the search pill is focused", st.settings.focus_ring_bold, HitAction::ToggleBoldFocus),
                    ("Larger click targets", "Extra height and padding for easier mouse or touch input", st.settings.large_targets, HitAction::ToggleLargeTargets),
                    ("Always show Enter hint", "Display a clear Enter keycap cue while typing queries", st.settings.show_enter_hint, HitAction::ToggleEnterHint),
                ];
                let tw = s(38.0);
                let th = s(22.0);
                for (i, (label, sub, on, act)) in rows.iter().enumerate() {
                    let ry = y + row_h * i as f32;
                    if i > 0 {
                        st.canvas.fill_rect(cx0 + s(14.0), ry, cw_area - s(28.0), 1.0, p.divider, 1.0);
                    }
                    if st.hover == Some(*act) {
                        st.canvas.fill_round_rect(cx0 + s(2.0), ry + s(2.0), cw_area - s(4.0), row_h - s(4.0), s(8.0), p.row_hover, 1.0);
                    }
                    st.canvas.draw_text_opaque((cx0 + s(14.0)) as i32, (ry + s(7.0)) as i32, (cw_area - s(76.0)) as i32, s(18.0) as i32, label, st.fonts.body_bold, p.text_primary, DT_LEFT | DT_VCENTER | DT_SINGLELINE);
                    st.canvas.draw_text_opaque((cx0 + s(14.0)) as i32, (ry + s(25.0)) as i32, (cw_area - s(76.0)) as i32, s(16.0) as i32, sub, st.fonts.small, p.text_muted, DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS);
                    draw_toggle_pal(&mut st.canvas, cx0 + cw_area - s(14.0) - tw, ry + (row_h - th) * 0.5, tw, th, *on, &p);
                    st.hits.push(StarterHit { x: cx0, y: ry, w: cw_area, h: row_h, action: *act });
                }
                y += row_h * 5.0 + s(14.0);

                // Sync with Windows Accessibility button
                let btn_w = s(226.0);
                let btn_h = s(32.0);
                let sync_act = HitAction::SyncWinA11y;
                draw_chip(&mut st.canvas, st.fonts.small_bold, cx0, y, btn_w, btn_h, "Sync Windows Accessibility", false, st.hover == Some(sync_act), &p, dpi);
                st.hits.push(StarterHit { x: cx0, y, w: btn_w, h: btn_h, action: sync_act });
                if !st.status_msg.is_empty() {
                    st.canvas.draw_text_opaque(
                        (cx0 + btn_w + s(12.0)) as i32, y as i32, (cw_area - btn_w - s(12.0)) as i32, btn_h as i32,
                        &st.status_msg, st.fonts.small, p.accent, DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS,
                    );
                }
            }
            Step::QuickStart => {
                st.canvas.draw_text_opaque(cx0 as i32, y as i32, cw_area as i32, s(24.0) as i32, "Quick Start Defaults", st.fonts.title, p.text_primary, DT_LEFT | DT_VCENTER | DT_SINGLELINE);
                y += s(24.0);
                st.canvas.draw_text_opaque(cx0 as i32, y as i32, cw_area as i32, s(18.0) as i32, "Pick your default engine, summon shortcut, and startup behavior.", st.fonts.small, p.text_muted, DT_LEFT | DT_VCENTER | DT_SINGLELINE);
                y += s(26.0);

                // Search engine card
                let eng_h = s(64.0);
                draw_card(&mut st.canvas, y, eng_h);
                st.canvas.draw_text_opaque((cx0 + s(14.0)) as i32, (y + s(8.0)) as i32, cw_area as i32, s(16.0) as i32, "Default search engine", st.fonts.small_bold, p.text_muted, DT_LEFT | DT_VCENTER | DT_SINGLELINE);
                let engs = [(SearchEngine::DuckDuckGo, "DuckDuckGo"), (SearchEngine::Google, "Google"), (SearchEngine::Brave, "Brave"), (SearchEngine::Startpage, "Startpage")];
                let ew = (cw_area - s(28.0) - s(6.0) * 3.0) / 4.0;
                for (i, (eng, lbl)) in engs.iter().enumerate() {
                    let bx = cx0 + s(14.0) + (ew + s(6.0)) * i as f32;
                    let act = HitAction::SetEngine(*eng);
                    draw_chip(&mut st.canvas, st.fonts.small_bold, bx, y + s(28.0), ew, s(26.0), lbl, st.settings.engine == *eng, st.hover == Some(act), &p, dpi);
                    st.hits.push(StarterHit { x: bx, y: y + s(28.0), w: ew, h: s(26.0), action: act });
                }
                y += eng_h + s(14.0);

                // Hotkey card
                let hk_h = s(92.0);
                draw_card(&mut st.canvas, y, hk_h);
                let tw = s(38.0);
                let th = s(22.0);
                st.canvas.draw_text_opaque((cx0 + s(14.0)) as i32, (y + s(7.0)) as i32, (cw_area - s(76.0)) as i32, s(18.0) as i32, "Global summon hotkey", st.fonts.body_bold, p.text_primary, DT_LEFT | DT_VCENTER | DT_SINGLELINE);
                st.canvas.draw_text_opaque((cx0 + s(14.0)) as i32, (y + s(25.0)) as i32, (cw_area - s(76.0)) as i32, s(16.0) as i32, &format!("Current: {}  (turn off to use desktop click & tray only)", st.settings.hotkey_str), st.fonts.small, p.text_muted, DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS);
                draw_toggle_pal(&mut st.canvas, cx0 + cw_area - s(14.0) - tw, y + s(12.0), tw, th, st.settings.hotkey_enabled, &p);
                st.hits.push(StarterHit { x: cx0, y, w: cw_area, h: s(46.0), action: HitAction::ToggleHotkey });
                st.canvas.fill_rect(cx0 + s(14.0), y + s(48.0), cw_area - s(28.0), 1.0, p.divider, 1.0);
                let h_presets = [(0usize, "Ctrl+Alt+Space"), (1usize, "Alt+Space"), (2usize, "Alt+`")];
                let hw = (cw_area - s(28.0) - s(8.0) * 2.0) / 3.0;
                for (i, (idx, lbl)) in h_presets.iter().enumerate() {
                    let bx = cx0 + s(14.0) + (hw + s(8.0)) * i as f32;
                    let act = HitAction::SetHotkeyPreset(*idx);
                    let sel = st.settings.hotkey_str == *lbl;
                    draw_chip(&mut st.canvas, st.fonts.small_bold, bx, y + s(57.0), hw, s(26.0), lbl, sel, st.hover == Some(act), &p, dpi);
                    st.hits.push(StarterHit { x: bx, y: y + s(57.0), w: hw, h: s(26.0), action: act });
                }
                y += hk_h + s(14.0);

                // Quick Calc & Launch at Login card
                let row_h = s(50.0);
                draw_card(&mut st.canvas, y, row_h * 2.0);
                let q_rows = [
                    ("Live quick calculator", "Evaluate math like 24*7 right inside the pill", st.settings.calc_enabled, HitAction::ToggleCalc),
                    ("Launch with Windows", "Start Searchify automatically when you sign in", st.settings.launch_at_login, HitAction::ToggleLaunchLogin),
                ];
                for (i, (label, sub, on, act)) in q_rows.iter().enumerate() {
                    let ry = y + row_h * i as f32;
                    if i > 0 {
                        st.canvas.fill_rect(cx0 + s(14.0), ry, cw_area - s(28.0), 1.0, p.divider, 1.0);
                    }
                    if st.hover == Some(*act) {
                        st.canvas.fill_round_rect(cx0 + s(2.0), ry + s(2.0), cw_area - s(4.0), row_h - s(4.0), s(8.0), p.row_hover, 1.0);
                    }
                    st.canvas.draw_text_opaque((cx0 + s(14.0)) as i32, (ry + s(7.0)) as i32, (cw_area - s(76.0)) as i32, s(18.0) as i32, label, st.fonts.body_bold, p.text_primary, DT_LEFT | DT_VCENTER | DT_SINGLELINE);
                    st.canvas.draw_text_opaque((cx0 + s(14.0)) as i32, (ry + s(25.0)) as i32, (cw_area - s(76.0)) as i32, s(16.0) as i32, sub, st.fonts.small, p.text_muted, DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS);
                    draw_toggle_pal(&mut st.canvas, cx0 + cw_area - s(14.0) - tw, ry + (row_h - th) * 0.5, tw, th, *on, &p);
                    st.hits.push(StarterHit { x: cx0, y: ry, w: cw_area, h: row_h, action: *act });
                }
            }
        }

        // Footer controls
        let btn_h = s(34.0);
        let btn_y = footer_y + (footer_h - btn_h) * 0.5;
        let step_note = format!(
            "Step {} of 4  ·  {} mode",
            st.step.index() + 1,
            if p.is_light { "Light" } else { "Dark" }
        );
        st.canvas.draw_text_opaque(
            s(18.0) as i32,
            btn_y as i32,
            s(210.0) as i32,
            btn_h as i32,
            &step_note,
            st.fonts.small,
            p.text_muted,
            DT_LEFT | DT_VCENTER | DT_SINGLELINE,
        );

        let is_last = st.step == Step::QuickStart;
        let primary_lbl = if is_last { "Finish & Launch" } else { "Next" };
        let primary_w = if is_last { s(138.0) } else { s(98.0) };
        let px = w - s(22.0) - primary_w;
        let p_hov = st.hover == Some(HitAction::Next);
        st.canvas.fill_round_rect(px, btn_y, primary_w, btn_h, s(8.0), if p_hov { p.accent_hover } else { p.accent }, 1.0);
        st.canvas.draw_text_opaque(
            px as i32, btn_y as i32, primary_w as i32, btn_h as i32,
            primary_lbl, st.fonts.body_bold, rgb(255, 255, 255), DT_CENTER | DT_VCENTER | DT_SINGLELINE,
        );
        st.hits.push(StarterHit { x: px, y: btn_y, w: primary_w, h: btn_h, action: HitAction::Next });

        let mut left_btn_x = px - s(10.0);
        if st.step.prev().is_some() {
            let bw_back = s(84.0);
            left_btn_x -= bw_back;
            let b_hov = st.hover == Some(HitAction::Back);
            st.canvas.fill_round_rect(left_btn_x, btn_y, bw_back, btn_h, s(8.0), if b_hov { p.btn_sec_hover } else { p.btn_sec_bg }, 1.0);
            st.canvas.stroke_round_rect(left_btn_x, btn_y, bw_back, btn_h, s(8.0), border_w, p.card_border, 1.0);
            st.canvas.draw_text_opaque(
                left_btn_x as i32, btn_y as i32, bw_back as i32, btn_h as i32,
                "Back", st.fonts.body, p.text_primary, DT_CENTER | DT_VCENTER | DT_SINGLELINE,
            );
            st.hits.push(StarterHit { x: left_btn_x, y: btn_y, w: bw_back, h: btn_h, action: HitAction::Back });
            left_btn_x -= s(10.0);
        }

        let skip_w = s(92.0);
        let skip_x = left_btn_x - skip_w;
        let sk_hov = st.hover == Some(HitAction::Skip);
        if sk_hov {
            st.canvas.fill_round_rect(skip_x, btn_y, skip_w, btn_h, s(8.0), p.row_hover, 1.0);
        }
        st.canvas.draw_text_opaque(
            skip_x as i32, btn_y as i32, skip_w as i32, btn_h as i32,
            "Skip for now", st.fonts.small, p.text_muted, DT_CENTER | DT_VCENTER | DT_SINGLELINE,
        );
        st.hits.push(StarterHit { x: skip_x, y: btn_y, w: skip_w, h: btn_h, action: HitAction::Skip });

        unsafe {
            BitBlt(hdc_dst, 0, 0, cw, ch, st.canvas.hdc, 0, 0, SRCCOPY);
        }
    }

    fn repaint(hwnd: HWND) {
        unsafe { InvalidateRect(hwnd, null(), 0); }
    }

    fn apply_action(st: &mut StarterState, act: HitAction) {
        let mut sync_dwm = false;
        let mut need_resize = false;
        match act {
            HitAction::Close | HitAction::Skip => {
                st.settings.starter_completed = true;
                st.applied = true;
                unsafe { PostQuitMessage(0); }
                return;
            }
            HitAction::Back => {
                if let Some(prev) = st.step.prev() {
                    st.step = prev;
                    st.status_msg.clear();
                }
            }
            HitAction::Next => {
                if let Some(next) = st.step.next() {
                    st.step = next;
                    st.status_msg.clear();
                } else {
                    st.settings.starter_completed = true;
                    st.applied = true;
                    unsafe { PostQuitMessage(0); }
                    return;
                }
            }
            HitAction::GoStep(step) => {
                st.step = step;
                st.status_msg.clear();
            }
            HitAction::SetUiTheme(th) => {
                st.settings.ui_theme = th;
                // Keep the search pill harmonized when picking Light or Dark in starter setup
                match th {
                    UiTheme::Light => st.settings.theme_preset = ThemePreset::Light,
                    UiTheme::Dark => {
                        if st.settings.theme_preset == ThemePreset::Light {
                            st.settings.theme_preset = ThemePreset::DarkCharcoal;
                        }
                    }
                    UiTheme::System => {
                        st.settings.theme_preset = if detect_windows_light_theme() {
                            ThemePreset::Light
                        } else {
                            ThemePreset::DarkCharcoal
                        };
                    }
                }
                sync_dwm = true;
            }
            HitAction::SetAppearance(a) => st.settings.appearance_style = a,
            HitAction::SetPillPreset(pr) => st.settings.theme_preset = pr,
            HitAction::SetAccent(col) => st.settings.accent_color = col,
            HitAction::SetUiScale(sc) => {
                st.settings.ui_scale = sc.clamp(0.85, 1.75);
                need_resize = true;
            }
            HitAction::SetWidgetSize(id) => {
                match id {
                    0 => { st.settings.width = 340.0; st.settings.height = 42.0; }
                    2 => { st.settings.width = 520.0; st.settings.height = 56.0; }
                    _ => { st.settings.width = 420.0; st.settings.height = 48.0; }
                }
                st.settings.clamp_all();
            }
            HitAction::SetFont(fc) => st.settings.font_choice = fc,
            HitAction::SetFontSize(sz) => { st.settings.font_size = sz; st.settings.clamp_all(); }
            HitAction::SetCorner(cr) => { st.settings.corner_radius = cr; st.settings.clamp_all(); }
            HitAction::ToggleHighContrast => {
                st.settings.high_contrast = !st.settings.high_contrast;
                sync_dwm = true;
            }
            HitAction::ToggleReducedMotion => {
                st.settings.reduced_motion = !st.settings.reduced_motion;
            }
            HitAction::ToggleBoldFocus => {
                st.settings.focus_ring_bold = !st.settings.focus_ring_bold;
            }
            HitAction::ToggleLargeTargets => {
                st.settings.large_targets = !st.settings.large_targets;
            }
            HitAction::ToggleEnterHint => {
                st.settings.show_enter_hint = !st.settings.show_enter_hint;
            }
            HitAction::SyncWinA11y => {
                let hc = detect_windows_high_contrast();
                let rm = detect_windows_reduced_motion();
                let lt = detect_windows_light_theme();
                st.settings.high_contrast = hc;
                st.settings.reduced_motion = rm;
                st.settings.focus_ring_bold = hc;
                st.settings.ui_theme = if lt { UiTheme::Light } else { UiTheme::Dark };
                st.settings.theme_preset = if lt { ThemePreset::Light } else { ThemePreset::DarkCharcoal };
                st.status_msg = format!(
                    "Synced: HC {} · Reduced motion {}",
                    if hc { "ON" } else { "OFF" },
                    if rm { "ON" } else { "OFF" }
                );
                sync_dwm = true;
            }
            HitAction::SetEngine(e) => st.settings.engine = e,
            HitAction::ToggleHotkey => st.settings.hotkey_enabled = !st.settings.hotkey_enabled,
            HitAction::SetHotkeyPreset(idx) => {
                st.settings.hotkey_str = match idx {
                    1 => "Alt+Space".to_string(),
                    2 => "Alt+`".to_string(),
                    _ => "Ctrl+Alt+Space".to_string(),
                };
                st.settings.hotkey_enabled = true;
            }
            HitAction::ToggleCalc => st.settings.calc_enabled = !st.settings.calc_enabled,
            HitAction::ToggleLaunchLogin => st.settings.launch_at_login = !st.settings.launch_at_login,
        }
        if sync_dwm {
            configure_dwm_settings_theme(st.hwnd, st.settings.is_ui_light());
        }
        if need_resize {
            resize_for_dpi(st);
        }
        repaint(st.hwnd);
    }

    unsafe extern "system" fn starter_wndproc(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
        match msg {
            WM_ERASEBKGND => 1,
            WM_NCHITTEST => {
                let mut pt = POINT {
                    x: (lparam & 0xFFFF) as i16 as i32,
                    y: ((lparam >> 16) & 0xFFFF) as i16 as i32,
                };
                ScreenToClient(hwnd, &mut pt);
                let mut drag = false;
                with_starter(|st| {
                    let hdr_h = (54.0 * st.eff_dpi).round() as i32;
                    if pt.y >= 0 && pt.y < hdr_h {
                        let on_btn = st.hits.iter().any(|h| h.contains(pt.x as f32, pt.y as f32));
                        if !on_btn {
                            drag = true;
                        }
                    }
                });
                if drag { 2 /* HTCAPTION */ } else { HTCLIENT }
            }
            WM_SETCURSOR => {
                let is_hand = with_starter(|st| st.hover.is_some()).unwrap_or(false);
                if (lparam & 0xFFFF) as isize == HTCLIENT && is_hand {
                    SetCursor(LoadCursorW(0, IDC_HAND as *const u16));
                    return 1;
                }
                DefWindowProcW(hwnd, msg, wparam, lparam)
            }
            WM_MOUSEMOVE => {
                let (mx, my) = get_mouse_lparam(lparam);
                with_starter(|st| {
                    if !st.tracking_leave {
                        let mut tme = TRACKMOUSEEVENT {
                            cb_size: size_of::<TRACKMOUSEEVENT>() as u32,
                            dw_flags: TME_LEAVE,
                            hwnd_track: hwnd,
                            dw_hover_time: 0,
                        };
                        let _ = TrackMouseEvent(&mut tme);
                        st.tracking_leave = true;
                    }
                    let new_hov = st.hits.iter().find(|h| h.contains(mx as f32, my as f32)).map(|h| h.action);
                    if new_hov != st.hover {
                        st.hover = new_hov;
                        repaint(hwnd);
                    }
                });
                0
            }
            WM_MOUSELEAVE => {
                with_starter(|st| {
                    st.tracking_leave = false;
                    if st.hover.take().is_some() {
                        repaint(hwnd);
                    }
                });
                0
            }
            WM_LBUTTONUP => {
                let (mx, my) = get_mouse_lparam(lparam);
                with_starter(|st| {
                    if let Some(act) = st.hits.iter().find(|h| h.contains(mx as f32, my as f32)).map(|h| h.action) {
                        apply_action(st, act);
                    }
                });
                0
            }
            WM_KEYDOWN => {
                match wparam {
                    VK_ESCAPE => {
                        with_starter(|st| apply_action(st, HitAction::Skip));
                    }
                    VK_RETURN => {
                        with_starter(|st| apply_action(st, HitAction::Next));
                    }
                    _ => {}
                }
                0
            }
            WM_PAINT => {
                let mut ps: PAINTSTRUCT = zeroed();
                let hdc = BeginPaint(hwnd, &mut ps);
                with_starter(|st| render_starter(st, hdc));
                EndPaint(hwnd, &ps);
                0
            }
            WM_CLOSE => {
                with_starter(|st| apply_action(st, HitAction::Close));
                0
            }
            _ => DefWindowProcW(hwnd, msg, wparam, lparam),
        }
    }

    pub fn show(settings: &mut Settings) -> bool {
        let hinst = unsafe { GetModuleHandleW(null()) };
        let icon_lg = create_app_hicon(32);
        let icon_sm = create_app_hicon(16);
        register_class(hinst, STARTER_CLASS, Some(starter_wndproc), icon_lg, icon_sm);

        let init_win_dpi = dpi_scale(0);
        let init_eff = compute_eff_dpi(init_win_dpi, settings.ui_scale);
        let wa = desktop_layer::primary_work_area();
        let max_w = (wa.right - wa.left - 32).max(520);
        let max_h = (wa.bottom - wa.top - 32).max(420);
        let pw = (684.0 * init_eff).round().min(max_w as f32) as i32;
        let ph = (512.0 * init_eff).round().min(max_h as f32) as i32;
        let x = wa.left + ((wa.right - wa.left) - pw) / 2;
        let y = wa.top + ((wa.bottom - wa.top) - ph) / 2;

        let cls = to_wide(STARTER_CLASS);
        let title = to_wide("Welcome to Searchify");
        let hwnd = unsafe {
            CreateWindowExW(
                WS_EX_APPWINDOW,
                cls.as_ptr(),
                title.as_ptr(),
                WS_POPUP | WS_SYSMENU | WS_MINIMIZEBOX,
                x, y, pw, ph,
                0, 0, hinst, null_mut(),
            )
        };
        if hwnd == 0 {
            unsafe {
                if icon_sm != 0 { DestroyIcon(icon_sm); }
                if icon_lg != 0 { DestroyIcon(icon_lg); }
            }
            return false;
        }
        let real_win_dpi = dpi_scale(hwnd);
        let real_eff = compute_eff_dpi(real_win_dpi, settings.ui_scale);
        configure_dwm_settings_theme(hwnd, settings.is_ui_light());
        if (real_eff - init_eff).abs() > 0.02 {
            let rw = (684.0 * real_eff).round().min(max_w as f32) as i32;
            let rh = (512.0 * real_eff).round().min(max_h as f32) as i32;
            let rx = wa.left + ((wa.right - wa.left) - rw) / 2;
            let ry = wa.top + ((wa.bottom - wa.top) - rh) / 2;
            unsafe {
                let _ = SetWindowPos(hwnd, 0, rx, ry, rw, rh, SWP_NOZORDER | SWP_NOACTIVATE);
            }
        }
        unsafe {
            SendMessageW(hwnd, WM_SETICON, ICON_BIG, icon_lg);
            SendMessageW(hwnd, WM_SETICON, ICON_SMALL, icon_sm);
        }

        let state = StarterState {
            settings: settings.clone(),
            original_login: settings.launch_at_login,
            step: Step::Theme,
            hwnd,
            canvas: Canvas::empty(),
            fonts: StarterFonts::create(real_eff),
            win_dpi: real_win_dpi,
            eff_dpi: real_eff,
            hits: Vec::with_capacity(24),
            hover: None,
            tracking_leave: false,
            status_msg: String::new(),
            applied: false,
        };
        STARTER_STATE.with(|c| {
            *c.borrow_mut() = Some(state);
        });

        unsafe {
            ShowWindow(hwnd, SW_SHOWNORMAL);
            SetForegroundWindow(hwnd);
            SetFocus(hwnd);
            let mut msg: MSG = zeroed();
            while GetMessageW(&mut msg, 0, 0, 0) > 0 {
                TranslateMessage(&msg);
                DispatchMessageW(&msg);
            }
        }

        let out = STARTER_STATE.with(|c| {
            if let Some(mut st) = c.borrow_mut().take() {
                st.canvas.destroy();
                st.fonts.destroy();
                unsafe { DestroyWindow(st.hwnd); }
                if st.applied {
                    let login_changed = st.settings.launch_at_login != st.original_login;
                    *settings = st.settings;
                    if login_changed {
                        let _ = win_startup::apply(
                            settings.launch_at_login,
                            settings.fast_startup,
                            settings.admin_startup_priority,
                        );
                    }
                    save_settings(settings);
                    true
                } else {
                    false
                }
            } else {
                false
            }
        });
        unsafe {
            if icon_sm != 0 { DestroyIcon(icon_sm); }
            if icon_lg != 0 { DestroyIcon(icon_lg); }
        }
        out
    }
}

// ---------- Improved Zero-Dep GitHub Online Updater (Reuses Native Self-Update Swap) ----------

mod updater {
    use super::*;

    #[derive(Clone)]
    pub enum UpdatePhase {
        Idle,
        Checking,
        UpToDate,
        Available {
            version: String,
            download_url: String,
            sha256_url: Option<String>,
            release_url: String,
            notes_summary: String,
        },
        Downloading { version: String },
        ReadyToApply {
            version: String,
            tmp_path: PathBuf,
            verified_sha256: Option<String>,
            notes_summary: String,
        },
        Error(String),
    }

    pub struct UpdateState {
        phase: Mutex<UpdatePhase>,
        busy: AtomicBool,
        notify_hwnd: Mutex<HWND>,
    }
    impl UpdateState {
        pub fn new() -> Self {
            Self {
                phase: Mutex::new(UpdatePhase::Idle),
                busy: AtomicBool::new(false),
                notify_hwnd: Mutex::new(0),
            }
        }
        pub fn set_hwnd(&self, hwnd: HWND) {
            if let Ok(mut h) = self.notify_hwnd.lock() {
                *h = hwnd;
            }
        }
        pub fn phase(&self) -> UpdatePhase {
            self.phase.lock().map(|p| p.clone()).unwrap_or(UpdatePhase::Idle)
        }
        pub fn set_phase(&self, p: UpdatePhase) {
            if let Ok(mut slot) = self.phase.lock() {
                *slot = p;
            }
            if let Ok(h) = self.notify_hwnd.lock() {
                if *h != 0 {
                    unsafe {
                        let _ = PostMessageW(*h, WM_APP_UPDATE, 0, 0);
                    }
                }
            }
        }
        pub fn take_ready(&self) -> Option<(String, PathBuf)> {
            let mut slot = self.phase.lock().ok()?;
            if let UpdatePhase::ReadyToApply { version, tmp_path, .. } = &*slot {
                let res = (version.clone(), tmp_path.clone());
                *slot = UpdatePhase::Idle;
                Some(res)
            } else {
                None
            }
        }
    }

    pub fn cleanup_leftover() {
        installer::cleanup_old_exe();
    }

    fn is_newer(remote: &str, current: &str) -> bool {
        match (installer::SemVer::parse(remote), installer::SemVer::parse(current)) {
            (Some(r), Some(c)) => r > c,
            _ => false,
        }
    }

    fn sanitize_ver_filename(v: &str) -> String {
        let s: String = v
            .trim()
            .trim_start_matches(['v', 'V'])
            .chars()
            .filter(|c| c.is_ascii_alphanumeric() || *c == '.' || *c == '-' || *c == '_')
            .collect();
        if s.is_empty() { "latest".to_string() } else { s }
    }

    fn summarize_notes(body: &str) -> String {
        let mut out = String::new();
        for line in body.lines() {
            let t = line.trim().trim_start_matches(['#', '-', '*', '>', ' ']).trim();
            if t.is_empty() || t.starts_with("![") || t.starts_with("http") {
                continue;
            }
            out.push_str(t);
            break;
        }
        if out.chars().count() > 110 {
            let truncated: String = out.chars().take(107).collect();
            format!("{}...", truncated.trim_end())
        } else {
            out
        }
    }

    fn is_allowed_github_url(url: &str) -> bool {
        url.starts_with("https://github.com/") || url.starts_with("https://objects.githubusercontent.com/")
    }

    fn pick_release_assets(json: &str) -> (String, Option<String>) {
        let mut exe_urls: Vec<String> = Vec::new();
        let mut sha_urls: Vec<String> = Vec::new();
        let mut search = json;
        while let Some(pos) = search.find("\"browser_download_url\"") {
            let tail = &search[pos..];
            if let Some(u) = json_str_val(tail, "browser_download_url") {
                let low = u.to_ascii_lowercase();
                if low.ends_with(".exe") {
                    exe_urls.push(u);
                } else if low.ends_with(".exe.sha256") || low.ends_with(".sha256") {
                    sha_urls.push(u);
                }
            }
            search = &tail[22..];
        }
        let target_arch = if cfg!(target_arch = "aarch64") {
            "arm64"
        } else if cfg!(target_arch = "x86") {
            "x86"
        } else {
            "x64"
        };
        let dl = exe_urls
            .iter()
            .find(|u| {
                let l = u.to_ascii_lowercase();
                l.ends_with("/searchify.exe") || l.contains(&format!("searchify-{}.exe", target_arch))
            })
            .or_else(|| exe_urls.iter().find(|u| u.to_ascii_lowercase().contains("searchify")))
            .or_else(|| exe_urls.first())
            .cloned()
            .unwrap_or_default();

        let sha = if !dl.is_empty() {
            let exact = format!("{}.sha256", dl).to_ascii_lowercase();
            sha_urls
                .iter()
                .find(|u| u.to_ascii_lowercase() == exact)
                .or_else(|| sha_urls.first())
                .cloned()
        } else {
            sha_urls.first().cloned()
        };
        (dl, sha)
    }

    fn fetch_expected_sha256(sha_url: &str) -> Result<String, String> {
        if !is_allowed_github_url(sha_url) {
            return Err("Blocked non-GitHub SHA-256 URL.".to_string());
        }
        let mut cmd = Command::new("curl.exe");
        cmd.args(["-fsSL", "--max-time", "15", "-A", "Searchify-Updater", sha_url])
            .stdin(Stdio::null())
            .stderr(Stdio::null());
        #[cfg(windows)]
        cmd.creation_flags(CREATE_NO_WINDOW);
        let out = cmd.output().map_err(|e| format!("Failed to fetch SHA-256: {}", e))?;
        if !out.status.success() {
            return Err("Could not download .sha256 checksum asset.".to_string());
        }
        let text = String::from_utf8_lossy(&out.stdout);
        let tok = text
            .split_whitespace()
            .next()
            .unwrap_or("")
            .trim()
            .to_ascii_lowercase();
        if tok.len() == 64 && tok.bytes().all(|b| b.is_ascii_hexdigit()) {
            Ok(tok)
        } else {
            Err("Invalid .sha256 checksum format.".to_string())
        }
    }

    fn download_and_verify(version: &str, url: &str, sha256_url: Option<&str>) -> Result<(PathBuf, Option<String>), String> {
        if !is_allowed_github_url(url) {
            return Err("Blocked non-GitHub download URL.".to_string());
        }
        let tmp = std::env::temp_dir().join(format!("Searchify-update-{}.exe", sanitize_ver_filename(version)));
        let _ = fs::remove_file(&tmp);
        let mut cmd = Command::new("curl.exe");
        cmd.args(["-fSL", "--max-time", "60", "-A", "Searchify-Updater", "-o", &tmp.to_string_lossy(), url])
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null());
        #[cfg(windows)]
        cmd.creation_flags(CREATE_NO_WINDOW);
        let status = cmd.status().map_err(|e| {
            let m = format!("curl.exe failed: {}", e);
            log_diag(&m);
            m
        })?;
        if !status.success() {
            let _ = fs::remove_file(&tmp);
            log_diag("Update download failed from GitHub Releases.");
            return Err("Download failed from GitHub Releases.".to_string());
        }
        let bytes = fs::read(&tmp).map_err(|_| "Could not read downloaded file.".to_string())?;
        if bytes.len() < 4096 || bytes[0] != b'M' || bytes[1] != b'Z' {
            let _ = fs::remove_file(&tmp);
            log_diag("Update verification failed: downloaded file is not a valid PE executable.");
            return Err("Downloaded file is not a valid Windows .exe.".to_string());
        }
        let actual_sha = sha256_hex(&bytes);
        let verified = if let Some(surl) = sha256_url {
            match fetch_expected_sha256(surl) {
                Ok(expected) => {
                    if actual_sha != expected {
                        let _ = fs::remove_file(&tmp);
                        let m = format!(
                            "Update SHA-256 mismatch! expected={} actual={}",
                            expected, actual_sha
                        );
                        log_diag(&m);
                        return Err("SHA-256 verification failed; update aborted.".to_string());
                    }
                    log_diag(&format!("Update SHA-256 verified OK: {}", actual_sha));
                    Some(actual_sha)
                }
                Err(e) => {
                    let _ = fs::remove_file(&tmp);
                    log_diag(&format!("Update aborted: {}", e));
                    return Err(e);
                }
            }
        } else {
            log_diag(&format!(
                "Update warning: release has no .sha256 asset; proceeding with PE check only (sha256={}).",
                actual_sha
            ));
            None
        };
        Ok((tmp, verified))
    }

    pub fn spawn_check(state: Arc<UpdateState>, auto_install: bool, startup_delay: bool) {
        if state.busy.compare_exchange(false, true, Ordering::SeqCst, Ordering::SeqCst).is_err() {
            return;
        }
        thread::spawn(move || {
            if startup_delay {
                thread::sleep(Duration::from_secs(4));
            }
            state.set_phase(UpdatePhase::Checking);
            let api = format!("https://api.github.com/repos/{}/releases/latest", DEFAULT_GITHUB_REPO);
            let mut cmd = Command::new("curl.exe");
            cmd.args([
                "-sSL",
                "--max-time",
                "15",
                "-H",
                "Accept: application/vnd.github+json",
                "-A",
                "Searchify-Updater",
                "-w",
                "\n%{http_code}",
                &api,
            ])
            .stdin(Stdio::null())
            .stderr(Stdio::null());
            #[cfg(windows)]
            cmd.creation_flags(CREATE_NO_WINDOW);
            let out = cmd.output();
            let raw = match out {
                Ok(o) if o.status.success() => String::from_utf8_lossy(&o.stdout).to_string(),
                Ok(_) => {
                    state.busy.store(false, Ordering::SeqCst);
                    if startup_delay {
                        state.set_phase(UpdatePhase::Idle);
                    } else {
                        state.set_phase(UpdatePhase::Error("Offline or could not reach GitHub Releases.".to_string()));
                    }
                    return;
                }
                Err(e) => {
                    log_diag(&format!("Update check spawn failed: {}", e));
                    state.busy.store(false, Ordering::SeqCst);
                    if startup_delay {
                        state.set_phase(UpdatePhase::Idle);
                    } else {
                        state.set_phase(UpdatePhase::Error("curl.exe unavailable on this system.".to_string()));
                    }
                    return;
                }
            };
            let (text, status_code) = match raw.rsplit_once('\n') {
                Some((body, code)) => (body, code.trim().parse::<u16>().unwrap_or(0)),
                None => (raw.as_str(), 0),
            };
            if status_code == 403 || status_code == 429 {
                state.busy.store(false, Ordering::SeqCst);
                state.set_phase(UpdatePhase::Error("GitHub API rate limit reached. Try again later.".to_string()));
                return;
            }
            if status_code == 404 {
                state.busy.store(false, Ordering::SeqCst);
                state.set_phase(UpdatePhase::Error("No published release found yet.".to_string()));
                return;
            }
            if status_code != 200 {
                state.busy.store(false, Ordering::SeqCst);
                if startup_delay {
                    state.set_phase(UpdatePhase::Idle);
                } else {
                    state.set_phase(UpdatePhase::Error(format!("GitHub returned HTTP {}.", status_code)));
                }
                return;
            }

            let tag = match json_str_val(text, "tag_name") {
                Some(t) => t,
                None => {
                    state.busy.store(false, Ordering::SeqCst);
                    state.set_phase(UpdatePhase::Error("No published release found.".to_string()));
                    return;
                }
            };
            let html = json_str_val(text, "html_url").unwrap_or_default();
            let notes_summary = json_str_val(text, "body")
                .map(|b| summarize_notes(&b))
                .unwrap_or_default();
            let (dl, sha_url) = pick_release_assets(text);

            if !is_newer(&tag, APP_VERSION) {
                state.busy.store(false, Ordering::SeqCst);
                state.set_phase(UpdatePhase::UpToDate);
                return;
            }
            if auto_install && !dl.is_empty() {
                state.set_phase(UpdatePhase::Downloading { version: tag.clone() });
                match download_and_verify(&tag, &dl, sha_url.as_deref()) {
                    Ok((tmp_path, verified_sha256)) => {
                        state.busy.store(false, Ordering::SeqCst);
                        state.set_phase(UpdatePhase::ReadyToApply {
                            version: tag,
                            tmp_path,
                            verified_sha256,
                            notes_summary,
                        });
                    }
                    Err(e) => {
                        state.busy.store(false, Ordering::SeqCst);
                        state.set_phase(UpdatePhase::Error(e));
                    }
                }
            } else {
                state.busy.store(false, Ordering::SeqCst);
                state.set_phase(UpdatePhase::Available {
                    version: tag,
                    download_url: dl,
                    sha256_url: sha_url,
                    release_url: html,
                    notes_summary,
                });
            }
        });
    }

    pub fn spawn_download(
        state: Arc<UpdateState>,
        version: String,
        url: String,
        sha256_url: Option<String>,
        notes_summary: String,
    ) {
        if state.busy.compare_exchange(false, true, Ordering::SeqCst, Ordering::SeqCst).is_err() {
            return;
        }
        thread::spawn(move || {
            state.set_phase(UpdatePhase::Downloading { version: version.clone() });
            match download_and_verify(&version, &url, sha256_url.as_deref()) {
                Ok((tmp_path, verified_sha256)) => {
                    state.busy.store(false, Ordering::SeqCst);
                    state.set_phase(UpdatePhase::ReadyToApply {
                        version,
                        tmp_path,
                        verified_sha256,
                        notes_summary,
                    });
                }
                Err(e) => {
                    state.busy.store(false, Ordering::SeqCst);
                    state.set_phase(UpdatePhase::Error(e));
                }
            }
        });
    }

    /// Launches the verified staged executable so the unified native self-updater performs the
    /// swap via Local\Searchify.Quit + Searchify.exe.old + version.txt + "--updated-to" tray notice.
    /// Zero batch scripts! In --portable mode, never silently installs into %LOCALAPPDATA%.
    pub fn launch_native_update(tmp_path: &Path, is_portable: bool) -> Result<(), String> {
        if is_portable {
            return Err(format!("Portable mode: saved update to {}", tmp_path.display()));
        }
        if !tmp_path.is_file() {
            return Err("Downloaded update binary is missing.".to_string());
        }
        let mut cmd = Command::new(tmp_path);
        cmd.arg("--apply-update")
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null());
        #[cfg(windows)]
        cmd.creation_flags(CREATE_NO_WINDOW);
        cmd.spawn().map_err(|e| {
            let m = format!("Update launch failed: {}", e);
            log_diag(&m);
            m
        })?;
        Ok(())
    }
}

// ---------- Part 2: Pure Win32 SDF & GDI Software Canvas ----------

mod win32_ext {
    use super::win32::{HBRUSH, HDC, HFONT, HGDIOBJ, HWND, RECT, SIZE};
    #[link(name = "gdi32")]
    extern "system" {
        pub fn GdiFlush() -> i32;
        pub fn GetTextExtentPoint32W(hdc: HDC, lpstring: *const u16, c: i32, lpsize: *mut SIZE) -> i32;
        pub fn GetStockObject(i: i32) -> HGDIOBJ;
    }
    #[link(name = "user32")]
    extern "system" {
        pub fn IsWindow(hwnd: HWND) -> i32;
        pub fn IsWindowVisible(hwnd: HWND) -> i32;
        pub fn GetForegroundWindow() -> HWND;
        pub fn GetWindowThreadProcessId(hwnd: HWND, lpdwprocessid: *mut u32) -> u32;
        pub fn EnableWindow(hwnd: HWND, benable: i32) -> i32;
        pub fn GetFocus() -> HWND;
        pub fn GetClassNameW(hwnd: HWND, lpclassname: *mut u16, nmaxcount: i32) -> i32;
        pub fn SetWindowRgn(hwnd: HWND, hrgn: super::win32::HANDLE, b_redraw: i32) -> i32;
        pub fn FillRect(hdc: HDC, lprc: *const RECT, hbr: HBRUSH) -> i32;
    }
    pub fn make_font(face: &str, px: i32, weight: i32, cleartype: bool) -> HFONT {
        let mut lf: super::win32::LOGFONTW = unsafe { std::mem::zeroed() };
        lf.lf_height = -px.max(8);
        lf.lf_weight = weight;
        lf.lf_char_set = 1; // DEFAULT_CHARSET
        lf.lf_quality = if cleartype {
            super::win32::CLEARTYPE_QUALITY
        } else {
            super::win32::ANTIALIASED_QUALITY
        };
        let mut idx = 0;
        for u in face.encode_utf16() {
            if idx >= 31 {
                break;
            }
            lf.lf_face_name[idx] = u;
            idx += 1;
        }
        unsafe { super::win32::CreateFontIndirectW(&lf) }
    }
    pub fn delete_font(f: &mut HFONT) {
        if *f != 0 {
            unsafe {
                super::win32::DeleteObject(*f as HGDIOBJ);
            }
            *f = 0;
        }
    }
}

#[inline]
fn cov_to_alpha(dist: f32, opacity: f32) -> u8 {
    // 1px anti-aliased ramp across edge (dist < 0 is inside)
    let cov = (0.5 - dist).clamp(0.0, 1.0) * opacity.clamp(0.0, 1.0);
    (cov * 255.0 + 0.5) as u8
}

#[inline]
fn sd_round_box(px: f32, py: f32, hw: f32, hh: f32, r: f32) -> f32 {
    let r = r.min(hw).min(hh).max(0.0);
    let qx = px.abs() - hw + r;
    let qy = py.abs() - hh + r;
    let ox = qx.max(0.0);
    let oy = qy.max(0.0);
    (ox * ox + oy * oy).sqrt() + qx.max(qy).min(0.0) - r
}

#[inline]
fn sd_segment(px: f32, py: f32, ax: f32, ay: f32, bx: f32, by: f32) -> f32 {
    let pax = px - ax;
    let pay = py - ay;
    let bax = bx - ax;
    let bay = by - ay;
    let denom = bax * bax + bay * bay;
    let h = if denom > 1e-6 {
        ((pax * bax + pay * bay) / denom).clamp(0.0, 1.0)
    } else {
        0.0
    };
    let dx = pax - bax * h;
    let dy = pay - bay * h;
    (dx * dx + dy * dy).sqrt()
}

#[inline]
fn blend_premul_px(dst: &mut u32, col: u32, sa: u8) {
    if sa == 0 {
        return;
    }
    let sr = (rr(col) as u32 * sa as u32 + 127) / 255;
    let sg = (gg(col) as u32 * sa as u32 + 127) / 255;
    let sb = (bb(col) as u32 * sa as u32 + 127) / 255;
    if sa == 255 {
        *dst = (255u32 << 24) | (sr << 16) | (sg << 8) | sb;
        return;
    }
    let d = *dst;
    let da = (d >> 24) & 0xFF;
    let dr = (d >> 16) & 0xFF;
    let dg = (d >> 8) & 0xFF;
    let db = d & 0xFF;
    let inv = 255u32 - sa as u32;
    let oa = (sa as u32 + (da * inv + 127) / 255).min(255);
    let or = (sr + (dr * inv + 127) / 255).min(255);
    let og = (sg + (dg * inv + 127) / 255).min(255);
    let ob = (sb + (db * inv + 127) / 255).min(255);
    *dst = (oa << 24) | (or << 16) | (og << 8) | ob;
}

struct Canvas {
    hdc: HDC,
    hbm: HBITMAP,
    old: HGDIOBJ,
    bits: *mut u32,
    w: i32,
    h: i32,
}

impl Drop for Canvas {
    fn drop(&mut self) {
        self.destroy();
    }
}

impl Canvas {
    fn empty() -> Self {
        Self {
            hdc: 0,
            hbm: 0,
            old: 0,
            bits: null_mut(),
            w: 0,
            h: 0,
        }
    }

    fn destroy(&mut self) {
        unsafe {
            if self.hdc != 0 {
                if self.old != 0 {
                    SelectObject(self.hdc, self.old);
                    self.old = 0;
                }
                if self.hbm != 0 {
                    DeleteObject(self.hbm);
                    self.hbm = 0;
                }
                DeleteDC(self.hdc);
                self.hdc = 0;
            }
        }
        self.bits = null_mut();
        self.w = 0;
        self.h = 0;
    }

    fn ensure(&mut self, w: i32, h: i32) -> bool {
        let w = w.max(1);
        let h = h.max(1);
        if self.hdc != 0 && self.w == w && self.h == h && !self.bits.is_null() {
            return true;
        }
        self.destroy();
        unsafe {
            let screen_dc = GetDC(0);
            let hdc = CreateCompatibleDC(screen_dc);
            if hdc == 0 {
                ReleaseDC(0, screen_dc);
                return false;
            }
            let mut bi: BITMAPINFO = zeroed();
            bi.bmi_header.bi_size = size_of::<BITMAPINFOHEADER>() as u32;
            bi.bmi_header.bi_width = w;
            bi.bmi_header.bi_height = -h; // top-down
            bi.bmi_header.bi_planes = 1;
            bi.bmi_header.bi_bit_count = 32;
            bi.bmi_header.bi_compression = BI_RGB;
            let mut raw: *mut c_void = null_mut();
            let hbm = CreateDIBSection(screen_dc, &bi, DIB_RGB_COLORS, &mut raw, 0, 0);
            ReleaseDC(0, screen_dc);
            if hbm == 0 || raw.is_null() {
                if hbm != 0 {
                    DeleteObject(hbm);
                }
                DeleteDC(hdc);
                return false;
            }
            let old = SelectObject(hdc, hbm);
            self.hdc = hdc;
            self.hbm = hbm;
            self.old = old;
            self.bits = raw as *mut u32;
            self.w = w;
            self.h = h;
            true
        }
    }

    #[inline]
    fn pixels_mut(&mut self) -> &mut [u32] {
        let len = (self.w as usize).saturating_mul(self.h as usize);
        if self.bits.is_null() || len == 0 {
            &mut []
        } else {
            unsafe { std::slice::from_raw_parts_mut(self.bits, len) }
        }
    }

    fn clear_transparent(&mut self) {
        self.pixels_mut().fill(0);
    }

    fn fill_opaque(&mut self, col: u32) {
        let px = (255u32 << 24) | (col & 0x00FF_FFFF);
        self.pixels_mut().fill(px);
    }

    fn fill_rect(&mut self, x: f32, y: f32, w: f32, h: f32, col: u32, opacity: f32) {
        if opacity <= 0.001 || w <= 0.0 || h <= 0.0 {
            return;
        }
        let x0 = x.floor().max(0.0) as i32;
        let y0 = y.floor().max(0.0) as i32;
        let x1 = (x + w).ceil().min(self.w as f32) as i32;
        let y1 = (y + h).ceil().min(self.h as f32) as i32;
        if x1 <= x0 || y1 <= y0 {
            return;
        }
        let a = (opacity.clamp(0.0, 1.0) * 255.0 + 0.5) as u8;
        let stride = self.w as usize;
        let buf = self.pixels_mut();
        for py in y0..y1 {
            let row = (py as usize) * stride;
            for px in x0..x1 {
                blend_premul_px(&mut buf[row + px as usize], col, a);
            }
        }
    }

    fn fill_round_rect(&mut self, x: f32, y: f32, w: f32, h: f32, r: f32, col: u32, opacity: f32) {
        if opacity <= 0.001 || w <= 0.0 || h <= 0.0 {
            return;
        }
        let x0 = (x - 1.5).floor().max(0.0) as i32;
        let y0 = (y - 1.5).floor().max(0.0) as i32;
        let x1 = (x + w + 1.5).ceil().min(self.w as f32) as i32;
        let y1 = (y + h + 1.5).ceil().min(self.h as f32) as i32;
        let cx = x + w * 0.5;
        let cy = y + h * 0.5;
        let hw = w * 0.5;
        let hh = h * 0.5;
        let stride = self.w as usize;
        let buf = self.pixels_mut();
        for py in y0..y1 {
            let row = (py as usize) * stride;
            let dy = (py as f32 + 0.5) - cy;
            for px in x0..x1 {
                let dx = (px as f32 + 0.5) - cx;
                let d = sd_round_box(dx, dy, hw, hh, r);
                if d < 0.5 {
                    let a = cov_to_alpha(d, opacity);
                    blend_premul_px(&mut buf[row + px as usize], col, a);
                }
            }
        }
    }

    fn fill_round_rect_glow(
        &mut self,
        x: f32,
        y: f32,
        w: f32,
        h: f32,
        r: f32,
        spread: f32,
        col: u32,
        opacity: f32,
    ) {
        if opacity <= 0.002 || spread <= 0.5 || w <= 0.0 || h <= 0.0 {
            return;
        }
        let x0 = (x - spread - 1.0).floor().max(0.0) as i32;
        let y0 = (y - spread - 1.0).floor().max(0.0) as i32;
        let x1 = (x + w + spread + 1.0).ceil().min(self.w as f32) as i32;
        let y1 = (y + h + spread + 1.0).ceil().min(self.h as f32) as i32;
        let cx = x + w * 0.5;
        let cy = y + h * 0.5;
        let hw = w * 0.5;
        let hh = h * 0.5;
        let stride = self.w as usize;
        let buf = self.pixels_mut();
        for py in y0..y1 {
            let row = (py as usize) * stride;
            let dy = (py as f32 + 0.5) - cy;
            for px in x0..x1 {
                let dx = (px as f32 + 0.5) - cx;
                let d = sd_round_box(dx, dy, hw, hh, r);
                if d > -0.5 && d < spread {
                    let t = (1.0 - d.max(0.0) / spread).clamp(0.0, 1.0);
                    let fall = t * t;
                    let a = (fall * opacity.clamp(0.0, 1.0) * 255.0 + 0.5) as u8;
                    blend_premul_px(&mut buf[row + px as usize], col, a);
                }
            }
        }
    }

    /// Apple-style Liquid Glass layered optical surface (pure SDF math, zero extra RAM/shaders).
    /// Renders multi-stop refractive body, soft curved caustic sheen, internal bounce,
    /// inner depth halo, and directional Fresnel specular edge without harsh flat lines.
    fn fill_liquid_glass_panel(
        &mut self,
        x: f32,
        y: f32,
        w: f32,
        h: f32,
        r: f32,
        dpi: f32,
        base_col: u32,
        opacity: f32,
        blur_enabled: bool,
        blur_intensity: f32,
        focus_t: f32,
        accent: u32,
    ) {
        if w <= 1.0 || h <= 1.0 {
            return;
        }
        let op = opacity.clamp(0.05, 1.0);
        let bi = blur_intensity.clamp(0.0, 1.0);
        let lum = (0.2126 * rr(base_col) as f32 + 0.7152 * gg(base_col) as f32 + 0.0722 * bb(base_col) as f32) / 255.0;
        let is_light = lum > 0.55;

        let eff_blur = blur_enabled && bi > 0.01;
        let body_alpha = if eff_blur {
            if is_light {
                (0.32 + 0.28 * bi) * (0.45 + 0.55 * op)
            } else {
                (0.24 + 0.26 * bi) * (0.42 + 0.58 * op)
            }
        } else if is_light {
            (0.60 + 0.26 * op).clamp(0.48, 0.90)
        } else {
            (0.54 + 0.28 * op).clamp(0.44, 0.88)
        };

        let top_tint = if is_light {
            lerp_rgb(base_col, rgb(255, 255, 255), 0.38)
        } else {
            lerp_rgb(base_col, rgb(208, 224, 248), 0.14)
        };
        let bot_tint = if is_light {
            lerp_rgb(base_col, rgb(214, 222, 236), 0.18)
        } else {
            lerp_rgb(base_col, rgb(8, 10, 16), 0.24)
        };
        let rim_base_col = if focus_t > 0.01 {
            lerp_rgb(rgb(255, 255, 255), accent, focus_t * 0.42)
        } else if is_light {
            rgb(255, 255, 255)
        } else {
            rgb(236, 244, 255)
        };
        let sep_col = if is_light { rgb(20, 24, 34) } else { rgb(0, 0, 0) };

        let x0 = (x - 1.5).floor().max(0.0) as i32;
        let y0 = (y - 1.5).floor().max(0.0) as i32;
        let x1 = (x + w + 1.5).ceil().min(self.w as f32) as i32;
        let y1 = (y + h + 1.5).ceil().min(self.h as f32) as i32;
        let hw = w * 0.5;
        let hh = h * 0.5;
        let cr = r.min(hw.min(hh)).max(0.0);
        let ix = (hw - cr).max(0.0);
        let iy = (hh - cr).max(0.0);
        let cx = x + hw;
        let cy = y + hh;
        let inv_w = 1.0 / w.max(1.0);
        let inv_h = 1.0 / h.max(1.0);
        let halo_inv = 1.0 / (5.5 * dpi).max(2.0);
        let rim_inv = 1.0 / (0.92 * dpi).max(0.75);
        let spec_peak = if is_light { 0.66 } else { 0.34 + focus_t * 0.14 };
        let sheen_peak = if is_light { 0.22 } else { 0.105 };
        let bounce_peak = if is_light { 0.095 } else { 0.048 };
        let halo_peak = if is_light { 0.10 } else { 0.055 };
        let outer_hair = if is_light { 0.12 } else { 0.18 };
        let stride = self.w as usize;
        let buf = self.pixels_mut();

        for py in y0..y1 {
            let row = (py as usize) * stride;
            let fy = py as f32 + 0.5;
            let dy = fy - cy;
            let v = ((fy - y) * inv_h).clamp(0.0, 1.0);
            let body_col = lerp_rgb(top_tint, bot_tint, v);
            let v_top = (1.0 - v).powf(2.6);
            let v_bot = v.powf(3.6);
            for px in x0..x1 {
                let fx = px as f32 + 0.5;
                let dx = fx - cx;
                let d = sd_round_box(dx, dy, hw, hh, cr);
                if d >= 0.75 {
                    continue;
                }
                let cov = (0.5 - d).clamp(0.0, 1.0);
                let dst = &mut buf[row + px as usize];

                // 1. Multi-stop translucent glass body
                let ba = (cov * body_alpha * 255.0 + 0.5) as u8;
                blend_premul_px(dst, body_col, ba);

                // 2. Soft curved caustic sheen & bottom internal bounce
                let u = ((fx - x) * inv_w).clamp(0.0, 1.0);
                let h_dome = (1.0 - ((u - 0.5) * 1.65).powi(2)).max(0.0);
                let edge = (-d).max(0.0);
                let light_a = (h_dome * v_top * sheen_peak
                    + h_dome.sqrt() * v_bot * bounce_peak
                    + (-edge * halo_inv).exp() * halo_peak)
                    * op
                    * cov;
                if light_a > 0.002 {
                    blend_premul_px(dst, rgb(245, 250, 255), (light_a.min(0.45) * 255.0 + 0.5) as u8);
                }

                // 3. Directional Fresnel specular edge (delicate top-left & subtle bottom-right)
                if edge < 3.6 * dpi {
                    let gx = dx - dx.clamp(-ix, ix);
                    let gy = dy - dy.clamp(-iy, iy);
                    let gl = (gx * gx + gy * gy).sqrt();
                    let (nx, ny) = if gl > 0.001 {
                        (gx / gl, gy / gl)
                    } else if dy < 0.0 {
                        (0.0, -1.0)
                    } else {
                        (0.0, 1.0)
                    };
                    let s1 = (nx * -0.32 + ny * -0.95).max(0.0).powf(2.15);
                    let s2 = (nx * 0.28 + ny * 0.96).max(0.0).powf(3.0) * 0.50;
                    let base_rim = 0.20 + (s1 + s2) * 0.80;
                    let rim_band = (-edge * rim_inv).exp();
                    let ra = rim_band * base_rim * spec_peak * cov * (0.65 + 0.35 * op);
                    if ra > 0.003 {
                        blend_premul_px(dst, rim_base_col, (ra.min(0.88) * 255.0 + 0.5) as u8);
                    }
                    // Faint crisp dark separation hairline on very outer edge
                    if edge < 0.95 * dpi {
                        let ha = (1.0 - edge / (0.95 * dpi).max(0.5)) * outer_hair * cov * op;
                        if ha > 0.003 {
                            blend_premul_px(dst, sep_col, (ha * 255.0 + 0.5) as u8);
                        }
                    }
                }
            }
        }
    }

    /// Ambient soft gradient wallpaper rendered solely inside Settings preview card
    /// when Liquid Glass or Background Blur is active so users see optical depth immediately.
    fn draw_glass_preview_backdrop(&mut self, x: f32, y: f32, w: f32, h: f32, r: f32, blur_enabled: bool, blur_intensity: f32, accent: u32) {
        let x0 = x.floor().max(0.0) as i32;
        let y0 = y.floor().max(0.0) as i32;
        let x1 = (x + w).ceil().min(self.w as f32) as i32;
        let y1 = (y + h).ceil().min(self.h as f32) as i32;
        let hw = w * 0.5;
        let hh = h * 0.5;
        let cx = x + hw;
        let cy = y + hh;
        let cr = r.min(hw.min(hh)).max(0.0);
        let spread = if blur_enabled { 0.42 + blur_intensity * 0.38 } else { 0.16 };
        let c1 = lerp_rgb(rgb(24, 62, 138), accent, 0.35);
        let c2 = rgb(118, 46, 138);
        let c3 = rgb(24, 132, 126);
        let stride = self.w as usize;
        let buf = self.pixels_mut();
        for py in y0..y1 {
            let row = (py as usize) * stride;
            let fy = py as f32 + 0.5;
            let v = ((fy - y) / h.max(1.0)).clamp(0.0, 1.0);
            for px in x0..x1 {
                let fx = px as f32 + 0.5;
                let d = sd_round_box(fx - cx, fy - cy, hw, hh, cr);
                if d >= 0.5 {
                    continue;
                }
                let cov = (0.5 - d).clamp(0.0, 1.0);
                let u = ((fx - x) / w.max(1.0)).clamp(0.0, 1.0);
                let mut col = lerp_rgb(rgb(18, 22, 32), rgb(30, 26, 42), u);
                let g1 = (-((u - 0.22).powi(2) / (spread * 0.35) + (v - 0.32).powi(2) / (spread * 0.9))).exp();
                let g2 = (-((u - 0.78).powi(2) / (spread * 0.40) + (v - 0.62).powi(2) / (spread * 0.85))).exp();
                let g3 = (-((u - 0.52).powi(2) / (spread * 0.32) + (v - 0.78).powi(2) / (spread * 0.80))).exp();
                col = lerp_rgb(col, c1, g1 * 0.82);
                col = lerp_rgb(col, c2, g2 * 0.72);
                col = lerp_rgb(col, c3, g3 * 0.60);
                if !blur_enabled {
                    // Subtle sharp diagonal bands to visibly contrast blur OFF vs blur ON
                    let band = (u * 14.0 + v * 4.0).sin() * 0.5 + 0.5;
                    if band > 0.72 {
                        col = lerp_rgb(col, rgb(255, 255, 255), 0.10);
                    }
                }
                blend_premul_px(&mut buf[row + px as usize], col, (cov * 255.0 + 0.5) as u8);
            }
        }
    }

    fn stroke_round_rect(
        &mut self,
        x: f32,
        y: f32,
        w: f32,
        h: f32,
        r: f32,
        stroke_w: f32,
        col: u32,
        opacity: f32,
    ) {
        if opacity <= 0.001 || stroke_w <= 0.05 || w <= 0.0 || h <= 0.0 {
            return;
        }
        let hs = stroke_w * 0.5;
        let x0 = (x - hs - 1.5).floor().max(0.0) as i32;
        let y0 = (y - hs - 1.5).floor().max(0.0) as i32;
        let x1 = (x + w + hs + 1.5).ceil().min(self.w as f32) as i32;
        let y1 = (y + h + hs + 1.5).ceil().min(self.h as f32) as i32;
        let cx = x + w * 0.5;
        let cy = y + h * 0.5;
        let hw = (w - stroke_w).max(0.5) * 0.5;
        let hh = (h - stroke_w).max(0.5) * 0.5;
        let ir = (r - hs).max(0.0);
        let stride = self.w as usize;
        let buf = self.pixels_mut();
        for py in y0..y1 {
            let row = (py as usize) * stride;
            let dy = (py as f32 + 0.5) - cy;
            for px in x0..x1 {
                let dx = (px as f32 + 0.5) - cx;
                let d = sd_round_box(dx, dy, hw, hh, ir).abs() - hs;
                if d < 0.5 {
                    let a = cov_to_alpha(d, opacity);
                    blend_premul_px(&mut buf[row + px as usize], col, a);
                }
            }
        }
    }

    fn fill_circle(&mut self, cx: f32, cy: f32, r: f32, col: u32, opacity: f32) {
        if opacity <= 0.001 || r <= 0.0 {
            return;
        }
        let x0 = (cx - r - 1.5).floor().max(0.0) as i32;
        let y0 = (cy - r - 1.5).floor().max(0.0) as i32;
        let x1 = (cx + r + 1.5).ceil().min(self.w as f32) as i32;
        let y1 = (cy + r + 1.5).ceil().min(self.h as f32) as i32;
        let stride = self.w as usize;
        let buf = self.pixels_mut();
        for py in y0..y1 {
            let row = (py as usize) * stride;
            let dy = (py as f32 + 0.5) - cy;
            for px in x0..x1 {
                let dx = (px as f32 + 0.5) - cx;
                let d = (dx * dx + dy * dy).sqrt() - r;
                if d < 0.5 {
                    let a = cov_to_alpha(d, opacity);
                    blend_premul_px(&mut buf[row + px as usize], col, a);
                }
            }
        }
    }

    fn stroke_circle(&mut self, cx: f32, cy: f32, r: f32, stroke_w: f32, col: u32, opacity: f32) {
        if opacity <= 0.001 || r <= 0.0 || stroke_w <= 0.05 {
            return;
        }
        let hs = stroke_w * 0.5;
        let x0 = (cx - r - hs - 1.5).floor().max(0.0) as i32;
        let y0 = (cy - r - hs - 1.5).floor().max(0.0) as i32;
        let x1 = (cx + r + hs + 1.5).ceil().min(self.w as f32) as i32;
        let y1 = (cy + r + hs + 1.5).ceil().min(self.h as f32) as i32;
        let stride = self.w as usize;
        let buf = self.pixels_mut();
        for py in y0..y1 {
            let row = (py as usize) * stride;
            let dy = (py as f32 + 0.5) - cy;
            for px in x0..x1 {
                let dx = (px as f32 + 0.5) - cx;
                let d = ((dx * dx + dy * dy).sqrt() - r).abs() - hs;
                if d < 0.5 {
                    let a = cov_to_alpha(d, opacity);
                    blend_premul_px(&mut buf[row + px as usize], col, a);
                }
            }
        }
    }

    fn stroke_arc(
        &mut self,
        cx: f32,
        cy: f32,
        r: f32,
        stroke_w: f32,
        start_deg: f32,
        end_deg: f32,
        col: u32,
        opacity: f32,
    ) {
        if opacity <= 0.001 || r <= 0.0 || stroke_w <= 0.05 {
            return;
        }
        let steps = ((end_deg - start_deg).abs() / 12.0).ceil().max(4.0) as i32;
        for i in 0..steps {
            let a0 = (start_deg + (end_deg - start_deg) * (i as f32 / steps as f32)).to_radians();
            let a1 = (start_deg + (end_deg - start_deg) * ((i + 1) as f32 / steps as f32)).to_radians();
            self.line_aa(
                cx + a0.cos() * r,
                cy + a0.sin() * r,
                cx + a1.cos() * r,
                cy + a1.sin() * r,
                stroke_w,
                col,
                opacity,
            );
        }
    }

    fn line_aa(&mut self, x0: f32, y0: f32, x1: f32, y1: f32, width: f32, col: u32, opacity: f32) {
        if opacity <= 0.001 || width <= 0.05 {
            return;
        }
        let hr = width * 0.5;
        let minx = (x0.min(x1) - hr - 1.5).floor().max(0.0) as i32;
        let miny = (y0.min(y1) - hr - 1.5).floor().max(0.0) as i32;
        let maxx = (x0.max(x1) + hr + 1.5).ceil().min(self.w as f32) as i32;
        let maxy = (y0.max(y1) + hr + 1.5).ceil().min(self.h as f32) as i32;
        let stride = self.w as usize;
        let buf = self.pixels_mut();
        for py in miny..maxy {
            let row = (py as usize) * stride;
            let fy = py as f32 + 0.5;
            for px in minx..maxx {
                let fx = px as f32 + 0.5;
                let d = sd_segment(fx, fy, x0, y0, x1, y1) - hr;
                if d < 0.5 {
                    let a = cov_to_alpha(d, opacity);
                    blend_premul_px(&mut buf[row + px as usize], col, a);
                }
            }
        }
    }

    fn measure_text(&self, font: HFONT, text: &str) -> (i32, i32) {
        if self.hdc == 0 || font == 0 || text.is_empty() {
            return (0, 0);
        }
        let w: Vec<u16> = text.encode_utf16().collect();
        unsafe {
            let old = SelectObject(self.hdc, font);
            let mut sz = SIZE::default();
            win32_ext::GetTextExtentPoint32W(self.hdc, w.as_ptr(), w.len() as i32, &mut sz);
            SelectObject(self.hdc, old);
            (sz.cx, sz.cy)
        }
    }

    fn measure_prefix(&self, font: HFONT, text: &str, byte_idx: usize) -> i32 {
        let idx = byte_idx.min(text.len());
        let slice = &text[..idx];
        self.measure_text(font, slice).0
    }

    fn draw_text_opaque(&mut self, x: i32, y: i32, w: i32, h: i32, text: &str, font: HFONT, col: u32, flags: u32) {
        if self.hdc == 0 || font == 0 || text.is_empty() || w <= 0 || h <= 0 {
            return;
        }
        let wide: Vec<u16> = text.encode_utf16().collect();
        let mut rc = RECT {
            left: x,
            top: y,
            right: x + w,
            bottom: y + h,
        };
        unsafe {
            let old = SelectObject(self.hdc, font);
            SetBkMode(self.hdc, TRANSPARENT);
            SetTextColor(self.hdc, to_colorref(col));
            DrawTextW(self.hdc, wide.as_ptr(), wide.len() as i32, &mut rc, flags | DT_NOPREFIX);
            SelectObject(self.hdc, old);
            win32_ext::GdiFlush();
        }
    }

    /// Renders crisp premultiplied alpha text onto a transparent layered DIB using a scratch alpha mask.
    fn draw_text_alpha(
        &mut self,
        x: i32,
        y: i32,
        w: i32,
        h: i32,
        text: &str,
        font: HFONT,
        col: u32,
        opacity: f32,
        flags: u32,
        scratch: &mut Canvas,
    ) {
        if opacity <= 0.004 || font == 0 || text.is_empty() || w <= 0 || h <= 0 {
            return;
        }
        if !scratch.ensure(w, h) {
            return;
        }
        scratch.pixels_mut().fill(0);
        let wide: Vec<u16> = text.encode_utf16().collect();
        let mut rc = RECT {
            left: 0,
            top: 0,
            right: w,
            bottom: h,
        };
        unsafe {
            let old = SelectObject(scratch.hdc, font);
            SetBkMode(scratch.hdc, TRANSPARENT);
            SetTextColor(scratch.hdc, 0x00FF_FFFF);
            DrawTextW(
                scratch.hdc,
                wide.as_ptr(),
                wide.len() as i32,
                &mut rc,
                flags | DT_NOPREFIX,
            );
            SelectObject(scratch.hdc, old);
            win32_ext::GdiFlush();
        }
        let op = opacity.clamp(0.0, 1.0);
        let dw = self.w;
        let dh = self.h;
        let sw = scratch.w as usize;
        let sbuf = scratch.pixels_mut();
        let dbuf = self.pixels_mut();
        for sy in 0..h {
            let dy = y + sy;
            if dy < 0 || dy >= dh {
                continue;
            }
            let srow = (sy as usize) * sw;
            let drow = (dy as usize) * (dw as usize);
            for sx in 0..w {
                let dx = x + sx;
                if dx < 0 || dx >= dw {
                    continue;
                }
                let p = sbuf[srow + sx as usize];
                let r = (p >> 16) & 0xFF;
                let g = (p >> 8) & 0xFF;
                let b = p & 0xFF;
                let cov = r.max(g).max(b);
                if cov > 0 {
                    let a = (cov as f32 * op + 0.5) as u8;
                    blend_premul_px(&mut dbuf[drow + dx as usize], col, a);
                }
            }
        }
    }

    // ---- Crisp Anti-Aliased Vector Icons ----

    fn icon_search(&mut self, cx: f32, cy: f32, size: f32, col: u32, opacity: f32) {
        let r = size * 0.30;
        let lx = cx - size * 0.08;
        let ly = cy - size * 0.08;
        let sw = (size * 0.115).max(1.25);
        self.stroke_circle(lx, ly, r, sw, col, opacity);
        let h0 = r * 0.72;
        let h1 = size * 0.36;
        self.line_aa(lx + h0, ly + h0, cx + h1, cy + h1, sw, col, opacity);
    }

    fn icon_return(&mut self, cx: f32, cy: f32, size: f32, col: u32, opacity: f32) {
        let sw = (size * 0.105).max(1.2);
        let rx = cx + size * 0.30;
        let lx = cx - size * 0.28;
        let ty = cy - size * 0.20;
        let by = cy + size * 0.12;
        self.line_aa(rx, ty, rx, by, sw, col, opacity);
        self.line_aa(rx, by, lx, by, sw, col, opacity);
        let ah = size * 0.18;
        self.line_aa(lx, by, lx + ah, by - ah, sw, col, opacity);
        self.line_aa(lx, by, lx + ah, by + ah, sw, col, opacity);
    }

    fn icon_clear(&mut self, cx: f32, cy: f32, size: f32, col: u32, opacity: f32) {
        let d = size * 0.26;
        let sw = (size * 0.115).max(1.2);
        self.line_aa(cx - d, cy - d, cx + d, cy + d, sw, col, opacity);
        self.line_aa(cx + d, cy - d, cx - d, cy + d, sw, col, opacity);
    }

    fn icon_lock(&mut self, cx: f32, cy: f32, size: f32, locked: bool, col: u32, opacity: f32) {
        let sw = (size * 0.095).max(1.15);
        let bw = size * 0.62;
        let bh = size * 0.44;
        self.stroke_round_rect(cx - bw * 0.5, cy - size * 0.04, bw, bh, size * 0.10, sw, col, opacity);
        let sr = size * 0.18;
        if locked {
            self.stroke_arc(cx, cy - size * 0.06, sr, sw, 180.0, 360.0, col, opacity);
            self.line_aa(cx - sr, cy - size * 0.06, cx - sr, cy - size * 0.02, sw, col, opacity);
            self.line_aa(cx + sr, cy - size * 0.06, cx + sr, cy - size * 0.02, sw, col, opacity);
        } else {
            self.stroke_arc(cx - sr * 0.35, cy - size * 0.14, sr, sw, 190.0, 345.0, col, opacity);
            self.line_aa(cx - sr * 1.35, cy - size * 0.14, cx - sr * 1.35, cy - size * 0.02, sw, col, opacity);
        }
    }

    fn icon_gear(&mut self, cx: f32, cy: f32, size: f32, col: u32, opacity: f32) {
        let sw = (size * 0.11).max(1.2);
        let r = size * 0.24;
        self.stroke_circle(cx, cy, r, sw, col, opacity);
        let t0 = size * 0.30;
        let t1 = size * 0.42;
        for i in 0..8 {
            let ang = (i as f32 * 45.0).to_radians();
            self.line_aa(
                cx + ang.cos() * t0,
                cy + ang.sin() * t0,
                cx + ang.cos() * t1,
                cy + ang.sin() * t1,
                sw,
                col,
                opacity,
            );
        }
    }

    fn icon_power(&mut self, cx: f32, cy: f32, size: f32, col: u32, opacity: f32) {
        let sw = (size * 0.105).max(1.2);
        self.stroke_arc(cx, cy + size * 0.04, size * 0.30, sw, -52.0, 232.0, col, opacity);
        self.line_aa(cx, cy - size * 0.34, cx, cy - size * 0.02, sw, col, opacity);
    }

    fn icon_check(&mut self, cx: f32, cy: f32, size: f32, col: u32, opacity: f32) {
        let sw = (size * 0.13).max(1.3);
        self.line_aa(cx - size * 0.28, cy + size * 0.02, cx - size * 0.06, cy + size * 0.24, sw, col, opacity);
        self.line_aa(cx - size * 0.06, cy + size * 0.24, cx + size * 0.30, cy - size * 0.22, sw, col, opacity);
    }

    fn icon_sidebar(&mut self, cx: f32, cy: f32, size: f32, col: u32, opacity: f32) {
        let sw = (size * 0.095).max(1.1);
        let w = size * 0.80;
        let h = size * 0.64;
        self.stroke_round_rect(cx - w * 0.5, cy - h * 0.5, w, h, size * 0.10, sw, col, opacity);
        let lx = cx - w * 0.16;
        self.line_aa(lx, cy - h * 0.45, lx, cy + h * 0.45, sw, col, opacity);
    }

    fn icon_chevron(&mut self, cx: f32, cy: f32, size: f32, left: bool, col: u32, opacity: f32) {
        let sw = (size * 0.11).max(1.2);
        let dx = if left { size * 0.14 } else { -size * 0.14 };
        let dy = size * 0.26;
        self.line_aa(cx + dx, cy - dy, cx - dx, cy, sw, col, opacity);
        self.line_aa(cx - dx, cy, cx + dx, cy + dy, sw, col, opacity);
    }

    fn icon_app(&mut self, cx: f32, cy: f32, size: f32, col: u32, opacity: f32) {
        let s = size * 0.28;
        let r = size * 0.06;
        let off = size * 0.18;
        self.fill_round_rect(cx - off - s * 0.5, cy - off - s * 0.5, s, s, r, col, opacity);
        self.fill_round_rect(cx + off - s * 0.5, cy - off - s * 0.5, s, s, r, col, opacity);
        self.fill_round_rect(cx - off - s * 0.5, cy + off - s * 0.5, s, s, r, col, opacity);
        self.fill_round_rect(cx + off - s * 0.5, cy + off - s * 0.5, s, s, r, col, opacity);
    }

    fn icon_file(&mut self, cx: f32, cy: f32, size: f32, col: u32, opacity: f32) {
        let sw = (size * 0.095).max(1.0);
        let w = size * 0.58;
        let h = size * 0.72;
        self.stroke_round_rect(cx - w * 0.5, cy - h * 0.5, w, h, size * 0.08, sw, col, opacity);
        let lx = cx - w * 0.26;
        let rx = cx + w * 0.26;
        self.line_aa(lx, cy - h * 0.14, rx, cy - h * 0.14, sw * 0.85, col, opacity);
        self.line_aa(lx, cy + h * 0.06, rx, cy + h * 0.06, sw * 0.85, col, opacity);
        self.line_aa(lx, cy + h * 0.25, cx + w * 0.06, cy + h * 0.25, sw * 0.85, col, opacity);
    }

    fn icon_folder(&mut self, cx: f32, cy: f32, size: f32, col: u32, opacity: f32) {
        let sw = (size * 0.095).max(1.0);
        let w = size * 0.74;
        let h = size * 0.50;
        let x0 = cx - w * 0.5;
        let y0 = cy - h * 0.36;
        self.fill_round_rect(x0, y0 - size * 0.12, w * 0.38, size * 0.18, size * 0.05, col, opacity);
        self.stroke_round_rect(x0, y0, w, h, size * 0.08, sw, col, opacity);
    }

    fn icon_tab(&mut self, tab: SettingsTab, cx: f32, cy: f32, size: f32, col: u32, opacity: f32) {
        let sw = (size * 0.105).max(1.15);
        match tab {
            SettingsTab::General => self.icon_gear(cx, cy, size * 0.92, col, opacity),
            SettingsTab::SearchEngine => self.icon_search(cx, cy, size * 0.92, col, opacity),
            SettingsTab::Appearance => {
                self.fill_circle(cx - size * 0.14, cy - size * 0.10, size * 0.16, col, opacity);
                self.stroke_circle(cx + size * 0.12, cy + size * 0.10, size * 0.19, sw, col, opacity);
            }
            SettingsTab::Animations => {
                // Spark / motion waves
                self.line_aa(cx, cy - size * 0.34, cx, cy + size * 0.34, sw, col, opacity);
                self.line_aa(cx - size * 0.34, cy, cx + size * 0.34, cy, sw, col, opacity);
                self.line_aa(cx - size * 0.20, cy - size * 0.20, cx + size * 0.20, cy + size * 0.20, sw * 0.8, col, opacity);
                self.line_aa(cx + size * 0.20, cy - size * 0.20, cx - size * 0.20, cy + size * 0.20, sw * 0.8, col, opacity);
            }
            SettingsTab::Position => {
                let w = size * 0.72;
                let h = size * 0.56;
                self.stroke_round_rect(cx - w * 0.5, cy - h * 0.5, w, h, size * 0.10, sw, col, opacity);
                self.fill_circle(cx, cy, size * 0.10, col, opacity);
            }
            SettingsTab::Advanced => {
                // Three slider bars
                for (i, off) in [-0.20f32, 0.0, 0.20].iter().enumerate() {
                    let y = cy + size * off;
                    self.line_aa(cx - size * 0.30, y, cx + size * 0.30, y, sw * 0.9, col, opacity);
                    let kx = if i == 1 { cx + size * 0.10 } else { cx - size * 0.12 };
                    self.fill_circle(kx, y, size * 0.09, col, opacity);
                }
            }
        }
    }

    fn draw_toggle(&mut self, x: f32, y: f32, w: f32, h: f32, on: bool, accent: u32) {
        let track = if on { accent } else { TOGGLE_OFF };
        let r = h * 0.5;
        self.fill_round_rect(x, y, w, h, r, track, 1.0);
        let kr = (h - 4.0).max(4.0) * 0.5;
        let kx = if on { x + w - 2.0 - kr } else { x + 2.0 + kr };
        self.fill_circle(kx, y + h * 0.5, kr, rgb(252, 252, 254), 1.0);
    }

    fn draw_radio(&mut self, cx: f32, cy: f32, r: f32, selected: bool, accent: u32) {
        if selected {
            self.fill_circle(cx, cy, r, accent, 1.0);
            self.fill_circle(cx, cy, r * 0.42, rgb(255, 255, 255), 1.0);
        } else {
            self.stroke_circle(cx, cy, r - 0.75, 1.5, rgb(120, 120, 126), 1.0);
        }
    }
}

// ---------- Part 3: DWM, Tray, Rounded Popup Menu, Layered Widget & App Loop ----------

use std::cell::RefCell;

const TRAY_ICON_ID: u32 = 1;
const ID_EDIT_SEARCH: isize = 1001;
const ID_EDIT_LABEL: isize = 1002;
const ID_EDIT_ENGINE_URL: isize = 1003;

const SWP_SHOWWINDOW_FLAG: u32 = 0x0040;
const WM_ACTIVATEAPP_NONE: usize = 0;

// ---- Desktop & DWM Helpers ----

fn configure_dwm_widget(hwnd: HWND) {
    if hwnd == 0 {
        return;
    }
    unsafe {
        let one: i32 = 1;
        let _ = DwmSetWindowAttribute(
            hwnd,
            DWMWA_TRANSITIONS_FORCEDISABLED,
            &one as *const i32 as *const c_void,
            4,
        );
        let _ = DwmSetWindowAttribute(
            hwnd,
            DWMWA_EXCLUDED_FROM_PEEK,
            &one as *const i32 as *const c_void,
            4,
        );
        let pref: i32 = DWMWCP_DONOTROUND as i32;
        let _ = DwmSetWindowAttribute(
            hwnd,
            DWMWA_WINDOW_CORNER_PREFERENCE,
            &pref as *const i32 as *const c_void,
            4,
        );
    }
}

fn configure_rounded_menu(hwnd: HWND) {
    if hwnd == 0 {
        return;
    }
    unsafe {
        let dark: i32 = 1;
        let _ = DwmSetWindowAttribute(
            hwnd,
            DWMWA_USE_IMMERSIVE_DARK_MODE,
            &dark as *const i32 as *const c_void,
            4,
        );
        let round: i32 = DWMWCP_ROUND as i32;
        let _ = DwmSetWindowAttribute(
            hwnd,
            DWMWA_WINDOW_CORNER_PREFERENCE,
            &round as *const i32 as *const c_void,
            4,
        );
        let border: u32 = 0x0046_4040; // BGR subtle charcoal border
        let _ = DwmSetWindowAttribute(
            hwnd,
            DWMWA_BORDER_COLOR,
            &border as *const u32 as *const c_void,
            4,
        );
    }
}

fn configure_dwm_settings_theme(hwnd: HWND, is_light: bool) {
    if hwnd == 0 {
        return;
    }
    unsafe {
        let dark: i32 = if is_light { 0 } else { 1 };
        let _ = DwmSetWindowAttribute(
            hwnd,
            DWMWA_USE_IMMERSIVE_DARK_MODE,
            &dark as *const i32 as *const c_void,
            4,
        );
        let round: i32 = DWMWCP_ROUND as i32;
        let _ = DwmSetWindowAttribute(
            hwnd,
            DWMWA_WINDOW_CORNER_PREFERENCE,
            &round as *const i32 as *const c_void,
            4,
        );
        let border: u32 = if is_light { 0x00DE_D8D4 } else { 0x003C_3838 };
        let _ = DwmSetWindowAttribute(
            hwnd,
            DWMWA_BORDER_COLOR,
            &border as *const u32 as *const c_void,
            4,
        );
        let margins = MARGINS {
            cx_left_width: 0,
            cx_right_width: 0,
            cy_top_height: 0,
            cy_bottom_height: 0,
        };
        let _ = DwmExtendFrameIntoClientArea(hwnd, &margins);
    }
}

fn configure_dwm_settings_dark(hwnd: HWND) {
    configure_dwm_settings_theme(hwnd, false);
}

// ---- Native Windows GPU Compositor Blur (Dedicated Non-Layered Rounded Backdrop HWND) ----
//
// Applying SetWindowCompositionAttribute(ACCENT_ENABLE_ACRYLICBLURBEHIND) directly to a
// WS_EX_LAYERED (UpdateLayeredWindow) window causes Windows 10/11 DWM to ignore SetWindowRgn
// and per-pixel alpha, filling the entire padded bounding rectangle with a dark box and 90° corners.
// Instead, we keep widget_hwnd/menu_hwnd purely WS_EX_LAYERED and place a lightweight, unactivated,
// non-layered WS_POPUP backdrop HWND immediately beneath it with ACCENT_ENABLE_BLURBEHIND clipped
// tightly to CreateRoundRectRgn (created lazily only when blur is enabled & intensity > 0%).

mod compositor {
    use super::*;
    use std::sync::atomic::AtomicUsize;

    const WCA_ACCENT_POLICY: u32 = 19;
    const ACCENT_DISABLED: u32 = 0;
    const ACCENT_ENABLE_BLURBEHIND: u32 = 3;
    const DWMWA_NCRENDERING_POLICY: u32 = 2;
    const DWMNCRP_DISABLED: i32 = 1;
    const DWMWA_COLOR_NONE: u32 = 0xFFFF_FFFE;
    const BLACK_BRUSH: i32 = 4;
    const HTTRANSPARENT: isize = -1;

    #[repr(C)]
    struct AccentPolicy {
        accent_state: u32,
        accent_flags: u32,
        gradient_color: u32,
        animation_id: u32,
    }

    #[repr(C)]
    struct WindowCompositionAttribData {
        attrib: u32,
        pv_data: *mut c_void,
        cb_data: usize,
    }

    type SetWcaFn = unsafe extern "system" fn(HWND, *mut WindowCompositionAttribData) -> i32;

    static SWCA_PTR: AtomicUsize = AtomicUsize::new(0);
    static SWCA_PROBED: AtomicBool = AtomicBool::new(false);

    fn get_swca() -> Option<SetWcaFn> {
        if !SWCA_PROBED.load(Ordering::Acquire) {
            unsafe {
                let m = LoadLibraryA(b"user32.dll\0".as_ptr());
                if m != 0 {
                    let p = GetProcAddress(m, b"SetWindowCompositionAttribute\0".as_ptr());
                    if p != 0 {
                        SWCA_PTR.store(p, Ordering::Release);
                    }
                }
            }
            SWCA_PROBED.store(true, Ordering::Release);
            if SWCA_PTR.load(Ordering::Acquire) == 0 {
                log_diag("SetWindowCompositionAttribute unavailable; background blur disabled gracefully.");
            }
        }
        let p = SWCA_PTR.load(Ordering::Acquire);
        if p == 0 {
            None
        } else {
            Some(unsafe { std::mem::transmute::<usize, SetWcaFn>(p) })
        }
    }

    pub unsafe extern "system" fn blur_wndproc(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
        match msg {
            WM_ERASEBKGND => 1,
            WM_PAINT => {
                let mut ps: PAINTSTRUCT = zeroed();
                let hdc = BeginPaint(hwnd, &mut ps);
                if hdc != 0 {
                    // Black (0x000000) under extended DWM glass sheet = pure transparent blur surface.
                    let br = win32_ext::GetStockObject(BLACK_BRUSH);
                    if br != 0 {
                        let _ = win32_ext::FillRect(hdc, &ps.rc_paint, br);
                    }
                }
                EndPaint(hwnd, &ps);
                0
            }
            WM_NCHITTEST => HTTRANSPARENT,
            _ => DefWindowProcW(hwnd, msg, wparam, lparam),
        }
    }

    fn apply_blur_policy(hwnd: HWND, enabled: bool) {
        let Some(swca) = get_swca() else {
            return;
        };
        let mut pol = AccentPolicy {
            accent_state: if enabled { ACCENT_ENABLE_BLURBEHIND } else { ACCENT_DISABLED },
            accent_flags: 0,
            gradient_color: 0,
            animation_id: 0,
        };
        let mut data = WindowCompositionAttribData {
            attrib: WCA_ACCENT_POLICY,
            pv_data: &mut pol as *mut AccentPolicy as *mut c_void,
            cb_data: size_of::<AccentPolicy>(),
        };
        unsafe {
            let _ = swca(hwnd, &mut data);
        }
    }

    fn configure_blur_hwnd(hwnd: HWND) {
        unsafe {
            let one: i32 = 1;
            let _ = DwmSetWindowAttribute(
                hwnd,
                DWMWA_TRANSITIONS_FORCEDISABLED,
                &one as *const i32 as *const c_void,
                4,
            );
            let _ = DwmSetWindowAttribute(
                hwnd,
                DWMWA_EXCLUDED_FROM_PEEK,
                &one as *const i32 as *const c_void,
                4,
            );
            let ncrp: i32 = DWMNCRP_DISABLED;
            let _ = DwmSetWindowAttribute(
                hwnd,
                DWMWA_NCRENDERING_POLICY,
                &ncrp as *const i32 as *const c_void,
                4,
            );
            let pref: i32 = DWMWCP_DONOTROUND as i32;
            let _ = DwmSetWindowAttribute(
                hwnd,
                DWMWA_WINDOW_CORNER_PREFERENCE,
                &pref as *const i32 as *const c_void,
                4,
            );
            let no_border: u32 = DWMWA_COLOR_NONE;
            let _ = DwmSetWindowAttribute(
                hwnd,
                DWMWA_BORDER_COLOR,
                &no_border as *const u32 as *const c_void,
                4,
            );
            let glass = MARGINS {
                cx_left_width: -1,
                cx_right_width: -1,
                cy_top_height: -1,
                cy_bottom_height: -1,
            };
            let _ = DwmExtendFrameIntoClientArea(hwnd, &glass);
        }
    }

    fn apply_rounded_rgn_inset(
        hwnd: HWND,
        pill: (i32, i32, i32, i32, i32), // x, y, w, h, radius
        dropdown: Option<(i32, i32, i32, i32, i32)>,
    ) {
        unsafe {
            let (px, py, pw, ph, pr) = pill;
            if pw <= 2 || ph <= 2 {
                return;
            }
            // Inset 1px so blur never peeks outside the anti-aliased SDF edge of the layered window.
            let pd = ((pr - 1).max(0) * 2).clamp(0, (pw - 2).min(ph - 2));
            let r1 = CreateRoundRectRgn(px + 1, py + 1, px + pw, py + ph, pd, pd);
            if r1 == 0 {
                return;
            }
            if let Some((dx, dy, dw, dh, dr)) = dropdown {
                if dw > 2 && dh > 2 {
                    let dd = ((dr - 1).max(0) * 2).clamp(0, (dw - 2).min(dh - 2));
                    let r2 = CreateRoundRectRgn(dx + 1, dy + 1, dx + dw, dy + dh, dd, dd);
                    if r2 != 0 {
                        let _ = CombineRgn(r1, r1, r2, RGN_OR);
                        let _ = DeleteObject(r2);
                    }
                }
            }
            // On success, Windows owns r1 and deletes it automatically.
            if win32_ext::SetWindowRgn(hwnd, r1, 1) == 0 {
                let _ = DeleteObject(r1);
            }
        }
    }

    pub fn destroy_blur_hwnd(blur_hwnd: &mut HWND) {
        if *blur_hwnd != 0 {
            let h = *blur_hwnd;
            *blur_hwnd = 0;
            unsafe {
                let _ = DestroyWindow(h);
            }
        }
    }

    pub fn follow_owner(blur_hwnd: HWND, owner_hwnd: HWND, x: i32, y: i32) {
        if blur_hwnd == 0 || owner_hwnd == 0 {
            return;
        }
        unsafe {
            let _ = SetWindowPos(blur_hwnd, owner_hwnd, x, y, 0, 0, SWP_NOSIZE | SWP_NOACTIVATE);
        }
    }

    pub fn place_below_owner(blur_hwnd: HWND, owner_hwnd: HWND) {
        if blur_hwnd == 0 || owner_hwnd == 0 {
            return;
        }
        unsafe {
            let _ = SetWindowPos(
                blur_hwnd,
                owner_hwnd,
                0,
                0,
                0,
                0,
                SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE,
            );
        }
    }

    pub fn sync_blur_backdrop(
        hinst: HINSTANCE,
        blur_hwnd: &mut HWND,
        owner_hwnd: HWND,
        enabled: bool,
        intensity: f32,
        win_x: i32,
        win_y: i32,
        win_w: i32,
        win_h: i32,
        pill: (i32, i32, i32, i32, i32),
        dropdown: Option<(i32, i32, i32, i32, i32)>,
        region_changed: bool,
        desktop_owner: Option<bool>,
    ) {
        if !enabled || intensity <= 0.01 || owner_hwnd == 0 || get_swca().is_none() {
            destroy_blur_hwnd(blur_hwnd);
            return;
        }
        let created = *blur_hwnd == 0;
        if created {
            let cls = to_wide(BLUR_CLASS);
            let title = to_wide("");
            let h = unsafe {
                CreateWindowExW(
                    WS_EX_TOOLWINDOW | WS_EX_TRANSPARENT | WS_EX_NOACTIVATE,
                    cls.as_ptr(),
                    title.as_ptr(),
                    WS_POPUP,
                    win_x,
                    win_y,
                    win_w,
                    win_h,
                    0,
                    0,
                    hinst,
                    null_mut(),
                )
            };
            if h == 0 {
                return;
            }
            *blur_hwnd = h;
            configure_blur_hwnd(h);
            apply_blur_policy(h, true);
        }
        let h = *blur_hwnd;
        if created || region_changed {
            if let Some(keep_win_d) = desktop_owner {
                set_desktop_owner(h, keep_win_d);
            }
            apply_rounded_rgn_inset(h, pill, dropdown);
        }
        unsafe {
            let _ = SetWindowPos(
                h,
                owner_hwnd,
                win_x,
                win_y,
                win_w,
                win_h,
                SWP_NOACTIVATE | SWP_SHOWWINDOW_FLAG,
            );
            if created {
                let _ = InvalidateRect(h, null(), 1);
            }
        }
    }
}

extern "system" fn find_shelldll_enum(hwnd: HWND, lparam: LPARAM) -> i32 {
    unsafe {
        let shell_cls = to_wide("SHELLDLL_DefView");
        let child = FindWindowExW(hwnd, 0, shell_cls.as_ptr(), null());
        if child != 0 {
            let out = lparam as *mut HWND;
            *out = hwnd;
            return 0;
        }
    }
    1
}

fn find_desktop_host() -> HWND {
    unsafe {
        let progman_cls = to_wide("Progman");
        let progman = FindWindowW(progman_cls.as_ptr(), null());
        if progman != 0 {
            let shell_cls = to_wide("SHELLDLL_DefView");
            if FindWindowExW(progman, 0, shell_cls.as_ptr(), null()) != 0 {
                return progman;
            }
        }
        let mut found: HWND = 0;
        EnumWindows(find_shelldll_enum, &mut found as *mut HWND as LPARAM);
        if found != 0 {
            return found;
        }
        progman
    }
}

fn set_desktop_owner(hwnd: HWND, enabled: bool) {
    if hwnd == 0 {
        return;
    }
    unsafe {
        if enabled {
            let host = find_desktop_host();
            if host != 0 {
                set_window_long_ptr(hwnd, GWLP_HWNDPARENT, host);
            }
        } else {
            set_window_long_ptr(hwnd, GWLP_HWNDPARENT, 0);
        }
    }
}

fn apply_toolwindow_style(hwnd: HWND, show_in_taskbar: bool) {
    if hwnd == 0 {
        return;
    }
    unsafe {
        let mut ex = get_window_long_ptr(hwnd, GWL_EXSTYLE) as u32;
        ex |= WS_EX_LAYERED;
        if show_in_taskbar {
            ex &= !WS_EX_TOOLWINDOW;
            ex |= WS_EX_APPWINDOW;
        } else {
            ex &= !WS_EX_APPWINDOW;
            ex |= WS_EX_TOOLWINDOW;
        }
        set_window_long_ptr(hwnd, GWL_EXSTYLE, ex as isize);
        let _ = SetWindowPos(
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

fn apply_window_layer(hwnd: HWND, layer: WindowLayer, keep_win_d: bool, show_in_taskbar: bool) {
    if hwnd == 0 {
        return;
    }
    apply_toolwindow_style(hwnd, show_in_taskbar);
    unsafe {
        let mut ex = get_window_long_ptr(hwnd, GWL_EXSTYLE) as u32;
        match layer {
            WindowLayer::AlwaysOnTop => {
                ex |= WS_EX_TOPMOST;
                set_window_long_ptr(hwnd, GWL_EXSTYLE, ex as isize);
                set_desktop_owner(hwnd, false);
                let _ = SetWindowPos(hwnd, HWND_TOPMOST, 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE);
            }
            WindowLayer::Normal => {
                ex &= !WS_EX_TOPMOST;
                set_window_long_ptr(hwnd, GWL_EXSTYLE, ex as isize);
                set_desktop_owner(hwnd, false);
                let _ = SetWindowPos(hwnd, HWND_NOTOPMOST, 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE);
            }
            WindowLayer::DesktopOnly => {
                ex &= !WS_EX_TOPMOST;
                set_window_long_ptr(hwnd, GWL_EXSTYLE, ex as isize);
                set_desktop_owner(hwnd, keep_win_d);
                let _ = SetWindowPos(hwnd, HWND_NOTOPMOST, 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE);
                let _ = SetWindowPos(hwnd, HWND_BOTTOM, 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE);
            }
        }
    }
}

fn primary_screen_size() -> (i32, i32) {
    unsafe { (GetSystemMetrics(SM_CXSCREEN).max(640), GetSystemMetrics(SM_CYSCREEN).max(480)) }
}

fn clamp_to_virtual_screen(x: i32, y: i32, w: i32, h: i32) -> (i32, i32) {
    unsafe {
        let vx = GetSystemMetrics(SM_XVIRTUALSCREEN);
        let vy = GetSystemMetrics(SM_YVIRTUALSCREEN);
        let vw = GetSystemMetrics(SM_CXVIRTUALSCREEN).max(640);
        let vh = GetSystemMetrics(SM_CYVIRTUALSCREEN).max(480);
        let max_x = (vx + vw - w).max(vx);
        let max_y = (vy + vh - h).max(vy);
        (x.clamp(vx, max_x), y.clamp(vy, max_y))
    }
}

fn get_mouse_lparam(lp: LPARAM) -> (i32, i32) {
    ((lp & 0xFFFF) as i16 as i32, ((lp >> 16) & 0xFFFF) as i16 as i32)
}

fn utf8_prev_boundary(s: &str, idx: usize) -> usize {
    let mut i = idx.min(s.len());
    if i == 0 {
        return 0;
    }
    i -= 1;
    while i > 0 && !s.is_char_boundary(i) {
        i -= 1;
    }
    i
}

fn utf8_next_boundary(s: &str, idx: usize) -> usize {
    let mut i = idx.min(s.len());
    if i >= s.len() {
        return s.len();
    }
    i += 1;
    while i < s.len() && !s.is_char_boundary(i) {
        i += 1;
    }
    i
}

// ---- Settings Hit Testing Types (used by Part 4) ----

#[derive(Clone, Copy, PartialEq)]
enum HitKind {
    None,
    Tab(SettingsTab),
    ToggleSidebar,
    NavBack,
    NavForward,
    WinMin,
    WinMax,
    WinClose,
    FocusSearchBox,
    SearchResult(SettingsTab),
    Toggle(ToggleId),
    SelectEngine(SearchEngine),
    SelectTheme(ThemePreset),
    SelectLayer(WindowLayer),
    SelectAnimStyle(AnimStyle),
    SelectTypingStyle(TypingAnimStyle),
    SelectTypingPos(TypingBarPos),
    SelectFont(FontChoice),
    SelectAlign(TextAlign),
    SelectAppearance(AppearanceStyle),
    PickColor(ColorId),
    SetAccentSwatch(u32),
    SetTypingSwatch(u32),
    Slider(SliderId),
    Button(BtnId),
    SelectHotkeyPreset(usize),
    SelectUiTheme(UiTheme),
    SetUiScale(f32),
}

#[derive(Clone, Copy, PartialEq)]
enum ToggleId {
    UseCustomLabel,
    TintIconsAccent,
    ShowClearBtn,
    ShowEnterHint,
    ShowBorder,
    ShowSearchIcon,
    ShowSubmitArrow,
    AnimationsEnabled,
    HoverGlow,
    FocusGlow,
    SubmitBounce,
    IconAnimations,
    TypingAnimEnabled,
    KeepVisibleWinD,
    Locked,
    RememberPosition,
    ShowInTaskbar,
    LaunchAtLogin,
    DesktopShortcut,
    FastStartup,
    AdminStartupPriority,
    HighPriority,
    SleepWhenIdle,
    ClearAfterSearch,
    RefocusAfterSearch,
    OpenDirectUrls,
    AutoUpdate,
    AutoInstallUpdates,
    SearchResultsEnabled,
    ResultsApps,
    ResultsFiles,
    ResultsSettings,
    ResultsWeb,
    BlurEnabled,
    HotkeyEnabled,
    CalcEnabled,
    HighContrast,
    ReducedMotion,
    BoldFocusRing,
    LargeTargets,
}

#[derive(Clone, Copy, PartialEq)]
enum ColorId {
    CustomBg,
    CustomText,
    CustomHint,
    CustomBorder,
    Accent,
    TypingAccent,
}

#[derive(Clone, Copy, PartialEq)]
enum SliderId {
    Opacity,
    IdleOpacity,
    Width,
    Height,
    CornerRadius,
    FontSize,
    PaddingX,
    BorderWidth,
    AnimSpeed,
    TypingThickness,
    TypingGlow,
    SleepAfterSecs,
    BlurIntensity,
}

#[derive(Clone, Copy, PartialEq)]
enum BtnId {
    TestBounce,
    TestTyping,
    SaveCurrentPos,
    SnapTopCenter,
    SnapCenter,
    SnapBottomCenter,
    SnapTopLeft,
    SnapTopRight,
    CheckUpdatesNow,
    DownloadUpdate,
    ApplyUpdateNow,
    OpenReleasePage,
    OpenConfigFolder,
    SaveBackup,
    RestoreBackup,
    ResetPosition,
    ResetDefaults,
    OpenGithubRepo,
    CopyDiagnostics,
    CaptureHotkey,
    ResetHotkey,
    OpenStarterMenu,
}

#[derive(Clone, Copy)]
struct HitRect {
    x: f32,
    y: f32,
    w: f32,
    h: f32,
    kind: HitKind,
    track_x: f32,
    track_w: f32,
}

impl HitRect {
    fn new(x: f32, y: f32, w: f32, h: f32, kind: HitKind) -> Self {
        Self { x, y, w, h, kind, track_x: x, track_w: w }
    }
    fn slider(x: f32, y: f32, w: f32, h: f32, id: SliderId, tx: f32, tw: f32) -> Self {
        Self { x, y, w, h, kind: HitKind::Slider(id), track_x: tx, track_w: tw }
    }
    fn contains(&self, px: f32, py: f32) -> bool {
        px >= self.x && px <= self.x + self.w && py >= self.y && py <= self.y + self.h
    }
}

struct SettingsFonts {
    title: HFONT,
    heading: HFONT,
    sub: HFONT,
    body: HFONT,
    body_bold: HFONT,
    small: HFONT,
    mono: HFONT,
    preview_sans: HFONT,
    preview_mono: HFONT,
    preview_px: i32,
    dpi_key: i32,
}

impl SettingsFonts {
    fn empty() -> Self {
        Self {
            title: 0,
            heading: 0,
            sub: 0,
            body: 0,
            body_bold: 0,
            small: 0,
            mono: 0,
            preview_sans: 0,
            preview_mono: 0,
            preview_px: 0,
            dpi_key: 0,
        }
    }
    fn destroy(&mut self) {
        win32_ext::delete_font(&mut self.title);
        win32_ext::delete_font(&mut self.heading);
        win32_ext::delete_font(&mut self.sub);
        win32_ext::delete_font(&mut self.body);
        win32_ext::delete_font(&mut self.body_bold);
        win32_ext::delete_font(&mut self.small);
        win32_ext::delete_font(&mut self.mono);
        win32_ext::delete_font(&mut self.preview_sans);
        win32_ext::delete_font(&mut self.preview_mono);
        self.dpi_key = 0;
        self.preview_px = 0;
    }
    fn ensure(&mut self, dpi: f32, preview_pt: f32) {
        let dk = (dpi * 100.0).round() as i32;
        if self.dpi_key != dk {
            self.destroy();
            let s = |v: f32| (v * dpi).round().max(9.0) as i32;
            self.title = win32_ext::make_font("Segoe UI", s(19.0), FW_SEMIBOLD, true);
            self.heading = win32_ext::make_font("Segoe UI", s(14.5), FW_SEMIBOLD, true);
            self.sub = win32_ext::make_font("Segoe UI", s(12.5), FW_SEMIBOLD, true);
            self.body = win32_ext::make_font("Segoe UI", s(13.0), FW_NORMAL, true);
            self.body_bold = win32_ext::make_font("Segoe UI", s(13.0), FW_SEMIBOLD, true);
            self.small = win32_ext::make_font("Segoe UI", s(11.5), FW_NORMAL, true);
            self.mono = win32_ext::make_font("Consolas", s(12.0), FW_NORMAL, true);
            self.dpi_key = dk;
        }
        let ppx = (preview_pt.clamp(11.0, 24.0) * dpi).round() as i32;
        if self.preview_px != ppx {
            win32_ext::delete_font(&mut self.preview_sans);
            win32_ext::delete_font(&mut self.preview_mono);
            self.preview_sans = win32_ext::make_font("Segoe UI", ppx, FW_NORMAL, true);
            self.preview_mono = win32_ext::make_font("Consolas", ppx, FW_NORMAL, true);
            self.preview_px = ppx;
        }
    }
}

impl Drop for SettingsFonts {
    fn drop(&mut self) {
        self.destroy();
    }
}

// ---- Global Single-Threaded App State ----

struct App {
    hinstance: HINSTANCE,
    settings: Settings,
    updater: Arc<updater::UpdateState>,
    app_icon_sm: HICON,
    app_icon_lg: HICON,

    // Widget state
    widget_hwnd: HWND,
    widget_canvas: Canvas,
    widget_scratch: Canvas,
    widget_font: HFONT,
    widget_font_key: (i32, bool),
    widget_hint_font: HFONT,
    widget_hint_px: i32,
    widget_dpi: f32,
    widget_pos_x: i32,
    widget_pos_y: i32,
    widget_hovered: bool,
    widget_focused: bool,
    widget_hover_clear: bool,
    widget_hover_submit: bool,
    widget_clear_rect: (f32, f32, f32, f32),
    widget_submit_rect: (f32, f32, f32, f32),
    widget_text_rect: (f32, f32, f32, f32),
    widget_scroll_x: f32,
    widget_dragging: bool,
    widget_drag_started: bool,
    widget_drag_start_pt: POINT,
    widget_drag_origin: (i32, i32),
    widget_anim_running: bool,
    widget_last_tick: Instant,

    // Text input state
    query: String,
    caret: usize,
    sel_anchor: Option<usize>,

    // Optional inline search results state (empty & unallocated when disabled)
    search_state: Option<Arc<search_results::SearchChannel>>,
    results: Vec<search_results::SearchItem>,
    result_sel: Option<usize>,
    result_rects: Vec<(f32, f32, f32, f32)>,
    widget_meta_font: HFONT,
    widget_meta_px: i32,
    search_gen: u64,

    // Springs & typing ring buffer (zero heap alloc)
    s_hover: Spring,
    s_focus: Spring,
    s_bounce: Spring,
    s_icon_submit: Spring,
    s_caret_x: Spring,
    typing_energy: f32,
    typing_phase: f32,
    typing_sparks: [(f32, Option<Instant>); 8],
    typing_spark_idx: usize,

    // Dedicated non-layered blur backdrop HWNDs (0 when blur is disabled or menu closed)
    widget_blur_hwnd: HWND,
    menu_blur_hwnd: HWND,
    widget_blur_key: (bool, u8, i32, i32, i32, i32, i32, i32, i32, i32),
    menu_blur_key: (bool, u8, i32, i32),

    // Tray & rounded popup menu
    tray_added: bool,
    menu_hwnd: HWND,
    menu_canvas: Canvas,
    menu_scratch: Canvas,
    menu_font: HFONT,
    menu_font_sm: HFONT,
    menu_dpi: f32,
    menu_hover: i32, // 0=lock, 1=settings, 2=quit

    // Settings window (created on demand, freed completely on close!)
    settings_hwnd: HWND,
    settings_canvas: Canvas,
    settings_fonts: SettingsFonts,
    settings_dpi: f32,
    settings_tab: SettingsTab,
    settings_history: Vec<SettingsTab>,
    settings_hist_idx: usize,
    settings_sidebar_forced_closed: bool,
    settings_search: String,
    settings_scroll: f32,
    settings_max_scroll: f32,
    settings_hits: Vec<HitRect>,
    settings_hover: Option<usize>,
    settings_drag_slider: Option<(SliderId, f32, f32)>,
    settings_edit_brush: HBRUSH,
    settings_search_edit: HWND,
    settings_label_edit: HWND,
    settings_url_edit: HWND,
    settings_syncing_edits: bool,
    settings_reset_confirm: bool,
    settings_startup_msg: String,
    settings_startup_ok: bool,
    settings_preview_hover: bool,
    settings_preview_focus: bool,
    settings_preview_bounce: Spring,
    settings_preview_typing_t: f32,
    settings_preview_spark: Option<Instant>,
    settings_preview_last_tick: Instant,
    settings_preview_anim_on: bool,
    settings_last_edit_rects: (Option<(i32, i32, i32, i32)>, Option<(i32, i32, i32, i32)>, Option<(i32, i32, i32, i32)>),
    settings_hover_tab_tip: Option<(SettingsTab, i32, i32)>,
    settings_scrollbar_drag: Option<(i32, f32)>,
    settings_diag_msg: String,
    settings_backup_msg: String,
    settings_backup_ok: bool,
    cfg_hot_reload_warn: usize,
    is_portable: bool,

    // Single EVENT_SYSTEM_FOREGROUND hook for Show Desktop ("Progman" / "WorkerW")
    fg_hook: isize,

    // Optional global hotkey summon (message-only window created only when enabled)
    hotkey_hwnd: HWND,
    hotkey_active: hotkey::HotkeyCombo,
    hotkey_registered: bool,
    hotkey_capturing: bool,
    hotkey_conflict_msg: String,
    summoned_active: bool,
    prev_foreground_hwnd: HWND,

    // Live quick calculator (default on, cached against query)
    calc_cached_input: String,
    calc_state: calc::CalcState,
    calc_copied_until: Option<Instant>,
}

thread_local! {
    static APP: RefCell<Option<App>> = const { RefCell::new(None) };
}

fn with_app<R>(f: impl FnOnce(&mut App) -> R) -> Option<R> {
    APP.with(|cell| {
        let mut guard = cell.try_borrow_mut().ok()?;
        guard.as_mut().map(f)
    })
}

impl App {
    fn new(hinstance: HINSTANCE) -> Self {
        let settings = load_settings();
        apply_priority(settings.high_priority);
        let icon_sm = create_app_hicon(16);
        let icon_lg = create_app_hicon(32);
        Self {
            hinstance,
            settings,
            updater: Arc::new(updater::UpdateState::new()),
            app_icon_sm: icon_sm,
            app_icon_lg: icon_lg,
            widget_hwnd: 0,
            widget_canvas: Canvas::empty(),
            widget_scratch: Canvas::empty(),
            widget_font: 0,
            widget_font_key: (0, false),
            widget_hint_font: 0,
            widget_hint_px: 0,
            widget_dpi: 1.0,
            widget_pos_x: 0,
            widget_pos_y: 0,
            widget_hovered: false,
            widget_focused: false,
            widget_hover_clear: false,
            widget_hover_submit: false,
            widget_clear_rect: (0.0, 0.0, 0.0, 0.0),
            widget_submit_rect: (0.0, 0.0, 0.0, 0.0),
            widget_text_rect: (0.0, 0.0, 0.0, 0.0),
            widget_scroll_x: 0.0,
            widget_dragging: false,
            widget_drag_started: false,
            widget_drag_start_pt: POINT::default(),
            widget_drag_origin: (0, 0),
            widget_anim_running: false,
            widget_last_tick: Instant::now(),
            query: String::new(),
            caret: 0,
            sel_anchor: None,
            search_state: None,
            results: Vec::new(),
            result_sel: None,
            result_rects: Vec::new(),
            widget_meta_font: 0,
            widget_meta_px: 0,
            search_gen: 0,
            s_hover: Spring::new(0.0),
            s_focus: Spring::new(0.0),
            s_bounce: Spring::new(0.0),
            s_icon_submit: Spring::new(0.0),
            s_caret_x: Spring::new(0.0),
            typing_energy: 0.0,
            typing_phase: 0.0,
            typing_sparks: [(0.0, None); 8],
            typing_spark_idx: 0,
            widget_blur_hwnd: 0,
            menu_blur_hwnd: 0,
            widget_blur_key: (false, 0, 0, 0, 0, 0, 0, 0, 0, 0),
            menu_blur_key: (false, 0, 0, 0),
            tray_added: false,
            menu_hwnd: 0,
            menu_canvas: Canvas::empty(),
            menu_scratch: Canvas::empty(),
            menu_font: 0,
            menu_font_sm: 0,
            menu_dpi: 1.0,
            menu_hover: 1,
            settings_hwnd: 0,
            settings_canvas: Canvas::empty(),
            settings_fonts: SettingsFonts::empty(),
            settings_dpi: 1.0,
            settings_tab: SettingsTab::General,
            settings_history: vec![SettingsTab::General],
            settings_hist_idx: 0,
            settings_sidebar_forced_closed: false,
            settings_search: String::new(),
            settings_scroll: 0.0,
            settings_max_scroll: 0.0,
            settings_hits: Vec::new(),
            settings_hover: None,
            settings_drag_slider: None,
            settings_edit_brush: 0,
            settings_search_edit: 0,
            settings_label_edit: 0,
            settings_url_edit: 0,
            settings_syncing_edits: false,
            settings_reset_confirm: false,
            settings_startup_msg: String::new(),
            settings_startup_ok: true,
            settings_preview_hover: false,
            settings_preview_focus: true,
            settings_preview_bounce: Spring::new(0.0),
            settings_preview_typing_t: 0.0,
            settings_preview_spark: None,
            settings_preview_last_tick: Instant::now(),
            settings_preview_anim_on: false,
            settings_last_edit_rects: (None, None, None),
            settings_hover_tab_tip: None,
            settings_scrollbar_drag: None,
            settings_diag_msg: String::new(),
            settings_backup_msg: String::new(),
            settings_backup_ok: true,
            cfg_hot_reload_warn: LAST_CFG_WARNINGS.load(Ordering::Relaxed),
            is_portable: false,
            fg_hook: 0,
            hotkey_hwnd: 0,
            hotkey_active: hotkey::HotkeyCombo::default(),
            hotkey_registered: false,
            hotkey_capturing: false,
            hotkey_conflict_msg: String::new(),
            summoned_active: false,
            prev_foreground_hwnd: 0,
            calc_cached_input: String::new(),
            calc_state: calc::CalcState::None,
            calc_copied_until: None,
        }
    }

    fn widget_glow_pad(&self) -> i32 {
        (14.0 * self.widget_dpi).ceil() as i32
    }

    fn widget_pill_size_px(&self) -> (i32, i32) {
        let s = self.widget_dpi * self.settings.ui_scale.clamp(0.85, 1.75);
        let extra_h = if self.settings.large_targets { 10.0 } else { 0.0 };
        let w = (self.settings.width * s).round() as i32;
        let h = ((self.settings.height + extra_h) * s).round() as i32;
        (w.max(160), h.max(28))
    }

    fn ensure_widget_fonts(&mut self) {
        let is_mono = self.settings.font_choice == FontChoice::Mono;
        let px = (self.settings.font_size * self.widget_dpi).round().max(10.0) as i32;
        if self.widget_font_key != (px, is_mono) || self.widget_font == 0 {
            win32_ext::delete_font(&mut self.widget_font);
            let face = if is_mono { "Consolas" } else { "Segoe UI" };
            self.widget_font = win32_ext::make_font(face, px, FW_NORMAL, false);
            self.widget_font_key = (px, is_mono);
        }
        let hpx = (10.5 * self.widget_dpi).round().max(9.0) as i32;
        if self.widget_hint_px != hpx || self.widget_hint_font == 0 {
            win32_ext::delete_font(&mut self.widget_hint_font);
            self.widget_hint_font = win32_ext::make_font("Segoe UI", hpx, FW_SEMIBOLD, false);
            self.widget_hint_px = hpx;
        }
        if self.settings.search_results_enabled {
            let mpx = (11.5 * self.widget_dpi).round().max(9.0) as i32;
            if self.widget_meta_px != mpx || self.widget_meta_font == 0 {
                win32_ext::delete_font(&mut self.widget_meta_font);
                self.widget_meta_font = win32_ext::make_font("Segoe UI", mpx, FW_NORMAL, false);
                self.widget_meta_px = mpx;
            }
        } else if self.widget_meta_font != 0 {
            win32_ext::delete_font(&mut self.widget_meta_font);
            self.widget_meta_px = 0;
        }
    }

    fn position_bottom_left_work_area(&mut self) {
        let (pw, ph) = self.widget_pill_size_px();
        let (x, y) = desktop_layer::bottom_left_work_area_pos(pw, ph, self.widget_dpi);
        self.widget_pos_x = x;
        self.widget_pos_y = y;
    }

    fn init_widget_position(&mut self) {
        let (pw, ph) = self.widget_pill_size_px();
        let (x, y) = if self.settings.remember_position {
            if let (Some(rx), Some(ry)) = (self.settings.pos_x, self.settings.pos_y) {
                let ratio = if self.settings.pos_dpi_scale > 0.1 {
                    self.widget_dpi / self.settings.pos_dpi_scale
                } else {
                    1.0
                };
                ((rx as f32 * ratio).round() as i32, (ry as f32 * ratio).round() as i32)
            } else {
                desktop_layer::bottom_left_work_area_pos(pw, ph, self.widget_dpi)
            }
        } else {
            desktop_layer::bottom_left_work_area_pos(pw, ph, self.widget_dpi)
        };
        let (cx, cy) = clamp_to_virtual_screen(x, y, pw, ph);
        self.widget_pos_x = cx;
        self.widget_pos_y = cy;
    }

    fn save_widget_position_now(&mut self) {
        if self.settings.remember_position {
            self.settings.pos_x = Some(self.widget_pos_x);
            self.settings.pos_y = Some(self.widget_pos_y);
            self.settings.pos_dpi_scale = self.widget_dpi;
            save_settings(&self.settings);
        }
    }

    fn schedule_pos_save(&self) {
        if self.widget_hwnd != 0 {
            unsafe {
                let _ = SetTimer(self.widget_hwnd, TIMER_SAVE_POS, 250, 0);
            }
        }
    }

    fn sync_wind_timer(&self) {
        // Show Desktop guard is handled by a single EVENT_SYSTEM_FOREGROUND hook (zero polling).
    }

    // ---- Two-State Desktop Layer (State A: HWND_BOTTOM desktop; State B: HWND_TOPMOST summoned) ----

    fn install_desktop_fg_hook(&mut self) {
        self.remove_desktop_fg_hook();
        unsafe {
            self.fg_hook = SetWinEventHook(
                EVENT_SYSTEM_FOREGROUND,
                EVENT_SYSTEM_FOREGROUND,
                0,
                Some(desktop_layer::fg_event_proc),
                0,
                0,
                WINEVENT_OUTOFCONTEXT | WINEVENT_SKIPOWNPROCESS,
            );
        }
    }

    fn remove_desktop_fg_hook(&mut self) {
        if self.fg_hook != 0 {
            unsafe {
                let _ = UnhookWinEvent(self.fg_hook);
            }
            self.fg_hook = 0;
        }
    }

    /// Invoked only when the foreground window becomes "Progman" or "WorkerW" (Show Desktop / Win+D).
    fn on_desktop_foreground(&mut self) {
        if self.widget_hwnd == 0 || self.summoned_active {
            return;
        }
        unsafe {
            ShowWindow(self.widget_hwnd, SW_SHOWNOACTIVATE);
            let _ = SetWindowPos(
                self.widget_hwnd,
                HWND_BOTTOM,
                0,
                0,
                0,
                0,
                SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE,
            );
            if self.widget_blur_hwnd != 0 {
                ShowWindow(self.widget_blur_hwnd, SW_SHOWNOACTIVATE);
                compositor::place_below_owner(self.widget_blur_hwnd, self.widget_hwnd);
            }
        }
    }

    fn set_widget_ex_state(&self, topmost: bool, no_activate: bool) {
        if self.widget_hwnd == 0 {
            return;
        }
        unsafe {
            let mut ex = get_window_long_ptr(self.widget_hwnd, GWL_EXSTYLE) as u32;
            ex |= WS_EX_LAYERED | WS_EX_TOOLWINDOW;
            ex &= !WS_EX_APPWINDOW;
            if topmost {
                ex |= WS_EX_TOPMOST;
            } else {
                ex &= !WS_EX_TOPMOST;
            }
            if no_activate {
                ex |= WS_EX_NOACTIVATE;
            } else {
                ex &= !WS_EX_NOACTIVATE;
            }
            set_window_long_ptr(self.widget_hwnd, GWL_EXSTYLE, ex as isize);
            set_window_long_ptr(self.widget_hwnd, GWLP_HWNDPARENT, 0);
        }
    }

    /// Transition into State A (desktop layer: WS_EX_NOACTIVATE | WS_EX_TOOLWINDOW | WS_EX_LAYERED, HWND_BOTTOM).
    fn enter_desktop_state(&mut self, update_pos: bool) {
        if self.widget_hwnd == 0 {
            return;
        }
        self.summoned_active = false;
        self.widget_focused = false;
        self.sel_anchor = None;
        self.clear_search_results(true);
        self.set_widget_ex_state(false, true);
        let pad = self.widget_glow_pad();
        let mut flags = SWP_NOSIZE | SWP_NOACTIVATE | SWP_SHOWWINDOW_FLAG | SWP_FRAMECHANGED;
        if !update_pos {
            flags |= SWP_NOMOVE;
        }
        unsafe {
            let _ = SetWindowPos(
                self.widget_hwnd,
                HWND_BOTTOM,
                self.widget_pos_x - pad,
                self.widget_pos_y - pad,
                0,
                0,
                flags,
            );
        }
        self.render_widget();
        if self.widget_blur_hwnd != 0 {
            compositor::place_below_owner(self.widget_blur_hwnd, self.widget_hwnd);
        }
        self.wake_widget_anim();
        self.arm_sleep_timer();
    }

    fn apply_widget_pos_hwnd(&self) {
        if self.widget_hwnd == 0 {
            return;
        }
        let pad = self.widget_glow_pad();
        let z_after = if self.summoned_active { HWND_TOPMOST } else { HWND_BOTTOM };
        unsafe {
            let _ = SetWindowPos(
                self.widget_hwnd,
                z_after,
                self.widget_pos_x - pad,
                self.widget_pos_y - pad,
                0,
                0,
                SWP_NOSIZE | SWP_NOACTIVATE,
            );
        }
        if self.widget_blur_hwnd != 0 {
            compositor::follow_owner(self.widget_blur_hwnd, self.widget_hwnd, self.widget_pos_x - pad, self.widget_pos_y - pad);
            compositor::place_below_owner(self.widget_blur_hwnd, self.widget_hwnd);
        }
    }

    fn apply_work_area_relayout(&mut self) {
        // Keep the user's saved position across DPI/display changes (e.g. launching fullscreen apps).
        self.init_widget_position();
        self.render_widget();
        self.apply_widget_pos_hwnd();
    }

    // ---- Optional Global Hotkey Summon (Message-Only Window Created Only When Enabled) ----

    fn show_tray_balloon(&self, title: &str, body: &str, warning: bool) {
        if !self.tray_added || self.widget_hwnd == 0 {
            return;
        }
        unsafe {
            let mut nid: NOTIFYICONDATAW = zeroed();
            nid.cb_size = size_of::<NOTIFYICONDATAW>() as u32;
            nid.hwnd = self.widget_hwnd;
            nid.u_id = TRAY_ICON_ID;
            nid.u_flags = NIF_INFO;
            nid.dw_info_flags = if warning { NIIF_WARNING } else { NIIF_INFO };
            nid.u_timeout_or_version = 4500;
            for (i, u) in title.encode_utf16().take(63).enumerate() {
                nid.sz_info_title[i] = u;
            }
            for (i, u) in body.encode_utf16().take(255).enumerate() {
                nid.sz_info[i] = u;
            }
            let _ = Shell_NotifyIconW(NIM_MODIFY, &nid);
        }
    }

    fn init_hotkey_window(&mut self) {
        if !self.settings.hotkey_enabled {
            self.destroy_hotkey_window();
            self.hotkey_conflict_msg.clear();
            if let Some(c) = hotkey::HotkeyCombo::parse(&self.settings.hotkey_str) {
                self.hotkey_active = c;
            }
            return;
        }
        if self.hotkey_hwnd != 0 {
            return;
        }
        let cls = to_wide(HOTKEY_CLASS);
        let title = to_wide("SearchifyHotkey");
        let h = unsafe {
            CreateWindowExW(
                0,
                cls.as_ptr(),
                title.as_ptr(),
                0,
                0,
                0,
                0,
                0,
                HWND_MESSAGE,
                0,
                self.hinstance,
                null_mut(),
            )
        };
        self.hotkey_hwnd = h;
        let initial = hotkey::HotkeyCombo::parse(&self.settings.hotkey_str).unwrap_or_default();
        self.register_hotkey_combo(initial, false);
    }

    fn destroy_hotkey_window(&mut self) {
        if self.hotkey_hwnd != 0 {
            unsafe {
                let _ = UnregisterHotKey(self.hotkey_hwnd, HOTKEY_SUMMON_ID);
                DestroyWindow(self.hotkey_hwnd);
            }
            self.hotkey_hwnd = 0;
            self.hotkey_registered = false;
        }
    }

    fn register_hotkey_combo(&mut self, combo: hotkey::HotkeyCombo, persist_on_ok: bool) -> bool {
        if !self.settings.hotkey_enabled {
            if hotkey::HotkeyCombo::is_forbidden(combo.mods, combo.vk) {
                self.hotkey_conflict_msg = format!("{} is reserved by Windows.", combo.format_display());
                self.repaint_settings_if_open();
                return false;
            }
            self.hotkey_active = combo;
            self.hotkey_conflict_msg.clear();
            if persist_on_ok {
                self.settings.hotkey_str = combo.format_config();
                save_settings(&self.settings);
            }
            self.repaint_settings_if_open();
            return true;
        }
        if self.hotkey_hwnd == 0 {
            return false;
        }
        if hotkey::HotkeyCombo::is_forbidden(combo.mods, combo.vk) {
            self.hotkey_conflict_msg = format!("{} is reserved by Windows.", combo.format_display());
            self.show_tray_balloon("Searchify Hotkey Unavailable", &self.hotkey_conflict_msg, true);
            self.repaint_settings_if_open();
            return false;
        }
        let prev = self.hotkey_active;
        let had_prev = self.hotkey_registered;
        unsafe {
            let _ = UnregisterHotKey(self.hotkey_hwnd, HOTKEY_SUMMON_ID);
            let ok = RegisterHotKey(self.hotkey_hwnd, HOTKEY_SUMMON_ID, combo.mods | MOD_NOREPEAT, combo.vk) != 0;
            if ok {
                self.hotkey_active = combo;
                self.hotkey_registered = true;
                self.hotkey_conflict_msg.clear();
                if persist_on_ok {
                    self.settings.hotkey_str = combo.format_config();
                    save_settings(&self.settings);
                }
                log_diag(&format!("Registered global hotkey: {}", combo.format_display()));
                self.repaint_settings_if_open();
                true
            } else {
                // Conflict: restore previous working hotkey and notify user clearly
                let mut fallback_note = String::new();
                if had_prev {
                    let restored = RegisterHotKey(self.hotkey_hwnd, HOTKEY_SUMMON_ID, prev.mods | MOD_NOREPEAT, prev.vk) != 0;
                    self.hotkey_registered = restored;
                    if restored {
                        fallback_note = format!(" Kept {}.", prev.format_display());
                    }
                } else {
                    self.hotkey_registered = false;
                }
                let msg = format!("{} is already in use by another app.{}", combo.format_display(), fallback_note);
                self.hotkey_conflict_msg = msg.clone();
                log_diag(&format!("Hotkey conflict: {}", msg));
                self.show_tray_balloon("Searchify Hotkey Conflict", &msg, true);
                self.repaint_settings_if_open();
                false
            }
        }
    }

    fn force_focus_window(&self, target: HWND) {
        if target == 0 {
            return;
        }
        unsafe {
            let fg = win32_ext::GetForegroundWindow();
            let my_tid = GetCurrentThreadId();
            let mut fg_pid = 0u32;
            let fg_tid = if fg != 0 {
                win32_ext::GetWindowThreadProcessId(fg, &mut fg_pid)
            } else {
                0
            };
            if fg_tid != 0 && fg_tid != my_tid {
                let _ = AttachThreadInput(fg_tid, my_tid, 1);
                let _ = SetForegroundWindow(target);
                let _ = SetFocus(target);
                let _ = AttachThreadInput(fg_tid, my_tid, 0);
            } else {
                let _ = SetForegroundWindow(target);
                let _ = SetFocus(target);
            }
        }
    }

    fn toggle_summon_pill(&mut self) {
        if self.summoned_active {
            self.dismiss_to_desktop_state(true);
        } else {
            self.summon_pill();
        }
    }

    /// Transition into State B (summoned): raise to HWND_TOPMOST, focus, select existing text.
    fn summon_pill(&mut self) {
        if self.widget_hwnd == 0 {
            return;
        }
        let fg = unsafe { win32_ext::GetForegroundWindow() };
        if fg != 0 && fg != self.widget_hwnd && fg != self.settings_hwnd && fg != self.menu_hwnd {
            self.prev_foreground_hwnd = fg;
        }
        self.summoned_active = true;
        if !self.query.is_empty() {
            self.sel_anchor = Some(0);
            self.caret = self.query.len();
        } else {
            self.sel_anchor = None;
            self.caret = 0;
        }
        self.update_calc_if_changed();
        self.set_widget_ex_state(true, false);
        self.widget_focused = true;
        self.render_widget();
        unsafe {
            let _ = SetWindowPos(
                self.widget_hwnd,
                HWND_TOPMOST,
                0,
                0,
                0,
                0,
                SWP_NOMOVE | SWP_NOSIZE | SWP_SHOWWINDOW_FLAG | SWP_FRAMECHANGED,
            );
            if self.widget_blur_hwnd != 0 {
                compositor::place_below_owner(self.widget_blur_hwnd, self.widget_hwnd);
            }
        }
        self.force_focus_window(self.widget_hwnd);
        self.wake_widget_anim();
    }

    /// Drop back to State A (HWND_BOTTOM, WS_EX_NOACTIVATE, unfocused); optionally restore prior focus.
    fn dismiss_to_desktop_state(&mut self, restore_focus: bool) {
        let restore = self.prev_foreground_hwnd;
        self.prev_foreground_hwnd = 0;
        self.enter_desktop_state(false);
        if restore_focus && restore != 0 && unsafe { win32_ext::IsWindow(restore) } != 0 {
            self.force_focus_window(restore);
        }
    }

    // ---- Feature 3: Optional Live Quick Calculator (Zero Execution When Off) ----

    fn update_calc_if_changed(&mut self) {
        if !self.settings.calc_enabled {
            if !matches!(self.calc_state, calc::CalcState::None) || !self.calc_cached_input.is_empty() {
                self.calc_state = calc::CalcState::None;
                self.calc_cached_input.clear();
                self.calc_copied_until = None;
            }
            return;
        }
        if self.calc_cached_input == self.query {
            return;
        }
        self.calc_cached_input = self.query.clone();
        self.calc_copied_until = None;
        self.calc_state = calc::evaluate(&self.query);
    }

    fn copy_calc_result(&mut self) -> bool {
        if !self.settings.calc_enabled {
            return false;
        }
        self.update_calc_if_changed();
        if let calc::CalcState::Value(val) = self.calc_state.clone() {
            clipboard_set(self.widget_hwnd, &val);
            self.calc_copied_until = Some(Instant::now() + Duration::from_millis(1200));
            if self.widget_hwnd != 0 {
                unsafe {
                    let _ = SetTimer(self.widget_hwnd, TIMER_CALC_COPIED, 1200, 0);
                }
            }
            if self.settings.animations_enabled && self.settings.submit_bounce {
                self.s_bounce.vel = 12.0;
                self.wake_widget_anim();
            }
            self.render_widget();
            return true;
        }
        false
    }

    fn arm_sleep_timer(&self) {
        if self.widget_hwnd == 0 {
            return;
        }
        unsafe {
            if self.settings.sleep_when_idle && !self.widget_focused {
                let ms = self.settings.sleep_after_secs.clamp(5, 120) * 1000;
                let _ = SetTimer(self.widget_hwnd, TIMER_SLEEP, ms, 0);
            } else {
                let _ = KillTimer(self.widget_hwnd, TIMER_SLEEP);
            }
        }
    }

    fn wake_widget_anim(&mut self) {
        if self.widget_hwnd == 0 {
            return;
        }
        if !self.widget_anim_running {
            self.widget_last_tick = Instant::now();
            self.widget_anim_running = true;
            unsafe {
                let _ = KillTimer(self.widget_hwnd, TIMER_SLEEP);
                let _ = SetTimer(self.widget_hwnd, TIMER_ANIM, 16, 0);
            }
        }
    }

    fn stop_widget_anim(&mut self) {
        if self.widget_anim_running {
            self.widget_anim_running = false;
            if self.widget_hwnd != 0 {
                unsafe {
                    let _ = KillTimer(self.widget_hwnd, TIMER_ANIM);
                }
            }
        }
        self.arm_sleep_timer();
    }

    fn trigger_keystroke_effect(&mut self) {
        if self.settings.animations_enabled && self.settings.typing_anim_enabled {
            self.typing_energy = 1.0;
            let slot = self.typing_spark_idx % self.typing_sparks.len();
            let norm_x = self.s_caret_x.value;
            self.typing_sparks[slot] = (norm_x, Some(Instant::now()));
            self.typing_spark_idx = self.typing_spark_idx.wrapping_add(1);
            self.wake_widget_anim();
        }
    }

    fn step_widget_anim(&mut self, dt: f32) -> bool {
        let on = self.settings.animations_enabled;
        let style = if on { self.settings.anim_style } else { AnimStyle::Off };
        let speed = self.settings.anim_speed;
        let mut active = false;

        active |= self.s_hover.step(if self.widget_hovered { 1.0 } else { 0.0 }, dt, style, speed);
        active |= self.s_focus.step(if self.widget_focused { 1.0 } else { 0.0 }, dt, style, speed);
        active |= self.s_bounce.step(0.0, dt, AnimStyle::Bouncy, speed * 1.15);
        active |= self.s_icon_submit.step(if self.widget_hover_submit { 1.0 } else { 0.0 }, dt, style, speed);

        if on && self.settings.typing_anim_enabled {
            if self.typing_energy > 0.004 {
                self.typing_energy = (self.typing_energy * (-4.0 * dt).exp()).max(0.0);
                self.typing_phase += dt * 7.2;
                active = true;
            } else {
                self.typing_energy = 0.0;
            }
            let now = Instant::now();
            for (_, ts) in &mut self.typing_sparks {
                if let Some(t0) = *ts {
                    if now.duration_since(t0).as_secs_f32() < 0.45 {
                        active = true;
                    } else {
                        *ts = None;
                    }
                }
            }
            active |= self.s_caret_x.step(self.s_caret_x.value, dt, style, speed);
        } else {
            self.typing_energy = 0.0;
            for (_, ts) in &mut self.typing_sparks {
                *ts = None;
            }
        }
        active
    }

    fn render_widget(&mut self) {
        if self.widget_hwnd == 0 {
            return;
        }
        let dpi = self.widget_dpi;
        let pad = self.widget_glow_pad();
        let (pw, ph) = self.widget_pill_size_px();
        let show_dd = self.settings.search_results_enabled && !self.results.is_empty();
        let dd_gap = (6.0 * dpi).round();
        let dd_pad = (6.0 * dpi).round();
        let dd_row_h = ((self.settings.font_size + 26.0) * dpi).round().max(40.0 * dpi);
        let dd_panel_h = if show_dd {
            dd_pad * 2.0 + self.results.len() as f32 * dd_row_h
        } else {
            0.0
        };
        let dropdown_h = if show_dd {
            (dd_gap + dd_panel_h + 2.0 * dpi).ceil() as i32
        } else {
            0
        };
        let cw = pw + pad * 2;
        let ch = ph + pad * 2 + dropdown_h;

        if !self.widget_canvas.ensure(cw, ch) {
            return;
        }
        self.ensure_widget_fonts();
        self.widget_canvas.clear_transparent();

        let (bg_col, text_col, hint_col, border_col) = self.settings.colors();
        let accent = self.settings.accent_color;
        let eff_anim = self.settings.effective_animations();
        let hover_t = if eff_anim {
            self.s_hover.value.clamp(0.0, 1.0)
        } else if self.widget_hovered {
            1.0
        } else {
            0.0
        };
        let focus_t = if eff_anim {
            self.s_focus.value.clamp(0.0, 1.0)
        } else if self.widget_focused {
            1.0
        } else {
            0.0
        };
        let bounce_y = if eff_anim && self.settings.submit_bounce {
            self.s_bounce.value * 4.5 * dpi
        } else {
            0.0
        };

        let px = pad as f32;
        let py = pad as f32 + bounce_y;
        let fw = pw as f32;
        let fh = ph as f32;
        let r = (self.settings.corner_radius * dpi).min(fh * 0.5);

        let idle_mult = if self.widget_focused || self.widget_hovered || !self.query.is_empty() {
            1.0
        } else {
            self.settings.idle_opacity_mult
        };
        let eff_idle = idle_mult + (1.0 - idle_mult) * hover_t.max(focus_t);
        let base_op = if self.settings.high_contrast {
            1.0
        } else {
            (self.settings.opacity as f32 / 255.0) * eff_idle
        };

        // Soft outer glow on hover/focus (skipped under reduced motion)
        let mut glow_a = 0.0f32;
        if eff_anim && self.settings.hover_glow && hover_t > 0.01 {
            glow_a = glow_a.max(hover_t * 0.14);
        }
        if eff_anim && self.settings.focus_glow && focus_t > 0.01 {
            glow_a = glow_a.max(focus_t * 0.28);
        }
        if glow_a > 0.005 {
            self.widget_canvas.fill_round_rect_glow(px, py, fw, fh, r, 10.0 * dpi, accent, glow_a);
        }

        // Main pill body: Classic keeps zero top white line; Liquid Glass renders layered optical glass
        let eff_blur = self.settings.effective_blur();
        if self.settings.appearance_style == AppearanceStyle::LiquidGlass && !self.settings.high_contrast {
            self.widget_canvas.fill_liquid_glass_panel(
                px,
                py,
                fw,
                fh,
                r,
                dpi,
                bg_col,
                base_op,
                eff_blur,
                self.settings.blur_intensity,
                focus_t,
                accent,
            );
            if self.settings.show_border && focus_t > 0.01 {
                let bw = if self.settings.focus_ring_bold {
                    (2.6 * dpi).max(2.0)
                } else {
                    (self.settings.border_width * dpi * 0.7).max(0.75)
                };
                self.widget_canvas.stroke_round_rect(px, py, fw, fh, r, bw, accent, if self.settings.focus_ring_bold { 1.0 } else { (focus_t * 0.45 * eff_idle).min(0.6) });
            }
        } else {
            let classic_op = if eff_blur {
                (base_op * (0.76 - self.settings.blur_intensity * 0.24)).clamp(0.46, 0.78)
            } else {
                base_op
            };
            self.widget_canvas.fill_round_rect(px, py, fw, fh, r, bg_col, classic_op);
            if self.settings.show_border || self.settings.high_contrast || (self.settings.focus_ring_bold && focus_t > 0.01) {
                let base_bw = if self.settings.high_contrast {
                    self.settings.border_width.max(2.0)
                } else {
                    self.settings.border_width
                };
                let bw = if self.settings.focus_ring_bold && focus_t > 0.01 {
                    (base_bw.max(2.6) * dpi).max(2.0)
                } else {
                    (base_bw * dpi).max(0.75)
                };
                let bcol = if focus_t > 0.01 {
                    if self.settings.focus_ring_bold {
                        accent
                    } else {
                        lerp_rgb(border_col, accent, focus_t * 0.72)
                    }
                } else if hover_t > 0.01 {
                    lerp_rgb(border_col, accent, hover_t * 0.30)
                } else if self.settings.high_contrast {
                    text_col
                } else {
                    border_col
                };
                self.widget_canvas.stroke_round_rect(px, py, fw, fh, r, bw, bcol, if self.settings.high_contrast { 1.0 } else { (base_op + 0.12).min(1.0) });
            }
        }

        // Layout inside pill
        let pad_extra = if self.settings.large_targets { 6.0 } else { 0.0 };
        let pad_x = ((self.settings.padding_x + pad_extra) * dpi).round();
        let cy = py + fh * 0.5;
        let icon_sz = (fh * 0.38).clamp(13.0 * dpi, 22.0 * dpi);
        let icon_base_col = if self.settings.tint_icons_accent {
            accent
        } else {
            hint_col
        };

        let mut left_x = px + pad_x;
        let mut right_x = px + fw - pad_x;

        // Search icon
        if self.settings.show_search_icon {
            let ic_col = if focus_t > 0.01 && self.settings.icon_animations {
                lerp_rgb(icon_base_col, accent, focus_t * 0.85)
            } else {
                icon_base_col
            };
            let sc = if self.settings.icon_animations && self.settings.animations_enabled {
                1.0 + focus_t * 0.08
            } else {
                1.0
            };
            self.widget_canvas.icon_search(left_x + icon_sz * 0.45, cy, icon_sz * sc, ic_col, eff_idle.max(0.75));
            left_x += icon_sz + 9.0 * dpi;
        }

        // Right-side controls: submit arrow, enter badge, clear button
        self.widget_submit_rect = (0.0, 0.0, 0.0, 0.0);
        if self.settings.show_submit_arrow {
            let btn_w = icon_sz + 8.0 * dpi;
            let sx = right_x - btn_w;
            let sub_t = if self.settings.animations_enabled { self.s_icon_submit.value } else if self.widget_hover_submit { 1.0 } else { 0.0 };
            let s_col = if sub_t > 0.01 || !self.query.is_empty() {
                lerp_rgb(icon_base_col, accent, (sub_t + if self.query.is_empty() { 0.0 } else { 0.65 }).min(1.0))
            } else {
                icon_base_col
            };
            let nudge = if self.settings.icon_animations { sub_t * 2.0 * dpi } else { 0.0 };
            self.widget_canvas.icon_return(sx + btn_w * 0.5 + nudge, cy, icon_sz * 0.96, s_col, eff_idle.max(0.75));
            self.widget_submit_rect = (sx, py, btn_w, fh);
            right_x = sx - 4.0 * dpi;
        }

        if self.settings.show_enter_hint && !self.query.is_empty() {
            let badge_w = 38.0 * dpi;
            let badge_h = 18.0 * dpi;
            let bx = right_x - badge_w;
            let by = cy - badge_h * 0.5;
            self.widget_canvas.fill_round_rect(bx, by, badge_w, badge_h, 5.0 * dpi, border_col, 0.55);
            self.widget_canvas.draw_text_alpha(
                bx as i32,
                by as i32,
                badge_w as i32,
                badge_h as i32,
                "Enter",
                self.widget_hint_font,
                text_col,
                0.82,
                DT_CENTER | DT_VCENTER | DT_SINGLELINE,
                &mut self.widget_scratch,
            );
            right_x = bx - 6.0 * dpi;
        }

        self.widget_clear_rect = (0.0, 0.0, 0.0, 0.0);
        if self.settings.show_clear_button && !self.query.is_empty() {
            let cw_btn = icon_sz + 6.0 * dpi;
            let cx_btn = right_x - cw_btn;
            let cc = if self.widget_hover_clear { text_col } else { hint_col };
            if self.widget_hover_clear {
                self.widget_canvas.fill_circle(cx_btn + cw_btn * 0.5, cy, icon_sz * 0.55, border_col, 0.55);
            }
            self.widget_canvas.icon_clear(cx_btn + cw_btn * 0.5, cy, icon_sz * 0.80, cc, 0.92);
            self.widget_clear_rect = (cx_btn, py, cw_btn, fh);
            right_x = cx_btn - 4.0 * dpi;
        }

        // Inline live calculator result (or brief "Copied" state) right before return arrow
        if self.settings.calc_enabled && !self.query.is_empty() {
            let copied_active = self.calc_copied_until.map(|t| Instant::now() < t).unwrap_or(false);
            let calc_label: Option<&str> = if copied_active {
                Some("Copied")
            } else {
                match &self.calc_state {
                    calc::CalcState::Value(v) => Some(v.as_str()),
                    calc::CalcState::Error(e) => Some(*e),
                    calc::CalcState::None => None,
                }
            };
            if let Some(lbl) = calc_label {
                let avail = (right_x - left_x - 32.0 * dpi).max(0.0);
                let max_calc_w = (avail * 0.48).min(180.0 * dpi);
                if max_calc_w >= 28.0 * dpi {
                    let measured = self.widget_canvas.measure_text(self.widget_font, lbl).0 as f32 + 6.0 * dpi;
                    let draw_w = measured.min(max_calc_w);
                    let rx = right_x - draw_w;
                    self.widget_canvas.draw_text_alpha(
                        rx.round() as i32,
                        py.round() as i32,
                        draw_w.round() as i32,
                        fh.round() as i32,
                        lbl,
                        self.widget_font,
                        hint_col,
                        eff_idle * 0.92,
                        0x0002 | DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS, // DT_RIGHT
                        &mut self.widget_scratch,
                    );
                    right_x = rx - 8.0 * dpi;
                }
            }
        }

        // Text area rect
        let tx = left_x;
        let tw = (right_x - left_x).max(20.0);
        self.widget_text_rect = (tx, py, tw, fh);

        // Compute caret pixel position and horizontal scroll
        let caret_px_raw = self.widget_canvas.measure_prefix(self.widget_font, &self.query, self.caret) as f32;
        if caret_px_raw - self.widget_scroll_x > tw - 6.0 * dpi {
            self.widget_scroll_x = caret_px_raw - tw + 6.0 * dpi;
        }
        if caret_px_raw - self.widget_scroll_x < 0.0 {
            self.widget_scroll_x = (caret_px_raw - 12.0 * dpi).max(0.0);
        }
        if self.query.is_empty() {
            self.widget_scroll_x = 0.0;
        }

        let align_flag = if self.settings.text_align == TextAlign::Center && self.query.is_empty() {
            DT_CENTER
        } else {
            DT_LEFT
        };

        // Selection highlight
        if self.widget_focused {
            if let Some(anc) = self.sel_anchor {
                if anc != self.caret {
                    let (a, b) = if anc < self.caret { (anc, self.caret) } else { (self.caret, anc) };
                    let sx0 = (self.widget_canvas.measure_prefix(self.widget_font, &self.query, a) as f32 - self.widget_scroll_x).clamp(0.0, tw);
                    let sx1 = (self.widget_canvas.measure_prefix(self.widget_font, &self.query, b) as f32 - self.widget_scroll_x).clamp(0.0, tw);
                    let sh = (self.settings.font_size * dpi * 1.28).min(fh - 10.0 * dpi);
                    self.widget_canvas.fill_rect(tx + sx0, cy - sh * 0.5, (sx1 - sx0).max(2.0), sh, accent, 0.36);
                }
            }
        }

        // Draw placeholder or query text (clipped to text rect using scratch DIB)
        let draw_str = if self.query.is_empty() {
            self.settings.active_placeholder().to_string()
        } else {
            self.query.clone()
        };
        let draw_col = if self.query.is_empty() { hint_col } else { text_col };
        let draw_op = if self.query.is_empty() { eff_idle * 0.88 } else { eff_idle };

        // To clip cleanly when scrolled, draw into scratch of width tw and only offset x
        if self.widget_scroll_x > 0.5 && !self.query.is_empty() {
            // Render visible substring starting near scroll_x
            let total_w = self.widget_canvas.measure_text(self.widget_font, &draw_str).0 + 16;
            let text_h = fh as i32;
            if self.widget_scratch.ensure(total_w, text_h) {
                self.widget_scratch.pixels_mut().fill(0);
                let wide: Vec<u16> = draw_str.encode_utf16().collect();
                let mut rc = RECT { left: 0, top: 0, right: total_w, bottom: text_h };
                unsafe {
                    let old = SelectObject(self.widget_scratch.hdc, self.widget_font);
                    SetBkMode(self.widget_scratch.hdc, TRANSPARENT);
                    SetTextColor(self.widget_scratch.hdc, 0x00FF_FFFF);
                    DrawTextW(self.widget_scratch.hdc, wide.as_ptr(), wide.len() as i32, &mut rc, DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX);
                    SelectObject(self.widget_scratch.hdc, old);
                    win32_ext::GdiFlush();
                }
                let start_x = self.widget_scroll_x.round() as i32;
                let clip_w = tw.round() as i32;
                let dst_x0 = tx.round() as i32;
                let dst_y0 = py.round() as i32;
                let sw = self.widget_scratch.w;
                let dw = self.widget_canvas.w;
                let dh = self.widget_canvas.h;
                let sbuf = self.widget_scratch.pixels_mut();
                let dbuf = self.widget_canvas.pixels_mut();
                for sy in 0..text_h {
                    let dy = dst_y0 + sy;
                    if dy < 0 || dy >= dh { continue; }
                    for cx_i in 0..clip_w {
                        let sx = start_x + cx_i;
                        if sx < 0 || sx >= sw { continue; }
                        let dx = dst_x0 + cx_i;
                        if dx < 0 || dx >= dw { continue; }
                        let p = sbuf[(sy as usize) * (sw as usize) + (sx as usize)];
                        let cov = ((p >> 16) & 0xFF).max((p >> 8) & 0xFF).max(p & 0xFF);
                        if cov > 0 {
                            let a = (cov as f32 * draw_op + 0.5) as u8;
                            blend_premul_px(&mut dbuf[(dy as usize) * (dw as usize) + (dx as usize)], draw_col, a);
                        }
                    }
                }
            }
        } else {
            self.widget_canvas.draw_text_alpha(
                tx.round() as i32,
                py.round() as i32,
                tw.round() as i32,
                fh.round() as i32,
                &draw_str,
                self.widget_font,
                draw_col,
                draw_op,
                align_flag | DT_VCENTER | DT_SINGLELINE,
                &mut self.widget_scratch,
            );
        }

        // Caret when focused
        let caret_local_x = (caret_px_raw - self.widget_scroll_x).clamp(0.0, tw);
        let caret_abs_x = if self.settings.text_align == TextAlign::Center && self.query.is_empty() {
            tx + tw * 0.5
        } else {
            tx + caret_local_x
        };
        if self.widget_focused {
            let ch_bar = (self.settings.font_size * dpi * 1.18).min(fh - 12.0 * dpi);
            self.widget_canvas.fill_round_rect(
                caret_abs_x,
                cy - ch_bar * 0.5,
                (1.8 * dpi).max(1.5),
                ch_bar,
                1.0,
                accent,
                0.95,
            );
        }

        // Optional typing animations (disabled by default for zero idle/light active cost)
        if self.settings.animations_enabled && self.settings.typing_anim_enabled {
            let tcol = self.settings.typing_anim_color;
            let thick = (self.settings.typing_bar_thickness * dpi).max(1.0);
            let glow_i = self.settings.typing_glow_intensity;
            let en = self.typing_energy;
            let target_norm = (caret_local_x / tw.max(1.0)).clamp(0.0, 1.0);
            self.s_caret_x.value = self.s_caret_x.value + (target_norm - self.s_caret_x.value) * 0.28;

            if en > 0.01 {
                let style = self.settings.typing_anim_style;
                let pos = self.settings.typing_bar_pos;
                let inset = (r * 0.65).min(fw * 0.2);
                let bw_max = fw - inset * 2.0;

                if matches!(style, TypingAnimStyle::WavePulse | TypingAnimStyle::Combined) {
                    let pulse = 0.55 + 0.45 * self.typing_phase.sin();
                    let bar_w = (bw_max * (0.30 + 0.70 * self.s_caret_x.value.max(0.15))).min(bw_max);
                    let bar_x = px + inset + (bw_max - bar_w) * (0.5 + 0.5 * (self.typing_phase * 0.6).cos()) * 0.35;
                    match pos {
                        TypingBarPos::Bottom => {
                            let by = py + fh - thick - 1.5 * dpi;
                            if glow_i > 0.05 {
                                self.widget_canvas.fill_round_rect_glow(bar_x, by, bar_w, thick, thick * 0.5, 6.0 * dpi * glow_i, tcol, en * pulse * 0.35 * glow_i);
                            }
                            self.widget_canvas.fill_round_rect(bar_x, by, bar_w, thick, thick * 0.5, tcol, en * pulse * 0.9);
                        }
                        TypingBarPos::Top => {
                            let by = py + 1.5 * dpi;
                            if glow_i > 0.05 {
                                self.widget_canvas.fill_round_rect_glow(bar_x, by, bar_w, thick, thick * 0.5, 6.0 * dpi * glow_i, tcol, en * pulse * 0.35 * glow_i);
                            }
                            self.widget_canvas.fill_round_rect(bar_x, by, bar_w, thick, thick * 0.5, tcol, en * pulse * 0.9);
                        }
                        TypingBarPos::FullBorder => {
                            if glow_i > 0.05 {
                                self.widget_canvas.fill_round_rect_glow(px, py, fw, fh, r, 7.0 * dpi * glow_i, tcol, en * pulse * 0.25 * glow_i);
                            }
                            self.widget_canvas.stroke_round_rect(px, py, fw, fh, r, thick, tcol, en * pulse * 0.85);
                        }
                    }
                }
                if matches!(style, TypingAnimStyle::SmoothCaret | TypingAnimStyle::Combined) {
                    let sx = tx + self.s_caret_x.value * tw;
                    let sw_bar = 18.0 * dpi;
                    let by = if pos == TypingBarPos::Top { py + 1.5 * dpi } else { py + fh - thick - 1.5 * dpi };
                    self.widget_canvas.fill_round_rect(sx - sw_bar * 0.5, by, sw_bar, thick, thick * 0.5, tcol, en * 0.92);
                }
            }
            if matches!(self.settings.typing_anim_style, TypingAnimStyle::KeystrokeSpark | TypingAnimStyle::Combined) {
                let now = Instant::now();
                for (nx, ts) in self.typing_sparks {
                    if let Some(t0) = ts {
                        let el = now.duration_since(t0).as_secs_f32();
                        if el < 0.45 {
                            let p = el / 0.45;
                            let sp_x = tx + nx.clamp(0.0, 1.0) * tw;
                            let sp_r = (3.0 + 18.0 * p) * dpi;
                            self.widget_canvas.stroke_circle(sp_x, cy, sp_r, (1.5 * (1.0 - p) * dpi).max(0.8), tcol, (1.0 - p) * 0.75);
                        }
                    }
                }
            }
        }

        // Optional inline Search Results dropdown (zero cost when disabled or empty)
        self.result_rects.clear();
        let mut dd_blur_rect: Option<(i32, i32, i32, i32, i32)> = None;
        if show_dd {
            let panel_y = py + fh + dd_gap;
            let panel_r = (self.settings.corner_radius * dpi * 0.55).clamp(8.0 * dpi, 16.0 * dpi);
            dd_blur_rect = Some((
                px.round() as i32,
                panel_y.round() as i32,
                fw.round() as i32,
                dd_panel_h.round() as i32,
                panel_r.round() as i32,
            ));
            let panel_op = (self.settings.opacity as f32 / 255.0).max(0.86).min(1.0);
            if self.settings.appearance_style == AppearanceStyle::LiquidGlass {
                self.widget_canvas.fill_liquid_glass_panel(
                    px,
                    panel_y,
                    fw,
                    dd_panel_h,
                    panel_r,
                    dpi,
                    bg_col,
                    panel_op,
                    eff_blur,
                    self.settings.blur_intensity,
                    focus_t * 0.35,
                    accent,
                );
            } else {
                let dd_op = if eff_blur {
                    (panel_op * (0.80 - self.settings.blur_intensity * 0.22)).clamp(0.50, 0.82)
                } else {
                    panel_op
                };
                self.widget_canvas.fill_round_rect(px, panel_y, fw, dd_panel_h, panel_r, bg_col, dd_op);
                if self.settings.show_border {
                    let bw = (self.settings.border_width * dpi).max(0.75);
                    self.widget_canvas.stroke_round_rect(px, panel_y, fw, dd_panel_h, panel_r, bw, border_col, (panel_op + 0.08).min(1.0));
                } else {
                    self.widget_canvas.stroke_round_rect(px, panel_y, fw, dd_panel_h, panel_r, 0.75, border_col, 0.42);
                }
            }

            let row_w = (fw - dd_pad * 2.0).max(20.0);
            let row_r = (panel_r - 3.0 * dpi).max(5.0 * dpi);
            let badge_w = (46.0 * dpi).round();
            let badge_h = (18.0 * dpi).round();
            let r_icon_sz = (15.0 * dpi).max(12.0);
            let title_h = ((self.settings.font_size + 6.0) * dpi).round().max(18.0 * dpi);
            let sub_h = (15.0 * dpi).round();
            let block_h = title_h + sub_h;
            let text_left_pad = r_icon_sz + 12.0 * dpi;

            for i in 0..self.results.len() {
                let rx = px + dd_pad;
                let ry = panel_y + dd_pad + i as f32 * dd_row_h;
                let rcy = ry + dd_row_h * 0.5;
                let is_sel = self.result_sel == Some(i);
                if is_sel {
                    self.widget_canvas.fill_round_rect(rx, ry, row_w, dd_row_h, row_r, accent, 0.24);
                }
                let kind = self.results[i].kind;
                let ic_col = if is_sel { accent } else { icon_base_col };
                let ic_x = rx + 10.0 * dpi + r_icon_sz * 0.42;
                match kind {
                    search_results::SearchKind::App => {
                        self.widget_canvas.icon_app(ic_x, rcy, r_icon_sz, ic_col, 0.94);
                    }
                    search_results::SearchKind::File => {
                        self.widget_canvas.icon_file(ic_x, rcy, r_icon_sz, ic_col, 0.94);
                    }
                    search_results::SearchKind::Folder => {
                        self.widget_canvas.icon_folder(ic_x, rcy, r_icon_sz, ic_col, 0.94);
                    }
                    search_results::SearchKind::Setting => {
                        self.widget_canvas.icon_gear(ic_x, rcy, r_icon_sz * 0.95, ic_col, 0.94);
                    }
                    search_results::SearchKind::Web => {
                        self.widget_canvas.icon_search(ic_x, rcy, r_icon_sz * 0.92, ic_col, 0.94);
                    }
                }

                // Right-aligned subtle category badge
                let bx = rx + row_w - badge_w - 8.0 * dpi;
                let by = rcy - badge_h * 0.5;
                let b_col = if is_sel { accent } else { border_col };
                self.widget_canvas.fill_round_rect(bx, by, badge_w, badge_h, 5.0 * dpi, b_col, if is_sel { 0.42 } else { 0.45 });
                self.widget_canvas.draw_text_alpha(
                    bx as i32,
                    by as i32,
                    badge_w as i32,
                    badge_h as i32,
                    kind.badge(),
                    self.widget_hint_font,
                    if is_sel { text_col } else { hint_col },
                    0.92,
                    DT_CENTER | DT_VCENTER | DT_SINGLELINE,
                    &mut self.widget_scratch,
                );

                // Title & subtitle
                let rtx = rx + 10.0 * dpi + text_left_pad;
                let rtw = (bx - rtx - 8.0 * dpi).max(20.0);
                let top_ty = rcy - block_h * 0.5;
                self.widget_canvas.draw_text_alpha(
                    rtx.round() as i32,
                    top_ty.round() as i32,
                    rtw.round() as i32,
                    title_h.round() as i32,
                    &self.results[i].title,
                    self.widget_font,
                    text_col,
                    0.98,
                    DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS,
                    &mut self.widget_scratch,
                );
                let meta_font = if self.widget_meta_font != 0 {
                    self.widget_meta_font
                } else {
                    self.widget_hint_font
                };
                self.widget_canvas.draw_text_alpha(
                    rtx.round() as i32,
                    (top_ty + title_h - 1.0 * dpi).round() as i32,
                    rtw.round() as i32,
                    sub_h.round() as i32,
                    &self.results[i].subtitle,
                    meta_font,
                    hint_col,
                    0.82,
                    DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS,
                    &mut self.widget_scratch,
                );
                self.result_rects.push((rx, ry, row_w, dd_row_h));
            }
        } else if !self.result_rects.is_empty() {
            self.result_rects = Vec::new();
        }

        // Present layered window cleanly
        unsafe {
            let dst = POINT {
                x: self.widget_pos_x - pad,
                y: self.widget_pos_y - pad,
            };
            let sz = SIZE { cx: cw, cy: ch };
            let src = POINT { x: 0, y: 0 };
            let bf = BLENDFUNCTION {
                blend_op: AC_SRC_OVER,
                blend_flags: 0,
                source_constant_alpha: 255,
                alpha_format: AC_SRC_ALPHA,
            };
            let screen_dc = GetDC(0);
            let _ = UpdateLayeredWindow(
                self.widget_hwnd,
                screen_dc,
                &dst,
                &sz,
                self.widget_canvas.hdc,
                &src,
                0,
                &bf,
                ULW_ALPHA,
            );
            ReleaseDC(0, screen_dc);
        }

        // Sync dedicated non-layered rounded blur backdrop HWND right beneath widget_hwnd
        let bi_q = (self.settings.blur_intensity * 100.0).round() as u8;
        let p_rect = (px.round() as i32, py.round() as i32, pw, ph, r.round() as i32);
        let d_rect = dd_blur_rect.unwrap_or((0, 0, 0, 0, 0));
        let key = (
            eff_blur,
            bi_q,
            p_rect.0,
            p_rect.1,
            p_rect.2,
            p_rect.3,
            p_rect.4,
            d_rect.1,
            d_rect.3,
            d_rect.4,
        );
        let region_changed = key != self.widget_blur_key;
        self.widget_blur_key = key;
        let desktop_owner = Some(false);
        compositor::sync_blur_backdrop(
            self.hinstance,
            &mut self.widget_blur_hwnd,
            self.widget_hwnd,
            eff_blur,
            self.settings.blur_intensity,
            self.widget_pos_x - pad,
            self.widget_pos_y - pad,
            cw,
            ch,
            p_rect,
            dd_blur_rect,
            region_changed,
            desktop_owner,
        );
    }

    fn delete_selection(&mut self) -> bool {
        if let Some(anc) = self.sel_anchor.take() {
            if anc != self.caret {
                let (a, b) = if anc < self.caret { (anc, self.caret) } else { (self.caret, anc) };
                self.query.drain(a..b);
                self.caret = a;
                return true;
            }
        }
        false
    }

    fn clear_search_results(&mut self, cancel_worker: bool) {
        if self.widget_hwnd != 0 {
            unsafe {
                let _ = KillTimer(self.widget_hwnd, TIMER_SEARCH_DEBOUNCE);
            }
        }
        if cancel_worker {
            if let Some(ch) = &self.search_state {
                self.search_gen = ch.cancel();
            } else {
                self.search_gen = self.search_gen.wrapping_add(1);
            }
        }
        if !self.results.is_empty() || self.results.capacity() > 0 {
            self.results = Vec::new();
        }
        if !self.result_rects.is_empty() || self.result_rects.capacity() > 0 {
            self.result_rects = Vec::new();
        }
        self.result_sel = None;
    }

    fn schedule_search_debounce(&mut self) {
        self.result_sel = None;
        if !self.settings.search_results_enabled {
            return;
        }
        if self.query.trim().is_empty() {
            self.clear_search_results(true);
            return;
        }
        if self.widget_hwnd != 0 {
            unsafe {
                let _ = SetTimer(self.widget_hwnd, TIMER_SEARCH_DEBOUNCE, 160, 0);
            }
        }
    }

    fn run_debounced_search(&mut self) {
        if self.widget_hwnd != 0 {
            unsafe {
                let _ = KillTimer(self.widget_hwnd, TIMER_SEARCH_DEBOUNCE);
            }
        }
        if !self.settings.search_results_enabled || !self.widget_focused {
            return;
        }
        let trimmed = self.query.trim();
        if trimmed.is_empty() {
            self.clear_search_results(true);
            self.render_widget();
            return;
        }
        let opts = search_results::SearchOptions {
            apps: self.settings.results_apps,
            files: self.settings.results_files,
            settings: self.settings.results_settings,
            web: self.settings.results_web,
        };
        if !opts.apps && !opts.files && !opts.settings && !opts.web {
            self.clear_search_results(true);
            self.render_widget();
            return;
        }
        if self.search_state.is_none() {
            self.search_state = Some(Arc::new(search_results::SearchChannel::new(self.widget_hwnd)));
        }
        let ch = match &self.search_state {
            Some(c) => Arc::clone(c),
            None => return,
        };
        let gen = ch.cancel();
        self.search_gen = gen;
        search_results::spawn_search(
            ch,
            gen,
            trimmed.to_string(),
            opts,
            self.settings.engine,
            self.settings.custom_engine_url.clone(),
        );
    }

    fn launch_result_item(&mut self, idx: usize) {
        if idx >= self.results.len() {
            return;
        }
        let target = self.results[idx].target.clone();
        open_url(&target);
        self.clear_search_results(true);
        if self.settings.clear_after_search {
            self.query.clear();
            self.caret = 0;
            self.sel_anchor = None;
            self.widget_scroll_x = 0.0;
            self.update_calc_if_changed();
        }
        if self.settings.animations_enabled && self.settings.submit_bounce {
            self.s_bounce.vel = 16.0;
            self.wake_widget_anim();
        }
        if !self.settings.refocus_after_search {
            self.widget_focused = false;
            self.arm_sleep_timer();
        }
        self.render_widget();
    }

    fn submit_search(&mut self) {
        if self.settings.search_results_enabled {
            if let Some(idx) = self.result_sel {
                if idx < self.results.len() {
                    self.launch_result_item(idx);
                    return;
                }
            }
        }
        // Quick calculator: Enter copies result and keeps bar open
        if self.copy_calc_result() {
            return;
        }
        let trimmed = self.query.trim().to_string();
        if trimmed.is_empty() {
            return;
        }
        let url = if self.settings.open_direct_urls && looks_like_url(&trimmed) {
            if trimmed.starts_with("http://") || trimmed.starts_with("https://") {
                trimmed.clone()
            } else {
                format!("https://{}", trimmed)
            }
        } else {
            let enc = url_encode(&trimmed);
            self.settings.engine.url(&enc, &self.settings.custom_engine_url)
        };
        open_url(&url);
        self.clear_search_results(true);
        if self.settings.clear_after_search {
            self.query.clear();
            self.caret = 0;
            self.sel_anchor = None;
            self.widget_scroll_x = 0.0;
            self.update_calc_if_changed();
        }
        if self.settings.animations_enabled && self.settings.submit_bounce {
            self.s_bounce.vel = 16.0;
            self.wake_widget_anim();
        }
        if !self.settings.refocus_after_search {
            self.widget_focused = false;
            self.arm_sleep_timer();
        }
        self.render_widget();
    }

    fn apply_widget_config_change(&mut self, re_layer: bool) {
        self.settings.clamp_all();
        if re_layer && !self.summoned_active {
            // Preserve two-state desktop layer: HWND_BOTTOM, WS_EX_NOACTIVATE | WS_EX_TOOLWINDOW | WS_EX_LAYERED
            self.set_widget_ex_state(false, !self.widget_focused);
            unsafe {
                let _ = SetWindowPos(
                    self.widget_hwnd,
                    HWND_BOTTOM,
                    0,
                    0,
                    0,
                    0,
                    SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_FRAMECHANGED,
                );
            }
            if self.widget_blur_hwnd != 0 {
                set_desktop_owner(self.widget_blur_hwnd, false);
                compositor::place_below_owner(self.widget_blur_hwnd, self.widget_hwnd);
            }
        }
        self.render_widget();
    }

    fn check_config_hot_reload(&mut self) {
        if self.widget_dragging {
            return;
        }
        let stamp_opt = config_file_stamp();
        let packed = pack_stamp(stamp_opt);
        if packed == 0 || packed == LAST_SAVED_CFG_STAMP.load(Ordering::Relaxed) {
            return;
        }
        let text = match fs::read_to_string(config_path()) {
            Ok(t) if !t.trim().is_empty() => t,
            _ => return, // Skip mid-write or empty transient file
        };
        let (new_s, warnings) = parse_settings_validated(&text);
        LAST_SAVED_CFG_STAMP.store(packed, Ordering::Relaxed);
        LAST_CFG_WARNINGS.store(warnings.len(), Ordering::Relaxed);
        self.cfg_hot_reload_warn = warnings.len();
        for w in &warnings {
            log_diag(w);
        }
        let prev_prio = self.settings.high_priority;
        let prev_px = self.settings.pos_x;
        let prev_py = self.settings.pos_y;
        let prev_search_on = self.settings.search_results_enabled;
        let prev_hotkey_on = self.settings.hotkey_enabled;
        let prev_hotkey = self.settings.hotkey_str.clone();
        let prev_calc = self.settings.calc_enabled;

        self.settings = new_s;
        if self.settings.high_priority != prev_prio {
            apply_priority(self.settings.high_priority);
        }
        if prev_search_on && !self.settings.search_results_enabled {
            self.clear_search_results(true);
        }
        if self.settings.calc_enabled != prev_calc {
            self.calc_cached_input.clear();
            self.update_calc_if_changed();
        }
        if self.settings.hotkey_enabled != prev_hotkey_on {
            self.init_hotkey_window();
        } else if self.settings.hotkey_str != prev_hotkey {
            if let Some(c) = hotkey::HotkeyCombo::parse(&self.settings.hotkey_str) {
                self.register_hotkey_combo(c, false);
            }
        }
        if self.settings.pos_x != prev_px || self.settings.pos_y != prev_py {
            self.init_widget_position();
            self.apply_widget_pos_hwnd();
        }
        self.apply_widget_config_change(false);
        if self.menu_hwnd != 0 && unsafe { win32_ext::IsWindowVisible(self.menu_hwnd) } != 0 {
            self.present_tray_menu();
        }
        self.repaint_settings_if_open();
        log_diag(&format!(
            "Hot-reloaded searchify.cfg (warnings={}, style={}, eff_blur={}, hotkey_on={}, hotkey='{}', calc={})",
            warnings.len(),
            self.settings.appearance_style.id(),
            self.settings.effective_blur(),
            self.settings.hotkey_enabled,
            self.settings.hotkey_str,
            self.settings.calc_enabled,
        ));
    }

    // ---- Tray Icon & Rounded Popup Menu ----

    fn add_tray_icon(&mut self) {
        if self.tray_added || self.widget_hwnd == 0 {
            return;
        }
        unsafe {
            let mut nid: NOTIFYICONDATAW = zeroed();
            nid.cb_size = size_of::<NOTIFYICONDATAW>() as u32;
            nid.hwnd = self.widget_hwnd;
            nid.u_id = TRAY_ICON_ID;
            nid.u_flags = NIF_MESSAGE | NIF_ICON | NIF_TIP;
            nid.u_callback_message = WM_APP_TRAY;
            nid.h_icon = self.app_icon_lg;
            let tip = format!("{} {}", APP_NAME, APP_VERSION_LABEL);
            for (i, u) in tip.encode_utf16().take(127).enumerate() {
                nid.sz_tip[i] = u;
            }
            if Shell_NotifyIconW(NIM_ADD, &nid) != 0 {
                self.tray_added = true;
            }
        }
    }

    fn remove_tray_icon(&mut self) {
        if !self.tray_added {
            return;
        }
        unsafe {
            let mut nid: NOTIFYICONDATAW = zeroed();
            nid.cb_size = size_of::<NOTIFYICONDATAW>() as u32;
            nid.hwnd = self.widget_hwnd;
            nid.u_id = TRAY_ICON_ID;
            let _ = Shell_NotifyIconW(NIM_DELETE, &nid);
        }
        self.tray_added = false;
    }

    fn open_tray_menu(&mut self) {
        let mut pt = POINT::default();
        unsafe {
            GetCursorPos(&mut pt);
        }
        let dpi = dpi_scale(self.widget_hwnd);
        self.menu_dpi = dpi;
        let w = (214.0 * dpi).round() as i32;
        let h = (186.0 * dpi).round() as i32;
        let (x, y) = clamp_to_virtual_screen(pt.x - w / 2, pt.y - h - (8.0 * dpi) as i32, w, h);

        if self.menu_hwnd == 0 {
            let cls = to_wide(MENU_CLASS);
            let title = to_wide("Searchify Menu");
            self.menu_hwnd = unsafe {
                CreateWindowExW(
                    WS_EX_LAYERED | WS_EX_TOPMOST | WS_EX_TOOLWINDOW,
                    cls.as_ptr(),
                    title.as_ptr(),
                    WS_POPUP,
                    x,
                    y,
                    w,
                    h,
                    0, // Unowned popup so SetForegroundWindow never lifts Desktop Only widget
                    0,
                    self.hinstance,
                    null_mut(),
                )
            };
            configure_dwm_widget(self.menu_hwnd);
        }
        win32_ext::delete_font(&mut self.menu_font);
        win32_ext::delete_font(&mut self.menu_font_sm);
        self.menu_font = win32_ext::make_font("Segoe UI", (13.0 * dpi).round() as i32, FW_NORMAL, false);
        self.menu_font_sm = win32_ext::make_font("Segoe UI", (11.5 * dpi).round() as i32, FW_SEMIBOLD, false);
        self.menu_hover = -1;
        self.menu_blur_key = (false, 255, 0, 0);
        unsafe {
            SetWindowPos(self.menu_hwnd, HWND_TOPMOST, x, y, w, h, SWP_NOACTIVATE);
        }
        self.present_tray_menu();
        unsafe {
            ShowWindow(self.menu_hwnd, SW_SHOW);
            SetForegroundWindow(self.menu_hwnd);
        }
    }

    fn close_tray_menu(&mut self) {
        compositor::destroy_blur_hwnd(&mut self.menu_blur_hwnd);
        self.menu_blur_key = (false, 0, 0, 0);
        if self.menu_hwnd != 0 {
            unsafe {
                ShowWindow(self.menu_hwnd, SW_HIDE);
            }
            // Free menu bitmaps immediately to keep idle RAM tiny
            self.menu_canvas.destroy();
            self.menu_scratch.destroy();
        }
    }

    fn present_tray_menu(&mut self) {
        if self.menu_hwnd == 0 {
            return;
        }
        let dpi = self.menu_dpi;
        let w = (214.0 * dpi).round() as i32;
        let h = (186.0 * dpi).round() as i32;
        let mr = (10.0 * dpi).round();
        if !self.menu_canvas.ensure(w, h) {
            return;
        }
        self.menu_canvas.clear_transparent();

        let pal = self.settings.ui_palette();
        let (bg_col, _, _, border_col) = self.settings.colors();
        let is_glass = self.settings.appearance_style == AppearanceStyle::LiquidGlass && !self.settings.high_contrast;
        let m_bg = if is_glass { bg_col } else { pal.menu_bg };
        let eff_blur = self.settings.effective_blur();
        if is_glass {
            self.menu_canvas.fill_liquid_glass_panel(
                0.0,
                0.0,
                w as f32,
                h as f32,
                mr,
                dpi,
                m_bg,
                0.94,
                eff_blur,
                self.settings.blur_intensity,
                0.0,
                self.settings.accent_color,
            );
        } else {
            let m_op = if eff_blur {
                (0.80 - self.settings.blur_intensity * 0.22).clamp(0.52, 0.82)
            } else {
                0.99
            };
            self.menu_canvas.fill_round_rect(0.0, 0.0, w as f32, h as f32, mr, m_bg, m_op);
            self.menu_canvas.stroke_round_rect(
                0.0,
                0.0,
                w as f32,
                h as f32,
                mr,
                1.0,
                if eff_blur { border_col } else { rgb(66, 66, 70) },
                0.9,
            );
        }

        let is_light = if is_glass {
            ((0.2126 * rr(m_bg) as f32 + 0.7152 * gg(m_bg) as f32 + 0.0722 * bb(m_bg) as f32) / 255.0) > 0.55
        } else {
            pal.is_light
        };
        let hdr_col = if is_light { rgb(64, 64, 72) } else { pal.text_muted };
        let ver_col = if is_light { rgb(110, 110, 120) } else { pal.text_muted };
        let txt_col = if is_light { rgb(24, 24, 28) } else { pal.text_primary };
        let div_col = if is_light { pal.divider } else { pal.divider };
        let div_op = if is_glass && is_light { 0.16 } else if is_glass { 0.45 } else { 1.0 };

        // Header: Searchify   v1.4
        let pad = (14.0 * dpi).round() as i32;
        self.menu_canvas.draw_text_alpha(
            pad,
            (8.0 * dpi) as i32,
            w - pad * 2,
            (22.0 * dpi) as i32,
            APP_NAME,
            self.menu_font_sm,
            hdr_col,
            0.95,
            DT_LEFT | DT_VCENTER | DT_SINGLELINE,
            &mut self.menu_scratch,
        );
        self.menu_canvas.draw_text_alpha(
            pad,
            (8.0 * dpi) as i32,
            w - pad * 2,
            (22.0 * dpi) as i32,
            APP_VERSION_LABEL,
            self.menu_font_sm,
            ver_col,
            0.90,
            0x0002 | DT_VCENTER | DT_SINGLELINE, // DT_RIGHT
            &mut self.menu_scratch,
        );
        self.menu_canvas.fill_rect(10.0 * dpi, 34.0 * dpi, w as f32 - 20.0 * dpi, 1.0, div_col, div_op);

        // Row positions: 0=Lock Position, 1=Starter Setup, 2=Settings, divider, 3=Quit
        let row_y = [40.0 * dpi, 74.0 * dpi, 108.0 * dpi, 148.0 * dpi];
        let row_h = 31.0 * dpi;

        let lock_lbl = if self.settings.locked { "Unlock Position" } else { "Lock Position" };
        let items = [lock_lbl, "Starter Setup...", "Settings", "Quit"];

        for (i, label) in items.iter().enumerate() {
            let y = row_y[i];
            let hov = self.menu_hover == i as i32;
            if hov {
                self.menu_canvas.fill_round_rect(
                    6.0 * dpi,
                    y,
                    w as f32 - 12.0 * dpi,
                    row_h,
                    7.0 * dpi,
                    self.settings.accent_color,
                    if is_glass { 0.88 } else { 1.0 },
                );
            }
            let ic_col = if hov {
                rgb(255, 255, 255)
            } else if i == 0 && self.settings.locked {
                self.settings.accent_color
            } else {
                hdr_col
            };
            let tx_col = if hov { rgb(255, 255, 255) } else { txt_col };
            let cx = 22.0 * dpi;
            let cy = y + row_h * 0.5;
            match i {
                0 => self.menu_canvas.icon_lock(cx, cy, 14.5 * dpi, self.settings.locked, ic_col, 1.0),
                1 => self.menu_canvas.icon_tab(SettingsTab::Appearance, cx, cy, 14.5 * dpi, ic_col, 1.0),
                2 => self.menu_canvas.icon_gear(cx, cy, 14.5 * dpi, ic_col, 1.0),
                _ => self.menu_canvas.icon_power(cx, cy, 14.5 * dpi, ic_col, 1.0),
            }
            self.menu_canvas.draw_text_alpha(
                (38.0 * dpi) as i32,
                y.round() as i32,
                w - (64.0 * dpi) as i32,
                row_h.round() as i32,
                label,
                self.menu_font,
                tx_col,
                0.98,
                DT_LEFT | DT_VCENTER | DT_SINGLELINE,
                &mut self.menu_scratch,
            );
            if i == 0 && self.settings.locked {
                let dot_col = if hov { rgb(255, 255, 255) } else { self.settings.accent_color };
                self.menu_canvas.fill_circle(w as f32 - 18.0 * dpi, cy, 3.2 * dpi, dot_col, 1.0);
            }
            if i == 2 {
                self.menu_canvas.fill_rect(10.0 * dpi, 143.0 * dpi, w as f32 - 20.0 * dpi, 1.0, div_col, div_op);
            }
        }

        unsafe {
            let mut wr = RECT::default();
            GetWindowRect(self.menu_hwnd, &mut wr);
            let dst = POINT { x: wr.left, y: wr.top };
            let sz = SIZE { cx: w, cy: h };
            let src = POINT { x: 0, y: 0 };
            let bf = BLENDFUNCTION {
                blend_op: AC_SRC_OVER,
                blend_flags: 0,
                source_constant_alpha: 255,
                alpha_format: AC_SRC_ALPHA,
            };
            let screen_dc = GetDC(0);
            let _ = UpdateLayeredWindow(self.menu_hwnd, screen_dc, &dst, &sz, self.menu_canvas.hdc, &src, 0, &bf, ULW_ALPHA);
            ReleaseDC(0, screen_dc);
        }

        let mut mwr = RECT::default();
        unsafe {
            GetWindowRect(self.menu_hwnd, &mut mwr);
        }
        let bi_q = (self.settings.blur_intensity * 100.0).round() as u8;
        let mkey = (eff_blur, bi_q, w, h);
        let region_changed = mkey != self.menu_blur_key;
        self.menu_blur_key = mkey;
        compositor::sync_blur_backdrop(
            self.hinstance,
            &mut self.menu_blur_hwnd,
            self.menu_hwnd,
            eff_blur,
            self.settings.blur_intensity,
            mwr.left,
            mwr.top,
            w,
            h,
            (0, 0, w, h, mr as i32),
            None,
            region_changed,
            None,
        );
    }

    fn menu_hit_row(&self, py: i32) -> i32 {
        let dpi = self.menu_dpi;
        let fy = py as f32;
        if fy >= 40.0 * dpi && fy <= 71.0 * dpi {
            0
        } else if fy >= 74.0 * dpi && fy <= 105.0 * dpi {
            1
        } else if fy >= 108.0 * dpi && fy <= 139.0 * dpi {
            2
        } else if fy >= 148.0 * dpi && fy <= 179.0 * dpi {
            3
        } else {
            -1
        }
    }
}

// ---- Window Procedures ----

unsafe extern "system" fn menu_wndproc(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    match msg {
        WM_ERASEBKGND => 1,
        WM_PAINT => {
            let mut ps: PAINTSTRUCT = zeroed();
            let _ = BeginPaint(hwnd, &mut ps);
            EndPaint(hwnd, &ps);
            0
        }
        WM_MOUSEMOVE => {
            let (_, y) = get_mouse_lparam(lparam);
            with_app(|app| {
                let hit = app.menu_hit_row(y);
                if hit != app.menu_hover {
                    app.menu_hover = hit;
                    app.present_tray_menu();
                }
                let mut tme = TRACKMOUSEEVENT {
                    cb_size: size_of::<TRACKMOUSEEVENT>() as u32,
                    dw_flags: TME_LEAVE,
                    hwnd_track: hwnd,
                    dw_hover_time: 0,
                };
                TrackMouseEvent(&mut tme);
            });
            0
        }
        WM_MOUSELEAVE => {
            with_app(|app| {
                if app.menu_hover != -1 {
                    app.menu_hover = -1;
                    app.present_tray_menu();
                }
            });
            0
        }
        WM_LBUTTONUP => {
            let (_, y) = get_mouse_lparam(lparam);
            let mut action = -1;
            with_app(|app| {
                action = app.menu_hit_row(y);
                app.close_tray_menu();
            });
            match action {
                0 => {
                    with_app(|app| {
                        app.settings.locked = !app.settings.locked;
                        save_settings(&app.settings);
                        app.repaint_settings_if_open();
                    });
                }
                1 => {
                    with_app(|app| app.open_starter_menu());
                }
                2 => {
                    with_app(|app| app.open_settings());
                }
                3 => {
                    with_app(|app| {
                        app.save_widget_position_now();
                        app.remove_desktop_fg_hook();
                        app.destroy_hotkey_window();
                        app.remove_tray_icon();
                        compositor::destroy_blur_hwnd(&mut app.widget_blur_hwnd);
                        compositor::destroy_blur_hwnd(&mut app.menu_blur_hwnd);
                        app.close_settings();
                    });
                    PostQuitMessage(0);
                }
                _ => {}
            }
            0
        }
        WM_ACTIVATE => {
            if (wparam & 0xFFFF) == WM_ACTIVATEAPP_NONE {
                with_app(|app| app.close_tray_menu());
            }
            0
        }
        WM_KEYDOWN => {
            if wparam == VK_ESCAPE {
                with_app(|app| app.close_tray_menu());
            }
            0
        }
        _ => DefWindowProcW(hwnd, msg, wparam, lparam),
    }
}

unsafe extern "system" fn widget_wndproc(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    match msg {
        WM_APP_TRAY => {
            let ev = (lparam & 0xFFFF) as u32;
            match ev {
                WM_LBUTTONUP => {
                    with_app(|app| {
                        app.summon_pill();
                    });
                }
                WM_LBUTTONDBLCLK => {
                    with_app(|app| app.open_settings());
                }
                WM_RBUTTONUP => {
                    with_app(|app| app.open_tray_menu());
                }
                _ => {}
            }
            0
        }
        WM_APP_UPDATE => {
            with_app(|app| {
                if app.settings.auto_install_updates && !app.is_portable {
                    if let Some((_v, tmp)) = app.updater.take_ready() {
                        match updater::launch_native_update(&tmp, app.is_portable) {
                            Ok(()) => {
                                app.save_widget_position_now();
                                app.remove_desktop_fg_hook();
                                app.destroy_hotkey_window();
                                app.remove_tray_icon();
                                compositor::destroy_blur_hwnd(&mut app.widget_blur_hwnd);
                                compositor::destroy_blur_hwnd(&mut app.menu_blur_hwnd);
                                app.close_settings();
                                PostQuitMessage(0);
                                return;
                            }
                            Err(e) => {
                                app.updater.set_phase(updater::UpdatePhase::Error(e));
                            }
                        }
                    }
                }
                app.repaint_settings_if_open();
            });
            0
        }
        WM_APP_FOCUS_SEARCH => {
            with_app(|app| {
                app.widget_focused = true;
                app.wake_widget_anim();
                app.render_widget();
            });
            0
        }
        WM_APP_SEARCH_RESULTS => {
            let gen = wparam as u64;
            with_app(|app| {
                if !app.settings.search_results_enabled || !app.widget_focused || app.query.trim().is_empty() {
                    return;
                }
                if gen != app.search_gen {
                    return;
                }
                let items = app
                    .search_state
                    .as_ref()
                    .and_then(|ch| ch.take_if_current(gen));
                if let Some(items) = items {
                    if let Some(sel) = app.result_sel {
                        if sel >= items.len() {
                            app.result_sel = None;
                        }
                    }
                    app.results = items;
                    app.render_widget();
                }
            });
            0
        }
        WM_SETCURSOR => {
            if (lparam & 0xFFFF) as isize == HTCLIENT {
                let mut pt = POINT::default();
                GetCursorPos(&mut pt);
                ScreenToClient(hwnd, &mut pt);
                let mut cur = IDC_ARROW;
                with_app(|app| {
                    let fx = pt.x as f32;
                    let fy = pt.y as f32;
                    let (cx, cy, cw, ch) = app.widget_clear_rect;
                    let (sx, sy, sw, sh) = app.widget_submit_rect;
                    let (tx, ty, tw, th) = app.widget_text_rect;
                    let on_result = app
                        .result_rects
                        .iter()
                        .any(|&(rx, ry, rw, rh)| fx >= rx && fx <= rx + rw && fy >= ry && fy <= ry + rh);
                    if on_result
                        || (cw > 0.0 && fx >= cx && fx <= cx + cw && fy >= cy && fy <= cy + ch)
                        || (sw > 0.0 && fx >= sx && fx <= sx + sw && fy >= sy && fy <= sy + sh)
                    {
                        cur = IDC_HAND;
                    } else if fx >= tx && fx <= tx + tw && fy >= ty && fy <= ty + th {
                        cur = IDC_IBEAM;
                    }
                });
                SetCursor(LoadCursorW(0, cur as *const u16));
                return 1;
            }
            DefWindowProcW(hwnd, msg, wparam, lparam)
        }
        WM_MOUSEMOVE => {
            let (mx, my) = get_mouse_lparam(lparam);
            with_app(|app| {
                if app.widget_dragging {
                    let mut cur = POINT::default();
                    GetCursorPos(&mut cur);
                    let dx = cur.x - app.widget_drag_start_pt.x;
                    let dy = cur.y - app.widget_drag_start_pt.y;
                    if !app.widget_drag_started && (dx.abs() > 5 || dy.abs() > 5) {
                        app.widget_drag_started = true;
                    }
                    if app.widget_drag_started && !app.settings.locked {
                        let (pw, ph) = app.widget_pill_size_px();
                        let (nx, ny) = clamp_to_virtual_screen(
                            app.widget_drag_origin.0 + dx,
                            app.widget_drag_origin.1 + dy,
                            pw,
                            ph,
                        );
                        app.widget_pos_x = nx;
                        app.widget_pos_y = ny;
                        let pad = app.widget_glow_pad();
                        SetWindowPos(app.widget_hwnd, 0, nx - pad, ny - pad, 0, 0, SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE);
                        compositor::follow_owner(app.widget_blur_hwnd, app.widget_hwnd, nx - pad, ny - pad);
                    }
                    return;
                }
                let fx = mx as f32;
                let fy = my as f32;
                let was_hov = app.widget_hovered;
                app.widget_hovered = true;
                let (cx, cy, cw, ch) = app.widget_clear_rect;
                let (sx, sy, sw, sh) = app.widget_submit_rect;
                let hc = cw > 0.0 && fx >= cx && fx <= cx + cw && fy >= cy && fy <= cy + ch;
                let hs = sw > 0.0 && fx >= sx && fx <= sx + sw && fy >= sy && fy <= sy + sh;
                let mut changed = was_hov != true || hc != app.widget_hover_clear || hs != app.widget_hover_submit;
                let mut hit_row = None;
                for (i, &(rx, ry, rw, rh)) in app.result_rects.iter().enumerate() {
                    if fx >= rx && fx <= rx + rw && fy >= ry && fy <= ry + rh {
                        hit_row = Some(i);
                        break;
                    }
                }
                if hit_row.is_some() && hit_row != app.result_sel {
                    app.result_sel = hit_row;
                    changed = true;
                }
                app.widget_hover_clear = hc;
                app.widget_hover_submit = hs;
                if !was_hov {
                    let mut tme = TRACKMOUSEEVENT {
                        cb_size: size_of::<TRACKMOUSEEVENT>() as u32,
                        dw_flags: TME_LEAVE,
                        hwnd_track: hwnd,
                        dw_hover_time: 0,
                    };
                    TrackMouseEvent(&mut tme);
                }
                if changed {
                    app.wake_widget_anim();
                    app.render_widget();
                }
            });
            0
        }
        WM_MOUSELEAVE => {
            with_app(|app| {
                app.widget_hovered = false;
                app.widget_hover_clear = false;
                app.widget_hover_submit = false;
                app.wake_widget_anim();
                app.render_widget();
            });
            0
        }
        WM_MOUSEACTIVATE => {
            // Allow clicking the pill on the desktop to focus it (especially when hotkey is off)
            MA_ACTIVATE
        }
        WM_ACTIVATEAPP => {
            if wparam == 0 {
                with_app(|app| {
                    if app.summoned_active {
                        app.dismiss_to_desktop_state(false);
                    } else if app.widget_focused {
                        app.enter_desktop_state(false);
                    }
                });
            }
            0
        }
        WM_LBUTTONDOWN => {
            let (mx, my) = get_mouse_lparam(lparam);
            with_app(|app| {
                // In State A, clicking the pill focuses it without raising it to topmost.
                if !app.summoned_active {
                    app.set_widget_ex_state(false, false);
                }
                SetForegroundWindow(hwnd);
                SetFocus(hwnd);
                app.widget_focused = true;
                compositor::place_below_owner(app.widget_blur_hwnd, hwnd);
                let fx = mx as f32;
                let fy = my as f32;
                let mut clicked_result = None;
                for (i, &(rx, ry, rw, rh)) in app.result_rects.iter().enumerate() {
                    if fx >= rx && fx <= rx + rw && fy >= ry && fy <= ry + rh {
                        clicked_result = Some(i);
                        break;
                    }
                }
                if let Some(idx) = clicked_result {
                    app.launch_result_item(idx);
                    return;
                }
                let (cx, cy, cw, ch) = app.widget_clear_rect;
                let (sx, sy, sw, sh) = app.widget_submit_rect;
                if cw > 0.0 && fx >= cx && fx <= cx + cw && fy >= cy && fy <= cy + ch {
                    app.query.clear();
                    app.caret = 0;
                    app.sel_anchor = None;
                    app.widget_scroll_x = 0.0;
                    app.update_calc_if_changed();
                    app.clear_search_results(true);
                    app.render_widget();
                    return;
                }
                if sw > 0.0 && fx >= sx && fx <= sx + sw && fy >= sy && fy <= sy + sh {
                    app.submit_search();
                    return;
                }
                // Start potential drag (or click-to-place caret on mouse up)
                if !app.settings.locked {
                    let mut cur = POINT::default();
                    GetCursorPos(&mut cur);
                    app.widget_dragging = true;
                    app.widget_drag_started = false;
                    app.widget_drag_start_pt = cur;
                    app.widget_drag_origin = (app.widget_pos_x, app.widget_pos_y);
                    SetCapture(hwnd);
                }
                // Place caret at approximate click x inside text
                let (tx, _ty, _tw, _th) = app.widget_text_rect;
                let target = (fx - tx + app.widget_scroll_x).max(0.0) as i32;
                let mut best = 0usize;
                let mut best_d = target.abs();
                for (idx, ch) in app.query.char_indices() {
                    let next = idx + ch.len_utf8();
                    let w = app.widget_canvas.measure_prefix(app.widget_font, &app.query, next);
                    let d = (w - target).abs();
                    if d <= best_d {
                        best_d = d;
                        best = next;
                    }
                }
                app.caret = best;
                app.sel_anchor = None;
                app.wake_widget_anim();
                app.render_widget();
            });
            0
        }
        WM_LBUTTONUP => {
            with_app(|app| {
                if app.widget_dragging {
                    let moved = app.widget_drag_started;
                    app.widget_dragging = false;
                    app.widget_drag_started = false;
                    ReleaseCapture();
                    if moved {
                        app.save_widget_position_now();
                    }
                }
            });
            0
        }
        WM_RBUTTONUP => {
            with_app(|app| app.open_tray_menu());
            0
        }
        WM_SETFOCUS => {
            with_app(|app| {
                app.widget_focused = true;
                KillTimer(hwnd, TIMER_SLEEP);
                app.wake_widget_anim();
                app.render_widget();
            });
            0
        }
        WM_KILLFOCUS => {
            let new_focus = wparam as HWND;
            with_app(|app| {
                let focus_left_app = new_focus == 0
                    || (new_focus != app.widget_hwnd
                        && new_focus != app.settings_hwnd
                        && new_focus != app.menu_hwnd);
                if focus_left_app {
                    if app.summoned_active {
                        app.dismiss_to_desktop_state(false);
                    } else {
                        app.enter_desktop_state(false);
                    }
                    return;
                }
                app.widget_focused = false;
                app.sel_anchor = None;
                app.clear_search_results(true);
                app.wake_widget_anim();
                app.render_widget();
            });
            0
        }
        WM_KEYDOWN => {
            let shift = (GetKeyState(VK_SHIFT) as u16 & 0x8000) != 0;
            let ctrl = (GetKeyState(VK_CONTROL) as u16 & 0x8000) != 0;
            with_app(|app| {
                if ctrl {
                    match wparam {
                        0x41 => {
                            // Ctrl+A
                            app.sel_anchor = Some(0);
                            app.caret = app.query.len();
                            app.render_widget();
                            return;
                        }
                        0x43 => {
                            // Ctrl+C
                            if let Some(anc) = app.sel_anchor {
                                if anc != app.caret {
                                    let (a, b) = if anc < app.caret { (anc, app.caret) } else { (app.caret, anc) };
                                    clipboard_set(hwnd, &app.query[a..b]);
                                }
                            }
                            return;
                        }
                        0x58 => {
                            // Ctrl+X
                            if let Some(anc) = app.sel_anchor {
                                if anc != app.caret {
                                    let (a, b) = if anc < app.caret { (anc, app.caret) } else { (app.caret, anc) };
                                    let s = app.query[a..b].to_string();
                                    clipboard_set(hwnd, &s);
                                    app.delete_selection();
                                    app.update_calc_if_changed();
                                    app.schedule_search_debounce();
                                    app.render_widget();
                                }
                            }
                            return;
                        }
                        0x56 => {
                            // Ctrl+V
                            if let Some(clip) = clipboard_get(hwnd) {
                                app.delete_selection();
                                app.query.insert_str(app.caret, &clip);
                                app.caret += clip.len();
                                app.update_calc_if_changed();
                                app.trigger_keystroke_effect();
                                app.schedule_search_debounce();
                                app.render_widget();
                            }
                            return;
                        }
                        _ => {}
                    }
                }
                match wparam {
                    VK_RETURN => app.submit_search(),
                    VK_ESCAPE => {
                        if !app.results.is_empty() {
                            app.clear_search_results(true);
                            app.render_widget();
                        } else if app.summoned_active {
                            app.dismiss_to_desktop_state(true);
                        } else {
                            app.enter_desktop_state(false);
                        }
                    }
                    VK_DOWN => {
                        if !app.results.is_empty() {
                            let len = app.results.len();
                            app.result_sel = match app.result_sel {
                                None => Some(0),
                                Some(i) if i + 1 < len => Some(i + 1),
                                Some(_) => None,
                            };
                            app.render_widget();
                        }
                    }
                    VK_UP => {
                        if !app.results.is_empty() {
                            let len = app.results.len();
                            app.result_sel = match app.result_sel {
                                None => Some(len - 1),
                                Some(0) => None,
                                Some(i) => Some(i - 1),
                            };
                            app.render_widget();
                        }
                    }
                    VK_BACK => {
                        if !app.delete_selection() && app.caret > 0 {
                            let prev = utf8_prev_boundary(&app.query, app.caret);
                            app.query.drain(prev..app.caret);
                            app.caret = prev;
                        }
                        app.update_calc_if_changed();
                        app.trigger_keystroke_effect();
                        app.schedule_search_debounce();
                        app.render_widget();
                    }
                    VK_DELETE => {
                        if !app.delete_selection() && app.caret < app.query.len() {
                            let next = utf8_next_boundary(&app.query, app.caret);
                            app.query.drain(app.caret..next);
                        }
                        app.update_calc_if_changed();
                        app.schedule_search_debounce();
                        app.render_widget();
                    }
                    VK_LEFT => {
                        if shift && app.sel_anchor.is_none() {
                            app.sel_anchor = Some(app.caret);
                        } else if !shift {
                            app.sel_anchor = None;
                        }
                        app.caret = utf8_prev_boundary(&app.query, app.caret);
                        app.render_widget();
                    }
                    VK_RIGHT => {
                        if shift && app.sel_anchor.is_none() {
                            app.sel_anchor = Some(app.caret);
                        } else if !shift {
                            app.sel_anchor = None;
                        }
                        app.caret = utf8_next_boundary(&app.query, app.caret);
                        app.render_widget();
                    }
                    VK_HOME => {
                        if shift && app.sel_anchor.is_none() {
                            app.sel_anchor = Some(app.caret);
                        } else if !shift {
                            app.sel_anchor = None;
                        }
                        app.caret = 0;
                        app.render_widget();
                    }
                    VK_END => {
                        if shift && app.sel_anchor.is_none() {
                            app.sel_anchor = Some(app.caret);
                        } else if !shift {
                            app.sel_anchor = None;
                        }
                        app.caret = app.query.len();
                        app.render_widget();
                    }
                    _ => {}
                }
            });
            0
        }
        WM_CHAR => {
            let code = wparam as u32;
            if code >= 0x20 && code != 0x7F {
                if let Some(ch) = char::from_u32(code) {
                    with_app(|app| {
                        app.delete_selection();
                        let mut buf = [0u8; 4];
                        let s = ch.encode_utf8(&mut buf);
                        app.query.insert_str(app.caret, s);
                        app.caret += s.len();
                        app.update_calc_if_changed();
                        app.trigger_keystroke_effect();
                        app.schedule_search_debounce();
                        app.render_widget();
                    });
                }
            }
            0
        }
        WM_TIMER => {
            match wparam {
                TIMER_ANIM => {
                    with_app(|app| {
                        let now = Instant::now();
                        let dt = now.duration_since(app.widget_last_tick).as_secs_f32().clamp(0.001, 0.05);
                        app.widget_last_tick = now;
                        let more = app.step_widget_anim(dt);
                        app.render_widget();
                        if !more {
                            app.stop_widget_anim();
                        }
                    });
                }
                TIMER_SEARCH_DEBOUNCE => {
                    KillTimer(hwnd, TIMER_SEARCH_DEBOUNCE);
                    with_app(|app| app.run_debounced_search());
                }
                TIMER_SLEEP => {
                    KillTimer(hwnd, TIMER_SLEEP);
                    with_app(|app| {
                        if !app.widget_focused && !app.widget_anim_running {
                            app.clear_search_results(true);
                            app.widget_scratch.destroy();
                            if app.settings_hwnd == 0 {
                                trim_ram();
                            }
                        }
                    });
                }
                TIMER_SAVE_POS => {
                    KillTimer(hwnd, TIMER_SAVE_POS);
                    with_app(|app| app.save_widget_position_now());
                }
                TIMER_CALC_COPIED => {
                    KillTimer(hwnd, TIMER_CALC_COPIED);
                    with_app(|app| {
                        app.calc_copied_until = None;
                        app.render_widget();
                    });
                }
                TIMER_CONFIG_WATCH => {
                    with_app(|app| app.check_config_hot_reload());
                }
                TIMER_UPDATE_OK => {
                    KillTimer(hwnd, TIMER_UPDATE_OK);
                    installer::cleanup_old_exe();
                }
                _ => {}
            }
            0
        }
        WM_DPICHANGED => {
            let new_dpi = ((wparam >> 16) & 0xFFFF) as f32 / 96.0;
            with_app(|app| {
                app.widget_dpi = if new_dpi > 0.5 && new_dpi < 5.0 { new_dpi } else { dpi_scale(hwnd) };
                app.apply_work_area_relayout();
            });
            0
        }
        WM_DISPLAYCHANGE => {
            with_app(|app| {
                app.widget_dpi = dpi_scale(hwnd);
                app.apply_work_area_relayout();
            });
            0
        }
        WM_CLOSE => {
            with_app(|app| {
                app.save_widget_position_now();
                app.remove_desktop_fg_hook();
                app.destroy_hotkey_window();
                app.remove_tray_icon();
                compositor::destroy_blur_hwnd(&mut app.widget_blur_hwnd);
                compositor::destroy_blur_hwnd(&mut app.menu_blur_hwnd);
                app.close_settings();
            });
            PostQuitMessage(0);
            0
        }
        WM_DESTROY => {
            with_app(|app| {
                app.remove_desktop_fg_hook();
                app.destroy_hotkey_window();
                app.remove_tray_icon();
                compositor::destroy_blur_hwnd(&mut app.widget_blur_hwnd);
                compositor::destroy_blur_hwnd(&mut app.menu_blur_hwnd);
                win32_ext::delete_font(&mut app.widget_font);
                win32_ext::delete_font(&mut app.widget_hint_font);
                win32_ext::delete_font(&mut app.widget_meta_font);
                win32_ext::delete_font(&mut app.menu_font);
                win32_ext::delete_font(&mut app.menu_font_sm);
                if app.app_icon_sm != 0 {
                    DestroyIcon(app.app_icon_sm);
                    app.app_icon_sm = 0;
                }
                if app.app_icon_lg != 0 {
                    DestroyIcon(app.app_icon_lg);
                    app.app_icon_lg = 0;
                }
            });
            0
        }
        _ => DefWindowProcW(hwnd, msg, wparam, lparam),
    }
}

fn register_class(hinst: HINSTANCE, name: &str, proc: WNDPROC, hicon: HICON, hicon_sm: HICON) {
    let cls = to_wide(name);
    let wc = WNDCLASSEXW {
        cb_size: size_of::<WNDCLASSEXW>() as u32,
        style: CS_DBLCLKS,
        lpfn_wnd_proc: proc,
        cb_cls_extra: 0,
        cb_wnd_extra: 0,
        h_instance: hinst,
        h_icon: hicon,
        h_cursor: unsafe { LoadCursorW(0, IDC_ARROW as *const u16) },
        hbr_background: 0,
        lpsz_menu_name: null(),
        lpsz_class_name: cls.as_ptr(),
        h_icon_sm: hicon_sm,
    };
    unsafe {
        let _ = RegisterClassExW(&wc);
    }
}

fn main() {
    // Handle headless CLI flags before creating any GUI window or acquiring mutex
    let args: Vec<String> = std::env::args().collect();
    if args.iter().any(|a| a == "--uninstall") {
        installer::run_uninstall();
    }
    let mut is_diag = false;
    let mut diag_out: Option<PathBuf> = None;
    let mut i = 1usize;
    while i < args.len() {
        match args[i].as_str() {
            "--diag" => is_diag = true,
            "--diag-out" => {
                if i + 1 < args.len() {
                    diag_out = Some(PathBuf::from(&args[i + 1]));
                    i += 1;
                }
            }
            _ => {}
        }
        i += 1;
    }
    if is_diag {
        enable_dpi_awareness();
        let settings = load_settings();
        let report = diagnostics::build_report(None, &settings);
        let out_path = diag_out.unwrap_or_else(diagnostics::default_report_path);
        match diagnostics::write_report_to(&out_path, &report) {
            Ok(()) => {
                log_diag(&format!("Diagnostics written to {}", out_path.to_string_lossy()));
                clipboard_set(0, &report);
                std::process::exit(0);
            }
            Err(e) => {
                log_diag(&e);
                std::process::exit(1);
            }
        }
    }

    // Portable self-installer / updater startup decision (one file read + semver compare; no network/timers)
    let (is_portable, updated_to) = match installer::startup_decision(&args) {
        installer::StartupOutcome::ContinueInstalled { updated_to } => (false, updated_to),
        installer::StartupOutcome::ContinuePortable => (true, None),
    };

    // Single-instance mutex check (installed copy acquires Local\Searchify.SingleInstance + Local\Searchify.Quit)
    let instance_guard = if !is_portable {
        match installer::SingleInstanceGuard::acquire() {
            Some(g) => Some(g),
            None => std::process::exit(0),
        }
    } else {
        None
    };
    let quit_event = instance_guard.as_ref().map(|g| g.quit_event).unwrap_or(0);

    enable_dpi_awareness();
    enable_dark_mode_menus();
    updater::cleanup_leftover();

    let hinst = unsafe { GetModuleHandleW(null()) };
    let mut app = App::new(hinst);
    app.is_portable = is_portable;
    let force_starter = args.iter().any(|a| a == "--starter" || a == "--welcome");
    if force_starter || (updated_to.is_none() && !app.settings.starter_completed) {
        let _ = starter_ui::show(&mut app.settings);
    }
    let icon_lg = app.app_icon_lg;
    let icon_sm = app.app_icon_sm;

    register_class(hinst, WIDGET_CLASS, Some(widget_wndproc), icon_lg, icon_sm);
    register_class(hinst, MENU_CLASS, Some(menu_wndproc), icon_lg, icon_sm);
    register_class(hinst, BLUR_CLASS, Some(compositor::blur_wndproc), 0, 0);
    register_class(hinst, SETTINGS_CLASS, Some(settings_wndproc), icon_lg, icon_sm);
    register_class(hinst, HOTKEY_CLASS, Some(hotkey::hotkey_wndproc), 0, 0);

    APP.with(|cell| {
        *cell.borrow_mut() = Some(app);
    });

    // Create layered desktop widget window (State A: WS_EX_NOACTIVATE | WS_EX_TOOLWINDOW | WS_EX_LAYERED)
    with_app(|app| {
        let cls = to_wide(WIDGET_CLASS);
        let title = to_wide(APP_NAME);
        let hwnd = unsafe {
            CreateWindowExW(
                WS_EX_LAYERED | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE,
                cls.as_ptr(),
                title.as_ptr(),
                WS_POPUP,
                0,
                0,
                460,
                88,
                0,
                0,
                hinst,
                null_mut(),
            )
        };
        app.widget_hwnd = hwnd;
        app.widget_dpi = dpi_scale(hwnd);
        configure_dwm_widget(hwnd);
        unsafe {
            SendMessageW(hwnd, WM_SETICON, ICON_BIG, app.app_icon_lg);
            SendMessageW(hwnd, WM_SETICON, ICON_SMALL, app.app_icon_sm);
        }
        app.init_widget_position();
        app.updater.set_hwnd(hwnd);
        app.add_tray_icon();
        if let Some(ref ver) = updated_to {
            app.show_tray_balloon("Searchify Updated", &format!("Updated to v{}", ver.trim_start_matches(['v', 'V'])), false);
        }
        if app.settings.hotkey_enabled {
            app.init_hotkey_window();
        }
        app.install_desktop_fg_hook();
        app.render_widget();
        let pad = app.widget_glow_pad();
        unsafe {
            // Single SetWindowPos on create: bottom-left of primary work area, HWND_BOTTOM
            let _ = SetWindowPos(
                hwnd,
                HWND_BOTTOM,
                app.widget_pos_x - pad,
                app.widget_pos_y - pad,
                0,
                0,
                SWP_NOSIZE | SWP_NOACTIVATE | SWP_SHOWWINDOW_FLAG,
            );
            if app.widget_blur_hwnd != 0 {
                compositor::place_below_owner(app.widget_blur_hwnd, hwnd);
            }
            // Lightweight config hot-reload metadata watcher (0 threads, ~1 stat per 1.2s)
            let _ = SetTimer(hwnd, TIMER_CONFIG_WATCH, 1200, 0);
        }
        app.arm_sleep_timer();

        if app.settings.auto_update && !app.is_portable {
            updater::spawn_check(app.updater.clone(), app.settings.auto_install_updates, true);
        }
    });

    // Trim initial startup working set right after first render for < 1 MB idle!
    trim_ram();

    // Pure blocking kernel message loop with Local\Searchify.Quit event wait — 0.00% CPU at idle!
    unsafe {
        let mut msg: MSG = zeroed();
        if quit_event != 0 {
            'msg_loop: loop {
                while PeekMessageW(&mut msg, 0, 0, 0, PM_REMOVE) != 0 {
                    if msg.message == WM_QUIT {
                        break 'msg_loop;
                    }
                    TranslateMessage(&msg);
                    DispatchMessageW(&msg);
                }
                let wr = MsgWaitForMultipleObjects(1, &quit_event, 0, INFINITE, QS_ALLINPUT);
                if wr == WAIT_OBJECT_0 {
                    with_app(|app| {
                        app.save_widget_position_now();
                        app.remove_desktop_fg_hook();
                        app.destroy_hotkey_window();
                        app.remove_tray_icon();
                        compositor::destroy_blur_hwnd(&mut app.widget_blur_hwnd);
                        compositor::destroy_blur_hwnd(&mut app.menu_blur_hwnd);
                        app.close_settings();
                    });
                    break 'msg_loop;
                }
                if wr == WAIT_FAILED {
                    break 'msg_loop;
                }
            }
        } else {
            while GetMessageW(&mut msg, 0, 0, 0) > 0 {
                TranslateMessage(&msg);
                DispatchMessageW(&msg);
            }
        }
    }
    drop(instance_guard);
}

// ---------- Part 4: Custom Dark Win32 Owner-Drawn Settings Window ----------

const SEARCH_INDEX: &[(&str, &str, SettingsTab)] = &[
    ("Clear search after submitting", "Empty query box after pressing Enter", SettingsTab::General),
    ("Refocus after search", "Keep keyboard focus inside the widget", SettingsTab::General),
    ("Open direct URLs", "Launch domains like github.com directly", SettingsTab::General),
    ("Launch with Windows", "Start automatically when you sign in", SettingsTab::General),
    ("Desktop shortcut", "Place a Searchify shortcut on your desktop", SettingsTab::General),
    ("Fast startup", "Zero Explorer delay via HKCU Run", SettingsTab::General),
    ("Launch before other apps (needs administrator access)", "Priority startup via HKLM Run", SettingsTab::General),
    ("High process priority", "Above-normal Windows scheduling priority", SettingsTab::General),
    ("Sleep when idle", "Trim working set below 1 MB when unfocused", SettingsTab::General),
    ("Check for updates", "Updates from kercix1/searchify", SettingsTab::General),
    ("Auto-install updates", "Download and apply releases automatically", SettingsTab::General),
    ("DuckDuckGo", "Default privacy search engine", SettingsTab::SearchEngine),
    ("DuckDuckGo (No AI)", "DuckDuckGo without AI answers", SettingsTab::SearchEngine),
    ("Google", "Standard Google web search", SettingsTab::SearchEngine),
    ("Brave Search", "Independent privacy-first engine", SettingsTab::SearchEngine),
    ("Startpage", "Private Google search results", SettingsTab::SearchEngine),
    ("Custom URL", "Use your own {query} template", SettingsTab::SearchEngine),
    ("Custom placeholder label", "Override widget hint text", SettingsTab::SearchEngine),
    ("Search results", "Inline apps, files, Windows settings & web suggestions", SettingsTab::SearchEngine),
    ("Installed apps", "Search Start Menu shortcuts on demand", SettingsTab::SearchEngine),
    ("Files and folders", "Lazy Windows Search API with local fallback", SettingsTab::SearchEngine),
    ("Windows settings", "Quick-open ms-settings pages and Device Manager", SettingsTab::SearchEngine),
    ("Web suggestions", "Optional autocomplete via native WinHTTP", SettingsTab::SearchEngine),
    ("Quick calculator", "Live inline math expressions with Enter to copy", SettingsTab::SearchEngine),
    ("Appearance style", "Switch between Classic and Apple-style Liquid Glass", SettingsTab::Appearance),
    ("Liquid Glass", "Translucent layered glass with specular edge highlights", SettingsTab::Appearance),
    ("Background blur", "Independent GPU-compositor blur behind widget and panels", SettingsTab::Appearance),
    ("Blur intensity", "Adjust background blur strength when blur is enabled", SettingsTab::Appearance),
    ("Theme preset", "Dark Charcoal, Midnight OLED, Slate, Light, Custom", SettingsTab::Appearance),
    ("Custom colors", "Pick background, text, hint, and border colors", SettingsTab::Appearance),
    ("Accent color", "Highlight color for focus, glow, and controls", SettingsTab::Appearance),
    ("Tint icons with accent", "Color search and submit icons with accent", SettingsTab::Appearance),
    ("Font choice", "Switch between Sans and Mono font", SettingsTab::Appearance),
    ("Text alignment", "Left or center placeholder text", SettingsTab::Appearance),
    ("Opacity", "Widget transparency level", SettingsTab::Appearance),
    ("Idle opacity", "Dim widget when unfocused and empty", SettingsTab::Appearance),
    ("Width & Height", "Resize widget pill dimensions", SettingsTab::Appearance),
    ("Corner radius", "Pill roundness from square to capsule", SettingsTab::Appearance),
    ("Border width", "Show or adjust subtle outer border", SettingsTab::Appearance),
    ("Show clear button", "Display X button when text is entered", SettingsTab::Appearance),
    ("Show Enter badge", "Display Enter key pill while typing", SettingsTab::Appearance),
    ("Enable animations", "Smooth spring hover, focus, and bounce motion", SettingsTab::Animations),
    ("Animation style", "Fluid, Bouncy, Snappy, or Off", SettingsTab::Animations),
    ("Animation speed", "Adjust spring transition speed", SettingsTab::Animations),
    ("Hover glow & Focus glow", "Soft outer halo around the pill", SettingsTab::Animations),
    ("Submit bounce", "Subtle bounce after launching a search", SettingsTab::Animations),
    ("Enable typing animation", "Wave Pulse, Spark, Caret (may increase CPU and RAM usage in use)", SettingsTab::Animations),
    ("Typing bar position", "Bottom, Top, or full Border", SettingsTab::Animations),
    ("Window layer", "Desktop layer (HWND_BOTTOM), summoned topmost", SettingsTab::Position),
    ("Global hotkey", "Optional system-wide summon shortcut and presets", SettingsTab::Position),
    ("Keep visible on Win+D", "Stay pinned on desktop when minimizing all", SettingsTab::Position),
    ("Lock widget position", "Prevent accidental dragging", SettingsTab::Position),
    ("Remember position", "Save coordinates across restarts", SettingsTab::Position),
    ("Show in taskbar", "Show widget button in taskbar", SettingsTab::Position),
    ("Snap placement", "Center, top, bottom, or corner presets", SettingsTab::Position),
    ("searchify.cfg", "Ultra-light flat config file folder", SettingsTab::Advanced),
    ("Reset position", "Move widget back to default top-center", SettingsTab::Advanced),
    ("Reset defaults", "Restore visual & behavior defaults (keeps startup & updates)", SettingsTab::Advanced),
    ("Diagnostics & Bug Report", "Copy OS/DWM/HWND snapshot and save searchify_diag.txt", SettingsTab::Advanced),
    ("About Searchify", "Version v1.4 zero-dependency Win32 build", SettingsTab::Advanced),
];

const ACCENT_SWATCHES: &[u32] = &[
    rgb(10, 132, 255),
    rgb(94, 92, 230),
    rgb(48, 209, 88),
    rgb(255, 159, 10),
    rgb(255, 55, 95),
    rgb(100, 210, 255),
    rgb(175, 82, 222),
];

fn get_edit_text(hwnd: HWND) -> String {
    if hwnd == 0 {
        return String::new();
    }
    unsafe {
        let len = GetWindowTextLengthW(hwnd);
        if len <= 0 {
            return String::new();
        }
        let mut buf = vec![0u16; (len + 1) as usize];
        let got = GetWindowTextW(hwnd, buf.as_mut_ptr(), buf.len() as i32);
        if got <= 0 {
            return String::new();
        }
        String::from_utf16_lossy(&buf[..got as usize])
    }
}

fn set_edit_text(hwnd: HWND, text: &str) {
    if hwnd == 0 {
        return;
    }
    let w = to_wide(text);
    unsafe {
        SetWindowTextW(hwnd, w.as_ptr());
    }
}

fn slider_norm(s: &Settings, id: SliderId) -> f32 {
    match id {
        SliderId::Opacity => (s.opacity as f32 - 80.0) / (255.0 - 80.0),
        SliderId::IdleOpacity => (s.idle_opacity_mult - 0.25) / (1.0 - 0.25),
        SliderId::Width => (s.width - 220.0) / (680.0 - 220.0),
        SliderId::Height => (s.height - 36.0) / (80.0 - 36.0),
        SliderId::CornerRadius => s.corner_radius / (s.height * 0.5).max(1.0),
        SliderId::FontSize => (s.font_size - 11.0) / (24.0 - 11.0),
        SliderId::PaddingX => (s.padding_x - 8.0) / (32.0 - 8.0),
        SliderId::BorderWidth => (s.border_width - 0.5) / (3.0 - 0.5),
        SliderId::AnimSpeed => (s.anim_speed - 0.4) / (2.2 - 0.4),
        SliderId::TypingThickness => (s.typing_bar_thickness - 1.0) / (5.0 - 1.0),
        SliderId::TypingGlow => s.typing_glow_intensity,
        SliderId::SleepAfterSecs => (s.sleep_after_secs as f32 - 5.0) / (120.0 - 5.0),
        SliderId::BlurIntensity => s.blur_intensity,
    }
    .clamp(0.0, 1.0)
}

fn slider_set_norm(s: &mut Settings, id: SliderId, t: f32) {
    let t = t.clamp(0.0, 1.0);
    match id {
        SliderId::Opacity => s.opacity = (80.0 + t * (255.0 - 80.0)).round() as u8,
        SliderId::IdleOpacity => s.idle_opacity_mult = ((0.25 + t * 0.75) * 100.0).round() / 100.0,
        SliderId::Width => s.width = (220.0 + t * 460.0).round(),
        SliderId::Height => {
            s.height = (36.0 + t * 44.0).round();
            if s.corner_radius > s.height * 0.5 {
                s.corner_radius = s.height * 0.5;
            }
        }
        SliderId::CornerRadius => s.corner_radius = (t * s.height * 0.5 * 2.0).round() / 2.0,
        SliderId::FontSize => s.font_size = (11.0 + t * 13.0).round(),
        SliderId::PaddingX => s.padding_x = (8.0 + t * 24.0).round(),
        SliderId::BorderWidth => s.border_width = ((0.5 + t * 2.5) * 2.0).round() / 2.0,
        SliderId::AnimSpeed => s.anim_speed = ((0.4 + t * 1.8) * 10.0).round() / 10.0,
        SliderId::TypingThickness => s.typing_bar_thickness = ((1.0 + t * 4.0) * 10.0).round() / 10.0,
        SliderId::TypingGlow => s.typing_glow_intensity = (t * 100.0).round() / 100.0,
        SliderId::SleepAfterSecs => s.sleep_after_secs = (5.0 + t * 115.0).round() as u32,
        SliderId::BlurIntensity => s.blur_intensity = (t * 100.0).round() / 100.0,
    }
}

fn slider_readout(s: &Settings, id: SliderId) -> String {
    match id {
        SliderId::Opacity => format!("{}%", ((s.opacity as f32 / 255.0) * 100.0).round() as i32),
        SliderId::IdleOpacity => format!("{}%", (s.idle_opacity_mult * 100.0).round() as i32),
        SliderId::Width => format!("{} px", s.width.round() as i32),
        SliderId::Height => format!("{} px", s.height.round() as i32),
        SliderId::CornerRadius => format!("{:.1} px", s.corner_radius),
        SliderId::FontSize => format!("{} px", s.font_size.round() as i32),
        SliderId::PaddingX => format!("{} px", s.padding_x.round() as i32),
        SliderId::BorderWidth => format!("{:.1} px", s.border_width),
        SliderId::AnimSpeed => format!("{:.1}x", s.anim_speed),
        SliderId::TypingThickness => format!("{:.1} px", s.typing_bar_thickness),
        SliderId::TypingGlow => format!("{}%", (s.typing_glow_intensity * 100.0).round() as i32),
        SliderId::SleepAfterSecs => format!("{}s", s.sleep_after_secs),
        SliderId::BlurIntensity => format!("{}%", (s.blur_intensity * 100.0).round() as i32),
    }
}

impl App {
    fn sync_settings_theme_brush(&mut self) {
        let pal = self.settings.ui_palette();
        if self.settings_edit_brush != 0 {
            unsafe {
                DeleteObject(self.settings_edit_brush);
            }
        }
        self.settings_edit_brush = unsafe { CreateSolidBrush(to_colorref(pal.input_bg)) };
        if self.settings_hwnd != 0 {
            configure_dwm_settings_theme(self.settings_hwnd, pal.is_light);
        }
    }

    fn open_starter_menu(&mut self) {
        if starter_ui::show(&mut self.settings) {
            self.hotkey_capturing = false;
            self.init_hotkey_window();
            self.update_calc_if_changed();
            self.sync_settings_theme_brush();
            self.init_widget_position();
            self.apply_widget_pos_hwnd();
            self.apply_widget_config_change(true);
            self.repaint_settings_if_open();
        }
    }

    fn open_settings(&mut self) {
        if self.settings_hwnd != 0 && unsafe { win32_ext::IsWindow(self.settings_hwnd) } != 0 {
            unsafe {
                if IsIconic(self.settings_hwnd) != 0 {
                    ShowWindow(self.settings_hwnd, SW_RESTORE);
                } else {
                    ShowWindow(self.settings_hwnd, SW_SHOW);
                }
                SetForegroundWindow(self.settings_hwnd);
            }
            return;
        }
        let dpi = dpi_scale(self.widget_hwnd);
        self.settings_dpi = dpi;
        let w = (820.0 * dpi).round() as i32;
        let h = (600.0 * dpi).round() as i32;
        let (sw, sh) = primary_screen_size();
        let x = (sw - w) / 2;
        let y = ((sh - h) / 2).max(20);

        let cls = to_wide(SETTINGS_CLASS);
        let title = to_wide(SETTINGS_TITLE);
        let hwnd = unsafe {
            CreateWindowExW(
                WS_EX_APPWINDOW,
                cls.as_ptr(),
                title.as_ptr(),
                WS_POPUP | WS_SYSMENU | WS_THICKFRAME | WS_MINIMIZEBOX | WS_MAXIMIZEBOX | WS_CLIPCHILDREN,
                x,
                y,
                w,
                h,
                0,
                0,
                self.hinstance,
                null_mut(),
            )
        };
        if hwnd == 0 {
            return;
        }
        self.settings_hwnd = hwnd;
        self.settings_dpi = dpi_scale(hwnd);
        let pal = self.settings.ui_palette();
        configure_dwm_settings_theme(hwnd, pal.is_light);
        unsafe {
            let _ = SetWindowPos(
                hwnd,
                0,
                0,
                0,
                0,
                0,
                SWP_NOMOVE | SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE | SWP_FRAMECHANGED,
            );
            SendMessageW(hwnd, WM_SETICON, ICON_BIG, self.app_icon_lg);
            SendMessageW(hwnd, WM_SETICON, ICON_SMALL, self.app_icon_sm);
        }
        self.settings_fonts.ensure(self.settings_dpi, self.settings.font_size);
        self.sync_settings_theme_brush();
        self.settings_scroll = 0.0;
        self.settings_hover = None;
        self.settings_reset_confirm = false;
        self.settings_last_edit_rects = (None, None, None);

        // Create 3 lightweight native borderless child EDIT controls
        let edit_cls = to_wide("EDIT");
        let empty = to_wide("");
        let make_edit = |id: isize, cue: &str| -> HWND {
            let e = unsafe {
                CreateWindowExW(
                    0,
                    edit_cls.as_ptr(),
                    empty.as_ptr(),
                    WS_CHILD | ES_AUTOHSCROLL,
                    0,
                    0,
                    10,
                    10,
                    hwnd,
                    id,
                    self.hinstance,
                    null_mut(),
                )
            };
            if e != 0 {
                unsafe {
                    SendMessageW(e, WM_SETFONT, self.settings_fonts.body as WPARAM, 1);
                    let cue_w = to_wide(cue);
                    SendMessageW(e, EM_SETCUEBANNER, 1, cue_w.as_ptr() as LPARAM);
                    let pad = (4.0 * self.settings_dpi).round() as isize;
                    SendMessageW(e, EM_SETMARGINS, 0x0003, pad | (pad << 16));
                }
            }
            e
        };
        self.settings_syncing_edits = true;
        self.settings_search_edit = make_edit(ID_EDIT_SEARCH, "Search settings...");
        self.settings_label_edit = make_edit(ID_EDIT_LABEL, "e.g. Search the web...");
        self.settings_url_edit = make_edit(ID_EDIT_ENGINE_URL, "https://example.com/?q={query}");
        set_edit_text(self.settings_search_edit, &self.settings_search);
        set_edit_text(self.settings_label_edit, &self.settings.custom_label);
        set_edit_text(self.settings_url_edit, &self.settings.custom_engine_url);
        self.settings_syncing_edits = false;

        unsafe {
            ShowWindow(hwnd, SW_SHOW);
            SetForegroundWindow(hwnd);
            InvalidateRect(hwnd, null(), 0);
        }
    }

    fn close_settings(&mut self) {
        self.hotkey_capturing = false;
        if self.settings_hwnd != 0 {
            let h = self.settings_hwnd;
            self.settings_hwnd = 0;
            unsafe {
                KillTimer(h, TIMER_PREVIEW_ANIM);
                if win32_ext::IsWindow(h) != 0 {
                    DestroyWindow(h);
                }
            }
        }
        self.free_settings_resources();
    }

    fn free_settings_resources(&mut self) {
        self.settings_hwnd = 0;
        self.settings_search_edit = 0;
        self.settings_label_edit = 0;
        self.settings_url_edit = 0;
        self.settings_last_edit_rects = (None, None, None);
        self.hotkey_capturing = false;
        self.settings_canvas.destroy();
        self.settings_fonts.destroy();
        self.settings_hits.clear();
        self.settings_hits.shrink_to_fit();
        self.settings_hover = None;
        self.settings_drag_slider = None;
        self.settings_scrollbar_drag = None;
        self.settings_preview_anim_on = false;
        self.settings_hover_tab_tip = None;
        if self.settings_edit_brush != 0 {
            unsafe {
                DeleteObject(self.settings_edit_brush);
            }
            self.settings_edit_brush = 0;
        }
        if !self.widget_focused && !self.widget_anim_running {
            trim_ram();
        }
    }

    fn repaint_settings_if_open(&self) {
        if self.settings_hwnd != 0 {
            unsafe {
                InvalidateRect(self.settings_hwnd, null(), 0);
            }
        }
    }

    fn navigate_tab(&mut self, tab: SettingsTab) {
        if self.settings_tab == tab && self.settings_search.is_empty() {
            return;
        }
        self.settings_tab = tab;
        self.settings_scroll = 0.0;
        self.settings_reset_confirm = false;
        if !self.settings_search.is_empty() {
            self.settings_search.clear();
            self.settings_syncing_edits = true;
            set_edit_text(self.settings_search_edit, "");
            self.settings_syncing_edits = false;
        }
        if self.settings_hist_idx + 1 < self.settings_history.len() {
            self.settings_history.truncate(self.settings_hist_idx + 1);
        }
        if self.settings_history.last().copied() != Some(tab) {
            self.settings_history.push(tab);
            self.settings_hist_idx = self.settings_history.len() - 1;
        }
        self.repaint_settings_if_open();
    }

    fn start_preview_anim(&mut self) {
        if self.settings_hwnd != 0 && !self.settings_preview_anim_on {
            self.settings_preview_anim_on = true;
            self.settings_preview_last_tick = Instant::now();
            unsafe {
                let _ = SetTimer(self.settings_hwnd, TIMER_PREVIEW_ANIM, 16, 0);
            }
        }
    }

    fn stop_preview_anim(&mut self) {
        if self.settings_preview_anim_on {
            self.settings_preview_anim_on = false;
            if self.settings_hwnd != 0 {
                unsafe {
                    let _ = KillTimer(self.settings_hwnd, TIMER_PREVIEW_ANIM);
                }
            }
        }
    }

    fn sync_child_edit(&self, child: HWND, rect: Option<(i32, i32, i32, i32)>, prev: &mut Option<(i32, i32, i32, i32)>) {
        if child == 0 || *prev == rect {
            return;
        }
        *prev = rect;
        unsafe {
            match rect {
                Some((x, y, w, h)) => {
                    MoveWindow(child, x, y, w.max(10), h.max(14), 1);
                    ShowWindow(child, SW_SHOW);
                }
                None => {
                    ShowWindow(child, SW_HIDE);
                }
            }
        }
    }

    fn handle_settings_action(&mut self, kind: HitKind) {
        match kind {
            HitKind::None | HitKind::Slider(_) => {}
            HitKind::Tab(t) | HitKind::SearchResult(t) => self.navigate_tab(t),
            HitKind::ToggleSidebar => {
                self.settings_sidebar_forced_closed = !self.settings_sidebar_forced_closed;
                self.repaint_settings_if_open();
            }
            HitKind::NavBack => {
                if self.settings_hist_idx > 0 {
                    self.settings_hist_idx -= 1;
                    self.settings_tab = self.settings_history[self.settings_hist_idx];
                    self.settings_scroll = 0.0;
                    self.repaint_settings_if_open();
                }
            }
            HitKind::NavForward => {
                if self.settings_hist_idx + 1 < self.settings_history.len() {
                    self.settings_hist_idx += 1;
                    self.settings_tab = self.settings_history[self.settings_hist_idx];
                    self.settings_scroll = 0.0;
                    self.repaint_settings_if_open();
                }
            }
            HitKind::WinMin => unsafe {
                ShowWindow(self.settings_hwnd, SW_MINIMIZE);
            },
            HitKind::WinMax => unsafe {
                if IsZoomed(self.settings_hwnd) != 0 {
                    ShowWindow(self.settings_hwnd, SW_RESTORE);
                } else {
                    ShowWindow(self.settings_hwnd, SW_MAXIMIZE);
                }
            },
            HitKind::WinClose => {
                self.close_settings();
            }
            HitKind::FocusSearchBox => {
                if self.settings_search_edit != 0 {
                    unsafe {
                        SetFocus(self.settings_search_edit);
                    }
                }
            }
            HitKind::Toggle(id) => {
                let mut re_layer = false;
                let mut apply_startup = false;
                match id {
                    ToggleId::UseCustomLabel => self.settings.use_custom_label = !self.settings.use_custom_label,
                    ToggleId::TintIconsAccent => self.settings.tint_icons_accent = !self.settings.tint_icons_accent,
                    ToggleId::ShowClearBtn => self.settings.show_clear_button = !self.settings.show_clear_button,
                    ToggleId::ShowEnterHint => self.settings.show_enter_hint = !self.settings.show_enter_hint,
                    ToggleId::ShowBorder => self.settings.show_border = !self.settings.show_border,
                    ToggleId::ShowSearchIcon => self.settings.show_search_icon = !self.settings.show_search_icon,
                    ToggleId::ShowSubmitArrow => self.settings.show_submit_arrow = !self.settings.show_submit_arrow,
                    ToggleId::AnimationsEnabled => self.settings.animations_enabled = !self.settings.animations_enabled,
                    ToggleId::HoverGlow => self.settings.hover_glow = !self.settings.hover_glow,
                    ToggleId::FocusGlow => self.settings.focus_glow = !self.settings.focus_glow,
                    ToggleId::SubmitBounce => self.settings.submit_bounce = !self.settings.submit_bounce,
                    ToggleId::IconAnimations => self.settings.icon_animations = !self.settings.icon_animations,
                    ToggleId::TypingAnimEnabled => self.settings.typing_anim_enabled = !self.settings.typing_anim_enabled,
                    ToggleId::KeepVisibleWinD => {
                        self.settings.keep_visible_win_d = !self.settings.keep_visible_win_d;
                        re_layer = true;
                    }
                    ToggleId::Locked => self.settings.locked = !self.settings.locked,
                    ToggleId::RememberPosition => self.settings.remember_position = !self.settings.remember_position,
                    ToggleId::ShowInTaskbar => {
                        self.settings.show_in_taskbar = !self.settings.show_in_taskbar;
                        re_layer = true;
                    }
                    ToggleId::LaunchAtLogin => {
                        self.settings.launch_at_login = !self.settings.launch_at_login;
                        apply_startup = true;
                    }
                    ToggleId::DesktopShortcut => {
                        self.settings.desktop_shortcut = !self.settings.desktop_shortcut;
                        let (ok, msg) = installer::sync_desktop_shortcut(self.settings.desktop_shortcut);
                        self.settings_startup_ok = ok;
                        self.settings_startup_msg = msg;
                    }
                    ToggleId::FastStartup => {
                        self.settings.fast_startup = !self.settings.fast_startup;
                        if self.settings.fast_startup {
                            self.settings.admin_startup_priority = false;
                        }
                        if self.settings.launch_at_login {
                            apply_startup = true;
                        }
                    }
                    ToggleId::AdminStartupPriority => {
                        self.settings.admin_startup_priority = !self.settings.admin_startup_priority;
                        if self.settings.admin_startup_priority {
                            self.settings.launch_at_login = true;
                        }
                        apply_startup = true;
                    }
                    ToggleId::HighPriority => {
                        self.settings.high_priority = !self.settings.high_priority;
                        apply_priority(self.settings.high_priority);
                    }
                    ToggleId::SleepWhenIdle => {
                        self.settings.sleep_when_idle = !self.settings.sleep_when_idle;
                        self.arm_sleep_timer();
                    }
                    ToggleId::ClearAfterSearch => self.settings.clear_after_search = !self.settings.clear_after_search,
                    ToggleId::RefocusAfterSearch => self.settings.refocus_after_search = !self.settings.refocus_after_search,
                    ToggleId::OpenDirectUrls => self.settings.open_direct_urls = !self.settings.open_direct_urls,
                    ToggleId::AutoUpdate => self.settings.auto_update = !self.settings.auto_update,
                    ToggleId::AutoInstallUpdates => self.settings.auto_install_updates = !self.settings.auto_install_updates,
                    ToggleId::SearchResultsEnabled => {
                        self.settings.search_results_enabled = !self.settings.search_results_enabled;
                        if !self.settings.search_results_enabled {
                            self.clear_search_results(true);
                            self.search_state = None;
                            win32_ext::delete_font(&mut self.widget_meta_font);
                            self.widget_meta_px = 0;
                            if self.settings_hwnd == 0 {
                                trim_ram();
                            }
                        }
                    }
                    ToggleId::ResultsApps => self.settings.results_apps = !self.settings.results_apps,
                    ToggleId::ResultsFiles => self.settings.results_files = !self.settings.results_files,
                    ToggleId::ResultsSettings => self.settings.results_settings = !self.settings.results_settings,
                    ToggleId::ResultsWeb => self.settings.results_web = !self.settings.results_web,
                    ToggleId::BlurEnabled => {
                        self.settings.blur_enabled = !self.settings.blur_enabled;
                    }
                    ToggleId::HotkeyEnabled => {
                        self.settings.hotkey_enabled = !self.settings.hotkey_enabled;
                        self.hotkey_capturing = false;
                        self.init_hotkey_window();
                    }
                    ToggleId::CalcEnabled => {
                        self.settings.calc_enabled = !self.settings.calc_enabled;
                        self.update_calc_if_changed();
                    }
                    ToggleId::HighContrast => {
                        self.settings.high_contrast = !self.settings.high_contrast;
                        self.sync_settings_theme_brush();
                    }
                    ToggleId::ReducedMotion => {
                        self.settings.reduced_motion = !self.settings.reduced_motion;
                    }
                    ToggleId::BoldFocusRing => {
                        self.settings.focus_ring_bold = !self.settings.focus_ring_bold;
                    }
                    ToggleId::LargeTargets => {
                        self.settings.large_targets = !self.settings.large_targets;
                        re_layer = true;
                    }
                }
                if apply_startup {
                    let (ok, msg) = win_startup::apply(
                        self.settings.launch_at_login,
                        self.settings.fast_startup,
                        self.settings.admin_startup_priority,
                    );
                    self.settings_startup_ok = ok;
                    self.settings_startup_msg = msg;
                }
                save_settings(&self.settings);
                self.apply_widget_config_change(re_layer);
                self.repaint_settings_if_open();
            }
            HitKind::SelectEngine(e) => {
                self.settings.engine = e;
                save_settings(&self.settings);
                self.render_widget();
                self.repaint_settings_if_open();
            }
            HitKind::SelectHotkeyPreset(idx) => {
                self.hotkey_capturing = false;
                if let Some(preset) = hotkey::PRESETS.get(idx) {
                    if let Some(combo) = hotkey::HotkeyCombo::parse(preset.combo_str) {
                        self.register_hotkey_combo(combo, true);
                    }
                }
                self.repaint_settings_if_open();
            }
            HitKind::SelectUiTheme(th) => {
                self.settings.ui_theme = th;
                save_settings(&self.settings);
                self.sync_settings_theme_brush();
                self.repaint_settings_if_open();
            }
            HitKind::SetUiScale(sc) => {
                self.settings.ui_scale = sc.clamp(0.85, 1.75);
                save_settings(&self.settings);
                self.apply_widget_config_change(true);
                self.repaint_settings_if_open();
            }
            HitKind::SelectTheme(t) => {
                self.settings.theme_preset = t;
                save_settings(&self.settings);
                self.render_widget();
                self.repaint_settings_if_open();
            }
            HitKind::SelectAppearance(a) => {
                self.settings.appearance_style = a;
                save_settings(&self.settings);
                self.render_widget();
                self.repaint_settings_if_open();
            }
            HitKind::SelectLayer(l) => {
                self.settings.window_layer = l;
                save_settings(&self.settings);
                self.apply_widget_config_change(true);
                self.repaint_settings_if_open();
            }
            HitKind::SelectAnimStyle(a) => {
                self.settings.anim_style = a;
                save_settings(&self.settings);
                self.repaint_settings_if_open();
            }
            HitKind::SelectTypingStyle(ts) => {
                self.settings.typing_anim_style = ts;
                save_settings(&self.settings);
                self.settings_preview_typing_t = 1.0;
                self.settings_preview_spark = Some(Instant::now());
                self.start_preview_anim();
                self.repaint_settings_if_open();
            }
            HitKind::SelectTypingPos(tp) => {
                self.settings.typing_bar_pos = tp;
                save_settings(&self.settings);
                self.settings_preview_typing_t = 1.0;
                self.start_preview_anim();
                self.repaint_settings_if_open();
            }
            HitKind::SelectFont(f) => {
                self.settings.font_choice = f;
                save_settings(&self.settings);
                self.render_widget();
                self.repaint_settings_if_open();
            }
            HitKind::SelectAlign(al) => {
                self.settings.text_align = al;
                save_settings(&self.settings);
                self.render_widget();
                self.repaint_settings_if_open();
            }
            HitKind::PickColor(cid) => {
                let cur = match cid {
                    ColorId::CustomBg => self.settings.custom_bg,
                    ColorId::CustomText => self.settings.custom_text,
                    ColorId::CustomHint => self.settings.custom_hint,
                    ColorId::CustomBorder => self.settings.custom_border,
                    ColorId::Accent => self.settings.accent_color,
                    ColorId::TypingAccent => self.settings.typing_anim_color,
                };
                if let Some(new_c) = choose_color_dialog(self.settings_hwnd, cur) {
                    match cid {
                        ColorId::CustomBg => self.settings.custom_bg = new_c,
                        ColorId::CustomText => self.settings.custom_text = new_c,
                        ColorId::CustomHint => self.settings.custom_hint = new_c,
                        ColorId::CustomBorder => self.settings.custom_border = new_c,
                        ColorId::Accent => self.settings.accent_color = new_c,
                        ColorId::TypingAccent => self.settings.typing_anim_color = new_c,
                    }
                    save_settings(&self.settings);
                    self.render_widget();
                    self.repaint_settings_if_open();
                }
            }
            HitKind::SetAccentSwatch(c) => {
                self.settings.accent_color = c;
                save_settings(&self.settings);
                self.render_widget();
                self.repaint_settings_if_open();
            }
            HitKind::SetTypingSwatch(c) => {
                self.settings.typing_anim_color = c;
                save_settings(&self.settings);
                self.settings_preview_typing_t = 1.0;
                self.start_preview_anim();
                self.repaint_settings_if_open();
            }
            HitKind::Button(b) => match b {
                BtnId::TestBounce => {
                    self.settings_preview_bounce.vel = 16.0;
                    self.start_preview_anim();
                }
                BtnId::TestTyping => {
                    self.settings_preview_typing_t = 1.0;
                    self.settings_preview_spark = Some(Instant::now());
                    self.start_preview_anim();
                }
                BtnId::SaveCurrentPos => {
                    self.save_widget_position_now();
                    self.repaint_settings_if_open();
                }
                BtnId::SnapTopCenter | BtnId::SnapCenter | BtnId::SnapBottomCenter | BtnId::SnapTopLeft | BtnId::SnapTopRight => {
                    let (sw, sh) = primary_screen_size();
                    let (pw, ph) = self.widget_pill_size_px();
                    let margin = (28.0 * self.widget_dpi).round() as i32;
                    let (nx, ny) = match b {
                        BtnId::SnapTopCenter => ((sw - pw) / 2, (sh as f32 * 0.14).round() as i32),
                        BtnId::SnapCenter => ((sw - pw) / 2, (sh - ph) / 2),
                        BtnId::SnapBottomCenter => ((sw - pw) / 2, sh - ph - margin - (48.0 * self.widget_dpi) as i32),
                        BtnId::SnapTopLeft => (margin, margin),
                        _ => (sw - pw - margin, margin),
                    };
                    let (cx, cy) = clamp_to_virtual_screen(nx, ny, pw, ph);
                    self.widget_pos_x = cx;
                    self.widget_pos_y = cy;
                    self.save_widget_position_now();
                    self.render_widget();
                    self.repaint_settings_if_open();
                }
                BtnId::CheckUpdatesNow => {
                    updater::spawn_check(self.updater.clone(), false, false);
                    self.repaint_settings_if_open();
                }
                BtnId::DownloadUpdate => {
                    if let updater::UpdatePhase::Available { version, download_url, sha256_url, notes_summary, .. } = self.updater.phase() {
                        if !download_url.is_empty() {
                            updater::spawn_download(self.updater.clone(), version, download_url, sha256_url, notes_summary);
                            self.repaint_settings_if_open();
                        }
                    }
                }
                BtnId::CaptureHotkey => {
                    self.hotkey_capturing = !self.hotkey_capturing;
                    if self.hotkey_capturing && self.settings_hwnd != 0 {
                        unsafe { SetFocus(self.settings_hwnd); }
                    }
                    self.repaint_settings_if_open();
                }
                BtnId::ResetHotkey => {
                    self.hotkey_capturing = false;
                    self.register_hotkey_combo(hotkey::HotkeyCombo::default(), true);
                    self.repaint_settings_if_open();
                }
                BtnId::OpenStarterMenu => {
                    self.open_starter_menu();
                }
                BtnId::ApplyUpdateNow => {
                    if let Some((_v, tmp)) = self.updater.take_ready() {
                        match updater::launch_native_update(&tmp, self.is_portable) {
                            Ok(()) => {
                                self.save_widget_position_now();
                                self.remove_desktop_fg_hook();
                                self.destroy_hotkey_window();
                                self.remove_tray_icon();
                                compositor::destroy_blur_hwnd(&mut self.widget_blur_hwnd);
                                compositor::destroy_blur_hwnd(&mut self.menu_blur_hwnd);
                                self.close_settings();
                                unsafe { PostQuitMessage(0); }
                            }
                            Err(e) => {
                                self.updater.set_phase(updater::UpdatePhase::Error(e));
                                self.repaint_settings_if_open();
                            }
                        }
                    }
                }
                BtnId::OpenReleasePage => {
                    if let updater::UpdatePhase::Available { release_url, .. } = self.updater.phase() {
                        if !release_url.is_empty() {
                            open_url(&release_url);
                        }
                    } else {
                        open_url(&format!("https://github.com/{}/releases", DEFAULT_GITHUB_REPO));
                    }
                }
                BtnId::OpenConfigFolder => {
                    let dir = exe_dir().to_string_lossy().to_string();
                    open_url(&dir);
                }
                BtnId::SaveBackup => {
                    // Always flush the current widget coordinates before writing the backup file.
                    if self.settings.remember_position {
                        self.settings.pos_x = Some(self.widget_pos_x);
                        self.settings.pos_y = Some(self.widget_pos_y);
                        self.settings.pos_dpi_scale = self.widget_dpi;
                    }
                    save_settings(&self.settings);
                    if let Some(dest) = pick_backup_save_path(self.settings_hwnd) {
                        match fs::copy(config_path(), &dest) {
                            Ok(_) => {
                                self.settings_backup_ok = true;
                                self.settings_backup_msg = "Backup saved!".to_string();
                            }
                            Err(_) => {
                                self.settings_backup_ok = false;
                                self.settings_backup_msg = "Couldn't save backup there.".to_string();
                            }
                        }
                        self.repaint_settings_if_open();
                    }
                }
                BtnId::RestoreBackup => {
                    if let Some(src) = pick_backup_open_path(self.settings_hwnd) {
                        match fs::read_to_string(&src) {
                            Ok(text) if !text.trim().is_empty() => {
                                let (mut restored, warnings) = parse_settings_validated(&text);
                                restored.starter_completed = true;
                                for w in &warnings {
                                    log_diag(w);
                                }
                                let prev_prio = self.settings.high_priority;
                                let prev_search_on = self.settings.search_results_enabled;
                                let prev_hotkey_on = self.settings.hotkey_enabled;
                                let prev_hotkey = self.settings.hotkey_str.clone();
                                let prev_calc = self.settings.calc_enabled;

                                self.settings = restored;
                                save_settings(&self.settings);

                                if self.settings.high_priority != prev_prio {
                                    apply_priority(self.settings.high_priority);
                                }
                                if prev_search_on && !self.settings.search_results_enabled {
                                    self.clear_search_results(true);
                                }
                                if self.settings.calc_enabled != prev_calc {
                                    self.calc_cached_input.clear();
                                    self.update_calc_if_changed();
                                }
                                if self.settings.hotkey_enabled != prev_hotkey_on {
                                    self.init_hotkey_window();
                                } else if self.settings.hotkey_str != prev_hotkey {
                                    if let Some(c) = hotkey::HotkeyCombo::parse(&self.settings.hotkey_str) {
                                        self.register_hotkey_combo(c, false);
                                    }
                                }

                                self.settings_syncing_edits = true;
                                set_edit_text(self.settings_label_edit, &self.settings.custom_label);
                                set_edit_text(self.settings_url_edit, &self.settings.custom_engine_url);
                                self.settings_syncing_edits = false;

                                self.sync_settings_theme_brush();
                                if self.settings_hwnd != 0 {
                                    let pal = self.settings.ui_palette();
                                    configure_dwm_settings_theme(self.settings_hwnd, pal.is_light);
                                }

                                // Immediately restore and apply the backed-up widget position!
                                self.init_widget_position();
                                self.apply_widget_pos_hwnd();
                                self.apply_widget_config_change(true);
                                if self.menu_hwnd != 0 && unsafe { win32_ext::IsWindowVisible(self.menu_hwnd) } != 0 {
                                    self.present_tray_menu();
                                }

                                self.settings_backup_ok = true;
                                self.settings_backup_msg = "Backup restored!".to_string();
                            }
                            _ => {
                                self.settings_backup_ok = false;
                                self.settings_backup_msg = "That file couldn't be read.".to_string();
                            }
                        }
                        self.repaint_settings_if_open();
                    }
                }
                BtnId::OpenGithubRepo => {
                    open_url(&format!("https://github.com/{}", DEFAULT_GITHUB_REPO));
                }
                BtnId::CopyDiagnostics => {
                    let report = diagnostics::build_report(Some(self), &self.settings);
                    let p = diagnostics::default_report_path();
                    clipboard_set(self.settings_hwnd, &report);
                    match diagnostics::write_report_to(&p, &report) {
                        Ok(()) => {
                            log_diag(&format!("Diagnostics copied & saved to {}", p.to_string_lossy()));
                            self.settings_diag_msg = "Copied & saved searchify_diag.txt".to_string();
                        }
                        Err(e) => {
                            log_diag(&e);
                            self.settings_diag_msg = "Copied to clipboard (file save failed)".to_string();
                        }
                    }
                    self.repaint_settings_if_open();
                }
                BtnId::ResetPosition => {
                    self.settings.pos_x = None;
                    self.settings.pos_y = None;
                    self.init_widget_position();
                    self.apply_widget_pos_hwnd();
                    self.save_widget_position_now();
                    self.render_widget();
                    self.repaint_settings_if_open();
                }
                BtnId::ResetDefaults => {
                    if !self.settings_reset_confirm {
                        self.settings_reset_confirm = true;
                        self.repaint_settings_if_open();
                    } else {
                        self.settings_reset_confirm = false;
                        // Preserve startup & updater settings per v1.1/v1.2 contract
                        let keep_login = self.settings.launch_at_login;
                        let keep_desktop = self.settings.desktop_shortcut;
                        let keep_fast = self.settings.fast_startup;
                        let keep_admin = self.settings.admin_startup_priority;
                        let keep_upd = self.settings.auto_update;
                        let keep_auto_inst = self.settings.auto_install_updates;
                        let mut fresh = Settings::default();
                        fresh.launch_at_login = keep_login;
                        fresh.desktop_shortcut = keep_desktop;
                        fresh.fast_startup = keep_fast;
                        fresh.admin_startup_priority = keep_admin;
                        fresh.auto_update = keep_upd;
                        fresh.auto_install_updates = keep_auto_inst;
                        self.settings = fresh;
                        save_settings(&self.settings);
                        self.settings_syncing_edits = true;
                        set_edit_text(self.settings_label_edit, &self.settings.custom_label);
                        set_edit_text(self.settings_url_edit, &self.settings.custom_engine_url);
                        self.settings_syncing_edits = false;
                        self.hotkey_capturing = false;
                        self.init_hotkey_window();
                        self.update_calc_if_changed();
                        self.position_bottom_left_work_area();
                        self.enter_desktop_state(true);
                        self.repaint_settings_if_open();
                    }
                }
            },
        }
    }

    fn settings_sidebar_width(&self, client_w: i32) -> i32 {
        let dpi = self.settings_dpi;
        if self.settings_sidebar_forced_closed || client_w < (460.0 * dpi) as i32 {
            0
        } else if client_w < (680.0 * dpi) as i32 {
            (54.0 * dpi).round() as i32
        } else {
            (214.0 * dpi).round() as i32
        }
    }

    fn render_settings(&mut self, hdc_dst: HDC) {
        if self.settings_hwnd == 0 {
            return;
        }
        let mut rc = RECT::default();
        unsafe {
            GetClientRect(self.settings_hwnd, &mut rc);
        }
        let cw = (rc.right - rc.left).max(120);
        let ch = (rc.bottom - rc.top).max(120);
        let dpi = self.settings_dpi;

        if !self.settings_canvas.ensure(cw, ch) {
            return;
        }
        self.settings_fonts.ensure(dpi, self.settings.font_size);
        self.settings_hits.clear();

        let s = |v: f32| v * dpi;
        let sb_w = self.settings_sidebar_width(cw);
        let is_rail = sb_w > 0 && sb_w < (120.0 * dpi) as i32;
        let hdr_h = s(48.0).round() as i32;

        let mut search_edit_rect: Option<(i32, i32, i32, i32)> = None;
        let mut label_edit_rect: Option<(i32, i32, i32, i32)> = None;
        let mut url_edit_rect: Option<(i32, i32, i32, i32)> = None;

        let pal = self.settings.ui_palette();

        // Background fills
        self.settings_canvas.fill_opaque(pal.content_bg);
        if sb_w > 0 {
            self.settings_canvas.fill_rect(0.0, 0.0, sb_w as f32, ch as f32, pal.sidebar_bg, 1.0);
            self.settings_canvas.fill_rect(sb_w as f32 - 1.0, 0.0, 1.0, ch as f32, pal.divider, 1.0);
        }
        self.settings_canvas.fill_rect(sb_w as f32, hdr_h as f32 - 1.0, (cw - sb_w) as f32, 1.0, pal.divider, 1.0);

        let hov_idx = self.settings_hover;
        let is_hov = |hits: &[HitRect], idx: usize| hov_idx == Some(idx) && idx < hits.len();
        let _ = is_hov;

        // ---- Sidebar ----
        let mut tip_tab: Option<(SettingsTab, i32, i32)> = None;
        if sb_w > 0 {
            if !is_rail {
                // Search box
                let bx = s(12.0);
                let by = s(12.0);
                let bw = sb_w as f32 - s(24.0);
                let bh = s(30.0);
                self.settings_canvas.fill_round_rect(bx, by, bw, bh, s(7.0), pal.input_bg, 1.0);
                self.settings_canvas.stroke_round_rect(bx, by, bw, bh, s(7.0), 1.0, pal.input_border, 1.0);
                self.settings_canvas.icon_search(bx + s(13.0), by + bh * 0.5, s(12.5), pal.text_muted, 1.0);
                self.settings_hits.push(HitRect::new(bx, by, bw, bh, HitKind::FocusSearchBox));
                search_edit_rect = Some((
                    (bx + s(24.0)).round() as i32,
                    (by + s(6.0)).round() as i32,
                    (bw - s(30.0)).round() as i32,
                    (bh - s(12.0)).round() as i32,
                ));
            }
            let mut ty = if is_rail { s(14.0) } else { s(54.0) };
            let tab_h = s(34.0);
            for tab in SettingsTab::ALL {
                let active = self.settings_search.is_empty() && self.settings_tab == tab;
                let tx = if is_rail { s(8.0) } else { s(10.0) };
                let tw = sb_w as f32 - if is_rail { s(16.0) } else { s(20.0) };
                let idx = self.settings_hits.len();
                let hov = self.settings_hover == Some(idx);
                if active {
                    self.settings_canvas.fill_round_rect(tx, ty, tw, tab_h, s(7.0), ACCENT_BLUE, 1.0);
                } else if hov {
                    self.settings_canvas.fill_round_rect(tx, ty, tw, tab_h, s(7.0), pal.row_hover, 1.0);
                }
                let badge_sz = s(22.0);
                let bx = if is_rail { (sb_w as f32 - badge_sz) * 0.5 } else { tx + s(8.0) };
                let by = ty + (tab_h - badge_sz) * 0.5;
                let badge_col = if active { rgb(255, 255, 255) } else { tab.badge_color() };
                let badge_op = if active { 0.22 } else { 1.0 };
                self.settings_canvas.fill_round_rect(bx, by, badge_sz, badge_sz, s(6.0), badge_col, badge_op);
                self.settings_canvas.icon_tab(tab, bx + badge_sz * 0.5, by + badge_sz * 0.5, s(13.0), rgb(255, 255, 255), 1.0);
                if !is_rail {
                    self.settings_canvas.draw_text_opaque(
                        (bx + badge_sz + s(10.0)).round() as i32,
                        ty.round() as i32,
                        (tw - badge_sz - s(24.0)).round() as i32,
                        tab_h.round() as i32,
                        tab.title(),
                        self.settings_fonts.body,
                        if active { rgb(255, 255, 255) } else { pal.text_primary },
                        DT_LEFT | DT_VCENTER | DT_SINGLELINE,
                    );
                } else if hov {
                    tip_tab = Some((tab, sb_w + s(6.0) as i32, (ty + s(4.0)) as i32));
                }
                self.settings_hits.push(HitRect::new(tx, ty, tw, tab_h, HitKind::Tab(tab)));
                ty += tab_h + s(4.0);
            }

            // Sidebar footer with Searchify brand + version
            if !is_rail {
                let fy = ch as f32 - s(34.0);
                self.settings_canvas.fill_circle(s(22.0), fy + s(13.0), s(8.5), rgb(28, 28, 32), 1.0);
                self.settings_canvas.stroke_circle(s(22.0), fy + s(13.0), s(8.5), 1.0, rgb(76, 76, 84), 1.0);
                self.settings_canvas.icon_search(s(22.0), fy + s(13.0), s(9.5), rgb(236, 236, 240), 1.0);
                self.settings_canvas.draw_text_opaque(
                    s(37.0).round() as i32,
                    fy.round() as i32,
                    sb_w - s(50.0).round() as i32,
                    s(26.0).round() as i32,
                    &format!("{} {}", APP_NAME, APP_VERSION_LABEL),
                    self.settings_fonts.small,
                    pal.text_muted,
                    DT_LEFT | DT_VCENTER | DT_SINGLELINE,
                );
            }
        }

        // ---- Top Header Bar ----
        let hx = sb_w as f32 + s(10.0);
        let btn_sz = s(28.0);
        let hcy = hdr_h as f32 * 0.5;
        let by_hdr = hcy - btn_sz * 0.5;
        let draw_hdr_btn = |c: &mut Canvas, hits: &mut Vec<HitRect>, hov: Option<usize>, x: f32, kind: HitKind| -> bool {
            let idx = hits.len();
            let h = hov == Some(idx);
            if h {
                c.fill_round_rect(x, by_hdr, btn_sz, btn_sz, s(6.0), rgb(52, 52, 56), 1.0);
            }
            hits.push(HitRect::new(x, by_hdr, btn_sz, btn_sz, kind));
            h
        };
        draw_hdr_btn(&mut self.settings_canvas, &mut self.settings_hits, self.settings_hover, hx, HitKind::ToggleSidebar);
        self.settings_canvas.icon_sidebar(hx + btn_sz * 0.5, hcy, s(15.0), pal.text_primary, 0.9);

        let bx_back = hx + btn_sz + s(4.0);
        let can_back = self.settings_hist_idx > 0;
        draw_hdr_btn(&mut self.settings_canvas, &mut self.settings_hits, self.settings_hover, bx_back, HitKind::NavBack);
        self.settings_canvas.icon_chevron(bx_back + btn_sz * 0.5, hcy, s(13.0), true, if can_back { pal.text_primary } else { pal.text_muted }, if can_back { 0.95 } else { 0.45 });

        let bx_fwd = bx_back + btn_sz + s(2.0);
        let can_fwd = self.settings_hist_idx + 1 < self.settings_history.len();
        draw_hdr_btn(&mut self.settings_canvas, &mut self.settings_hits, self.settings_hover, bx_fwd, HitKind::NavForward);
        self.settings_canvas.icon_chevron(bx_fwd + btn_sz * 0.5, hcy, s(13.0), false, if can_fwd { pal.text_primary } else { pal.text_muted }, if can_fwd { 0.95 } else { 0.45 });

        let title_str = if !self.settings_search.trim().is_empty() {
            "Search Results"
        } else {
            self.settings_tab.title()
        };
        self.settings_canvas.draw_text_opaque(
            (bx_fwd + btn_sz + s(12.0)).round() as i32,
            0,
            (cw as f32 - (bx_fwd + btn_sz + s(130.0))).max(40.0).round() as i32,
            hdr_h,
            title_str,
            self.settings_fonts.heading,
            pal.text_primary,
            DT_LEFT | DT_VCENTER | DT_SINGLELINE,
        );

        // Window controls (min / max / close)
        let wctrl_w = s(38.0);
        let x_close = cw as f32 - wctrl_w;
        let x_max = x_close - wctrl_w;
        let x_min = x_max - wctrl_w;

        let idx_min = self.settings_hits.len();
        if self.settings_hover == Some(idx_min) {
            self.settings_canvas.fill_rect(x_min, 0.0, wctrl_w, hdr_h as f32 - 1.0, rgb(52, 52, 56), 1.0);
        }
        self.settings_canvas.line_aa(x_min + wctrl_w * 0.5 - s(5.5), hcy, x_min + wctrl_w * 0.5 + s(5.5), hcy, 1.3 * dpi, pal.text_primary, 0.9);
        self.settings_hits.push(HitRect::new(x_min, 0.0, wctrl_w, hdr_h as f32, HitKind::WinMin));

        let idx_max = self.settings_hits.len();
        if self.settings_hover == Some(idx_max) {
            self.settings_canvas.fill_rect(x_max, 0.0, wctrl_w, hdr_h as f32 - 1.0, rgb(52, 52, 56), 1.0);
        }
        self.settings_canvas.stroke_round_rect(x_max + wctrl_w * 0.5 - s(5.0), hcy - s(5.0), s(10.0), s(10.0), s(1.5), 1.2 * dpi, pal.text_primary, 0.9);
        self.settings_hits.push(HitRect::new(x_max, 0.0, wctrl_w, hdr_h as f32, HitKind::WinMax));

        let idx_cls = self.settings_hits.len();
        if self.settings_hover == Some(idx_cls) {
            self.settings_canvas.fill_rect(x_close, 0.0, wctrl_w, hdr_h as f32 - 1.0, DANGER_RED, 1.0);
        }
        self.settings_canvas.icon_clear(x_close + wctrl_w * 0.5, hcy, s(17.0), rgb(255, 255, 255), 0.95);
        self.settings_hits.push(HitRect::new(x_close, 0.0, wctrl_w, hdr_h as f32, HitKind::WinClose));

        // ---- Content Area Layout Helper ----
        let pad_c = s(22.0);
        let cx0 = sb_w as f32 + pad_c;
        let max_cw = (cw as f32 - sb_w as f32 - pad_c * 2.0).max(200.0).min(s(620.0));
        let top_y = hdr_h as f32;
        let view_h = (ch as f32 - top_y).max(60.0);
        let mut y = top_y + s(18.0) - self.settings_scroll;
        let prev_hit_start = self.settings_hits.len();

        let in_view = |ry: f32, rh: f32| ry + rh >= top_y - 4.0 && ry <= ch as f32 + 4.0;

        // Local closures cannot borrow self mutably cleanly across calls, so we draw using explicit fields
        let query_lc = self.settings_search.trim().to_ascii_lowercase();

        if !query_lc.is_empty() {
            let mut count = 0;
            for &(title, desc, tab) in SEARCH_INDEX {
                if title.to_ascii_lowercase().contains(&query_lc)
                    || desc.to_ascii_lowercase().contains(&query_lc)
                    || tab.title().to_ascii_lowercase().contains(&query_lc)
                {
                    let ch_card = s(56.0);
                    if in_view(y, ch_card) {
                        let idx = self.settings_hits.len();
                        let bg = if self.settings_hover == Some(idx) { rgb(50, 50, 54) } else { pal.card_bg };
                        self.settings_canvas.fill_round_rect(cx0, y, max_cw, ch_card, s(9.0), bg, 1.0);
                        self.settings_canvas.stroke_round_rect(cx0, y, max_cw, ch_card, s(9.0), 1.0, pal.card_border, 1.0);
                        self.settings_canvas.draw_text_opaque(
                            (cx0 + s(14.0)) as i32,
                            (y + s(9.0)) as i32,
                            (max_cw - s(110.0)) as i32,
                            s(20.0) as i32,
                            title,
                            self.settings_fonts.body_bold,
                            pal.text_primary,
                            DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS,
                        );
                        self.settings_canvas.draw_text_opaque(
                            (cx0 + s(14.0)) as i32,
                            (y + s(29.0)) as i32,
                            (max_cw - s(110.0)) as i32,
                            s(18.0) as i32,
                            desc,
                            self.settings_fonts.small,
                            pal.text_muted,
                            DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS,
                        );
                        self.settings_canvas.draw_text_opaque(
                            (cx0 + max_cw - s(115.0)) as i32,
                            y as i32,
                            s(100.0) as i32,
                            ch_card as i32,
                            tab.title(),
                            self.settings_fonts.small,
                            ACCENT_BLUE,
                            0x0002 | DT_VCENTER | DT_SINGLELINE,
                        );
                        self.settings_hits.push(HitRect::new(cx0, y, max_cw, ch_card, HitKind::SearchResult(tab)));
                    }
                    y += ch_card + s(8.0);
                    count += 1;
                }
            }
            if count == 0 {
                self.settings_canvas.draw_text_opaque(
                    cx0 as i32,
                    y as i32,
                    max_cw as i32,
                    s(32.0) as i32,
                    "No matching settings found.",
                    self.settings_fonts.body,
                    pal.text_muted,
                    DT_LEFT | DT_VCENTER | DT_SINGLELINE,
                );
                y += s(40.0);
            }
        } else {
            // Render active tab using clean helper lambdas bound to locals
            let accent = self.settings.accent_color;
            let row_h = s(44.0);
            let card_r = s(10.0);

            macro_rules! section_hdr {
                ($lbl:expr) => {
                    if in_view(y, s(24.0)) {
                        self.settings_canvas.draw_text_opaque(
                            (cx0 + s(4.0)) as i32,
                            y as i32,
                            max_cw as i32,
                            s(22.0) as i32,
                            $lbl,
                            self.settings_fonts.sub,
                            pal.text_muted,
                            DT_LEFT | DT_VCENTER | DT_SINGLELINE,
                        );
                    }
                    y += s(26.0);
                };
            }

            let is_glass_ui = self.settings.appearance_style == AppearanceStyle::LiquidGlass;
            macro_rules! card_bg {
                ($h:expr) => {{
                    let ch_c = $h;
                    if in_view(y, ch_c) {
                        if is_glass_ui {
                            self.settings_canvas.fill_liquid_glass_panel(
                                cx0,
                                y,
                                max_cw,
                                ch_c,
                                card_r,
                                dpi,
                                rgb(44, 46, 54),
                                0.88,
                                false,
                                self.settings.blur_intensity,
                                0.0,
                                accent,
                            );
                        } else {
                            self.settings_canvas.fill_round_rect(cx0, y, max_cw, ch_c, card_r, pal.card_bg, 1.0);
                            self.settings_canvas.stroke_round_rect(cx0, y, max_cw, ch_c, card_r, 1.0, pal.card_border, 1.0);
                        }
                    }
                    y
                }};
            }

            macro_rules! toggle_row {
                ($ry:expr, $title:expr, $sub:expr, $on:expr, $id:expr, $div:expr) => {{
                    if in_view($ry, row_h) {
                        self.settings_canvas.draw_text_opaque(
                            (cx0 + s(14.0)) as i32,
                            ($ry + if $sub.is_empty() { 0.0 } else { s(5.0) }) as i32,
                            (max_cw - s(78.0)) as i32,
                            (if $sub.is_empty() { row_h } else { s(20.0) }) as i32,
                            $title,
                            self.settings_fonts.body,
                            pal.text_primary,
                            DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS,
                        );
                        if !$sub.is_empty() {
                            self.settings_canvas.draw_text_opaque(
                                (cx0 + s(14.0)) as i32,
                                ($ry + s(23.0)) as i32,
                                (max_cw - s(78.0)) as i32,
                                s(16.0) as i32,
                                $sub,
                                self.settings_fonts.small,
                                pal.text_muted,
                                DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS,
                            );
                        }
                        self.settings_canvas.draw_toggle(cx0 + max_cw - s(54.0), $ry + (row_h - s(22.0)) * 0.5, s(40.0), s(22.0), $on, accent);
                        self.settings_hits.push(HitRect::new(cx0, $ry, max_cw, row_h, HitKind::Toggle($id)));
                        if $div {
                            self.settings_canvas.fill_rect(cx0 + s(14.0), $ry + row_h - 1.0, max_cw - s(28.0), 1.0, pal.divider, 1.0);
                        }
                    }
                }};
            }

            macro_rules! slider_row {
                ($ry:expr, $lbl:expr, $id:expr, $div:expr) => {{
                    if in_view($ry, row_h) {
                        let lbl_w = s(134.0).min(max_cw * 0.36);
                        let val_w = s(64.0);
                        let tr_x = cx0 + s(14.0) + lbl_w + s(8.0);
                        let tr_w = (max_cw - s(28.0) - lbl_w - val_w - s(20.0)).max(s(60.0));
                        let tr_y = $ry + row_h * 0.5;
                        let t = slider_norm(&self.settings, $id);
                        self.settings_canvas.draw_text_opaque(
                            (cx0 + s(14.0)) as i32,
                            $ry as i32,
                            lbl_w as i32,
                            row_h as i32,
                            $lbl,
                            self.settings_fonts.body,
                            pal.text_primary,
                            DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS,
                        );
                        self.settings_canvas.fill_round_rect(tr_x, tr_y - s(2.5), tr_w, s(5.0), s(2.5), pal.slider_track, 1.0);
                        if t > 0.005 {
                            self.settings_canvas.fill_round_rect(tr_x, tr_y - s(2.5), tr_w * t, s(5.0), s(2.5), accent, 1.0);
                        }
                        self.settings_canvas.fill_circle(tr_x + tr_w * t, tr_y, s(7.5), rgb(248, 248, 250), 1.0);
                        let vx = cx0 + max_cw - s(14.0) - val_w;
                        self.settings_canvas.fill_round_rect(vx, $ry + (row_h - s(24.0)) * 0.5, val_w, s(24.0), s(6.0), pal.input_bg, 1.0);
                        let rd = slider_readout(&self.settings, $id);
                        self.settings_canvas.draw_text_opaque(
                            vx as i32,
                            ($ry + (row_h - s(24.0)) * 0.5) as i32,
                            val_w as i32,
                            s(24.0) as i32,
                            &rd,
                            self.settings_fonts.small,
                            pal.text_primary,
                            DT_CENTER | DT_VCENTER | DT_SINGLELINE,
                        );
                        self.settings_hits.push(HitRect::slider(tr_x - s(8.0), $ry, tr_w + s(16.0), row_h, $id, tr_x, tr_w));
                        if $div {
                            self.settings_canvas.fill_rect(cx0 + s(14.0), $ry + row_h - 1.0, max_cw - s(28.0), 1.0, pal.divider, 1.0);
                        }
                    }
                }};
            }

            macro_rules! chip_btn {
                ($x:expr, $cy:expr, $w:expr, $h:expr, $lbl:expr, $sel:expr, $kind:expr) => {{
                    let idx = self.settings_hits.len();
                    let hov = self.settings_hover == Some(idx);
                    let bg = if $sel { accent } else if hov { pal.btn_sec_hover } else { pal.btn_sec_bg };
                    self.settings_canvas.fill_round_rect($x, $cy, $w, $h, s(7.0), bg, 1.0);
                    self.settings_canvas.draw_text_opaque(
                        $x as i32,
                        $cy as i32,
                        $w as i32,
                        $h as i32,
                        $lbl,
                        self.settings_fonts.small,
                        if $sel { rgb(255, 255, 255) } else { pal.text_primary },
                        DT_CENTER | DT_VCENTER | DT_SINGLELINE,
                    );
                    self.settings_hits.push(HitRect::new($x, $cy, $w, $h, $kind));
                }};
            }

            match self.settings_tab {
                SettingsTab::General => {
                    section_hdr!("Starter Setup, Theme & Accessibility");
                    let cy = card_bg!(row_h * 7.0);
                    if in_view(cy, row_h) {
                        self.settings_canvas.draw_text_opaque((cx0 + s(14.0)) as i32, (cy + s(5.0)) as i32, (max_cw - s(160.0)) as i32, s(20.0) as i32, "Interactive Starter Setup", self.settings_fonts.body_bold, pal.text_primary, DT_LEFT | DT_VCENTER | DT_SINGLELINE);
                        self.settings_canvas.draw_text_opaque((cx0 + s(14.0)) as i32, (cy + s(23.0)) as i32, (max_cw - s(160.0)) as i32, s(16.0) as i32, "Re-open the guided Dark/Light, HiDPI & Accessibility wizard", self.settings_fonts.small, pal.text_muted, DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS);
                        chip_btn!(cx0 + max_cw - s(148.0), cy + s(9.0), s(134.0), s(26.0), "Open Starter Setup", true, HitKind::Button(BtnId::OpenStarterMenu));
                        self.settings_canvas.fill_rect(cx0 + s(14.0), cy + row_h - 1.0, max_cw - s(28.0), 1.0, pal.divider, 1.0);
                    }
                    let ry_th = cy + row_h;
                    if in_view(ry_th, row_h) {
                        self.settings_canvas.draw_text_opaque((cx0 + s(14.0)) as i32, ry_th as i32, s(120.0) as i32, row_h as i32, "App theme", self.settings_fonts.body, pal.text_primary, DT_LEFT | DT_VCENTER | DT_SINGLELINE);
                        let tw_c = s(68.0);
                        let t_start = cx0 + max_cw - s(14.0) - (tw_c * 3.0 + s(6.0) * 2.0);
                        for (i, th) in UiTheme::ALL.iter().enumerate() {
                            chip_btn!(t_start + (tw_c + s(6.0)) * i as f32, ry_th + s(9.0), tw_c, s(26.0), th.label(), self.settings.ui_theme == *th, HitKind::SelectUiTheme(*th));
                        }
                        self.settings_canvas.fill_rect(cx0 + s(14.0), ry_th + row_h - 1.0, max_cw - s(28.0), 1.0, pal.divider, 1.0);
                    }
                    let ry_sc = cy + row_h * 2.0;
                    if in_view(ry_sc, row_h) {
                        self.settings_canvas.draw_text_opaque((cx0 + s(14.0)) as i32, ry_sc as i32, s(130.0) as i32, row_h as i32, "HiDPI UI scale", self.settings_fonts.body, pal.text_primary, DT_LEFT | DT_VCENTER | DT_SINGLELINE);
                        let scales = [(0.85f32, "85%"), (1.0, "100%"), (1.25, "125%"), (1.5, "150%"), (1.75, "175%")];
                        let sw_c = s(48.0);
                        let s_start = cx0 + max_cw - s(14.0) - (sw_c * 5.0 + s(5.0) * 4.0);
                        for (i, (val, lbl)) in scales.iter().enumerate() {
                            chip_btn!(s_start + (sw_c + s(5.0)) * i as f32, ry_sc + s(9.0), sw_c, s(26.0), lbl, (self.settings.ui_scale - *val).abs() < 0.04, HitKind::SetUiScale(*val));
                        }
                        self.settings_canvas.fill_rect(cx0 + s(14.0), ry_sc + row_h - 1.0, max_cw - s(28.0), 1.0, pal.divider, 1.0);
                    }
                    toggle_row!(cy + row_h * 3.0, "High contrast mode", "Stronger borders, solid backgrounds, and sharper text", self.settings.high_contrast, ToggleId::HighContrast, true);
                    toggle_row!(cy + row_h * 4.0, "Reduced motion", "Disable glows, bounces, icon motion, and typing animations", self.settings.reduced_motion, ToggleId::ReducedMotion, true);
                    toggle_row!(cy + row_h * 5.0, "Bold keyboard focus ring", "Thicker accent outline when the search pill is focused", self.settings.focus_ring_bold, ToggleId::BoldFocusRing, true);
                    toggle_row!(cy + row_h * 6.0, "Larger click targets", "Extra pill height and padding for mouse or touch input", self.settings.large_targets, ToggleId::LargeTargets, false);
                    y += row_h * 7.0 + s(18.0);

                    section_hdr!("Behavior");
                    let cy = card_bg!(row_h * 3.0);
                    toggle_row!(cy, "Clear search after submitting", "Empties the box once your browser opens", self.settings.clear_after_search, ToggleId::ClearAfterSearch, true);
                    toggle_row!(cy + row_h, "Refocus widget after search", "Keeps cursor ready for another query", self.settings.refocus_after_search, ToggleId::RefocusAfterSearch, true);
                    toggle_row!(cy + row_h * 2.0, "Open direct URLs", "Launch domains like github.com without searching", self.settings.open_direct_urls, ToggleId::OpenDirectUrls, false);
                    y += row_h * 3.0 + s(18.0);

                    section_hdr!("Startup & Performance");
                    let extra_msg_h = if self.settings_startup_msg.is_empty() { 0.0 } else { s(26.0) };
                    let cy = card_bg!(row_h * 7.0 + extra_msg_h);
                    toggle_row!(cy, "Launch with Windows", "Start Searchify automatically on login", self.settings.launch_at_login, ToggleId::LaunchAtLogin, true);
                    toggle_row!(cy + row_h, "Desktop shortcut", "Place a Searchify.lnk shortcut on your desktop", self.settings.desktop_shortcut, ToggleId::DesktopShortcut, true);
                    toggle_row!(cy + row_h * 2.0, "Fast startup", "Uses HKCU Run with zero Explorer delay", self.settings.fast_startup, ToggleId::FastStartup, true);
                    toggle_row!(cy + row_h * 3.0, "Launch before other apps (needs administrator access)", "Writes HKLM Run for earliest login start", self.settings.admin_startup_priority, ToggleId::AdminStartupPriority, true);
                    toggle_row!(cy + row_h * 4.0, "High process priority", "Use above-normal Windows CPU scheduling", self.settings.high_priority, ToggleId::HighPriority, true);
                    toggle_row!(cy + row_h * 5.0, "Sleep when idle", "Trim working set under 1 MB when unfocused", self.settings.sleep_when_idle, ToggleId::SleepWhenIdle, true);
                    slider_row!(cy + row_h * 6.0, "Idle sleep delay", SliderId::SleepAfterSecs, !self.settings_startup_msg.is_empty());
                    if !self.settings_startup_msg.is_empty() && in_view(cy + row_h * 7.0, extra_msg_h) {
                        self.settings_canvas.draw_text_opaque(
                            (cx0 + s(14.0)) as i32,
                            (cy + row_h * 7.0) as i32,
                            (max_cw - s(28.0)) as i32,
                            extra_msg_h as i32,
                            &self.settings_startup_msg,
                            self.settings_fonts.small,
                            if self.settings_startup_ok { rgb(68, 214, 114) } else { rgb(255, 168, 60) },
                            DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS,
                        );
                    }
                    y += row_h * 7.0 + extra_msg_h + s(18.0);

                    section_hdr!("Updates (kercix1/searchify)");
                    let phase = self.updater.phase();
                    let status_h = s(52.0);
                    let cy = card_bg!(row_h * 2.0 + status_h);
                    toggle_row!(cy, "Check for updates on launch", "Checks GitHub Releases silently (skipped in --portable)", self.settings.auto_update, ToggleId::AutoUpdate, true);
                    toggle_row!(cy + row_h, "Auto-download & install updates", "Uses native safe swap & version.txt updater", self.settings.auto_install_updates, ToggleId::AutoInstallUpdates, true);
                    let sy = cy + row_h * 2.0;
                    if in_view(sy, status_h) {
                        let status_txt = match &phase {
                            updater::UpdatePhase::Idle => {
                                if self.is_portable {
                                    format!("Portable: {}  ·  Source: {}", APP_VERSION_LABEL, DEFAULT_GITHUB_REPO)
                                } else {
                                    format!("Installed: {}  ·  Source: {}", APP_VERSION_LABEL, DEFAULT_GITHUB_REPO)
                                }
                            }
                            updater::UpdatePhase::Checking => "Checking GitHub Releases...".to_string(),
                            updater::UpdatePhase::UpToDate => format!("Up to date ({})", APP_VERSION_LABEL),
                            updater::UpdatePhase::Available { version, notes_summary, .. } => {
                                if notes_summary.is_empty() {
                                    format!("Update available: {}", version)
                                } else {
                                    format!("{} available · {}", version, notes_summary)
                                }
                            }
                            updater::UpdatePhase::Downloading { version } => format!("Downloading {}...", version),
                            updater::UpdatePhase::ReadyToApply { version, verified_sha256, .. } => {
                                if self.is_portable {
                                    format!("{} saved to Temp (portable mode).", version)
                                } else if verified_sha256.is_some() {
                                    format!("{} verified (SHA-256) and ready to install.", version)
                                } else {
                                    format!("{} downloaded (PE checked, no .sha256) and ready.", version)
                                }
                            }
                            updater::UpdatePhase::Error(e) => e.clone(),
                        };
                        self.settings_canvas.draw_text_opaque(
                            (cx0 + s(14.0)) as i32,
                            sy as i32,
                            (max_cw - s(230.0)).max(s(80.0)) as i32,
                            status_h as i32,
                            &status_txt,
                            self.settings_fonts.small,
                            pal.text_muted,
                            DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS,
                        );
                        let bh = s(28.0);
                        let by = sy + (status_h - bh) * 0.5;
                        match &phase {
                            updater::UpdatePhase::Available { .. } => {
                                chip_btn!(cx0 + max_cw - s(106.0), by, s(92.0), bh, "Download", true, HitKind::Button(BtnId::DownloadUpdate));
                                chip_btn!(cx0 + max_cw - s(198.0), by, s(86.0), bh, "Release", false, HitKind::Button(BtnId::OpenReleasePage));
                            }
                            updater::UpdatePhase::ReadyToApply { .. } if !self.is_portable => {
                                chip_btn!(cx0 + max_cw - s(134.0), by, s(120.0), bh, "Update & Restart", true, HitKind::Button(BtnId::ApplyUpdateNow));
                            }
                            _ => {
                                chip_btn!(cx0 + max_cw - s(106.0), by, s(92.0), bh, "Check Now", false, HitKind::Button(BtnId::CheckUpdatesNow));
                            }
                        }
                    }
                    y += row_h * 2.0 + status_h + s(24.0);
                }

                SettingsTab::SearchEngine => {
                    section_hdr!("Default Search Engine");
                    let eh = s(50.0);
                    let total_h = eh * SearchEngine::ALL.len() as f32;
                    let cy = card_bg!(total_h);
                    for (i, eng) in SearchEngine::ALL.iter().enumerate() {
                        let ry = cy + eh * i as f32;
                        if in_view(ry, eh) {
                            let sel = self.settings.engine == *eng;
                            self.settings_canvas.draw_radio(cx0 + s(22.0), ry + eh * 0.5, s(8.0), sel, accent);
                            self.settings_canvas.draw_text_opaque(
                                (cx0 + s(40.0)) as i32,
                                (ry + s(6.0)) as i32,
                                (max_cw - s(54.0)) as i32,
                                s(20.0) as i32,
                                eng.display_name(),
                                self.settings_fonts.body_bold,
                                pal.text_primary,
                                DT_LEFT | DT_VCENTER | DT_SINGLELINE,
                            );
                            self.settings_canvas.draw_text_opaque(
                                (cx0 + s(40.0)) as i32,
                                (ry + s(25.0)) as i32,
                                (max_cw - s(54.0)) as i32,
                                s(18.0) as i32,
                                eng.description(),
                                self.settings_fonts.small,
                                pal.text_muted,
                                DT_LEFT | DT_VCENTER | DT_SINGLELINE,
                            );
                            self.settings_hits.push(HitRect::new(cx0, ry, max_cw, eh, HitKind::SelectEngine(*eng)));
                            if i + 1 < SearchEngine::ALL.len() {
                                self.settings_canvas.fill_rect(cx0 + s(40.0), ry + eh - 1.0, max_cw - s(54.0), 1.0, pal.divider, 1.0);
                            }
                        }
                    }
                    y += total_h + s(16.0);

                    if self.settings.engine == SearchEngine::Custom {
                        section_hdr!("Custom Engine URL");
                        let cy = card_bg!(s(58.0));
                        let bx = cx0 + s(14.0);
                        let by = cy + s(14.0);
                        let bw = max_cw - s(28.0);
                        let bh = s(30.0);
                        if in_view(cy, s(58.0)) {
                            self.settings_canvas.fill_round_rect(bx, by, bw, bh, s(7.0), pal.input_bg, 1.0);
                            self.settings_canvas.stroke_round_rect(bx, by, bw, bh, s(7.0), 1.0, pal.input_border, 1.0);
                            if by >= top_y && by + bh <= ch as f32 {
                                url_edit_rect = Some(((bx + s(6.0)) as i32, (by + s(5.0)) as i32, (bw - s(12.0)) as i32, (bh - s(10.0)) as i32));
                            }
                        }
                        y += s(58.0) + s(16.0);
                    }

                    section_hdr!("Placeholder Label");
                    let extra = if self.settings.use_custom_label { s(52.0) } else { 0.0 };
                    let cy = card_bg!(row_h + extra);
                    toggle_row!(cy, "Use custom placeholder label", "Replaces the default engine hint text", self.settings.use_custom_label, ToggleId::UseCustomLabel, self.settings.use_custom_label);
                    if self.settings.use_custom_label && in_view(cy + row_h, extra) {
                        let bx = cx0 + s(14.0);
                        let by = cy + row_h + s(10.0);
                        let bw = max_cw - s(28.0);
                        let bh = s(30.0);
                        self.settings_canvas.fill_round_rect(bx, by, bw, bh, s(7.0), pal.input_bg, 1.0);
                        self.settings_canvas.stroke_round_rect(bx, by, bw, bh, s(7.0), 1.0, pal.input_border, 1.0);
                        if by >= top_y && by + bh <= ch as f32 {
                            label_edit_rect = Some(((bx + s(6.0)) as i32, (by + s(5.0)) as i32, (bw - s(12.0)) as i32, (bh - s(10.0)) as i32));
                        }
                    }
                    y += row_h + extra + s(18.0);

                    section_hdr!("Search Results (Optional)");
                    let sub_rows = if self.settings.search_results_enabled { 4.0 } else { 0.0 };
                    let sr_h = row_h * (1.0 + sub_rows);
                    let cy = card_bg!(sr_h);
                    toggle_row!(
                        cy,
                        "Enable inline search results",
                        "Off by default • lazy Windows Search (~0 KB when off)",
                        self.settings.search_results_enabled,
                        ToggleId::SearchResultsEnabled,
                        self.settings.search_results_enabled
                    );
                    if self.settings.search_results_enabled {
                        toggle_row!(
                            cy + row_h,
                            "Installed apps",
                            "Scan Start Menu shortcuts on demand (no background index)",
                            self.settings.results_apps,
                            ToggleId::ResultsApps,
                            true
                        );
                        toggle_row!(
                            cy + row_h * 2.0,
                            "Files and folders",
                            "Windows Search API with lightweight folder fallback",
                            self.settings.results_files,
                            ToggleId::ResultsFiles,
                            true
                        );
                        toggle_row!(
                            cy + row_h * 3.0,
                            "Windows settings",
                            "Built-in ms-settings pages and Device Manager",
                            self.settings.results_settings,
                            ToggleId::ResultsSettings,
                            true
                        );
                        toggle_row!(
                            cy + row_h * 4.0,
                            "Web suggestions",
                            "DuckDuckGo autocomplete over native WinHTTP",
                            self.settings.results_web,
                            ToggleId::ResultsWeb,
                            false
                        );
                    }
                    y += sr_h + s(18.0);

                    section_hdr!("Quick Calculator");
                    let calc_cy = card_bg!(row_h);
                    toggle_row!(
                        calc_cy,
                        "Quick calculator",
                        "Live inline math · Enter copies result (zero work when off)",
                        self.settings.calc_enabled,
                        ToggleId::CalcEnabled,
                        false
                    );
                    y += row_h + s(24.0);
                }

                SettingsTab::Appearance => {
                    // Live widget preview (shows ambient wallpaper depth when Liquid Glass or blur is ON)
                    let prev_h = s(96.0);
                    let py_card = card_bg!(prev_h);
                    if in_view(py_card, prev_h) {
                        self.draw_settings_preview(cx0, py_card, max_cw, prev_h, false);
                    }
                    y += prev_h + s(18.0);

                    section_hdr!("Appearance Style");
                    let st_h = s(54.0);
                    let cy = card_bg!(st_h);
                    if in_view(cy, st_h) {
                        let gap = s(8.0);
                        let cw_s = (max_cw - s(28.0) - gap) * 0.5;
                        let bh = s(32.0);
                        let by = cy + (st_h - bh) * 0.5;
                        for (i, st) in AppearanceStyle::ALL.iter().enumerate() {
                            chip_btn!(
                                cx0 + s(14.0) + (cw_s + gap) * i as f32,
                                by,
                                cw_s,
                                bh,
                                st.label(),
                                self.settings.appearance_style == *st,
                                HitKind::SelectAppearance(*st)
                            );
                        }
                    }
                    y += st_h + s(16.0);

                    section_hdr!("Background Blur");
                    let cy = card_bg!(row_h * 2.0);
                    toggle_row!(
                        cy,
                        "Background blur",
                        "Independent GPU-compositor blur via Windows DWM",
                        self.settings.blur_enabled,
                        ToggleId::BlurEnabled,
                        true
                    );
                    if in_view(cy + row_h, row_h) {
                        let ry = cy + row_h;
                        let on = self.settings.blur_enabled;
                        let lbl_w = s(134.0).min(max_cw * 0.36);
                        let val_w = s(64.0);
                        let tr_x = cx0 + s(14.0) + lbl_w + s(8.0);
                        let tr_w = (max_cw - s(28.0) - lbl_w - val_w - s(20.0)).max(s(60.0));
                        let tr_y = ry + row_h * 0.5;
                        let t = slider_norm(&self.settings, SliderId::BlurIntensity);
                        self.settings_canvas.draw_text_opaque(
                            (cx0 + s(14.0)) as i32,
                            ry as i32,
                            lbl_w as i32,
                            row_h as i32,
                            "Blur intensity",
                            self.settings_fonts.body,
                            if on { pal.text_primary } else { rgb(104, 104, 110) },
                            DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS,
                        );
                        self.settings_canvas.fill_round_rect(
                            tr_x,
                            tr_y - s(2.5),
                            tr_w,
                            s(5.0),
                            s(2.5),
                            if on { rgb(64, 64, 68) } else { rgb(50, 50, 54) },
                            1.0,
                        );
                        if t > 0.005 {
                            self.settings_canvas.fill_round_rect(
                                tr_x,
                                tr_y - s(2.5),
                                tr_w * t,
                                s(5.0),
                                s(2.5),
                                if on { accent } else { rgb(78, 78, 84) },
                                1.0,
                            );
                        }
                        self.settings_canvas.fill_circle(
                            tr_x + tr_w * t,
                            tr_y,
                            s(7.5),
                            if on { rgb(248, 248, 250) } else { rgb(118, 118, 124) },
                            1.0,
                        );
                        let vx = cx0 + max_cw - s(14.0) - val_w;
                        self.settings_canvas.fill_round_rect(vx, ry + (row_h - s(24.0)) * 0.5, val_w, s(24.0), s(6.0), pal.input_bg, 1.0);
                        let rd = slider_readout(&self.settings, SliderId::BlurIntensity);
                        self.settings_canvas.draw_text_opaque(
                            vx as i32,
                            (ry + (row_h - s(24.0)) * 0.5) as i32,
                            val_w as i32,
                            s(24.0) as i32,
                            &rd,
                            self.settings_fonts.small,
                            if on { pal.text_primary } else { rgb(104, 104, 110) },
                            DT_CENTER | DT_VCENTER | DT_SINGLELINE,
                        );
                        if on {
                            self.settings_hits.push(HitRect::slider(tr_x - s(8.0), ry, tr_w + s(16.0), row_h, SliderId::BlurIntensity, tr_x, tr_w));
                        }
                    }
                    y += row_h * 2.0 + s(16.0);

                    section_hdr!("Theme Preset");
                    let tp_h = s(52.0);
                    let cy = card_bg!(tp_h);
                    if in_view(cy, tp_h) {
                        let gap = s(6.0);
                        let cw_b = (max_cw - s(28.0) - gap * 4.0) / 5.0;
                        let bh = s(30.0);
                        let by = cy + (tp_h - bh) * 0.5;
                        for (i, preset) in ThemePreset::ALL.iter().enumerate() {
                            let short = match preset {
                                ThemePreset::DarkCharcoal => "Charcoal",
                                ThemePreset::MidnightOled => "OLED",
                                ThemePreset::FrostedSlate => "Slate",
                                ThemePreset::Light => "Light",
                                ThemePreset::Custom => "Custom",
                            };
                            chip_btn!(cx0 + s(14.0) + (cw_b + gap) * i as f32, by, cw_b, bh, short, self.settings.theme_preset == *preset, HitKind::SelectTheme(*preset));
                        }
                    }
                    y += tp_h + s(16.0);

                    if self.settings.theme_preset == ThemePreset::Custom {
                        section_hdr!("Custom Colors");
                        let cy = card_bg!(row_h * 4.0);
                        let color_rows = [
                            ("Background", self.settings.custom_bg, ColorId::CustomBg),
                            ("Text color", self.settings.custom_text, ColorId::CustomText),
                            ("Placeholder hint", self.settings.custom_hint, ColorId::CustomHint),
                            ("Border color", self.settings.custom_border, ColorId::CustomBorder),
                        ];
                        for (i, (lbl, col, cid)) in color_rows.iter().enumerate() {
                            let ry = cy + row_h * i as f32;
                            if in_view(ry, row_h) {
                                self.settings_canvas.draw_text_opaque((cx0 + s(14.0)) as i32, ry as i32, (max_cw - s(140.0)) as i32, row_h as i32, lbl, self.settings_fonts.body, pal.text_primary, DT_LEFT | DT_VCENTER | DT_SINGLELINE);
                                self.settings_canvas.fill_round_rect(cx0 + max_cw - s(106.0), ry + s(10.0), s(26.0), s(24.0), s(6.0), *col, 1.0);
                                self.settings_canvas.stroke_round_rect(cx0 + max_cw - s(106.0), ry + s(10.0), s(26.0), s(24.0), s(6.0), 1.0, pal.card_border, 1.0);
                                chip_btn!(cx0 + max_cw - s(72.0), ry + s(9.0), s(58.0), s(26.0), "Pick...", false, HitKind::PickColor(*cid));
                                if i + 1 < 4 {
                                    self.settings_canvas.fill_rect(cx0 + s(14.0), ry + row_h - 1.0, max_cw - s(28.0), 1.0, pal.divider, 1.0);
                                }
                            }
                        }
                        y += row_h * 4.0 + s(16.0);
                    }

                    section_hdr!("Accent & Icons");
                    let cy = card_bg!(row_h * 2.0);
                    if in_view(cy, row_h) {
                        self.settings_canvas.draw_text_opaque((cx0 + s(14.0)) as i32, cy as i32, s(120.0) as i32, row_h as i32, "Accent color", self.settings_fonts.body, pal.text_primary, DT_LEFT | DT_VCENTER | DT_SINGLELINE);
                        let sw_start = cx0 + max_cw - s(14.0) - s(64.0) - (ACCENT_SWATCHES.len() as f32 * s(24.0));
                        for (i, &sc) in ACCENT_SWATCHES.iter().enumerate() {
                            let sx = sw_start + i as f32 * s(24.0);
                            let sy_c = cy + row_h * 0.5;
                            self.settings_canvas.fill_circle(sx, sy_c, s(8.0), sc, 1.0);
                            if self.settings.accent_color == sc {
                                self.settings_canvas.stroke_circle(sx, sy_c, s(10.5), 1.5, rgb(255, 255, 255), 0.9);
                            }
                            self.settings_hits.push(HitRect::new(sx - s(10.0), sy_c - s(10.0), s(20.0), s(20.0), HitKind::SetAccentSwatch(sc)));
                        }
                        chip_btn!(cx0 + max_cw - s(70.0), cy + s(9.0), s(56.0), s(26.0), "Pick...", false, HitKind::PickColor(ColorId::Accent));
                        self.settings_canvas.fill_rect(cx0 + s(14.0), cy + row_h - 1.0, max_cw - s(28.0), 1.0, pal.divider, 1.0);
                    }
                    toggle_row!(cy + row_h, "Tint icons with accent color", "", self.settings.tint_icons_accent, ToggleId::TintIconsAccent, false);
                    y += row_h * 2.0 + s(16.0);

                    section_hdr!("Typography & Controls");
                    let cy = card_bg!(row_h * 6.0);
                    if in_view(cy, row_h) {
                        self.settings_canvas.draw_text_opaque((cx0 + s(14.0)) as i32, cy as i32, s(130.0) as i32, row_h as i32, "Font family", self.settings_fonts.body, pal.text_primary, DT_LEFT | DT_VCENTER | DT_SINGLELINE);
                        chip_btn!(cx0 + max_cw - s(142.0), cy + s(9.0), s(60.0), s(26.0), "Sans", self.settings.font_choice == FontChoice::Sans, HitKind::SelectFont(FontChoice::Sans));
                        chip_btn!(cx0 + max_cw - s(74.0), cy + s(9.0), s(60.0), s(26.0), "Mono", self.settings.font_choice == FontChoice::Mono, HitKind::SelectFont(FontChoice::Mono));
                        self.settings_canvas.fill_rect(cx0 + s(14.0), cy + row_h - 1.0, max_cw - s(28.0), 1.0, pal.divider, 1.0);
                    }
                    if in_view(cy + row_h, row_h) {
                        let ry = cy + row_h;
                        self.settings_canvas.draw_text_opaque((cx0 + s(14.0)) as i32, ry as i32, s(130.0) as i32, row_h as i32, "Placeholder align", self.settings_fonts.body, pal.text_primary, DT_LEFT | DT_VCENTER | DT_SINGLELINE);
                        chip_btn!(cx0 + max_cw - s(142.0), ry + s(9.0), s(60.0), s(26.0), "Left", self.settings.text_align == TextAlign::Left, HitKind::SelectAlign(TextAlign::Left));
                        chip_btn!(cx0 + max_cw - s(74.0), ry + s(9.0), s(60.0), s(26.0), "Center", self.settings.text_align == TextAlign::Center, HitKind::SelectAlign(TextAlign::Center));
                        self.settings_canvas.fill_rect(cx0 + s(14.0), ry + row_h - 1.0, max_cw - s(28.0), 1.0, pal.divider, 1.0);
                    }
                    toggle_row!(cy + row_h * 2.0, "Show search icon", "", self.settings.show_search_icon, ToggleId::ShowSearchIcon, true);
                    toggle_row!(cy + row_h * 3.0, "Show submit arrow", "", self.settings.show_submit_arrow, ToggleId::ShowSubmitArrow, true);
                    toggle_row!(cy + row_h * 4.0, "Show clear button (X)", "", self.settings.show_clear_button, ToggleId::ShowClearBtn, true);
                    toggle_row!(cy + row_h * 5.0, "Show Enter key badge", "", self.settings.show_enter_hint, ToggleId::ShowEnterHint, false);
                    y += row_h * 6.0 + s(16.0);

                    section_hdr!("Dimensions & Surface");
                    let cy = card_bg!(row_h * 9.0);
                    slider_row!(cy, "Opacity", SliderId::Opacity, true);
                    slider_row!(cy + row_h, "Idle opacity", SliderId::IdleOpacity, true);
                    slider_row!(cy + row_h * 2.0, "Width", SliderId::Width, true);
                    slider_row!(cy + row_h * 3.0, "Height", SliderId::Height, true);
                    slider_row!(cy + row_h * 4.0, "Corner radius", SliderId::CornerRadius, true);
                    slider_row!(cy + row_h * 5.0, "Font size", SliderId::FontSize, true);
                    slider_row!(cy + row_h * 6.0, "Padding X", SliderId::PaddingX, true);
                    toggle_row!(cy + row_h * 7.0, "Show outer border", "", self.settings.show_border, ToggleId::ShowBorder, true);
                    slider_row!(cy + row_h * 8.0, "Border width", SliderId::BorderWidth, false);
                    y += row_h * 9.0 + s(24.0);
                }

                SettingsTab::Animations => {
                    let prev_h = s(126.0);
                    let py_card = card_bg!(prev_h);
                    if in_view(py_card, prev_h) {
                        self.draw_settings_preview(cx0, py_card, max_cw, prev_h - s(36.0), true);
                        let by = py_card + prev_h - s(36.0);
                        chip_btn!(cx0 + max_cw * 0.5 - s(106.0), by, s(100.0), s(26.0), "Test Bounce", false, HitKind::Button(BtnId::TestBounce));
                        chip_btn!(cx0 + max_cw * 0.5 + s(6.0), by, s(100.0), s(26.0), "Test Typing", true, HitKind::Button(BtnId::TestTyping));
                    }
                    y += prev_h + s(18.0);

                    section_hdr!("Widget Motion");
                    let cy = card_bg!(row_h * 7.0);
                    toggle_row!(cy, "Enable animations", "Smooth hover, focus, and submit transitions", self.settings.animations_enabled, ToggleId::AnimationsEnabled, true);
                    if in_view(cy + row_h, row_h) {
                        let ry = cy + row_h;
                        self.settings_canvas.draw_text_opaque((cx0 + s(14.0)) as i32, ry as i32, s(120.0) as i32, row_h as i32, "Style", self.settings_fonts.body, pal.text_primary, DT_LEFT | DT_VCENTER | DT_SINGLELINE);
                        let gap = s(6.0);
                        let cw_b = s(62.0);
                        let start_x = cx0 + max_cw - s(14.0) - cw_b * 4.0 - gap * 3.0;
                        for (i, st) in AnimStyle::ALL.iter().enumerate() {
                            chip_btn!(start_x + (cw_b + gap) * i as f32, ry + s(9.0), cw_b, s(26.0), st.label(), self.settings.anim_style == *st, HitKind::SelectAnimStyle(*st));
                        }
                        self.settings_canvas.fill_rect(cx0 + s(14.0), ry + row_h - 1.0, max_cw - s(28.0), 1.0, pal.divider, 1.0);
                    }
                    slider_row!(cy + row_h * 2.0, "Animation speed", SliderId::AnimSpeed, true);
                    toggle_row!(cy + row_h * 3.0, "Hover glow", "", self.settings.hover_glow, ToggleId::HoverGlow, true);
                    toggle_row!(cy + row_h * 4.0, "Focus glow", "", self.settings.focus_glow, ToggleId::FocusGlow, true);
                    toggle_row!(cy + row_h * 5.0, "Submit bounce", "", self.settings.submit_bounce, ToggleId::SubmitBounce, true);
                    toggle_row!(cy + row_h * 6.0, "Icon animations", "", self.settings.icon_animations, ToggleId::IconAnimations, false);
                    y += row_h * 7.0 + s(18.0);

                    section_hdr!("Typing Effects");
                    let cy = card_bg!(row_h * 6.0);
                    toggle_row!(
                        cy,
                        "Enable typing animation",
                        "(may increase CPU and RAM usage in use)",
                        self.settings.typing_anim_enabled,
                        ToggleId::TypingAnimEnabled,
                        true
                    );
                    if in_view(cy + row_h, row_h) {
                        let ry = cy + row_h;
                        self.settings_canvas.draw_text_opaque((cx0 + s(14.0)) as i32, ry as i32, s(96.0) as i32, row_h as i32, "Effect style", self.settings_fonts.body, pal.text_primary, DT_LEFT | DT_VCENTER | DT_SINGLELINE);
                        let gap = s(5.0);
                        let cw_b = ((max_cw - s(130.0) - gap * 3.0) / 4.0).max(s(54.0));
                        let start_x = cx0 + max_cw - s(14.0) - cw_b * 4.0 - gap * 3.0;
                        for (i, ts) in TypingAnimStyle::ALL.iter().enumerate() {
                            let lbl = match ts {
                                TypingAnimStyle::WavePulse => "Wave",
                                TypingAnimStyle::KeystrokeSpark => "Spark",
                                TypingAnimStyle::SmoothCaret => "Caret",
                                TypingAnimStyle::Combined => "Combined",
                            };
                            chip_btn!(start_x + (cw_b + gap) * i as f32, ry + s(9.0), cw_b, s(26.0), lbl, self.settings.typing_anim_style == *ts, HitKind::SelectTypingStyle(*ts));
                        }
                        self.settings_canvas.fill_rect(cx0 + s(14.0), ry + row_h - 1.0, max_cw - s(28.0), 1.0, pal.divider, 1.0);
                    }
                    if in_view(cy + row_h * 2.0, row_h) {
                        let ry = cy + row_h * 2.0;
                        self.settings_canvas.draw_text_opaque((cx0 + s(14.0)) as i32, ry as i32, s(110.0) as i32, row_h as i32, "Bar position", self.settings_fonts.body, pal.text_primary, DT_LEFT | DT_VCENTER | DT_SINGLELINE);
                        let gap = s(6.0);
                        let cw_b = s(70.0);
                        let start_x = cx0 + max_cw - s(14.0) - cw_b * 3.0 - gap * 2.0;
                        for (i, tp) in TypingBarPos::ALL.iter().enumerate() {
                            chip_btn!(start_x + (cw_b + gap) * i as f32, ry + s(9.0), cw_b, s(26.0), tp.label(), self.settings.typing_bar_pos == *tp, HitKind::SelectTypingPos(*tp));
                        }
                        self.settings_canvas.fill_rect(cx0 + s(14.0), ry + row_h - 1.0, max_cw - s(28.0), 1.0, pal.divider, 1.0);
                    }
                    if in_view(cy + row_h * 3.0, row_h) {
                        let ry = cy + row_h * 3.0;
                        self.settings_canvas.draw_text_opaque((cx0 + s(14.0)) as i32, ry as i32, s(120.0) as i32, row_h as i32, "Effect color", self.settings_fonts.body, pal.text_primary, DT_LEFT | DT_VCENTER | DT_SINGLELINE);
                        let sw_start = cx0 + max_cw - s(14.0) - s(64.0) - (ACCENT_SWATCHES.len() as f32 * s(24.0));
                        for (i, &sc) in ACCENT_SWATCHES.iter().enumerate() {
                            let sx = sw_start + i as f32 * s(24.0);
                            let sy_c = ry + row_h * 0.5;
                            self.settings_canvas.fill_circle(sx, sy_c, s(8.0), sc, 1.0);
                            if self.settings.typing_anim_color == sc {
                                self.settings_canvas.stroke_circle(sx, sy_c, s(10.5), 1.5, rgb(255, 255, 255), 0.9);
                            }
                            self.settings_hits.push(HitRect::new(sx - s(10.0), sy_c - s(10.0), s(20.0), s(20.0), HitKind::SetTypingSwatch(sc)));
                        }
                        chip_btn!(cx0 + max_cw - s(70.0), ry + s(9.0), s(56.0), s(26.0), "Pick...", false, HitKind::PickColor(ColorId::TypingAccent));
                        self.settings_canvas.fill_rect(cx0 + s(14.0), ry + row_h - 1.0, max_cw - s(28.0), 1.0, pal.divider, 1.0);
                    }
                    slider_row!(cy + row_h * 4.0, "Bar thickness", SliderId::TypingThickness, true);
                    slider_row!(cy + row_h * 5.0, "Glow intensity", SliderId::TypingGlow, false);
                    y += row_h * 6.0 + s(24.0);
                }

                SettingsTab::Position => {
                    section_hdr!("Global Hotkey");
                    let hk_hdr_h = s(58.0);
                    let hk_row_h = s(46.0);
                    let hk_body_h = if self.settings.hotkey_enabled {
                        hk_hdr_h + hk_row_h * hotkey::PRESETS.len() as f32
                    } else {
                        0.0
                    };
                    let hk_total_h = row_h + hk_body_h;
                    let hk_cy = card_bg!(hk_total_h);
                    toggle_row!(
                        hk_cy,
                        "Global hotkey",
                        "Enable system-wide summon shortcut (tray & desktop click still work)",
                        self.settings.hotkey_enabled,
                        ToggleId::HotkeyEnabled,
                        self.settings.hotkey_enabled
                    );
                    if self.settings.hotkey_enabled {
                        let htop = hk_cy + row_h;
                        if in_view(htop, hk_hdr_h) {
                            let hk_sub = if !self.hotkey_conflict_msg.is_empty() {
                                format!("Unavailable: {}", self.hotkey_conflict_msg)
                            } else if self.hotkey_capturing {
                                "Press any shortcut now (Esc to cancel · Caps Lock allowed)".to_string()
                            } else {
                                "Global summon · raises pill topmost, focuses & selects text".to_string()
                            };
                            let hk_sub_col = if !self.hotkey_conflict_msg.is_empty() {
                                rgb(255, 190, 92)
                            } else if self.hotkey_capturing {
                                accent
                            } else {
                                pal.text_muted
                            };
                            self.settings_canvas.draw_text_opaque(
                                (cx0 + s(14.0)) as i32,
                                (htop + s(8.0)) as i32,
                                (max_cw - s(274.0)).max(80.0) as i32,
                                s(20.0) as i32,
                                "Summon shortcut",
                                self.settings_fonts.body_bold,
                                pal.text_primary,
                                DT_LEFT | DT_VCENTER | DT_SINGLELINE,
                            );
                            self.settings_canvas.draw_text_opaque(
                                (cx0 + s(14.0)) as i32,
                                (htop + s(29.0)) as i32,
                                (max_cw - s(274.0)).max(80.0) as i32,
                                s(18.0) as i32,
                                &hk_sub,
                                self.settings_fonts.small,
                                hk_sub_col,
                                DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS,
                            );
                            let cap_lbl = if self.hotkey_capturing {
                                "Press keys...".to_string()
                            } else {
                                self.hotkey_active.format_display()
                            };
                            let cap_w = s(134.0);
                            let rst_w = s(112.0);
                            let gap = s(8.0);
                            let rst_x = cx0 + max_cw - s(14.0) - rst_w;
                            let cap_x = rst_x - gap - cap_w;
                            let by = htop + s(15.0);
                            chip_btn!(cap_x, by, cap_w, s(28.0), &cap_lbl, self.hotkey_capturing, HitKind::Button(BtnId::CaptureHotkey));
                            chip_btn!(rst_x, by, rst_w, s(28.0), "Reset to default", false, HitKind::Button(BtnId::ResetHotkey));
                            self.settings_canvas.fill_rect(cx0 + s(14.0), htop + hk_hdr_h - 1.0, max_cw - s(28.0), 1.0, pal.divider, 1.0);
                        }
                        let active_cfg = self.hotkey_active.format_config();
                        for (i, preset) in hotkey::PRESETS.iter().enumerate() {
                            let ry = htop + hk_hdr_h + hk_row_h * i as f32;
                            if in_view(ry, hk_row_h) {
                                let sel = active_cfg.eq_ignore_ascii_case(preset.combo_str);
                                self.settings_canvas.draw_radio(cx0 + s(22.0), ry + hk_row_h * 0.5, s(7.5), sel, accent);
                                self.settings_canvas.draw_text_opaque(
                                    (cx0 + s(40.0)) as i32,
                                    (ry + s(5.0)) as i32,
                                    (max_cw - s(54.0)) as i32,
                                    s(19.0) as i32,
                                    preset.label,
                                    self.settings_fonts.body_bold,
                                    pal.text_primary,
                                    DT_LEFT | DT_VCENTER | DT_SINGLELINE,
                                );
                                let note_col = if preset.is_warning { rgb(255, 190, 92) } else { pal.text_muted };
                                self.settings_canvas.draw_text_opaque(
                                    (cx0 + s(40.0)) as i32,
                                    (ry + s(23.0)) as i32,
                                    (max_cw - s(54.0)) as i32,
                                    s(17.0) as i32,
                                    preset.note,
                                    self.settings_fonts.small,
                                    note_col,
                                    DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS,
                                );
                                self.settings_hits.push(HitRect::new(cx0, ry, max_cw, hk_row_h, HitKind::SelectHotkeyPreset(i)));
                                if i + 1 < hotkey::PRESETS.len() {
                                    self.settings_canvas.fill_rect(cx0 + s(40.0), ry + hk_row_h - 1.0, max_cw - s(54.0), 1.0, pal.divider, 1.0);
                                }
                            }
                        }
                    }
                    y += hk_total_h + s(16.0);

                    section_hdr!("Window Layer");
                    let lh = s(50.0);
                    let total_h = lh * 3.0;
                    let cy = card_bg!(total_h);
                    for (i, layer) in WindowLayer::ALL.iter().enumerate() {
                        let ry = cy + lh * i as f32;
                        if in_view(ry, lh) {
                            let sel = self.settings.window_layer == *layer;
                            self.settings_canvas.draw_radio(cx0 + s(22.0), ry + lh * 0.5, s(8.0), sel, accent);
                            self.settings_canvas.draw_text_opaque((cx0 + s(40.0)) as i32, (ry + s(6.0)) as i32, (max_cw - s(54.0)) as i32, s(20.0) as i32, layer.label(), self.settings_fonts.body_bold, pal.text_primary, DT_LEFT | DT_VCENTER | DT_SINGLELINE);
                            self.settings_canvas.draw_text_opaque((cx0 + s(40.0)) as i32, (ry + s(25.0)) as i32, (max_cw - s(54.0)) as i32, s(18.0) as i32, layer.description(), self.settings_fonts.small, pal.text_muted, DT_LEFT | DT_VCENTER | DT_SINGLELINE);
                            self.settings_hits.push(HitRect::new(cx0, ry, max_cw, lh, HitKind::SelectLayer(*layer)));
                            if i + 1 < 3 {
                                self.settings_canvas.fill_rect(cx0 + s(40.0), ry + lh - 1.0, max_cw - s(54.0), 1.0, pal.divider, 1.0);
                            }
                        }
                    }
                    y += total_h + s(16.0);

                    section_hdr!("Window Behavior");
                    let cy = card_bg!(row_h * 4.0);
                    toggle_row!(cy, "Keep visible on Win+D", "Attaches widget to desktop host layer", self.settings.keep_visible_win_d, ToggleId::KeepVisibleWinD, true);
                    toggle_row!(cy + row_h, "Lock widget position", "Prevents accidental dragging", self.settings.locked, ToggleId::Locked, true);
                    toggle_row!(cy + row_h * 2.0, "Remember position", "Save coordinates across restarts", self.settings.remember_position, ToggleId::RememberPosition, true);
                    toggle_row!(cy + row_h * 3.0, "Show widget in taskbar", "", self.settings.show_in_taskbar, ToggleId::ShowInTaskbar, false);
                    y += row_h * 4.0 + s(16.0);

                    section_hdr!("Quick Placement");
                    let ph_card = s(92.0);
                    let cy = card_bg!(ph_card);
                    if in_view(cy, ph_card) {
                        let coord = format!("Current position: X = {}, Y = {} px", self.widget_pos_x, self.widget_pos_y);
                        self.settings_canvas.draw_text_opaque((cx0 + s(14.0)) as i32, (cy + s(6.0)) as i32, (max_cw - s(130.0)) as i32, s(30.0) as i32, &coord, self.settings_fonts.small, pal.text_muted, DT_LEFT | DT_VCENTER | DT_SINGLELINE);
                        chip_btn!(cx0 + max_cw - s(112.0), cy + s(10.0), s(98.0), s(26.0), "Save Current", true, HitKind::Button(BtnId::SaveCurrentPos));
                        let gap = s(6.0);
                        let bw = (max_cw - s(28.0) - gap * 4.0) / 5.0;
                        let by = cy + s(50.0);
                        chip_btn!(cx0 + s(14.0), by, bw, s(28.0), "Top Center", false, HitKind::Button(BtnId::SnapTopCenter));
                        chip_btn!(cx0 + s(14.0) + (bw + gap), by, bw, s(28.0), "Center", false, HitKind::Button(BtnId::SnapCenter));
                        chip_btn!(cx0 + s(14.0) + (bw + gap) * 2.0, by, bw, s(28.0), "Bottom", false, HitKind::Button(BtnId::SnapBottomCenter));
                        chip_btn!(cx0 + s(14.0) + (bw + gap) * 3.0, by, bw, s(28.0), "Top Left", false, HitKind::Button(BtnId::SnapTopLeft));
                        chip_btn!(cx0 + s(14.0) + (bw + gap) * 4.0, by, bw, s(28.0), "Top Right", false, HitKind::Button(BtnId::SnapTopRight));
                    }
                    y += ph_card + s(24.0);
                }

                SettingsTab::Advanced => {
                    section_hdr!("Backup & Restore");
                    let bk_h = s(64.0);
                    let cy = card_bg!(bk_h);
                    if in_view(cy, bk_h) {
                        let sub = if !self.settings_backup_msg.is_empty() {
                            self.settings_backup_msg.clone()
                        } else {
                            "Save your settings anywhere or restore a saved backup".to_string()
                        };
                        let sub_col = if !self.settings_backup_msg.is_empty() {
                            if self.settings_backup_ok { rgb(48, 209, 88) } else { rgb(255, 168, 60) }
                        } else {
                            pal.text_muted
                        };
                        self.settings_canvas.draw_text_opaque((cx0 + s(14.0)) as i32, (cy + s(10.0)) as i32, (max_cw - s(248.0)) as i32, s(20.0) as i32, "Settings Backup", self.settings_fonts.body_bold, pal.text_primary, DT_LEFT | DT_VCENTER | DT_SINGLELINE);
                        self.settings_canvas.draw_text_opaque((cx0 + s(14.0)) as i32, (cy + s(32.0)) as i32, (max_cw - s(248.0)) as i32, s(18.0) as i32, &sub, self.settings_fonts.small, sub_col, DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS);
                        chip_btn!(cx0 + max_cw - s(226.0), cy + s(18.0), s(100.0), s(28.0), "Save Backup", true, HitKind::Button(BtnId::SaveBackup));
                        chip_btn!(cx0 + max_cw - s(118.0), cy + s(18.0), s(104.0), s(28.0), "Restore...", false, HitKind::Button(BtnId::RestoreBackup));
                    }
                    y += bk_h + s(16.0);

                    section_hdr!("Settings Folder");
                    let cfg_h = s(54.0);
                    let cy = card_bg!(cfg_h);
                    if in_view(cy, cfg_h) {
                        let p = config_path().to_string_lossy().to_string();
                        self.settings_canvas.draw_text_opaque((cx0 + s(14.0)) as i32, (cy + s(7.0)) as i32, (max_cw - s(126.0)) as i32, s(19.0) as i32, "Open settings folder", self.settings_fonts.body_bold, pal.text_primary, DT_LEFT | DT_VCENTER | DT_SINGLELINE);
                        self.settings_canvas.draw_text_opaque((cx0 + s(14.0)) as i32, (cy + s(27.0)) as i32, (max_cw - s(126.0)) as i32, s(18.0) as i32, &p, self.settings_fonts.small, pal.text_muted, DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS);
                        chip_btn!(cx0 + max_cw - s(106.0), cy + s(13.0), s(92.0), s(28.0), "Open Folder", false, HitKind::Button(BtnId::OpenConfigFolder));
                    }
                    y += cfg_h + s(16.0);

                    section_hdr!("Maintenance");
                    let cy = card_bg!(row_h * 2.0);
                    if in_view(cy, row_h) {
                        self.settings_canvas.draw_text_opaque((cx0 + s(14.0)) as i32, cy as i32, (max_cw - s(140.0)) as i32, row_h as i32, "Move search bar back to default corner", self.settings_fonts.body, pal.text_primary, DT_LEFT | DT_VCENTER | DT_SINGLELINE);
                        chip_btn!(cx0 + max_cw - s(120.0), cy + s(9.0), s(106.0), s(26.0), "Reset Position", false, HitKind::Button(BtnId::ResetPosition));
                        self.settings_canvas.fill_rect(cx0 + s(14.0), cy + row_h - 1.0, max_cw - s(28.0), 1.0, pal.divider, 1.0);
                    }
                    if in_view(cy + row_h, row_h) {
                        let ry = cy + row_h;
                        self.settings_canvas.draw_text_opaque((cx0 + s(14.0)) as i32, ry as i32, (max_cw - s(150.0)) as i32, row_h as i32, "Restore defaults (keeps startup & updates)", self.settings_fonts.body, pal.text_primary, DT_LEFT | DT_VCENTER | DT_SINGLELINE);
                        let lbl = if self.settings_reset_confirm { "Confirm Reset" } else { "Reset Defaults" };
                        let col_bg = if self.settings_reset_confirm { DANGER_RED } else { pal.btn_sec_bg };
                        let idx = self.settings_hits.len();
                        let bg = if !self.settings_reset_confirm && self.settings_hover == Some(idx) { pal.btn_sec_hover } else { col_bg };
                        self.settings_canvas.fill_round_rect(cx0 + max_cw - s(120.0), ry + s(9.0), s(106.0), s(26.0), s(7.0), bg, 1.0);
                        self.settings_canvas.draw_text_opaque((cx0 + max_cw - s(120.0)) as i32, (ry + s(9.0)) as i32, s(106.0) as i32, s(26.0) as i32, lbl, self.settings_fonts.small, rgb(255, 255, 255), DT_CENTER | DT_VCENTER | DT_SINGLELINE);
                        self.settings_hits.push(HitRect::new(cx0 + max_cw - s(120.0), ry + s(9.0), s(106.0), s(26.0), HitKind::Button(BtnId::ResetDefaults)));
                    }
                    y += row_h * 2.0 + s(16.0);

                    section_hdr!("Diagnostics & Bug Report");
                    let dg_h = s(58.0);
                    let cy = card_bg!(dg_h);
                    if in_view(cy, dg_h) {
                        let sub = if !self.settings_diag_msg.is_empty() {
                            self.settings_diag_msg.clone()
                        } else if self.cfg_hot_reload_warn > 0 {
                            format!("OS/DWM/HWND snapshot · {} config warning(s) logged", self.cfg_hot_reload_warn)
                        } else {
                            "OS build, DPI, monitors, eff_blur, HWND & DWM state".to_string()
                        };
                        self.settings_canvas.draw_text_opaque((cx0 + s(14.0)) as i32, (cy + s(8.0)) as i32, (max_cw - s(144.0)) as i32, s(20.0) as i32, "Diagnostics & Bug Report", self.settings_fonts.body_bold, pal.text_primary, DT_LEFT | DT_VCENTER | DT_SINGLELINE);
                        self.settings_canvas.draw_text_opaque((cx0 + s(14.0)) as i32, (cy + s(29.0)) as i32, (max_cw - s(144.0)) as i32, s(18.0) as i32, &sub, self.settings_fonts.small, if !self.settings_diag_msg.is_empty() { rgb(48, 209, 88) } else { pal.text_muted }, DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS);
                        chip_btn!(cx0 + max_cw - s(126.0), cy + s(15.0), s(112.0), s(28.0), "Copy Diagnostics", false, HitKind::Button(BtnId::CopyDiagnostics));
                    }
                    y += dg_h + s(16.0);

                    section_hdr!("About");
                    let ab_h = s(76.0);
                    let cy = card_bg!(ab_h);
                    if in_view(cy, ab_h) {
                        self.settings_canvas.fill_circle(cx0 + s(32.0), cy + ab_h * 0.5, s(16.0), rgb(28, 28, 32), 1.0);
                        self.settings_canvas.stroke_circle(cx0 + s(32.0), cy + ab_h * 0.5, s(16.0), 1.2, rgb(76, 76, 84), 1.0);
                        self.settings_canvas.icon_search(cx0 + s(32.0), cy + ab_h * 0.5, s(17.0), rgb(236, 236, 240), 1.0);
                        self.settings_canvas.draw_text_opaque((cx0 + s(60.0)) as i32, (cy + s(14.0)) as i32, (max_cw - s(180.0)) as i32, s(24.0) as i32, &format!("{} {} ({})", APP_NAME, APP_VERSION_LABEL, APP_VERSION), self.settings_fonts.heading, pal.text_primary, DT_LEFT | DT_VCENTER | DT_SINGLELINE);
                        self.settings_canvas.draw_text_opaque((cx0 + s(60.0)) as i32, (cy + s(40.0)) as i32, (max_cw - s(180.0)) as i32, s(20.0) as i32, "Pure Win32 + SDF renderer · zero dependencies", self.settings_fonts.small, pal.text_muted, DT_LEFT | DT_VCENTER | DT_SINGLELINE);
                        chip_btn!(cx0 + max_cw - s(112.0), cy + s(24.0), s(98.0), s(28.0), "Open GitHub", false, HitKind::Button(BtnId::OpenGithubRepo));
                    }
                    y += ab_h + s(24.0);
                }
            }
        }

        // Clip overflow above header cleanly (repaint header strip background over scrolled edge)
        let _ = prev_hit_start;
        self.settings_canvas.fill_rect(sb_w as f32, 0.0, (cw - sb_w) as f32, hdr_h as f32 - 1.0, pal.content_bg, 1.0);
        // Re-draw header widgets on top so scrolled content never peeks into header
        {
            self.settings_canvas.fill_rect(sb_w as f32, hdr_h as f32 - 1.0, (cw - sb_w) as f32, 1.0, pal.divider, 1.0);
            let hdr_hit_hov = |hits: &[HitRect], target: HitKind, hov: Option<usize>| -> bool {
                hov.and_then(|i| hits.get(i)).map(|h| h.kind == target).unwrap_or(false)
            };
            if hdr_hit_hov(&self.settings_hits, HitKind::ToggleSidebar, self.settings_hover) {
                self.settings_canvas.fill_round_rect(hx, by_hdr, btn_sz, btn_sz, s(6.0), rgb(52, 52, 56), 1.0);
            }
            self.settings_canvas.icon_sidebar(hx + btn_sz * 0.5, hcy, s(15.0), pal.text_primary, 0.9);
            let can_back = self.settings_hist_idx > 0;
            if hdr_hit_hov(&self.settings_hits, HitKind::NavBack, self.settings_hover) {
                self.settings_canvas.fill_round_rect(bx_back, by_hdr, btn_sz, btn_sz, s(6.0), rgb(52, 52, 56), 1.0);
            }
            self.settings_canvas.icon_chevron(bx_back + btn_sz * 0.5, hcy, s(13.0), true, if can_back { pal.text_primary } else { pal.text_muted }, if can_back { 0.95 } else { 0.45 });
            let can_fwd = self.settings_hist_idx + 1 < self.settings_history.len();
            if hdr_hit_hov(&self.settings_hits, HitKind::NavForward, self.settings_hover) {
                self.settings_canvas.fill_round_rect(bx_fwd, by_hdr, btn_sz, btn_sz, s(6.0), rgb(52, 52, 56), 1.0);
            }
            self.settings_canvas.icon_chevron(bx_fwd + btn_sz * 0.5, hcy, s(13.0), false, if can_fwd { pal.text_primary } else { pal.text_muted }, if can_fwd { 0.95 } else { 0.45 });
            self.settings_canvas.draw_text_opaque(
                (bx_fwd + btn_sz + s(12.0)).round() as i32,
                0,
                (cw as f32 - (bx_fwd + btn_sz + s(130.0))).max(40.0).round() as i32,
                hdr_h,
                title_str,
                self.settings_fonts.heading,
                pal.text_primary,
                DT_LEFT | DT_VCENTER | DT_SINGLELINE,
            );
            if self.settings_hover == Some(idx_min) {
                self.settings_canvas.fill_rect(x_min, 0.0, wctrl_w, hdr_h as f32 - 1.0, rgb(52, 52, 56), 1.0);
            }
            self.settings_canvas.line_aa(x_min + wctrl_w * 0.5 - s(5.5), hcy, x_min + wctrl_w * 0.5 + s(5.5), hcy, 1.3 * dpi, pal.text_primary, 0.9);
            if self.settings_hover == Some(idx_max) {
                self.settings_canvas.fill_rect(x_max, 0.0, wctrl_w, hdr_h as f32 - 1.0, rgb(52, 52, 56), 1.0);
            }
            self.settings_canvas.stroke_round_rect(x_max + wctrl_w * 0.5 - s(5.0), hcy - s(5.0), s(10.0), s(10.0), s(1.5), 1.2 * dpi, pal.text_primary, 0.9);
            if self.settings_hover == Some(idx_cls) {
                self.settings_canvas.fill_rect(x_close, 0.0, wctrl_w, hdr_h as f32 - 1.0, DANGER_RED, 1.0);
            }
            self.settings_canvas.icon_clear(x_close + wctrl_w * 0.5, hcy, s(17.0), rgb(255, 255, 255), 0.95);
        }

        // Scrollbar math & subtle thumb
        let total_content_h = (y + self.settings_scroll - top_y).max(view_h);
        self.settings_max_scroll = (total_content_h - view_h).max(0.0);
        if self.settings_scroll > self.settings_max_scroll {
            self.settings_scroll = self.settings_max_scroll;
        }
        if self.settings_max_scroll > 2.0 {
            let track_h = view_h - s(12.0);
            let thumb_h = ((view_h / total_content_h) * track_h).clamp(s(28.0), track_h);
            let thumb_y = top_y + s(6.0) + (self.settings_scroll / self.settings_max_scroll) * (track_h - thumb_h);
            self.settings_canvas.fill_round_rect(cw as f32 - s(8.0), thumb_y, s(5.0), thumb_h, s(2.5), rgb(96, 96, 102), 0.72);
        }

        // Rail icon hover tooltip
        if let Some((tab, tx, ty)) = tip_tab {
            let tw = s(124.0);
            let th = s(26.0);
            self.settings_canvas.fill_round_rect(tx as f32, ty as f32, tw, th, s(6.0), rgb(24, 24, 26), 0.98);
            self.settings_canvas.stroke_round_rect(tx as f32, ty as f32, tw, th, s(6.0), 1.0, pal.card_border, 1.0);
            self.settings_canvas.draw_text_opaque(tx, ty, tw as i32, th as i32, tab.title(), self.settings_fonts.small, pal.text_primary, DT_CENTER | DT_VCENTER | DT_SINGLELINE);
        }

        // Sync native child EDIT positions
        let (mut p_search, mut p_label, mut p_url) = self.settings_last_edit_rects;
        self.sync_child_edit(self.settings_search_edit, search_edit_rect, &mut p_search);
        self.sync_child_edit(self.settings_label_edit, label_edit_rect, &mut p_label);
        self.sync_child_edit(self.settings_url_edit, url_edit_rect, &mut p_url);
        self.settings_last_edit_rects = (p_search, p_label, p_url);

        unsafe {
            BitBlt(hdc_dst, 0, 0, cw, ch, self.settings_canvas.hdc, 0, 0, SRCCOPY);
        }
    }

    fn draw_settings_preview(&mut self, x: f32, y: f32, w: f32, h: f32, animated: bool) {
        let dpi = self.settings_dpi;
        let (bg_col, text_col, hint_col, border_col) = self.settings.colors();
        let accent = self.settings.accent_color;
        let is_glass = self.settings.appearance_style == AppearanceStyle::LiquidGlass;
        let pw = (self.settings.width * dpi * 0.85).clamp(180.0 * dpi, w - 36.0 * dpi);
        let ph = (self.settings.height * dpi).clamp(32.0 * dpi, 60.0 * dpi);
        let bounce_y = if animated { self.settings_preview_bounce.value * 4.5 * dpi } else { 0.0 };
        let px = x + (w - pw) * 0.5;
        let py = y + (h - ph) * 0.5 + bounce_y;
        let r = (self.settings.corner_radius * dpi).min(ph * 0.5);
        let base_op = self.settings.opacity as f32 / 255.0;

        let eff_blur = self.settings.effective_blur();
        if is_glass || eff_blur {
            self.settings_canvas.draw_glass_preview_backdrop(
                x + 1.0,
                y + 1.0,
                w - 2.0,
                h - 2.0,
                10.0 * dpi,
                eff_blur,
                self.settings.blur_intensity,
                accent,
            );
        }

        if self.settings.focus_glow && self.settings_preview_focus {
            self.settings_canvas.fill_round_rect_glow(px, py, pw, ph, r, 8.0 * dpi, accent, 0.22);
        }
        if is_glass {
            self.settings_canvas.fill_liquid_glass_panel(
                px,
                py,
                pw,
                ph,
                r,
                dpi,
                bg_col,
                base_op,
                eff_blur,
                self.settings.blur_intensity,
                if self.settings_preview_focus { 0.65 } else { 0.0 },
                accent,
            );
        } else {
            // Classic style — NO top white highlight line in preview either!
            self.settings_canvas.fill_round_rect(px, py, pw, ph, r, bg_col, base_op);
            if self.settings.show_border {
                let bw = (self.settings.border_width * dpi).max(0.75);
                let bcol = if self.settings_preview_focus {
                    lerp_rgb(border_col, accent, 0.55)
                } else {
                    border_col
                };
                self.settings_canvas.stroke_round_rect(px, py, pw, ph, r, bw, bcol, 1.0);
            }
        }

        let cy = py + ph * 0.5;
        let ic_col = if self.settings.tint_icons_accent { accent } else { hint_col };
        let icon_sz = (ph * 0.36).clamp(12.0 * dpi, 20.0 * dpi);
        let mut lx = px + self.settings.padding_x * dpi;
        let mut rx = px + pw - self.settings.padding_x * dpi;
        if self.settings.show_search_icon {
            self.settings_canvas.icon_search(lx + icon_sz * 0.45, cy, icon_sz, ic_col, 1.0);
            lx += icon_sz + 8.0 * dpi;
        }
        if self.settings.show_submit_arrow {
            self.settings_canvas.icon_return(rx - icon_sz * 0.5, cy, icon_sz * 0.92, ic_col, 1.0);
            rx -= icon_sz + 8.0 * dpi;
        }
        let sample = if animated && self.settings_preview_typing_t > 0.05 {
            concat!("searchify v", env!("CARGO_PKG_VERSION"))
        } else {
            self.settings.active_placeholder()
        };
        let pfont = if self.settings.font_choice == FontChoice::Mono {
            self.settings_fonts.preview_mono
        } else {
            self.settings_fonts.preview_sans
        };
        let align = if self.settings.text_align == TextAlign::Center && !(animated && self.settings_preview_typing_t > 0.05) {
            DT_CENTER
        } else {
            DT_LEFT
        };
        self.settings_canvas.draw_text_opaque(
            lx as i32,
            py as i32,
            (rx - lx).max(20.0) as i32,
            ph as i32,
            sample,
            pfont,
            if animated && self.settings_preview_typing_t > 0.05 { text_col } else { hint_col },
            align | DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS,
        );

        if animated && self.settings.typing_anim_enabled && self.settings_preview_typing_t > 0.02 {
            let tcol = self.settings.typing_anim_color;
            let thick = (self.settings.typing_bar_thickness * dpi).max(1.0);
            let en = self.settings_preview_typing_t;
            match self.settings.typing_bar_pos {
                TypingBarPos::Bottom => self.settings_canvas.fill_round_rect(px + r * 0.6, py + ph - thick - 1.5 * dpi, (pw - r * 1.2) * en, thick, thick * 0.5, tcol, en),
                TypingBarPos::Top => self.settings_canvas.fill_round_rect(px + r * 0.6, py + 1.5 * dpi, (pw - r * 1.2) * en, thick, thick * 0.5, tcol, en),
                TypingBarPos::FullBorder => self.settings_canvas.stroke_round_rect(px, py, pw, ph, r, thick, tcol, en * 0.9),
            }
            if let Some(t0) = self.settings_preview_spark {
                let el = Instant::now().duration_since(t0).as_secs_f32();
                if el < 0.45 {
                    let p = el / 0.45;
                    self.settings_canvas.stroke_circle(lx + 40.0 * dpi, cy, (4.0 + 18.0 * p) * dpi, (1.5 * (1.0 - p) * dpi).max(0.8), tcol, (1.0 - p) * 0.8);
                }
            }
        }
    }
}

unsafe extern "system" fn settings_wndproc(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    match msg {
        WM_ERASEBKGND => 1,
        WM_NCPAINT => 0,
        WM_NCACTIVATE => {
            if IsIconic(hwnd) == 0 {
                1
            } else {
                DefWindowProcW(hwnd, msg, wparam, lparam)
            }
        }
        WM_NCCALCSIZE => {
            if wparam != 0 {
                if IsZoomed(hwnd) != 0 {
                    let params = lparam as *mut NCCALCSIZE_PARAMS;
                    let pad = GetSystemMetrics(SM_CXPADDEDBORDER);
                    let fx = GetSystemMetrics(SM_CXFRAME) + pad;
                    let fy = GetSystemMetrics(SM_CYFRAME) + pad;
                    (*params).rgrc[0].left += fx;
                    (*params).rgrc[0].top += fy;
                    (*params).rgrc[0].right -= fx;
                    (*params).rgrc[0].bottom -= fy;
                }
                return 0;
            }
            DefWindowProcW(hwnd, msg, wparam, lparam)
        }
        WM_GETMINMAXINFO => {
            let mmi = lparam as *mut MINMAXINFO;
            let dpi = dpi_scale(hwnd);
            (*mmi).pt_min_track_size.x = (360.0 * dpi).round() as i32;
            (*mmi).pt_min_track_size.y = (320.0 * dpi).round() as i32;
            0
        }
        WM_NCHITTEST => {
            let mut pt = POINT {
                x: (lparam & 0xFFFF) as i16 as i32,
                y: ((lparam >> 16) & 0xFFFF) as i16 as i32,
            };
            let mut rc = RECT::default();
            GetWindowRect(hwnd, &mut rc);
            let dpi = dpi_scale(hwnd);
            let b = (6.0 * dpi).round() as i32;
            let zoomed = IsZoomed(hwnd) != 0;
            if !zoomed {
                let left = pt.x < rc.left + b;
                let right = pt.x >= rc.right - b;
                let top = pt.y < rc.top + b;
                let bottom = pt.y >= rc.bottom - b;
                if top && left { return HTTOPLEFT; }
                if top && right { return HTTOPRIGHT; }
                if bottom && left { return HTBOTTOMLEFT; }
                if bottom && right { return HTBOTTOMRIGHT; }
                if left { return HTLEFT; }
                if right { return HTRIGHT; }
                if top { return HTTOP; }
                if bottom { return HTBOTTOM; }
            }
            ScreenToClient(hwnd, &mut pt);
            let mut caption_drag = false;
            with_app(|app| {
                let hdr_h = (48.0 * app.settings_dpi).round() as i32;
                let sb_w = app.settings_sidebar_width(rc.right - rc.left);
                if pt.y >= 0 && pt.y < hdr_h && pt.x >= sb_w {
                    let on_hit = app.settings_hits.iter().any(|h| h.contains(pt.x as f32, pt.y as f32));
                    if !on_hit {
                        caption_drag = true;
                    }
                }
            });
            if caption_drag {
                2 // HTCAPTION
            } else {
                HTCLIENT
            }
        }
        WM_PAINT => {
            let mut ps: PAINTSTRUCT = zeroed();
            let hdc = BeginPaint(hwnd, &mut ps);
            with_app(|app| app.render_settings(hdc));
            EndPaint(hwnd, &ps);
            0
        }
        WM_SIZE => {
            InvalidateRect(hwnd, null(), 0);
            0
        }
        WM_CTLCOLOREDIT => {
            let hdc = wparam as HDC;
            let mut fg = TEXT_PRIMARY;
            let mut bg = INPUT_BG;
            let mut br: HBRUSH = 0;
            with_app(|app| {
                let pal = app.settings.ui_palette();
                fg = pal.text_primary;
                bg = pal.input_bg;
                br = app.settings_edit_brush;
            });
            SetTextColor(hdc, to_colorref(fg));
            SetBkColor(hdc, to_colorref(bg));
            br
        }
        WM_COMMAND => {
            let ctrl_id = (wparam & 0xFFFF) as isize;
            let notif = ((wparam >> 16) & 0xFFFF) as u32;
            if notif == EN_CHANGE {
                with_app(|app| {
                    if app.settings_syncing_edits {
                        return;
                    }
                    match ctrl_id {
                        ID_EDIT_SEARCH => {
                            app.settings_search = get_edit_text(app.settings_search_edit);
                            app.settings_scroll = 0.0;
                            app.repaint_settings_if_open();
                        }
                        ID_EDIT_LABEL => {
                            app.settings.custom_label = get_edit_text(app.settings_label_edit);
                            save_settings(&app.settings);
                            app.render_widget();
                            app.repaint_settings_if_open();
                        }
                        ID_EDIT_ENGINE_URL => {
                            app.settings.custom_engine_url = get_edit_text(app.settings_url_edit);
                            save_settings(&app.settings);
                        }
                        _ => {}
                    }
                });
            }
            0
        }
        WM_KEYDOWN | WM_SYSKEYDOWN => {
            let mut handled = false;
            let vk = wparam as u32;
            with_app(|app| {
                if !app.hotkey_capturing {
                    return;
                }
                handled = true;
                if vk == VK_ESCAPE as u32 {
                    app.hotkey_capturing = false;
                    app.repaint_settings_if_open();
                    return;
                }
                if hotkey::is_modifier_vk(vk) {
                    return;
                }
                let mods = hotkey::current_mods();
                // Allow standalone Caps Lock and F1..F24; otherwise require at least one modifier
                let standalone_ok = vk == VK_CAPITAL || (0x70..=0x87).contains(&vk);
                if mods == 0 && !standalone_ok {
                    return;
                }
                if hotkey::HotkeyCombo::is_forbidden(mods, vk) {
                    app.hotkey_conflict_msg = "That shortcut is reserved by Windows.".to_string();
                    app.hotkey_capturing = false;
                    app.repaint_settings_if_open();
                    return;
                }
                let combo = hotkey::HotkeyCombo { mods, vk };
                app.hotkey_capturing = false;
                app.register_hotkey_combo(combo, true);
                app.repaint_settings_if_open();
            });
            if handled {
                0
            } else {
                DefWindowProcW(hwnd, msg, wparam, lparam)
            }
        }
        WM_MOUSEWHEEL => {
            let delta = ((wparam >> 16) & 0xFFFF) as i16 as f32;
            with_app(|app| {
                let step = (delta / 120.0) * 46.0 * app.settings_dpi;
                app.settings_scroll = (app.settings_scroll - step).clamp(0.0, app.settings_max_scroll);
                app.repaint_settings_if_open();
            });
            0
        }
        WM_SETCURSOR => {
            if (lparam & 0xFFFF) as isize == HTCLIENT {
                let mut cur = IDC_ARROW;
                with_app(|app| {
                    if let Some(i) = app.settings_hover {
                        if let Some(h) = app.settings_hits.get(i) {
                            cur = match h.kind {
                                HitKind::FocusSearchBox => IDC_IBEAM,
                                HitKind::None => IDC_ARROW,
                                _ => IDC_HAND,
                            };
                        }
                    }
                });
                SetCursor(LoadCursorW(0, cur as *const u16));
                return 1;
            }
            DefWindowProcW(hwnd, msg, wparam, lparam)
        }
        WM_MOUSEMOVE => {
            let (mx, my) = get_mouse_lparam(lparam);
            with_app(|app| {
                if let Some((sid, tx, tw)) = app.settings_drag_slider {
                    let t = ((mx as f32 - tx) / tw.max(1.0)).clamp(0.0, 1.0);
                    slider_set_norm(&mut app.settings, sid, t);
                    app.render_widget();
                    app.repaint_settings_if_open();
                    return;
                }
                let fx = mx as f32;
                let fy = my as f32;
                let found = app.settings_hits.iter().rposition(|h| h.contains(fx, fy));
                if found != app.settings_hover {
                    app.settings_hover = found;
                    app.repaint_settings_if_open();
                }
                let mut tme = TRACKMOUSEEVENT {
                    cb_size: size_of::<TRACKMOUSEEVENT>() as u32,
                    dw_flags: TME_LEAVE,
                    hwnd_track: hwnd,
                    dw_hover_time: 0,
                };
                TrackMouseEvent(&mut tme);
            });
            0
        }
        WM_MOUSELEAVE => {
            with_app(|app| {
                if app.settings_hover.is_some() {
                    app.settings_hover = None;
                    app.repaint_settings_if_open();
                }
            });
            0
        }
        WM_LBUTTONDOWN => {
            let (mx, my) = get_mouse_lparam(lparam);
            let mut action = HitKind::None;
            with_app(|app| {
                let fx = mx as f32;
                let fy = my as f32;
                if let Some(hit) = app.settings_hits.iter().rev().find(|h| h.contains(fx, fy)).copied() {
                    if app.hotkey_capturing && hit.kind != HitKind::Button(BtnId::CaptureHotkey) {
                        app.hotkey_capturing = false;
                        app.repaint_settings_if_open();
                    }
                    if let HitKind::Slider(sid) = hit.kind {
                        let t = ((fx - hit.track_x) / hit.track_w.max(1.0)).clamp(0.0, 1.0);
                        slider_set_norm(&mut app.settings, sid, t);
                        app.settings_drag_slider = Some((sid, hit.track_x, hit.track_w));
                        SetCapture(hwnd);
                        app.render_widget();
                        app.repaint_settings_if_open();
                    } else {
                        action = hit.kind;
                    }
                } else if app.hotkey_capturing {
                    app.hotkey_capturing = false;
                    app.repaint_settings_if_open();
                }
            });
            if action != HitKind::None {
                with_app(|app| app.handle_settings_action(action));
            }
            0
        }
        WM_LBUTTONUP => {
            with_app(|app| {
                if app.settings_drag_slider.take().is_some() {
                    ReleaseCapture();
                    save_settings(&app.settings);
                }
            });
            0
        }
        WM_TIMER => {
            if wparam == TIMER_PREVIEW_ANIM {
                with_app(|app| {
                    let now = Instant::now();
                    let dt = now.duration_since(app.settings_preview_last_tick).as_secs_f32().clamp(0.001, 0.05);
                    app.settings_preview_last_tick = now;
                    let mut active = false;
                    active |= app.settings_preview_bounce.step(0.0, dt, AnimStyle::Bouncy, app.settings.anim_speed);
                    if app.settings_preview_typing_t > 0.01 {
                        app.settings_preview_typing_t = (app.settings_preview_typing_t * (-2.6 * dt).exp()).max(0.0);
                        active = true;
                    } else {
                        app.settings_preview_typing_t = 0.0;
                    }
                    if let Some(t0) = app.settings_preview_spark {
                        if now.duration_since(t0).as_secs_f32() < 0.45 {
                            active = true;
                        } else {
                            app.settings_preview_spark = None;
                        }
                    }
                    app.repaint_settings_if_open();
                    if !active {
                        app.stop_preview_anim();
                    }
                });
            }
            0
        }
        WM_DPICHANGED => {
            with_app(|app| {
                app.settings_dpi = dpi_scale(hwnd);
                app.repaint_settings_if_open();
            });
            0
        }
        WM_CLOSE => {
            with_app(|app| app.close_settings());
            0
        }
        WM_DESTROY => {
            with_app(|app| app.free_settings_resources());
            0
        }
        _ => DefWindowProcW(hwnd, msg, wparam, lparam),
    }
}

// ---------- Optional Lazy Inline Search Results Module (Zero External Crates) ----------

mod search_results {
    use super::*;
    use std::sync::atomic::{AtomicIsize, AtomicU64};

    pub const MAX_TOTAL_RESULTS: usize = 8;

    #[derive(Clone, Copy, PartialEq, Eq)]
    pub enum SearchKind {
        App,
        File,
        Folder,
        Setting,
        Web,
    }

    impl SearchKind {
        pub fn badge(self) -> &'static str {
            match self {
                SearchKind::App => "App",
                SearchKind::File => "File",
                SearchKind::Folder => "Folder",
                SearchKind::Setting => "Setting",
                SearchKind::Web => "Web",
            }
        }
    }

    #[derive(Clone)]
    pub struct SearchItem {
        pub kind: SearchKind,
        pub title: String,
        pub subtitle: String,
        pub target: String,
    }

    #[derive(Clone, Copy)]
    pub struct SearchOptions {
        pub apps: bool,
        pub files: bool,
        pub settings: bool,
        pub web: bool,
    }

    pub struct SearchChannel {
        pub gen: AtomicU64,
        pub hwnd: AtomicIsize,
        results: Mutex<(u64, Vec<SearchItem>)>,
    }

    impl SearchChannel {
        pub fn new(hwnd: HWND) -> Self {
            Self {
                gen: AtomicU64::new(0),
                hwnd: AtomicIsize::new(hwnd),
                results: Mutex::new((0, Vec::new())),
            }
        }
        pub fn cancel(&self) -> u64 {
            let next = self.gen.fetch_add(1, Ordering::SeqCst) + 1;
            if let Ok(mut slot) = self.results.lock() {
                slot.0 = next;
                slot.1 = Vec::new();
            }
            next
        }
        pub fn take_if_current(&self, expected_gen: u64) -> Option<Vec<SearchItem>> {
            if self.gen.load(Ordering::SeqCst) != expected_gen {
                return None;
            }
            let mut slot = self.results.lock().ok()?;
            if slot.0 != expected_gen {
                return None;
            }
            Some(std::mem::take(&mut slot.1))
        }
        fn publish(&self, gen: u64, items: Vec<SearchItem>) {
            if self.gen.load(Ordering::SeqCst) != gen {
                return;
            }
            if let Ok(mut slot) = self.results.lock() {
                if self.gen.load(Ordering::SeqCst) != gen {
                    return;
                }
                slot.0 = gen;
                slot.1 = items;
            }
            let h = self.hwnd.load(Ordering::SeqCst);
            if h != 0 {
                unsafe {
                    let _ = PostMessageW(h, WM_APP_SEARCH_RESULTS, gen as WPARAM, 0);
                }
            }
        }
    }

    // ---- 1. Built-in Windows Settings (Zero Heap Cost, Instant) ----

    const WINDOWS_SETTINGS: &[(&str, &str, &str)] = &[
        ("Display", "Resolution, scale, night light, brightness", "ms-settings:display"),
        ("Sound", "Speakers, microphone, volume mixer", "ms-settings:sound"),
        ("Network & Internet", "Connection status, proxy, Ethernet", "ms-settings:network"),
        ("Wi-Fi", "Manage wireless networks", "ms-settings:network-wifi"),
        ("Bluetooth & Devices", "Pair headphones, controllers, peripherals", "ms-settings:bluetooth"),
        ("Apps & Features", "Installed apps, uninstall, repair", "ms-settings:appsfeatures"),
        ("Default Apps", "Browser and file associations", "ms-settings:defaultapps"),
        ("Startup Apps", "Apps launching when Windows starts", "ms-settings:startupapps"),
        ("Storage", "Disk usage, cleanup recommendations", "ms-settings:storagesense"),
        ("Windows Update", "Check for OS updates and history", "ms-settings:windowsupdate"),
        ("Personalization", "Wallpaper, themes, accent colors", "ms-settings:personalization"),
        ("Taskbar", "Taskbar icons, alignment, behavior", "ms-settings:taskbar"),
        ("Power & Battery", "Sleep timeout, power mode, battery", "ms-settings:powersleep"),
        ("Privacy & Security", "Windows Security, permissions", "ms-settings:windowsdefender"),
        ("Notifications", "App alerts, Do Not Disturb", "ms-settings:notifications"),
        ("Mouse", "Pointer speed, scroll, primary button", "ms-settings:mousetouchpad"),
        ("Keyboard", "Typing, shortcuts, input settings", "ms-settings:keyboard"),
        ("Date & Time", "Time zone, clock sync", "ms-settings:dateandtime"),
        ("Language & Region", "Display language, keyboard layouts", "ms-settings:regionlanguage"),
        ("Accounts", "Sign-in options, PIN, user profile", "ms-settings:yourinfo"),
        ("Accessibility", "Text size, contrast, narrator", "ms-settings:easeofaccess-display"),
        ("Printers & Scanners", "Add or configure printers", "ms-settings:printers"),
        ("VPN", "Virtual private network connections", "ms-settings:network-vpn"),
        ("Gaming", "Game Mode, Xbox Game Bar", "ms-settings:gaming-gamemode"),
        ("Recovery", "Reset PC, advanced startup", "ms-settings:recovery"),
        ("System", "Main Windows system settings", "ms-settings:system"),
        ("About PC", "Specs, Windows version, rename PC", "ms-settings:about"),
        ("Device Manager", "Hardware drivers and devices", "devmgmt.msc"),
    ];

    fn search_windows_settings(q_lc: &str, out: &mut Vec<SearchItem>, limit: usize) {
        let mut matches: Vec<(u8, usize)> = Vec::new();
        for (i, &(title, keywords, _)) in WINDOWS_SETTINGS.iter().enumerate() {
            let t_lc = title.to_ascii_lowercase();
            let k_lc = keywords.to_ascii_lowercase();
            let score = if t_lc == q_lc {
                0
            } else if t_lc.starts_with(q_lc) {
                1
            } else if t_lc.contains(q_lc) {
                2
            } else if k_lc.contains(q_lc) {
                3
            } else {
                continue;
            };
            matches.push((score, i));
        }
        matches.sort_by_key(|m| m.0);
        for (_, idx) in matches.into_iter().take(limit) {
            let (title, sub, uri) = WINDOWS_SETTINGS[idx];
            out.push(SearchItem {
                kind: SearchKind::Setting,
                title: title.to_string(),
                subtitle: sub.to_string(),
                target: uri.to_string(),
            });
        }
    }

    // ---- 2. Installed Applications (On-Demand Start Menu Scan, Zero Cached Index) ----

    fn scan_start_menu(dir: &Path, depth: u8, visited: &mut usize, q_lc: &str, matches: &mut Vec<(u8, String, String)>) {
        if depth == 0 || *visited >= 600 {
            return;
        }
        let Ok(rd) = fs::read_dir(dir) else {
            return;
        };
        for entry in rd.flatten() {
            if *visited >= 600 {
                break;
            }
            *visited += 1;
            let path = entry.path();
            let Ok(ft) = entry.file_type() else {
                continue;
            };
            if ft.is_dir() {
                scan_start_menu(&path, depth - 1, visited, q_lc, matches);
                continue;
            }
            let Some(ext) = path.extension().and_then(|e| e.to_str()) else {
                continue;
            };
            let ext_lc = ext.to_ascii_lowercase();
            if !matches!(ext_lc.as_str(), "lnk" | "appref-ms" | "url") {
                continue;
            }
            let Some(stem) = path.file_stem().and_then(|s| s.to_str()) else {
                continue;
            };
            let name_lc = stem.to_ascii_lowercase();
            if name_lc.contains("uninstall") || name_lc.contains("remove ") || name_lc.contains("readme") {
                continue;
            }
            let score = if name_lc == q_lc {
                0
            } else if name_lc.starts_with(q_lc) {
                1
            } else if name_lc.contains(q_lc) {
                2
            } else {
                continue;
            };
            let target = path.to_string_lossy().to_string();
            if !matches.iter().any(|(_, t, _)| t.eq_ignore_ascii_case(stem)) {
                matches.push((score, stem.to_string(), target));
            }
        }
    }

    fn search_apps(q_lc: &str, out: &mut Vec<SearchItem>, limit: usize) {
        let mut matches: Vec<(u8, String, String)> = Vec::new();
        let mut visited = 0usize;
        if let Ok(pd) = std::env::var("ProgramData") {
            let p = Path::new(&pd).join("Microsoft\\Windows\\Start Menu\\Programs");
            scan_start_menu(&p, 4, &mut visited, q_lc, &mut matches);
        }
        if let Ok(ad) = std::env::var("APPDATA") {
            let p = Path::new(&ad).join("Microsoft\\Windows\\Start Menu\\Programs");
            scan_start_menu(&p, 4, &mut visited, q_lc, &mut matches);
        }
        matches.sort_by(|a, b| a.0.cmp(&b.0).then_with(|| a.1.len().cmp(&b.1.len())));
        for (_, title, target) in matches.into_iter().take(limit) {
            out.push(SearchItem {
                kind: SearchKind::App,
                title,
                subtitle: "Installed application".to_string(),
                target,
            });
        }
    }

    // ---- 3. Files & Folders via Lazy Windows Search COM (ADODB/Search.CollatorDSO) + Fallback ----

    #[repr(C)]
    #[derive(Clone, Copy)]
    struct GUID {
        data1: u32,
        data2: u16,
        data3: u16,
        data4: [u8; 8],
    }

    const IID_NULL: GUID = GUID { data1: 0, data2: 0, data3: 0, data4: [0; 8] };
    const IID_IDISPATCH: GUID = GUID {
        data1: 0x0002_0400,
        data2: 0x0000,
        data3: 0x0000,
        data4: [0xC0, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x46],
    };

    #[cfg(target_pointer_width = "64")]
    #[repr(C)]
    #[derive(Clone, Copy)]
    struct Variant {
        vt: u16,
        w1: u16,
        w2: u16,
        w3: u16,
        data: [u64; 2],
    }
    #[cfg(target_pointer_width = "32")]
    #[repr(C)]
    #[derive(Clone, Copy)]
    struct Variant {
        vt: u16,
        w1: u16,
        w2: u16,
        w3: u16,
        data: [u64; 1],
    }
    impl Variant {
        fn empty() -> Self {
            unsafe { zeroed() }
        }
        fn i4(v: i32) -> Self {
            let mut var = Self::empty();
            var.vt = 3; // VT_I4
            var.data[0] = v as u32 as u64;
            var
        }
    }

    #[repr(C)]
    struct DISPPARAMS {
        rgvarg: *mut Variant,
        rgdispid_named_args: *mut i32,
        c_args: u32,
        c_named_args: u32,
    }

    #[repr(C)]
    struct IDispatchVtbl {
        query_interface: unsafe extern "system" fn(*mut c_void, *const GUID, *mut *mut c_void) -> i32,
        add_ref: unsafe extern "system" fn(*mut c_void) -> u32,
        release: unsafe extern "system" fn(*mut c_void) -> u32,
        get_type_info_count: unsafe extern "system" fn(*mut c_void, *mut u32) -> i32,
        get_type_info: unsafe extern "system" fn(*mut c_void, u32, u32, *mut *mut c_void) -> i32,
        get_ids_of_names: unsafe extern "system" fn(*mut c_void, *const GUID, *const *const u16, u32, u32, *mut i32) -> i32,
        invoke: unsafe extern "system" fn(
            *mut c_void,
            i32,
            *const GUID,
            u32,
            u16,
            *mut DISPPARAMS,
            *mut Variant,
            *mut c_void,
            *mut u32,
        ) -> i32,
    }

    struct ComFns {
        co_init: unsafe extern "system" fn(*mut c_void, u32) -> i32,
        co_uninit: unsafe extern "system" fn(),
        clsid_from_progid: unsafe extern "system" fn(*const u16, *mut GUID) -> i32,
        co_create: unsafe extern "system" fn(*const GUID, *mut c_void, u32, *const GUID, *mut *mut c_void) -> i32,
        sys_alloc: unsafe extern "system" fn(*const u16) -> *mut u16,
        sys_free: unsafe extern "system" fn(*mut u16),
        sys_len: unsafe extern "system" fn(*const u16) -> u32,
        var_clear: unsafe extern "system" fn(*mut Variant) -> i32,
    }

    static OLE32_MOD: AtomicIsize = AtomicIsize::new(0);
    static OLEAUT32_MOD: AtomicIsize = AtomicIsize::new(0);

    fn load_com_fns() -> Option<ComFns> {
        unsafe {
            let mut o32 = OLE32_MOD.load(Ordering::Relaxed);
            if o32 == 0 {
                o32 = LoadLibraryA(b"ole32.dll\0".as_ptr());
                if o32 == 0 {
                    return None;
                }
                OLE32_MOD.store(o32, Ordering::Relaxed);
            }
            let mut oa = OLEAUT32_MOD.load(Ordering::Relaxed);
            if oa == 0 {
                oa = LoadLibraryA(b"oleaut32.dll\0".as_ptr());
                if oa == 0 {
                    return None;
                }
                OLEAUT32_MOD.store(oa, Ordering::Relaxed);
            }
            let g = |m: isize, name: &[u8]| -> Option<usize> {
                let p = GetProcAddress(m, name.as_ptr());
                if p == 0 { None } else { Some(p) }
            };
            Some(ComFns {
                co_init: std::mem::transmute(g(o32, b"CoInitializeEx\0")?),
                co_uninit: std::mem::transmute(g(o32, b"CoUninitialize\0")?),
                clsid_from_progid: std::mem::transmute(g(o32, b"CLSIDFromProgID\0")?),
                co_create: std::mem::transmute(g(o32, b"CoCreateInstance\0")?),
                sys_alloc: std::mem::transmute(g(oa, b"SysAllocString\0")?),
                sys_free: std::mem::transmute(g(oa, b"SysFreeString\0")?),
                sys_len: std::mem::transmute(g(oa, b"SysStringLen\0")?),
                var_clear: std::mem::transmute(g(oa, b"VariantClear\0")?),
            })
        }
    }

    struct DispGuard(*mut c_void);
    impl Drop for DispGuard {
        fn drop(&mut self) {
            if !self.0.is_null() {
                unsafe {
                    let vtbl = *(self.0 as *mut *const IDispatchVtbl);
                    ((*vtbl).release)(self.0);
                }
                self.0 = null_mut();
            }
        }
    }

    struct VarGuard<'a> {
        var: Variant,
        com: &'a ComFns,
    }
    impl<'a> Drop for VarGuard<'a> {
        fn drop(&mut self) {
            unsafe {
                let _ = (self.com.var_clear)(&mut self.var);
            }
        }
    }

    struct ComScope<'a> {
        com: &'a ComFns,
        active: bool,
    }
    impl<'a> Drop for ComScope<'a> {
        fn drop(&mut self) {
            if self.active {
                unsafe {
                    (self.com.co_uninit)();
                }
            }
        }
    }

    fn disp_invoke(
        obj: *mut c_void,
        name: &str,
        flags: u16,
        args: &mut [Variant],
        com: &ComFns,
    ) -> Option<Variant> {
        if obj.is_null() {
            return None;
        }
        let wname = to_wide(name);
        let name_ptr = wname.as_ptr();
        let mut dispid: i32 = 0;
        let mut dp = DISPPARAMS {
            rgvarg: if args.is_empty() { null_mut() } else { args.as_mut_ptr() },
            rgdispid_named_args: null_mut(),
            c_args: args.len() as u32,
            c_named_args: 0,
        };
        let mut res = Variant::empty();
        unsafe {
            let vtbl = *(obj as *mut *const IDispatchVtbl);
            let hr1 = ((*vtbl).get_ids_of_names)(obj, &IID_NULL, &name_ptr, 1, 0x0400, &mut dispid);
            if hr1 < 0 {
                return None;
            }
            let hr2 = ((*vtbl).invoke)(obj, dispid, &IID_NULL, 0x0400, flags, &mut dp, &mut res, null_mut(), null_mut());
            if hr2 < 0 {
                let _ = (com.var_clear)(&mut res);
                return None;
            }
        }
        Some(res)
    }

    fn bstr_var(s: &str, com: &ComFns) -> Variant {
        let w = to_wide(s);
        let mut var = Variant::empty();
        unsafe {
            let b = (com.sys_alloc)(w.as_ptr());
            if !b.is_null() {
                var.vt = 8; // VT_BSTR
                var.data[0] = b as usize as u64;
            }
        }
        var
    }

    fn var_to_string(var: &Variant, com: &ComFns) -> Option<String> {
        if var.vt != 8 {
            return None;
        }
        let ptr = var.data[0] as usize as *const u16;
        if ptr.is_null() {
            return None;
        }
        unsafe {
            let len = (com.sys_len)(ptr) as usize;
            let slice = std::slice::from_raw_parts(ptr, len.min(1024));
            Some(String::from_utf16_lossy(slice))
        }
    }

    fn var_take_dispatch(var: &mut Variant) -> Option<DispGuard> {
        if var.vt != 9 {
            return None;
        }
        let p = var.data[0] as usize as *mut c_void;
        if p.is_null() {
            return None;
        }
        var.vt = 0;
        var.data[0] = 0;
        Some(DispGuard(p))
    }

    fn sanitize_wsearch_term(raw: &str) -> Option<String> {
        let mut out = String::with_capacity(raw.len().min(64));
        for ch in raw.chars() {
            if out.len() >= 60 {
                break;
            }
            if matches!(ch, '%' | '_' | '[' | ']' | ';' | '\\' | '\0' | '\r' | '\n') {
                continue;
            }
            if ch == '\'' {
                out.push_str("''");
            } else if !ch.is_control() {
                out.push(ch);
            }
        }
        let t = out.trim().to_string();
        if t.is_empty() { None } else { Some(t) }
    }

    fn query_windows_search_api(raw_query: &str, limit: usize) -> Option<Vec<SearchItem>> {
        let clean = sanitize_wsearch_term(raw_query)?;
        let com = load_com_fns()?;
        let hr_init = unsafe { (com.co_init)(null_mut(), 0) }; // COINIT_MULTITHREADED
        // S_OK (0) or S_FALSE (1) require matching CoUninitialize; RPC_E_CHANGED_MODE (0x80010106) still lets us proceed
        let _scope = ComScope {
            com: &com,
            active: hr_init == 0 || hr_init == 1,
        };
        if hr_init < 0 && hr_init != 0x8001_0106u32 as i32 {
            return None;
        }

        let prog = to_wide("ADODB.Connection");
        let mut clsid = GUID { data1: 0, data2: 0, data3: 0, data4: [0; 8] };
        let mut raw_conn: *mut c_void = null_mut();
        unsafe {
            if (com.clsid_from_progid)(prog.as_ptr(), &mut clsid) < 0 {
                return None;
            }
            if (com.co_create)(&clsid, null_mut(), 1, &IID_IDISPATCH, &mut raw_conn) < 0 || raw_conn.is_null() {
                return None;
            }
        }
        let conn = DispGuard(raw_conn);

        // Open Search.CollatorDSO
        let mut open_args = [bstr_var("Provider=Search.CollatorDSO;Extended Properties='Application=Windows';", &com)];
        let opened = disp_invoke(conn.0, "Open", 1, &mut open_args, &com);
        unsafe {
            let _ = (com.var_clear)(&mut open_args[0]);
        }
        if let Some(mut v) = opened {
            unsafe { let _ = (com.var_clear)(&mut v); }
        } else {
            return None;
        }

        // Execute indexed query
        let sql = format!(
            "SELECT TOP {} System.ItemName, System.ItemPathDisplay, System.ItemType FROM SYSTEMINDEX WHERE System.ItemName LIKE '%{}%' ORDER BY System.DateModified DESC",
            limit.max(1).min(8),
            clean
        );
        let mut exec_args = [bstr_var(&sql, &com)];
        let rs_var = disp_invoke(conn.0, "Execute", 1, &mut exec_args, &com);
        unsafe {
            let _ = (com.var_clear)(&mut exec_args[0]);
        }
        let mut rs_v = VarGuard { var: rs_var?, com: &com };
        let rs = var_take_dispatch(&mut rs_v.var)?;

        let mut items = Vec::new();
        for _ in 0..limit {
            let eof_v = match disp_invoke(rs.0, "EOF", 2, &mut [], &com) {
                Some(v) => VarGuard { var: v, com: &com },
                None => break,
            };
            if eof_v.var.vt == 11 && (eof_v.var.data[0] & 0xFFFF) != 0 {
                break;
            }
            let mut fields_v = match disp_invoke(rs.0, "Fields", 2, &mut [], &com) {
                Some(v) => VarGuard { var: v, com: &com },
                None => break,
            };
            let Some(fields) = var_take_dispatch(&mut fields_v.var) else {
                break;
            };

            let read_col = |idx: i32| -> Option<String> {
                let mut iargs = [Variant::i4(idx)];
                let mut fv = VarGuard { var: disp_invoke(fields.0, "Item", 2, &mut iargs, &com)?, com: &com };
                let field = var_take_dispatch(&mut fv.var)?;
                let val_v = VarGuard { var: disp_invoke(field.0, "Value", 2, &mut [], &com)?, com: &com };
                var_to_string(&val_v.var, &com)
            };

            let name = read_col(0).unwrap_or_default();
            let path = read_col(1).unwrap_or_default();
            let itype = read_col(2).unwrap_or_default().to_ascii_lowercase();
            if !name.is_empty() && !path.is_empty() {
                let is_dir = itype.contains("directory") || itype.contains("folder") || Path::new(&path).is_dir();
                let parent = Path::new(&path)
                    .parent()
                    .and_then(|p| p.to_str())
                    .unwrap_or("")
                    .to_string();
                items.push(SearchItem {
                    kind: if is_dir { SearchKind::Folder } else { SearchKind::File },
                    title: name,
                    subtitle: parent,
                    target: path,
                });
            }

            if let Some(mut v) = disp_invoke(rs.0, "MoveNext", 1, &mut [], &com) {
                unsafe { let _ = (com.var_clear)(&mut v); }
            } else {
                break;
            }
        }

        if let Some(mut v) = disp_invoke(rs.0, "Close", 1, &mut [], &com) {
            unsafe { let _ = (com.var_clear)(&mut v); }
        }
        if let Some(mut v) = disp_invoke(conn.0, "Close", 1, &mut [], &com) {
            unsafe { let _ = (com.var_clear)(&mut v); }
        }
        Some(items)
    }

    fn scan_user_dir(dir: &Path, depth: u8, visited: &mut usize, q_lc: &str, matches: &mut Vec<(u8, SearchItem)>) {
        if depth == 0 || *visited >= 500 {
            return;
        }
        let Ok(rd) = fs::read_dir(dir) else {
            return;
        };
        for entry in rd.flatten() {
            if *visited >= 500 {
                break;
            }
            *visited += 1;
            let path = entry.path();
            let Some(name) = path.file_name().and_then(|n| n.to_str()) else {
                continue;
            };
            if name.starts_with('.') || name.eq_ignore_ascii_case("desktop.ini") {
                continue;
            }
            let Ok(ft) = entry.file_type() else {
                continue;
            };
            let is_dir = ft.is_dir();
            let name_lc = name.to_ascii_lowercase();
            if let Some(score) = if name_lc == q_lc {
                Some(0u8)
            } else if name_lc.starts_with(q_lc) {
                Some(1u8)
            } else if name_lc.contains(q_lc) {
                Some(2u8)
            } else {
                None
            } {
                let parent = path.parent().and_then(|p| p.to_str()).unwrap_or("").to_string();
                matches.push((
                    score,
                    SearchItem {
                        kind: if is_dir { SearchKind::Folder } else { SearchKind::File },
                        title: name.to_string(),
                        subtitle: parent,
                        target: path.to_string_lossy().to_string(),
                    },
                ));
            }
            if is_dir && depth > 1 {
                scan_user_dir(&path, depth - 1, visited, q_lc, matches);
            }
        }
    }

    fn search_files_and_folders(raw_query: &str, q_lc: &str, out: &mut Vec<SearchItem>, limit: usize) {
        if let Some(indexed) = query_windows_search_api(raw_query, limit) {
            out.extend(indexed);
            return;
        }
        // Graceful fallback when WSearch is stopped or unavailable
        let Ok(profile) = std::env::var("USERPROFILE") else {
            return;
        };
        let mut visited = 0usize;
        let mut matches: Vec<(u8, SearchItem)> = Vec::new();
        for sub in ["Desktop", "Documents", "Downloads", "Pictures", "Music", "Videos"] {
            let p = Path::new(&profile).join(sub);
            scan_user_dir(&p, 2, &mut visited, q_lc, &mut matches);
        }
        matches.sort_by_key(|m| m.0);
        for (_, item) in matches.into_iter().take(limit) {
            out.push(item);
        }
    }

    // ---- 4. Web Suggestions via Lazily Loaded winhttp.dll (Zero Process Spawns) ----

    static WINHTTP_MOD: AtomicIsize = AtomicIsize::new(0);

    struct WinHttpFns {
        open: unsafe extern "system" fn(*const u16, u32, *const u16, *const u16, u32) -> isize,
        connect: unsafe extern "system" fn(isize, *const u16, u16, u32) -> isize,
        open_req: unsafe extern "system" fn(isize, *const u16, *const u16, *const u16, *const u16, *const *const u16, u32) -> isize,
        set_timeouts: unsafe extern "system" fn(isize, i32, i32, i32, i32) -> i32,
        send_req: unsafe extern "system" fn(isize, *const u16, u32, *mut c_void, u32, u32, usize) -> i32,
        recv_resp: unsafe extern "system" fn(isize, *mut c_void) -> i32,
        read_data: unsafe extern "system" fn(isize, *mut c_void, u32, *mut u32) -> i32,
        close: unsafe extern "system" fn(isize) -> i32,
    }

    fn load_winhttp() -> Option<WinHttpFns> {
        unsafe {
            let mut m = WINHTTP_MOD.load(Ordering::Relaxed);
            if m == 0 {
                m = LoadLibraryA(b"winhttp.dll\0".as_ptr());
                if m == 0 {
                    return None;
                }
                WINHTTP_MOD.store(m, Ordering::Relaxed);
            }
            let g = |name: &[u8]| -> Option<usize> {
                let p = GetProcAddress(m, name.as_ptr());
                if p == 0 { None } else { Some(p) }
            };
            Some(WinHttpFns {
                open: std::mem::transmute(g(b"WinHttpOpen\0")?),
                connect: std::mem::transmute(g(b"WinHttpConnect\0")?),
                open_req: std::mem::transmute(g(b"WinHttpOpenRequest\0")?),
                set_timeouts: std::mem::transmute(g(b"WinHttpSetTimeouts\0")?),
                send_req: std::mem::transmute(g(b"WinHttpSendRequest\0")?),
                recv_resp: std::mem::transmute(g(b"WinHttpReceiveResponse\0")?),
                read_data: std::mem::transmute(g(b"WinHttpReadData\0")?),
                close: std::mem::transmute(g(b"WinHttpCloseHandle\0")?),
            })
        }
    }

    struct HttpHandle<'a> {
        h: isize,
        api: &'a WinHttpFns,
    }
    impl<'a> Drop for HttpHandle<'a> {
        fn drop(&mut self) {
            if self.h != 0 {
                unsafe {
                    let _ = (self.api.close)(self.h);
                }
            }
        }
    }

    fn parse_ddg_ac(json: &str, limit: usize) -> Vec<String> {
        let mut out = Vec::new();
        let mut rest = json;
        while out.len() < limit {
            let Some(pos) = rest.find("\"phrase\"") else {
                break;
            };
            let tail = &rest[pos..];
            if let Some(phrase) = json_str_val(tail, "phrase") {
                if !phrase.trim().is_empty() {
                    out.push(phrase);
                }
            }
            rest = &tail[8..];
        }
        out
    }

    fn fetch_web_suggestions(query: &str, engine: SearchEngine, custom_url: &str, limit: usize) -> Vec<SearchItem> {
        let Some(api) = load_winhttp() else {
            return Vec::new();
        };
        let ua = to_wide(concat!("Searchify/", env!("CARGO_PKG_VERSION")));
        let host = to_wide("duckduckgo.com");
        let verb = to_wide("GET");
        let path = to_wide(&format!("/ac/?q={}", url_encode(query)));

        let session = unsafe { (api.open)(ua.as_ptr(), 4, null(), null(), 0) };
        let session = if session == 0 {
            unsafe { (api.open)(ua.as_ptr(), 0, null(), null(), 0) }
        } else {
            session
        };
        if session == 0 {
            return Vec::new();
        }
        let _s = HttpHandle { h: session, api: &api };
        unsafe {
            let _ = (api.set_timeouts)(session, 1500, 1500, 1500, 1500);
        }
        let conn = unsafe { (api.connect)(session, host.as_ptr(), 443, 0) };
        if conn == 0 {
            return Vec::new();
        }
        let _c = HttpHandle { h: conn, api: &api };
        let req = unsafe { (api.open_req)(conn, verb.as_ptr(), path.as_ptr(), null(), null(), null(), 0x0080_0000) };
        if req == 0 {
            return Vec::new();
        }
        let _r = HttpHandle { h: req, api: &api };
        let ok = unsafe {
            (api.send_req)(req, null(), 0, null_mut(), 0, 0, 0) != 0 && (api.recv_resp)(req, null_mut()) != 0
        };
        if !ok {
            return Vec::new();
        }
        let mut buf = Vec::with_capacity(1024);
        let mut chunk = [0u8; 512];
        while buf.len() < 8192 {
            let mut got: u32 = 0;
            let r = unsafe { (api.read_data)(req, chunk.as_mut_ptr() as *mut c_void, chunk.len() as u32, &mut got) };
            if r == 0 || got == 0 {
                break;
            }
            buf.extend_from_slice(&chunk[..got as usize]);
        }
        let text = String::from_utf8_lossy(&buf);
        let mut out = Vec::new();
        for phrase in parse_ddg_ac(&text, limit) {
            let url = engine.url(&url_encode(&phrase), custom_url);
            out.push(SearchItem {
                kind: SearchKind::Web,
                title: phrase,
                subtitle: format!("Search {}", engine.display_name()),
                target: url,
            });
        }
        out
    }

    // ---- Async Short-Lived Worker ----

    pub fn spawn_search(
        channel: Arc<SearchChannel>,
        gen: u64,
        query: String,
        opts: SearchOptions,
        engine: SearchEngine,
        custom_url: String,
    ) {
        thread::spawn(move || {
            let trimmed = query.trim();
            if trimmed.is_empty() || channel.gen.load(Ordering::SeqCst) != gen {
                return;
            }
            let q_lc = trimmed.to_ascii_lowercase();
            let mut local_items = Vec::with_capacity(MAX_TOTAL_RESULTS);

            if opts.settings {
                search_windows_settings(&q_lc, &mut local_items, 2);
            }
            if channel.gen.load(Ordering::SeqCst) != gen {
                return;
            }
            if opts.apps && trimmed.len() >= 1 {
                search_apps(&q_lc, &mut local_items, 3);
            }
            if channel.gen.load(Ordering::SeqCst) != gen {
                return;
            }
            if opts.files && trimmed.len() >= 2 {
                let rem = MAX_TOTAL_RESULTS.saturating_sub(local_items.len()).min(3);
                if rem > 0 {
                    search_files_and_folders(trimmed, &q_lc, &mut local_items, rem);
                }
            }
            if channel.gen.load(Ordering::SeqCst) != gen {
                return;
            }

            // Publish local results immediately before touching network
            if !local_items.is_empty() {
                channel.publish(gen, local_items.clone());
            }

            if opts.web && trimmed.len() >= 2 {
                let rem = MAX_TOTAL_RESULTS.saturating_sub(local_items.len()).min(3);
                if rem > 0 {
                    let web = fetch_web_suggestions(trimmed, engine, &custom_url, rem);
                    if channel.gen.load(Ordering::SeqCst) != gen {
                        return;
                    }
                    if !web.is_empty() {
                        local_items.extend(web);
                        channel.publish(gen, local_items);
                        return;
                    }
                }
            }
            if local_items.is_empty() && channel.gen.load(Ordering::SeqCst) == gen {
                channel.publish(gen, Vec::new());
            }
        });
    }
}