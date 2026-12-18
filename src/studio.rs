use super::*;
use windows_sys::Win32::UI::{Controls::Dialogs::*, Shell::ShellExecuteW};
const BUTTON: u32 = 0x34312e;
const ACTIVE: u32 = 0x484542;
impl Ui {
    pub unsafe fn pad(&mut self, i: usize, right: bool) -> Result<(), Box<dyn std::error::Error>> {
        let slot = self.board.page * 6 + i;
        let h = self.h;
        let filled = self.board.pads[slot].is_some();
        let mut action = if filled { 1 } else { 2 };
        if right && filled {
            let menu = CreatePopupMenu();
            for (id, label) in ["Play / stop", "Replace sound", "Remove from bank"]
                .iter()
                .enumerate()
            {
                AppendMenuW(menu, 0, id + 1, wide(label).as_ptr());
            }
            let mut pt = POINT { x: 0, y: 0 };
            GetCursorPos(&mut pt);
            action = TrackPopupMenu(menu, TPM_RETURNCMD, pt.x, pt.y, 0, h, nil());
            DestroyMenu(menu);
        }
        match action {
            1 => {
                if board::PLAY
                    .lock()
                    .unwrap()
                    .as_ref()
                    .is_some_and(|p| p.slot == slot)
                {
                    board::stop();
                } else if self.streams.is_none() && self.monitor.is_none() {
                    return Err(
                        "Click Hear myself to preview, or Start to send sounds to your output."
                            .into(),
                    );
                } else {
                    self.board.play(slot)?;
                }
            }
            2 => {
                let mut file = [0u16; 4096];
                let filter = wide("Sounds (*.mp3, *.wav)\0*.mp3;*.wav\0");
                let mut dialog: OPENFILENAMEW = std::mem::zeroed();
                dialog.lStructSize = std::mem::size_of_val(&dialog) as u32;
                dialog.hwndOwner = h;
                dialog.lpstrFilter = filter.as_ptr();
                dialog.lpstrFile = file.as_mut_ptr();
                dialog.nMaxFile = file.len() as u32;
                dialog.Flags = OFN_FILEMUSTEXIST | OFN_NOCHANGEDIR | OFN_EXPLORER;
                if GetOpenFileNameW(&mut dialog) != 0 {
                    let path = String::from_utf16(
                        &file[..file.iter().position(|v| *v == 0).unwrap_or(file.len())],
                    )?;
                    self.board.add(slot, std::path::Path::new(&path))?;
                }
            }
            3 => {
                if MessageBoxW(
                    h,
                    wide("Remove this pad? The original download stays on disk.").as_ptr(),
                    wide("Micc").as_ptr(),
                    MB_YESNO | MB_DEFBUTTON2,
                ) == IDYES
                {
                    board::stop();
                    self.board.remove(slot)?;
                }
            }
            _ => {}
        }
        Ok(())
    }
    pub unsafe fn zoom(&self) {
        ShowWindow(
            self.h,
            if IsZoomed(self.h) != 0 {
                SW_RESTORE
            } else {
                SW_MAXIMIZE
            },
        );
    }
}

