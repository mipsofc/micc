#![windows_subsystem = "windows"]
mod audio;
mod board;
mod dropdown;
mod icons;
mod motion;
mod paint;
mod studio;
mod update;
mod voice;
use audio::*;
use std::{ptr::null_mut as nil, sync::atomic::Ordering::Relaxed};
use windows_sys::Win32::{
    Foundation::*,
    Graphics::{Dwm::*, Gdi::*},
    System::LibraryLoader::*,
    UI::{HiDpi::*, Input::KeyboardAndMouse::*, WindowsAndMessaging::*},
};
const BG: u32 = 0x191715;
const PANEL: u32 = 0x282522;
const MUTED: u32 = 0xafa7a1;
const WHITE: u32 = 0xf9f7f4;
const ACCENT: u32 = 0xffffff;
fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain([0]).collect()
}
struct Ui {
    update: Option<update::Job>,
    hover: Option<studio::Action>,
    transition: Option<motion::Transition>,
    dropdown: Option<dropdown::List>,
    page: usize,
    tab: usize,
    compact: bool,
    keys: bool,
    meter: bool,
    hits: std::cell::RefCell<Vec<studio::Hit>>,
    h: HWND,
    board: board::Board,
    dev: [Devices; 2],
    sel: [usize; 2],
    monitor: Option<[cpal::Stream; 2]>,
    streams: Option<[cpal::Stream; 2]>,
    drag: i32,
    level: i32,
}
impl Ui {
    fn refresh(&mut self) {
        let new = devices();
        for i in 0..2 {
            let old = self.dev[i].get(self.sel[i]).map(|d| &d.0);
            self.sel[i] = new[i]
                .iter()
                .position(|d| Some(&d.0) == old)
                .or_else(|| {
                    new[i].iter().position(|d| {
                        d.0.contains(if i == 0 { "SteelSeries" } else { "CABLE In" })
                    })
                })
                .unwrap_or(0);
        }
        self.dev = new;
    }
    fn name(&self, i: usize) -> &str {
        self.dev[i]
            .get(self.sel[i])
            .map_or("No device found", |d| &d.0)
    }
    fn slide(&self, x: i32) {
        if self.drag == 4 {
            board::VOL.store(
                ((x - 150 - self.rail() / 2).clamp(0, 628) * 100 + 314) as u32 / 628,
                Relaxed,
            );
            return;
        }
        let n = (x - 150 - self.rail() / 2).clamp(0, 444) as u32;
        if self.drag == 1 {
            GAIN.store((n * 140 + 222) / 444 * 5, Relaxed)
        } else if self.drag == 3 {
            DISTORTION.store((n * 700 + 222) / 444, Relaxed)
        } else {
            ECHO.store((n * 100 + 222) / 444, Relaxed)
        }
    }
}
struct Canvas(HDC, f32, *mut u32, i32, i32);
impl Canvas {
    fn px(&self, x: i32) -> i32 {
        (x as f32 * self.1).round() as i32
    }
    unsafe fn rect(&self, x: i32, y: i32, w: i32, h: i32, c: u32) {
        let b = CreateSolidBrush(c);
        FillRect(
            self.0,
            &RECT {
                left: self.px(x),
                top: self.px(y),
                right: self.px(x + w),
                bottom: self.px(y + h),
            },
            b,
        );
        DeleteObject(b);
    }
    unsafe fn label(&self, x: i32, y: i32, w: i32, size: i32, c: u32, s: &str) {
        self.text(x, y, w, size, c, s, 0);
    }
    unsafe fn text(&self, x: i32, y: i32, w: i32, size: i32, c: u32, s: &str, align: u32) {
        if let Some(ch @ '\u{e000}'..='\u{e01b}') = s.chars().next().filter(|_| s.len() == 3) {
            self.icon(
                if align == DT_CENTER {
                    x + (w - size) / 2
                } else {
                    x
                },
                y,
                size,
                c,
                ch as usize - 0xe000,
            );
            return;
        }
        let font = if size >= 20 {
            "Segoe UI Semibold"
        } else {
            "Segoe UI"
        };
        let f = CreateFontW(
            -self.px(size),
            0,
            0,
            0,
            400,
            0,
            0,
            0,
            1,
            0,
            0,
            5,
            0,
            wide(font).as_ptr(),
        );
        let old = SelectObject(self.0, f);
        SetBkMode(self.0, 1);
        SetTextColor(self.0, c);
        DrawTextW(
            self.0,
            wide(s).as_ptr(),
            -1,
            &mut RECT {
                left: self.px(x),
                top: self.px(y),
                right: self.px(x + w),
                bottom: self.px(y + size + 9),
            },
            align | DT_SINGLELINE | DT_END_ELLIPSIS | DT_NOPREFIX,
        );
        SelectObject(self.0, old);
        DeleteObject(f);
    }
}
unsafe extern "system" fn procwin(h: HWND, m: u32, w: usize, l: isize) -> isize {
    let ptr = GetWindowLongPtrW(h, GWLP_USERDATA) as *mut Ui;
    if ptr.is_null() {
        return DefWindowProcW(h, m, w, l);
    }
    let u = &mut *ptr;
    let mut area = std::mem::zeroed::<RECT>();
    GetClientRect(h, &mut area);
    let scale = (area.right as f32 / 928.)
        .min(area.bottom as f32 / 616.)
        .max(0.1);
    let dx = (area.right - (928. * scale).round() as i32) / 2;
    let dy = (area.bottom - (616. * scale).round() as i32) / 2;
    let x = ((l as i16 as i32 - dx) as f32 / scale) as i32;
    let y = (((l >> 16) as i16 as i32 - dy) as f32 / scale) as i32;
    let (page, from_y, rail) = (u.page, u.nav_y(), u.rail());
    let mut before = if u.dropdown.is_some()
        && matches!(
            m,
            WM_KEYDOWN | WM_LBUTTONDOWN | WM_RBUTTONDOWN | WM_KILLFOCUS
        )
        || m == WM_KEYDOWN && w == 66 && GetKeyState(17) < 0
    {
        u.capture(scale)
    } else {
        None
    };
    match m {
        _ if u.dropdown.is_some() && u.dropdown_event(m, w, x, y) => {}
        WM_PAINT => {
            let mut ps = std::mem::zeroed();
            let dc = BeginPaint(h, &mut ps);
            if let Some(frame) = motion::Frame::render(u, dc, scale) {
                let c = &frame.canvas;
                if dx > 0 || dy > 0 {
                    Canvas(dc, 1., nil(), 0, 0).rect(0, 0, area.right, area.bottom, BG);
                }
                BitBlt(dc, dx, dy, c.3, c.4, c.0, 0, 0, SRCCOPY);
            }
            EndPaint(h, &ps);
            return 0;
        }
        WM_DESTROY => {
            PostQuitMessage(0);
            return 0;
        }
        WM_TIMER if w == update::TIMER => u.poll_update(),
        WM_TIMER if w == 2 => u.advance(),
        WM_TIMER => {
            board::tick(u.streams.is_some(), u.monitor.is_some());
            u.level = PEAK.swap(0, Relaxed) as i32;
            if FAILED.swap(0, Relaxed) != 0 {
                u.monitor = None;
                u.streams = None;
                board::stop();
                KillTimer(h, 1);
                u.dropdown = None;
                u.refresh();
                MessageBoxW(
                    h,
                    wide("Audio disconnected. Check your devices and restart audio.").as_ptr(),
                    wide("Micc").as_ptr(),
                    MB_ICONWARNING,
                );
            }
        }
        WM_LBUTTONUP => {
            u.drag = 0;
            ReleaseCapture();
        }
        WM_MOUSEMOVE if u.drag != 0 && w & 1 != 0 => u.slide(x),
        WM_MOUSEMOVE | 0x02a3 => {
            use studio::Action::*;
            let next = if m == WM_MOUSEMOVE && u.page != 3 {
                let mut track = TRACKMOUSEEVENT {
                    cbSize: std::mem::size_of::<TRACKMOUSEEVENT>() as u32,
                    dwFlags: TME_LEAVE,
                    hwndTrack: h,
                    dwHoverTime: 0,
                };
                TrackMouseEvent(&mut track);
                u.hits
                    .borrow()
                    .iter()
                    .rev()
                    .find(|hit| hit.contains(x, y))
                    .map(|hit| hit.action)
                    .filter(|a| !matches!(a, Drag | Slide(_)))
            } else {
                None
            };
            if next == u.hover {
                return 0;
            }
            if u.transition.is_none() {
                before = u.capture(scale);
            }
            u.hover = next;
        }
        WM_KEYDOWN if w == 66 && GetKeyState(17) < 0 => u.toggle_nav(),
        WM_KEYDOWN if u.keys && (49..=54).contains(&w) && l & (1 << 30) == 0 => {
            if u.board.pads[u.board.page * 6 + w - 49].is_some() {
                if let Err(e) = u.pad(w - 49, false) {
                    MessageBoxW(
                        h,
                        wide(&e.to_string()).as_ptr(),
                        wide("Micc").as_ptr(),
                        MB_ICONINFORMATION,
                    );
                }
            }
        }
        WM_KEYDOWN if w == 27 => board::stop(),
        WM_NCLBUTTONDBLCLK if w == HTCAPTION as usize => u.zoom(),
        WM_LBUTTONDOWN | WM_RBUTTONUP | WM_LBUTTONDBLCLK => {
            use studio::Action::*;
            let action = u
                .hits
                .borrow()
                .iter()
                .rev()
                .find(|hit| hit.contains(x, y))
                .map(|hit| hit.action);
            if m == WM_RBUTTONUP && !matches!(action, Some(Pad(_))) {
                return 0;
            }
            if !matches!(action, None | Some(Drag | Min | Max | Close | Slide(_))) {
                before = u.capture(scale);
            }
            u.hover = None;
            match action {
                Some(Drag) => {
                    if m == WM_LBUTTONDBLCLK {
                        u.zoom()
                    } else {
                        ReleaseCapture();
                        SendMessageW(h, WM_NCLBUTTONDOWN, HTCAPTION as usize, 0);
                    }
                    return 0;
                }
                Some(Monitor) => {
                    if u.monitor.take().is_some() {
                        if u.streams.is_none() {
                            board::stop();
                            KillTimer(h, 1);
                        }
                    } else {
                        board::join_monitor();
                        let phones = u.dev[1]
                            .iter()
                            .filter(|d| d.0.starts_with("Headphones") || d.0.starts_with("Headset"))
                            .max_by_key(|d| d.0.contains("SteelSeries"));
                        let result = match (u.dev[0].get(u.sel[0]), phones) {
                            (Some(_), Some(p)) if u.streams.is_some() && p.0 == u.name(1) => {
                                Err("Already playing through these headphones.".to_string())
                            }
                            (Some(a), Some(p)) => {
                                start(&a.1, &p.1, true).map_err(|e| e.to_string())
                            }
                            _ => Err("Connect a microphone and headphones, then click Refresh."
                                .to_string()),
                        };
                        match result {
                            Ok(s) => {
                                u.monitor = Some(s);
                                SetTimer(h, 1, 60, None);
                            }
                            Err(e) => {
                                MessageBoxW(
                                    h,
                                    wide(&e).as_ptr(),
                                    wide("Micc").as_ptr(),
                                    MB_ICONWARNING,
                                );
                            }
                        }
                    }
                }
                Some(Start) => {
                    if u.streams.take().is_some() {
                        u.monitor = None;
                        board::stop();
                        KillTimer(h, 1);
                    } else if let (Some(a), Some(b)) =
                        (u.dev[0].get(u.sel[0]), u.dev[1].get(u.sel[1]))
                    {
                        if a.0.contains("VB-Audio") && b.0.contains("VB-Audio") {
                            MessageBoxW(
                                h,
                                wide("Choose a physical microphone to avoid feedback.").as_ptr(),
                                wide("Micc").as_ptr(),
                                MB_ICONWARNING,
                            );
                        } else {
                            board::stop();
                            match start(&a.1, &b.1, false) {
                                Ok(s) => {
                                    if b.0.starts_with("Headphones") || b.0.starts_with("Headset") {
                                        u.monitor = None;
                                    }
                                    u.streams = Some(s);
                                    SetTimer(h, 1, 60, None);
                                }
                                Err(e) => {
                                    MessageBoxW(
                                        h,
                                        wide(&e.to_string()).as_ptr(),
                                        wide("Micc").as_ptr(),
                                        MB_ICONERROR,
                                    );
                                }
                            }
                        }
                    }
                }
                Some(Refresh) => {
                    u.monitor = None;
                    u.streams = None;
                    board::stop();
                    KillTimer(h, 1);
                    u.refresh();
                }
                Some(Device(i)) => u.open_list(Some(i), x, y),
                Some(Bank) => u.open_list(None, x, y),
                Some(a) => u.activate(a, x, m == WM_RBUTTONUP),
                None => {}
            }
        }
        _ => return DefWindowProcW(h, m, w, l),
    }
    if let Some(frame) = before {
        u.animate(frame, page, from_y, rail);
    }
    InvalidateRect(h, nil(), 0);
    0
}
fn main() {
    unsafe {
        SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_SYSTEM_AWARE);
        let scale = (GetDpiForSystem() as f32 / 96.)
            .min(GetSystemMetrics(SM_CXSCREEN) as f32 / 960.)
            .min((GetSystemMetrics(SM_CYSCREEN) - 64) as f32 / 616.);
        let mut u = Ui {
            update: None,
            hover: None,
            transition: None,
            dropdown: None,
            page: 0,
            tab: 0,
            compact: studio::compact(),
            keys: true,
            meter: true,
            hits: Default::default(),
            h: nil(),
            board: board::Board::load(),
            dev: [vec![], vec![]],
            sel: [0, 0],
            monitor: None,
            streams: None,
            drag: 0,
            level: 0,
        };
        u.refresh();
        let name = wide("Micc");
        let inst = GetModuleHandleW(nil());
        let wc = WNDCLASSW {
            style: CS_DBLCLKS,
            lpfnWndProc: Some(procwin),
            hInstance: inst,
            lpszClassName: name.as_ptr(),
            hIcon: LoadIconW(inst, 1 as _),
            hCursor: LoadCursorW(nil(), IDC_ARROW),
            ..std::mem::zeroed()
        };
        RegisterClassW(&wc);
        let style = WS_POPUP | WS_SYSMENU | WS_MINIMIZEBOX | WS_MAXIMIZEBOX;
        let mut rect = RECT {
            left: 0,
            top: 0,
            right: (928. * scale).round() as i32,
            bottom: (616. * scale).round() as i32,
        };
        AdjustWindowRect(&mut rect, style, 0);
        let h = CreateWindowExW(
            0,
            name.as_ptr(),
            name.as_ptr(),
            style,
            (GetSystemMetrics(SM_CXSCREEN) - rect.right) / 2,
            (GetSystemMetrics(SM_CYSCREEN) - rect.bottom) / 2,
            rect.right - rect.left,
            rect.bottom - rect.top,
            nil(),
            nil(),
            inst,
            nil(),
        );
        if h.is_null() {
            return;
        }
        u.h = h;
        SetWindowLongPtrW(h, GWLP_USERDATA, &mut u as *mut Ui as isize);
        DwmSetWindowAttribute(h, 20, &1i32 as *const _ as _, 4);
        DwmSetWindowAttribute(h, 35, &BG as *const _ as _, 4);
        ShowWindow(h, SW_SHOW);
        let mut msg = std::mem::zeroed();
        while GetMessageW(&mut msg, nil(), 0, 0) > 0 {
            TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
    }
}