#[derive(Clone, Copy, PartialEq)]
pub enum Action {
    Drag,
    Min,
    Max,
    Close,
    Nav,
    Page(usize),
    Tab(usize),
    Device(usize),
    Start,
    Monitor,
    Update,
    Refresh,
    Slide(i32),
    Clarity,
    Reset,
    Defaults,
    Voice(usize),
    Pad(usize),
    Bank,
    Stop,
    Web,
    Keys,
    Meter,
}
use Action::*;
pub struct Hit {
    pub action: Action,
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub h: i32,
}
impl Hit {
    pub fn contains(&self, x: i32, y: i32) -> bool {
        (self.x..self.x + self.w).contains(&x) && (self.y..self.y + self.h).contains(&y)
    }
}
fn pref() -> std::path::PathBuf {
    std::path::PathBuf::from(std::env::var_os("LOCALAPPDATA").unwrap_or_default())
        .join("Micc/compact")
}
pub fn compact() -> bool {
    pref().exists()
}
impl Ui {
    fn hit(&self, x: i32, y: i32, w: i32, h: i32, action: Action) {
        self.hits.borrow_mut().push(Hit { x, y, w, h, action });
    }
    pub fn toggle_nav(&mut self) {
        self.compact = !self.compact;
        let p = pref();
        if self.compact {
            let _ = std::fs::create_dir_all(p.parent().unwrap());
            let _ = std::fs::write(p, b"1");
        } else {
            let _ = std::fs::remove_file(p);
        }
    }
    pub unsafe fn activate(&mut self, a: Action, x: i32, right: bool) {
        match a {
            Update => self.check_updates(),
            Min => {
                ShowWindow(self.h, SW_MINIMIZE);
            }
            Max => self.zoom(),
            Close => {
                PostMessageW(self.h, WM_CLOSE, 0, 0);
            }
            Nav => self.toggle_nav(),
            Page(i) => self.page = i,
            Tab(i) => self.tab = i,
            Slide(i) => {
                self.drag = i;
                SetCapture(self.h);
                self.slide(x);
            }
            Clarity => {
                CLARITY.fetch_xor(1, Relaxed);
            }
            Reset | Defaults => {
                if matches!(a, Defaults) {
                    if MessageBoxW(
                        self.h,
                        wide("Reset audio, devices and layout? Your saved sounds will stay.")
                            .as_ptr(),
                        wide("Micc").as_ptr(),
                        MB_YESNO | MB_DEFBUTTON2,
                    ) != IDYES
                    {
                        return;
                    }
                    self.monitor = None;
                    self.streams = None;
                    KillTimer(self.h, 1);
                    board::stop();
                    self.dev = [vec![], vec![]];
                    self.refresh();
                    self.keys = true;
                    self.meter = true;
                    self.board.page = 0;
                    board::VOL.store(50, Relaxed);
                    if self.compact {
                        self.toggle_nav();
                    }
                }
                GAIN.store(100, Relaxed);
                ECHO.store(0, Relaxed);
                DISTORTION.store(0, Relaxed);
                CLARITY.store(0, Relaxed);
                voice::PRESET.store(0, Relaxed);
            }
            Keys => self.keys = !self.keys,
            Meter => self.meter = !self.meter,
            Voice(i) => voice::PRESET.store(i as u32, Relaxed),
            Pad(i) => {
                if let Err(e) = self.pad(i, right) {
                    MessageBoxW(
                        self.h,
                        wide(&e.to_string()).as_ptr(),
                        wide("Micc").as_ptr(),
                        MB_ICONINFORMATION,
                    );
                }
            }
            Stop => board::stop(),
            Web => {
                ShellExecuteW(
                    self.h,
                    wide("open").as_ptr(),
                    wide("https://www.myinstants.com/").as_ptr(),
                    nil(),
                    nil(),
                    SW_SHOW,
                );
            }
            _ => {}
        }
    }
}
const NAV: u32 = 0x201e1c;
const TRACK: u32 = 0x494440;
const CORAL: u32 = 0x9281ff;
const PAGES: [&str; 5] = ["Home", "Voice presets", "Soundboard", "Settings", "About"];
const ICONS: [&str; 5] = [
    icons::HOME,
    icons::PRESETS,
    icons::PLAY,
    icons::SETTINGS,
    icons::INFO,
];
impl Canvas {
    unsafe fn mark(&self, x: i32, y: i32) {
        for (i, h) in [10, 20, 30, 18, 10].into_iter().enumerate() {
            self.rounded(x + i as i32 * 6, y - h / 2, 4, h, ACCENT);
        }
    }
    unsafe fn button(
        &self,
        u: &Ui,
        x: i32,
        y: i32,
        w: i32,
        icon: &str,
        name: &str,
        on: bool,
        a: Action,
    ) {
        u.hit(x, y, w, 44, a);
        self.rounded(x, y, w, 44, if on { ACTIVE } else { BUTTON });
        let c = if on { ACCENT } else { WHITE };
        self.label(x + 14, y + 14, 22, 16, c, icon);
        self.label(x + 42, y + 11, w - 50, 16, c, name);
    }
    unsafe fn device(&self, u: &Ui, x: i32, y: i32, w: i32, i: usize) {
        self.button(
            u,
            x,
            y,
            w,
            if i == 0 { icons::MIC } else { icons::SPEAKER },
            "",
            false,
            Device(i),
        );
        let name = u.name(i);
        let display = name
            .strip_prefix("Headset Microphone (")
            .and_then(|s| s.strip_suffix(")"))
            .unwrap_or(name);
        self.label(x + 42, y + 11, w - 82, 16, WHITE, display);
        self.chevron(u, x, y, w);
    }
    unsafe fn slider(&self, u: &Ui, x: i32, y: i32, i: i32, name: &str, v: u32, max: u32) {
        let w = if i == 4 { 628 } else { 444 };
        let big = i == 1;
        self.rounded(x, y, w + 40, if big { 114 } else { 88 }, PANEL);
        self.label(x + 20, y + 14, 250, if big { 20 } else { 16 }, WHITE, name);
        self.label(
            x + w - 54,
            y + 9,
            90,
            if big { 26 } else { 19 },
            ACCENT,
            &format!("{v}%"),
        );
        let top = y + if big { 62 } else { 56 };
        let n = w * v as i32 / max as i32;
        self.rounded(x + 20, top, w, 4, TRACK);
        self.rounded(x + 20, top, n, 4, ACCENT);
        self.rounded(x + 11 + n, top - 7, 18, 18, WHITE);
        u.hit(x, top - 17, w + 40, 38, Slide(i));
        if big {
            self.label(x + 20, y + 80, 50, 13, MUTED, "0%");
            self.label(x + w - 16, y + 80, 56, 13, MUTED, "700%");
        }
    }
    pub unsafe fn draw(&self, u: &Ui) {
        u.hits.borrow_mut().clear();
        let live = u.streams.is_some();
        let listening = u.monitor.is_some();
        let rail = u.rail();
        let x = 130 + rail / 2;
        self.rect(0, 0, 928, 616, BG);
        self.rect(0, 0, 928, 60, NAV);
        self.rect(0, 60, rail, 504, NAV);
        if !u.compact {
            self.mark(24, 30);
        }
        self.label(if u.compact { 84 } else { 64 }, 12, 108, 25, WHITE, "Micc");
        u.hit(0, 0, 928, 60, Drag);
        self.label(rail - 48, 21, 28, 18, MUTED, icons::MENU);
        if u.compact {
            self.rounded(12, 8, 52, 44, NAV);
            self.label(28, 21, 28, 18, WHITE, icons::MENU);
        }
        u.hit(rail - 60, 8, 48, 44, Nav);
        for (i, (icon, a)) in [
            (icons::MINIMIZE, Min),
            (
                if IsZoomed(u.h) != 0 {
                    icons::RESTORE
                } else {
                    icons::MAXIMIZE
                },
                Max,
            ),
            (icons::CLOSE, Close),
        ]
        .iter()
        .enumerate()
        {
            let xx = 772 + 52 * i as i32;
            self.label(xx + 18, 22, 22, 15, MUTED, icon);
            u.hit(xx, 0, 52, 60, *a);
        }
        self.rounded(12, u.nav_y(), rail - 24, 48, ACTIVE);
        for i in 0..5 {
            let y = 84 + i as i32 * 56;
            let on = u.page == i;
            let ink = if on { ACCENT } else { MUTED };

            self.label(28, y + 15, 24, 18, ink, ICONS[i]);
            if !u.compact {
                self.label(
                    62,
                    y + 12,
                    128,
                    17,
                    if on { ACCENT } else { WHITE },
                    PAGES[i],
                );
            }
            u.hit(12, y, rail - 24, 48, Page(i));
        }
        let preset = voice::PRESET.load(Relaxed) as usize;
        if u.page < 4 {
            self.label(
                x,
                82,
                300,
                28,
                WHITE,
                if u.page == 0 {
                    "Microphone"
                } else {
                    PAGES[u.page]
                },
            );
        }
        match u.page {
            0 => {
                self.device(u, x + 192, 80, 352, 0);
                self.rounded(x + 556, 80, 112, 44, if live { CORAL } else { ACCENT });
                self.label(
                    x + 574,
                    94,
                    22,
                    16,
                    BG,
                    if live { icons::STOP } else { icons::PLAY },
                );
                self.label(x + 604, 90, 60, 17, BG, if live { "Stop" } else { "Start" });
                u.hit(x + 556, 80, 112, 44, Start);
                self.label(x, 144, 200, 15, MUTED, "Send audio to");
                self.device(u, x, 172, 484, 1);
                self.slider(u, x, 232, 1, "Mic gain", GAIN.load(Relaxed), 700);
                self.slider(u, x, 358, 2, "Echo", ECHO.load(Relaxed), 100);
                self.slider(u, x, 458, 3, "Distortion", DISTORTION.load(Relaxed), 700);
                let q = x + 500;
                self.rounded(q, 172, 168, 374, PANEL);
                self.label(q + 18, 189, 148, 18, WHITE, "Quick actions");
                for (i, (icon, label, on, a)) in [
                    (icons::HEADPHONES, "Hear myself", listening, Monitor),
                    (
                        icons::CLARITY,
                        "Clarity",
                        CLARITY.load(Relaxed) > 0,
                        Clarity,
                    ),
                    (icons::REFRESH, "Refresh", false, Refresh),
                    (icons::RESET, "Reset mix", false, Reset),
                ]
                .iter()
                .enumerate()
                {
                    let y = 232 + i as i32 * 76;
                    if *on {
                        self.rounded(q + 10, y, 148, 66, ACTIVE);
                    }
                    let ink = if *on { ACCENT } else { WHITE };
                    self.label(q + 74, y + 6, 28, 21, ink, icon);
                    self.center(q, y + 34, 168, 15, ink, label);
                    u.hit(q, y, 168, 68, *a);
                }
            }
            1 | 2 => self.tiles(u, x, preset),
            3 => self.settings(u, x),
            _ => {
                self.mark(x + 260, 224);
                self.label(x + 306, 190, 180, 48, WHITE, "Micc");
                self.center(x, 278, 668, 20, WHITE, "Voice changer and soundboard");
                self.center(
                    x,
                    326,
                    668,
                    16,
                    MUTED,
                    concat!("Version ", env!("CARGO_PKG_VERSION")),
                );
                self.button(
                    u,
                    x + 232,
                    372,
                    204,
                    icons::REFRESH,
                    u.update.as_ref().map_or("Check for updates", |j| j.label),
                    u.update.is_some(),
                    Update,
                );
                self.center(
                    x,
                    452,
                    668,
                    16,
                    MUTED,
                    "Choose CABLE Input here and CABLE Output in Discord.",
                );
            }
        }
        self.rect(0, 564, 928, 52, PANEL);
        if u.meter {
            for i in 0..24 {
                self.rounded(
                    24 + i * 7,
                    583,
                    4,
                    14,
                    if (live || listening) && i * 100 < u.level * 24 {
                        if i > 21 {
                            CORAL
                        } else {
                            ACCENT
                        }
                    } else {
                        TRACK
                    },
                );
            }
        }
        self.label(
            if u.meter { 212 } else { 24 },
            579,
            180,
            15,
            MUTED,
            voice::NAMES[preset],
        );
    }
    unsafe fn center(&self, x: i32, y: i32, w: i32, size: i32, c: u32, s: &str) {
        self.text(x, y, w, size, c, s, DT_CENTER);
    }
    unsafe fn tiles(&self, u: &Ui, x: i32, preset: usize) {
        let board = u.page == 2;
        if board {
            self.rounded(x + 366, 80, 128, 44, BUTTON);
            u.hit(x + 366, 80, 128, 44, Bank);
            self.label(
                x + 382,
                91,
                84,
                16,
                WHITE,
                &format!("Bank {}", u.board.page + 1),
            );
            self.chevron(u, x + 366, 80, 128);
            self.button(u, x + 506, 80, 162, icons::STOP, "Stop sound", false, Stop);
            self.label(x, 141, 370, 15, MUTED, "Add an MP3 or WAV file to a pad.");
            self.label(x + 546, 141, 24, 16, ACCENT, icons::EXTERNAL);
            self.label(x + 574, 138, 100, 16, ACCENT, "Myinstants");
            u.hit(x + 534, 128, 134, 40, Web);
        } else {
            self.button(
                u,
                x + 508,
                80,
                160,
                icons::HEADPHONES,
                "Hear myself",
                u.monitor.is_some(),
                Monitor,
            );
            self.label(
                x,
                141,
                600,
                15,
                MUTED,
                "Select a voice to apply it instantly.",
            );
        }
        let playing = board::PLAY.lock().unwrap().as_ref().map(|p| p.slot);
        for i in 0..6 {
            let left = x + i as i32 % 3 * 227;
            let height = if board { 116 } else { 164 };
            let top = 184 + i as i32 / 3 * (height + 12);
            let slot = u.board.page * 6 + i;
            let active = if board {
                playing == Some(slot)
            } else {
                preset == i
            };
            self.rounded(left, top, 214, height, if active { ACTIVE } else { PANEL });
            if board {
                let name = u.board.pads[slot]
                    .as_ref()
                    .and_then(|p| p.file_stem()?.to_str()?.split_once('_').map(|v| v.1));
                self.label(
                    left + 20,
                    top + 20,
                    34,
                    22,
                    if name.is_some() { ACCENT } else { MUTED },
                    if active {
                        icons::STOP
                    } else if name.is_some() {
                        icons::PLAY
                    } else {
                        icons::ADD
                    },
                );
                if u.keys {
                    self.label(left + 178, top + 20, 24, 15, MUTED, &(i + 1).to_string());
                }
                self.label(
                    left + 20,
                    top + 68,
                    176,
                    17,
                    if name.is_some() { WHITE } else { MUTED },
                    name.unwrap_or("Add sound"),
                );
                u.hit(left, top, 214, height, Pad(i));
            } else {
                self.center(
                    left,
                    top + 40,
                    214,
                    33,
                    if active { ACCENT } else { MUTED },
                    [
                        icons::MIC,
                        icons::DEEP,
                        icons::HIGH,
                        icons::ROBOT,
                        icons::BOLT,
                        icons::RADIO,
                    ][i],
                );
                self.center(
                    left,
                    top + 96,
                    214,
                    19,
                    if active { ACCENT } else { WHITE },
                    voice::NAMES[i],
                );
                u.hit(left, top, 214, height, Voice(i));
            }
        }
        if board {
            self.slider(u, x, 454, 4, "Sound volume", board::VOL.load(Relaxed), 100);
        }
    }
    unsafe fn settings(&self, u: &Ui, x: i32) {
        for (i, name) in ["General", "Audio", "Hotkeys", "Appearance"]
            .iter()
            .enumerate()
        {
            self.button(
                u,
                x + 170 * i as i32,
                144,
                158,
                [
                    icons::SETTINGS,
                    icons::SPEAKER,
                    icons::KEYBOARD,
                    icons::APPEARANCE,
                ][i],
                name,
                u.tab == i,
                Tab(i),
            );
        }
        self.rounded(x, 208, 438, 260, PANEL);
        self.rounded(x + 454, 208, 214, 208, PANEL);
        self.label(x + 474, 228, 178, 20, WHITE, "Reset settings");
        self.label(x + 474, 270, 176, 15, MUTED, "Keep saved sounds.");
        self.button(
            u,
            x + 474,
            342,
            174,
            icons::RESET,
            "Reset all",
            false,
            Defaults,
        );
        let left = x + 20;
        match u.tab {
            0 => {
                self.label(left, 228, 300, 16, MUTED, "Output device");
                self.device(u, left, 262, 398, 1);
                self.button(
                    u,
                    left,
                    342,
                    398,
                    icons::REFRESH,
                    "Refresh devices",
                    false,
                    Refresh,
                );
            }
            1 => {
                self.label(left, 228, 300, 16, MUTED, "Microphone");
                self.device(u, left, 262, 398, 0);
                self.button(
                    u,
                    left,
                    342,
                    398,
                    icons::CLARITY,
                    "Clarity",
                    CLARITY.load(Relaxed) > 0,
                    Clarity,
                );
            }
            2 => {
                self.button(
                    u,
                    left,
                    230,
                    398,
                    icons::KEYBOARD,
                    "Soundboard keys  1 - 6",
                    u.keys,
                    Keys,
                );
                for (i, s) in [
                    "Esc     Stop sound",
                    "Ctrl+B     Toggle sidebar",
                    "Shortcuts work while Micc has focus.",
                ]
                .iter()
                .enumerate()
                {
                    self.label(left, 300 + i as i32 * 40, 398, 16, MUTED, s);
                }
            }
            _ => {
                self.button(
                    u,
                    left,
                    230,
                    398,
                    icons::MENU,
                    "Compact sidebar",
                    u.compact,
                    Nav,
                );
                self.button(
                    u,
                    left,
                    294,
                    398,
                    icons::METER,
                    "Show level meter",
                    u.meter,
                    Meter,
                );
            }
        }
    }
}
