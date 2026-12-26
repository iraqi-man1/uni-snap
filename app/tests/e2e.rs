//! Drives the finished uni-snap.exe on a real Windows desktop and compares its output with the
//! screen, pixel by pixel:
//!
//!     cargo test --release --test e2e -- --run [folder for screenshots]
//!
//! It moves the mouse, types, uses the clipboard, changes the display scale and deletes UniSnap's
//! own settings, so it does nothing without `--run`. Use a test machine.
#[cfg(not(windows))]
fn main() {}

#[cfg(windows)]
fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match args.iter().position(|a| a == "--run" || a == "--pattern" || a == "--page" || a == "--text") {
        Some(i) if args[i] == "--pattern" => run::pattern(),
        Some(i) if args[i] == "--page" => run::page(),
        Some(i) if args[i] == "--text" => run::text(&args[i + 1]),
        Some(i) => run::all(args.get(i + 1).map(Into::into)),
        None => println!("skipped: pass `-- --run` on a test machine"),
    }
}

#[cfg(windows)]
mod run {
    use base64::Engine;
    use snap_core::editor::Tool;
    use snap_core::layout::{self, GuidePart, Item, Part};
    use snap_core::objects::{Area, Kind};
    use snap_core::{Config, Frame, Lang, Theme};
    use std::path::{Path, PathBuf};
    use std::process::{Child, Command};
    use std::thread::sleep;
    use std::time::{Duration, Instant};
    use windows::core::{w, BOOL};
    use windows::Win32::Devices::Display::*;
    use windows::Win32::Foundation::*;
    use windows::Win32::Graphics::Gdi::*;
    use windows::Win32::System::LibraryLoader::GetModuleHandleW;
    use windows::Win32::System::ProcessStatus::*;
    use windows::Win32::System::Registry::*;
    use windows::Win32::System::Threading::*;
    use windows::Win32::UI::HiDpi::*;
    use windows::Win32::UI::Input::KeyboardAndMouse::*;
    use windows::Win32::UI::WindowsAndMessaging::*;

    type P = (i32, i32);
    const EXE: &str = env!("CARGO_BIN_EXE_uni-snap");

    // ---- The screen ----

    fn screen() -> (u32, u32) {
        unsafe { (GetSystemMetrics(SM_CXSCREEN) as u32, GetSystemMetrics(SM_CYSCREEN) as u32) }
    }
    fn header(w: u32, h: u32) -> BITMAPINFO {
        let bmi = BITMAPINFOHEADER { biSize: 40, biWidth: w as i32, biHeight: -(h as i32), biPlanes: 1, biBitCount: 32, ..Default::default() };
        BITMAPINFO { bmiHeader: bmi, ..Default::default() }
    }
    fn grab() -> Frame {
        let (w, h) = screen();
        let mut data = vec![0u8; w as usize * h as usize * 4];
        unsafe {
            let dc = GetDC(None);
            let mem = CreateCompatibleDC(Some(dc));
            let bitmap = CreateCompatibleBitmap(dc, w as i32, h as i32);
            let old = SelectObject(mem, bitmap.into());
            BitBlt(mem, 0, 0, w as i32, h as i32, Some(dc), 0, 0, SRCCOPY).unwrap();
            SelectObject(mem, old);
            GetDIBits(mem, bitmap, 0, h, Some(data.as_mut_ptr() as _), &mut header(w, h), DIB_RGB_COLORS);
            let _ = DeleteObject(bitmap.into());
            let _ = DeleteDC(mem);
            ReleaseDC(None, dc);
        }
        Frame::from_bgra(w, h, data).unwrap()
    }
    fn at(f: &Frame, x: i32, y: i32) -> [u8; 3] {
        let i = (y as usize * f.width as usize + x as usize) * 4;
        [f.rgba[i], f.rgba[i + 1], f.rgba[i + 2]]
    }
    fn wanted(x: i32, y: i32) -> [u8; 3] {
        [x as u8, y as u8, ((x >> 8) << 4 | y >> 8) as u8]
    }

    /// A topmost window over the whole screen in which every pixel differs from its neighbours.
    pub fn pattern() {
        unsafe extern "system" fn proc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
            unsafe {
                if msg == WM_PAINT {
                    let (w, h) = screen();
                    let data: Vec<u8> = (0..h as i32).flat_map(|y| (0..w as i32).flat_map(move |x| [wanted(x, y)[2], y as u8, x as u8, 0])).collect();
                    let mut ps = PAINTSTRUCT::default();
                    let dc = BeginPaint(hwnd, &mut ps);
                    SetDIBitsToDevice(dc, 0, 0, w, h, 0, 0, 0, h, data.as_ptr() as _, &header(w, h), DIB_RGB_COLORS);
                    let _ = EndPaint(hwnd, &ps);
                    return LRESULT(0);
                }
                DefWindowProcW(hwnd, msg, wp, lp)
            }
        }
        unsafe {
            let _ = SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
            let instance = GetModuleHandleW(None).unwrap().into();
            RegisterClassW(&WNDCLASSW { lpfnWndProc: Some(proc), hInstance: instance, lpszClassName: w!("pattern"), ..Default::default() });
            let (w, h) = screen();
            let ex = WS_EX_TOPMOST | WS_EX_NOACTIVATE | WS_EX_TOOLWINDOW;
            CreateWindowExW(ex, w!("pattern"), w!("pattern"), WS_POPUP | WS_VISIBLE, 0, 0, w as i32, h as i32, None, None, Some(instance), None).unwrap();
            let mut msg = MSG::default();
            while GetMessageW(&mut msg, None, 0, 0).as_bool() {
                DispatchMessageW(&msg);
            }
        }
    }

    const PAGE: (i32, i32) = (900, 3000);

    /// One pixel of the page that scrolls: rows of "text" with empty rows between them.
    fn printed(x: i32, y: i32) -> [u8; 3] {
        if y % 30 < 12 { [255; 3] } else { [(x / 7 * 13 + y / 30 * 57) as u8, (y >> 4) as u8, (y * 3) as u8] }
    }
    static SCROLLED: std::sync::atomic::AtomicI32 = std::sync::atomic::AtomicI32::new(0);

    fn show(proc: WNDPROC, class: windows::core::PCWSTR, at: P, size: (i32, i32)) {
        unsafe {
            let _ = SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
            let instance = GetModuleHandleW(None).unwrap().into();
            RegisterClassW(&WNDCLASSW { lpfnWndProc: proc, hInstance: instance, lpszClassName: class, ..Default::default() });
            CreateWindowExW(WS_EX_TOPMOST | WS_EX_TOOLWINDOW, class, class, WS_POPUP | WS_VISIBLE, at.0, at.1, size.0, size.1, None, None, Some(instance), None).unwrap();
            let mut msg = MSG::default();
            while GetMessageW(&mut msg, None, 0, 0).as_bool() {
                DispatchMessageW(&msg);
            }
        }
    }

    /// A window with a long page, 600 rows at a time. One turn of the wheel moves it by 100 rows.
    pub fn page() {
        use std::sync::atomic::Ordering::Relaxed;
        unsafe extern "system" fn proc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
            unsafe {
                match msg {
                    WM_MOUSEWHEEL => {
                        let turns = (wp.0 >> 16) as i16 as i32 / 120;
                        SCROLLED.store((SCROLLED.load(Relaxed) - turns * 100).clamp(0, PAGE.1 - 600), Relaxed);
                        let _ = InvalidateRect(Some(hwnd), None, false);
                    }
                    WM_PAINT => {
                        let from = SCROLLED.load(Relaxed);
                        let data: Vec<u8> = (0..600).flat_map(|y| (0..PAGE.0).flat_map(move |x| { let [r, g, b] = printed(x, y + from); [b, g, r, 0] })).collect();
                        let mut ps = PAINTSTRUCT::default();
                        let dc = BeginPaint(hwnd, &mut ps);
                        SetDIBitsToDevice(dc, 0, 0, PAGE.0 as u32, 600, 0, 0, 0, 600, data.as_ptr() as _, &header(PAGE.0 as u32, 600), DIB_RGB_COLORS);
                        let _ = EndPaint(hwnd, &ps);
                    }
                    _ => return DefWindowProcW(hwnd, msg, wp, lp),
                }
                LRESULT(0)
            }
        }
        show(Some(proc), w!("page"), (300, 200), (PAGE.0, 600));
    }

    /// A white window with one line of large black text.
    pub fn text(line: &str) {
        thread_local!(static LINE: std::cell::RefCell<Vec<u16>> = const { std::cell::RefCell::new(Vec::new()) });
        LINE.set(line.encode_utf16().collect());
        unsafe extern "system" fn proc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
            unsafe {
                if msg == WM_PAINT {
                    let mut ps = PAINTSTRUCT::default();
                    let dc = BeginPaint(hwnd, &mut ps);
                    let mut r = RECT { left: 0, top: 0, right: 700, bottom: 160 };
                    FillRect(dc, &r, HBRUSH(GetStockObject(WHITE_BRUSH).0));
                    let font = CreateFontW(-40, 0, 0, 0, 400, 0, 0, 0, DEFAULT_CHARSET, OUT_DEFAULT_PRECIS, CLIP_DEFAULT_PRECIS, CLEARTYPE_QUALITY, 0, w!("Segoe UI"));
                    SelectObject(dc, font.into());
                    LINE.with_borrow_mut(|l| DrawTextW(dc, l, &mut r, DT_CENTER | DT_VCENTER | DT_SINGLELINE));
                    let _ = EndPaint(hwnd, &ps);
                    return LRESULT(0);
                }
                DefWindowProcW(hwnd, msg, wp, lp)
            }
        }
        show(Some(proc), w!("text"), (400, 300), (700, 160));
    }

    // ---- Input ----

    fn ms(n: u64) {
        sleep(Duration::from_millis(n));
    }
    fn send(i: INPUT_0, kind: INPUT_TYPE) {
        assert_eq!(unsafe { SendInput(&[INPUT { r#type: kind, Anonymous: i }], size_of::<INPUT>() as i32) }, 1, "SendInput failed");
    }
    fn key(vk: VIRTUAL_KEY, up: bool) {
        let flags = if up { KEYEVENTF_KEYUP } else { KEYBD_EVENT_FLAGS(0) };
        send(INPUT_0 { ki: KEYBDINPUT { wVk: vk, dwFlags: flags, ..Default::default() } }, INPUT_KEYBOARD);
    }
    fn press(keys: &[VIRTUAL_KEY]) {
        keys.iter().for_each(|k| key(*k, false));
        keys.iter().rev().for_each(|k| key(*k, true));
        ms(40);
    }
    /// Letters of any language, whatever the keyboard layout is.
    fn type_text(text: &str) {
        for u in text.encode_utf16() {
            for up in [KEYBD_EVENT_FLAGS(0), KEYEVENTF_KEYUP] {
                send(INPUT_0 { ki: KEYBDINPUT { wScan: u, dwFlags: KEYEVENTF_UNICODE | up, ..Default::default() } }, INPUT_KEYBOARD);
            }
            ms(15);
        }
    }
    fn go(p: P) {
        unsafe { SetCursorPos(p.0, p.1).unwrap() };
        ms(20);
    }
    fn button(up: bool) {
        // Windows notes the pointer's place when it handles the button, which can be a moment later.
        ms(60);
        let flags = if up { MOUSEEVENTF_LEFTUP } else { MOUSEEVENTF_LEFTDOWN };
        send(INPUT_0 { mi: MOUSEINPUT { dwFlags: flags, ..Default::default() } }, INPUT_MOUSE);
        ms(60);
    }
    fn click(p: P) {
        go(p);
        button(false);
        button(true);
        ms(80);
    }
    fn drag(a: P, b: P) {
        go(a);
        button(false);
        for i in 1..=10 {
            go((a.0 + (b.0 - a.0) * i / 10, a.1 + (b.1 - a.1) * i / 10));
        }
        button(true);
        ms(100);
    }

    // ---- The program ----

    /// Screenshots go to a folder, and small copies into the log, where they can be seen without it.
    struct Out(Option<PathBuf>);
    impl Out {
        fn keep(&self, name: &str, f: &Frame) {
            if let Some(dir) = &self.0 {
                std::fs::write(dir.join(format!("{name}.png")), f.to_png().unwrap()).unwrap();
            }
        }
        fn shot(&self, name: &str) {
            let Some(dir) = &self.0 else { return };
            let f = grab();
            std::fs::write(dir.join(format!("{name}.png")), f.to_png().unwrap()).unwrap();
            let k = f.width.div_ceil(960).max(1);
            let (w, h) = (f.width / k, f.height / k);
            let small: Vec<u8> = (0..h).flat_map(|y| (0..w).flat_map({ let f = &f; move |x| at(f, (x * k) as i32, (y * k) as i32) })).collect();
            let mut jpeg = Vec::new();
            jpeg_encoder::Encoder::new(&mut jpeg, 55).encode(&small, w as u16, h as u16, jpeg_encoder::ColorType::Rgb).unwrap();
            println!("IMAGE {name} {}", base64::engine::general_purpose::STANDARD.encode(jpeg));
        }
    }

    fn wait<T>(what: &str, out: &Out, mut test: impl FnMut() -> Option<T>) -> T {
        let start = Instant::now();
        while start.elapsed() < Duration::from_secs(40) {
            if let Some(t) = test() {
                return t;
            }
            ms(5);
        }
        out.shot("failure");
        panic!("timed out: {what}");
    }

    struct App(Child);
    impl Drop for App {
        fn drop(&mut self) {
            let _ = self.0.kill();
            let _ = self.0.wait();
        }
    }
    impl App {
        fn start() -> Self {
            Self(Command::new(EXE).spawn().unwrap())
        }
        /// Visible windows: (left, top, right, bottom).
        fn windows(&self) -> Vec<(HWND, RECT)> {
            unsafe extern "system" fn each(h: HWND, l: LPARAM) -> BOOL {
                let (pid, out) = unsafe { &mut *(l.0 as *mut (u32, Vec<(HWND, RECT)>)) };
                let (mut owner, mut r) = (0, RECT::default());
                unsafe {
                    GetWindowThreadProcessId(h, Some(&mut owner));
                    if owner == *pid && IsWindowVisible(h).as_bool() && GetWindowRect(h, &mut r).is_ok() && r.right > r.left {
                        out.push((h, r));
                    }
                }
                true.into()
            }
            let mut found = (self.0.id(), Vec::new());
            let _ = unsafe { EnumWindows(Some(each), LPARAM(&mut found as *mut _ as isize)) };
            found.1
        }
        fn overlay(&self) -> bool {
            let (w, h) = screen();
            self.windows().iter().any(|(_, r)| (r.left, r.top, r.right, r.bottom) == (0, 0, w as i32, h as i32))
        }
        /// Opens a capture and returns how long that took.
        fn capture(&self, out: &Out) -> u128 {
            let t = Instant::now();
            press(&[VK_CONTROL, VK_MENU, VK_S]);
            wait("overlay to appear", out, || self.overlay().then_some(()));
            let took = t.elapsed().as_millis();
            // Until it also has the keyboard.
            wait("overlay to be in front", out, || {
                let front = unsafe { GetForegroundWindow() };
                self.windows().iter().any(|(h, _)| *h == front).then_some(())
            });
            ms(250);
            took
        }
        fn gone(&self, out: &Out) {
            wait("overlay to close", out, || self.windows().is_empty().then_some(()));
            ms(150);
        }
        /// Nothing of the capture is left on the screen.
        fn clean(&self, out: &Out) {
            let (w, h) = screen();
            let whole = snap_core::Rect::new(0, 0, w, h);
            self.gone(out);
            wait("the screen to look as before", out, || changed(&grab(), whole, 0).is_none().then_some(()));
        }
        fn handle(&self) -> HANDLE {
            unsafe { OpenProcess(PROCESS_QUERY_INFORMATION | PROCESS_VM_READ, false, self.0.id()) }.unwrap()
        }
        /// Percent of one processor core.
        fn cpu(&self, seconds: u64) -> f64 {
            let used = || unsafe {
                let mut t = [FILETIME::default(); 4];
                let [a, b, c, d] = &mut t;
                GetProcessTimes(self.handle(), a, b, c, d).unwrap();
                [t[2], t[3]].iter().map(|f| (f.dwHighDateTime as u64) << 32 | f.dwLowDateTime as u64).sum::<u64>()
            };
            let before = used();
            sleep(Duration::from_secs(seconds));
            (used() - before) as f64 / 1e7 / seconds as f64 * 100.0
        }
        fn memory(&self) -> f64 {
            let mut m = PROCESS_MEMORY_COUNTERS_EX::default();
            let size = size_of_val(&m) as u32;
            unsafe { GetProcessMemoryInfo(self.handle(), &mut m as *mut _ as _, size) }.unwrap();
            m.PrivateUsage as f64 / 1048576.0
        }
    }

    // ---- Checks ----

    fn clipboard() -> Frame {
        let i = arboard::Clipboard::new().unwrap().get_image().expect("an image on the clipboard");
        Frame { width: i.width as u32, height: i.height as u32, rgba: i.bytes.into_owned() }
    }

    /// The box around all pixels that are not the pattern's own, relative to the area.
    fn changed(f: &Frame, area: snap_core::Rect, from_x: i32) -> Option<(i32, i32, i32, i32)> {
        assert_eq!((f.width, f.height), (area.w, area.h), "size of the image");
        let mut b: Option<(i32, i32, i32, i32)> = None;
        for y in 0..f.height as i32 {
            for x in from_x..f.width as i32 {
                if at(f, x, y) != wanted(x + area.x, y + area.y) {
                    let (l, t, r, d) = b.unwrap_or((x, y, x, y));
                    b = Some((l.min(x), t.min(y), r.max(x), d.max(y)));
                }
            }
        }
        b
    }
    fn exact(f: &Frame, area: snap_core::Rect, what: &str) {
        let b = changed(f, area, 0);
        assert!(b.is_none(), "{what}: pixels differ in {b:?}");
    }

    fn scale() -> f64 {
        unsafe {
            let (mut x, mut y) = (0, 0);
            GetDpiForMonitor(MonitorFromPoint(POINT::default(), MONITOR_DEFAULTTOPRIMARY), MDT_EFFECTIVE_DPI, &mut x, &mut y).unwrap();
            x as f64 / 96.0
        }
    }

    /// Changes the display's scale the way Windows Settings does (undocumented requests -3 and -4).
    fn set_scale(percent: i32) -> bool {
        if (scale() * 100.0).round() as i32 == percent {
            return true;
        }
        #[repr(C)]
        struct Get(DISPLAYCONFIG_DEVICE_INFO_HEADER, i32, i32, i32);
        #[repr(C)]
        struct Set(DISPLAYCONFIG_DEVICE_INFO_HEADER, i32);
        let Some(step) = [100, 125, 150, 175, 200, 225, 250].iter().position(|p| *p == percent) else { return false };
        unsafe {
            let (mut np, mut nm) = (0, 0);
            if GetDisplayConfigBufferSizes(QDC_ONLY_ACTIVE_PATHS, &mut np, &mut nm).is_err() || np == 0 {
                return false;
            }
            let (mut paths, mut modes) = (vec![DISPLAYCONFIG_PATH_INFO::default(); np as usize], vec![DISPLAYCONFIG_MODE_INFO::default(); nm as usize]);
            if QueryDisplayConfig(QDC_ONLY_ACTIVE_PATHS, &mut np, paths.as_mut_ptr(), &mut nm, modes.as_mut_ptr(), None).is_err() {
                return false;
            }
            let source = paths[0].sourceInfo;
            let head = |t, size| DISPLAYCONFIG_DEVICE_INFO_HEADER { r#type: DISPLAYCONFIG_DEVICE_INFO_TYPE(t), size: size as u32, adapterId: source.adapterId, id: source.id };
            let mut get = Get(head(-3, size_of::<Get>()), 0, 0, 0);
            if DisplayConfigGetDeviceInfo(&mut get.0) != 0 {
                return false;
            }
            let relative = step as i32 + get.1;
            if relative > get.3 {
                return false;
            }
            let set = Set(head(-4, size_of::<Set>()), relative);
            if DisplayConfigSetDeviceInfo(&set.0) != 0 {
                return false;
            }
        }
        ms(2000);
        (scale() * 100.0).round() as i32 == percent
    }

    fn at_scale(app: &App, percent: i32, out: &Out) {
        let _pattern = App(Command::new(std::env::current_exe().unwrap()).arg("--pattern").spawn().unwrap());
        wait("pattern", out, || (at(&grab(), 300, 200) == wanted(300, 200)).then_some(()));
        ms(300);
        let (w, h) = screen();
        let s = scale();
        let whole = snap_core::Rect::new(0, 0, w, h);
        exact(&grab(), whole, "the test pattern itself");
        let (a, b): (P, P) = ((103, 57), (w as i32 - 211, h as i32 - 173));
        let area = snap_core::selection::from_drag(a, b);
        let bar = layout::toolbar(Area::from(area), (w as f64, h as f64), s, true);
        let tool = |item| {
            let c = bar.find(item).unwrap().center();
            click((c.x as i32, c.y as i32));
        };

        // Copy an area.
        let opened = app.capture(out);
        drag(a, b);
        ms(300);
        out.shot(&format!("overlay-{percent}"));
        press(&[VK_RETURN]);
        app.clean(out);
        exact(&clipboard(), area, "copy");

        // Save the whole screen.
        app.capture(out);
        drag((0, 0), (w as i32 - 1, h as i32 - 1));
        press(&[VK_CONTROL, VK_S]);
        wait("save dialog", out, || (app.windows().len() > 1).then_some(()));
        ms(1500);
        out.shot(&format!("save-{percent}"));
        let file = std::env::temp_dir().join(format!("uni-snap-e2e-{percent}.png"));
        let _ = std::fs::remove_file(&file);
        press(&[VK_CONTROL, VK_A]);
        type_text(&file.display().to_string());
        press(&[VK_RETURN]);
        app.clean(out);
        exact(&read_png(&file), whole, "saved file");
        std::fs::remove_file(&file).unwrap();

        // An arrow. Enter follows at once, while the spring still moves: the copy has the settled shape.
        app.capture(out);
        drag(a, b);
        tool(Item::Tool(Tool::Draw(Kind::Arrow)));
        drag((a.0 + 200, a.1 + 400), (a.0 + 700, a.1 + 400));
        out.shot(&format!("arrow-{percent}"));
        press(&[VK_RETURN]);
        app.clean(out);
        let got = clipboard();
        out.keep("arrow-copy", &got);
        let c = changed(&got, area, 0).expect("an arrow in the copy");
        // 500 px long, bent 90 px upwards at its middle.
        assert!((c.0 - 200).abs() < 8 && (c.2 - 700).abs() < 8 && (290..312).contains(&c.1), "arrow at {c:?}");
        let [r, g, _] = at(&got, 450, 310);
        assert!(r > 200 && g < 90, "the settled middle is not painted");

        // Every other tool, with keys that must stay with the text.
        app.capture(out);
        drag(a, b);
        tool(Item::Tool(Tool::Draw(Kind::Pixelate)));
        drag((a.0 + 100, a.1 + 100), (a.0 + 499, a.1 + 299));
        tool(Item::Tool(Tool::Draw(Kind::Rect)));
        drag((a.0 + 100, a.1 + 400), (a.0 + 499, a.1 + 599));
        tool(Item::Tool(Tool::Draw(Kind::Highlight)));
        drag((a.0 + 120, a.1 + 700), (a.0 + 480, a.1 + 700));
        tool(Item::Tool(Tool::Draw(Kind::Text)));
        click((a.0 + 1200, a.1 + 500));
        type_text("السلام Unix");
        press(&[VK_BACK]);
        press(&[VK_CONTROL, VK_S]);
        press(&[VK_CONTROL, VK_Z]);
        press(&[VK_CONTROL, VK_Y]);
        press(&[VK_DELETE]);
        press(&[VK_RETURN]);
        type_text("abc");
        ms(100);
        out.shot(&format!("typing-{percent}"));
        press(&[VK_ESCAPE]);
        assert!(app.overlay(), "Esc while typing must not end the capture");
        tool(Item::Tool(Tool::Draw(Kind::Arrow))); // nothing selected: no handles on screen
        go((a.0 + 5, a.1 + 5));
        ms(500);
        let shown = grab().crop(area).unwrap();
        out.shot(&format!("tools-{percent}"));
        press(&[VK_RETURN]);
        app.clean(out);
        let got = clipboard();
        out.keep("tools-copy", &got);
        let block = (18.0 * s + 0.5).floor() as i32;
        for y in 100..300 {
            for x in 100..500 {
                let corner = (100 + (x - 100) / block * block, 100 + (y - 100) / block * block);
                assert_eq!(at(&got, x, y), at(&got, corner.0, corner.1), "the block at {corner:?} is not flat");
            }
        }
        for (p, painted) in [((100, 500), true), ((499, 500), true), ((99, 500), false), ((300, 500), false), ((300, 700), true)] {
            assert_eq!(at(&got, p.0, p.1) != wanted(p.0 + area.x, p.1 + area.y), painted, "pixel {p:?}");
        }
        let text = changed(&got, area, 510).expect("text in the copy");
        assert!(text.2 <= 1203 && text.0 < 1200 - (60.0 * s) as i32, "Arabic text at {text:?}");
        assert!(text.3 - text.1 > (40.0 * s) as i32, "two lines of text: {text:?}");
        // Without room above the area its size label lies inside, at the right end. It is not exported.
        let label = |i: usize| (i as u32 % area.w) as f64 > area.w as f64 - 120.0 * s && ((i as u32 / area.w) as f64) < 40.0 * s;
        let pairs = shown.rgba.chunks(4).zip(got.rgba.chunks(4)).enumerate();
        let differ = pairs.filter(|(i, (a, b))| !label(*i) && (0..3).any(|c| a[c].abs_diff(b[c]) > 60)).count();
        assert!(differ < 400, "the copy differs from the screen in {differ} pixels");

        // A click takes the window under the pointer (here the pattern), Enter repeats the last area.
        app.capture(out);
        go((500, 400));
        ms(200);
        out.shot(&format!("window-{percent}"));
        click((500, 400));
        press(&[VK_RETURN]);
        app.clean(out);
        exact(&clipboard(), whole, "the clicked window");
        app.capture(out);
        drag(a, b);
        press(&[VK_RETURN]);
        app.clean(out);
        app.capture(out);
        press(&[VK_RETURN]);
        ms(400);
        press(&[VK_RETURN]);
        app.clean(out);
        exact(&clipboard(), area, "the repeated area");

        // Tools by key, moving by arrow key, and the quick save.
        app.capture(out);
        drag(a, b);
        press(&[VK_C]);
        drag((a.0 + 100, a.1 + 100), (a.0 + 299, a.1 + 199));
        press(&[VK_RIGHT]);
        press(&[VK_N]);
        [500, 600].into_iter().for_each(|x| click((a.0 + x, a.1 + 150)));
        ms(200);
        out.shot(&format!("cover-{percent}"));
        press(&[VK_CONTROL, VK_SHIFT, VK_S]);
        app.clean(out);
        let saved: Vec<_> = std::fs::read_dir(quick()).unwrap().map(|f| f.unwrap().path()).collect();
        assert_eq!(saved.len(), 1, "one quick save: {saved:?}");
        let got = read_png(&saved[0]);
        std::fs::remove_file(&saved[0]).unwrap();
        let mut left = got.clone();
        for y in 100..200 {
            for x in 101..301 {
                assert_eq!(at(&got, x, y), [0x15, 0x18, 0x1e], "covered pixel {x},{y}");
            }
        }
        let mut wipe = |x0: i32, y0: i32, x1: i32, y1: i32| {
            for (x, y) in (y0..y1).flat_map(|y| (x0..x1).map(move |x| (x, y))) {
                let i = (y as usize * left.width as usize + x as usize) * 4;
                left.rgba[i..i + 3].copy_from_slice(&wanted(x + area.x, y + area.y));
            }
        };
        wipe(101, 100, 301, 200);
        let r = (17.0 * s + 2.0) as i32;
        for x in [500, 600] {
            assert_ne!(at(&got, x - r / 2, 150), wanted(x - r / 2 + area.x, 150 + area.y), "a numbered circle at {x}");
            wipe(x - r, 150 - r, x + r, 150 + r);
        }
        exact(&left, area, "beside the cover and the numbers");

        // A pinned image lies exactly where it was taken from.
        app.capture(out);
        drag(a, b);
        press(&[VK_CONTROL, VK_P]);
        wait("the pinned image alone", out, || (app.windows().len() == 1 && !app.overlay()).then_some(()));
        let r = app.windows()[0].1;
        assert_eq!((r.left, r.top, r.right, r.bottom), (area.x, area.y, area.right(), area.bottom()), "place of the pinned image");
        drag((700, 500), (760, 540));
        let r = app.windows()[0].1;
        assert!((r.left - area.x - 60).abs() <= 6 && (r.top - area.y - 40).abs() <= 6, "the pinned image moves with the mouse: {r:?}");
        out.shot(&format!("pin-{percent}"));
        press(&[VK_ESCAPE]);
        agree(app, 2, out);
        app.clean(out);

        // Without an area there is nothing to lose. With one, closing asks, and Esc means no.
        app.capture(out);
        press(&[VK_ESCAPE]);
        app.clean(out);
        app.capture(out);
        drag(a, b);
        press(&[VK_ESCAPE]);
        ms(200);
        out.shot(&format!("ask-{percent}"));
        press(&[VK_ESCAPE]);
        ms(200);
        assert!(app.overlay(), "Esc twice must not lose the capture");
        press(&[VK_CONTROL, VK_MENU, VK_S]); // the hotkey asks as well
        ms(200);
        assert!(app.overlay(), "the hotkey must not lose the capture");
        press(&[VK_TAB]);
        press(&[VK_RETURN]);
        app.clean(out);
        println!("ok  {w}x{h} at {percent}%: copy and save are exact, every tool is in place; opened in {opened} ms");
    }

    /// Where the test lets the quick save put its files.
    fn quick() -> PathBuf {
        std::env::temp_dir().join("uni-snap-e2e")
    }

    /// Says yes in a message box of the app: the button for no has the keyboard at first.
    fn agree(app: &App, windows: usize, out: &Out) {
        wait("the question", out, || (app.windows().len() == windows).then_some(()));
        ms(300);
        press(&[VK_TAB]);
        press(&[VK_RETURN]);
        wait("the answer", out, || (app.windows().len() < windows).then_some(()));
    }

    fn helper(args: &[&str]) -> App {
        let child = App(Command::new(std::env::current_exe().unwrap()).args(args).spawn().unwrap());
        while child.windows().is_empty() {
            ms(20);
        }
        ms(500);
        child
    }

    /// The long capture joins the whole page without losing or repeating a row.
    fn long_page(app: &App, out: &Out) {
        let page = helper(&["--page"]);
        app.capture(out);
        click((700, 500)); // selects the window
        press(&[VK_L]);
        ms(1500);
        out.shot("long-running");
        wait("the end of the long capture", out, || {
            ms(400); // looking all the time would keep the app from using the clipboard
            let i = arboard::Clipboard::new().ok()?.get_image().ok()?;
            (i.width == PAGE.0 as usize).then_some(())
        });
        let got = clipboard();
        out.keep("long-copy", &got);
        assert_eq!((got.width, got.height), (PAGE.0 as u32, PAGE.1 as u32));
        for y in 0..PAGE.1 {
            for x in 0..PAGE.0 {
                assert_eq!(at(&got, x, y), printed(x, y), "pixel {x},{y} of the long capture");
            }
        }
        out.shot("long-done");
        drop(page);
        wait("the message to go away", out, || app.windows().is_empty().then_some(()));
        println!("ok  long capture: {} rows joined exactly", got.height);
    }

    fn read_text(app: &App, out: &Out, name: &str, line: &str) {
        let shown = helper(&["--text", line]);
        arboard::Clipboard::new().unwrap().set_text("nothing").unwrap();
        app.capture(out);
        click((700, 350));
        press(&[VK_O]);
        wait("the message about the text", out, || (app.windows().len() == 1 && !app.overlay()).then_some(()));
        ms(300);
        out.shot(&format!("read-{name}"));
        let got = arboard::Clipboard::new().unwrap().get_text().unwrap();
        println!("read ({name}): {line:?} as {got:?}");
        drop(shown);
        wait("the message to go away", out, || app.windows().is_empty().then_some(()));
    }

    /// Two captures, their texts and links, all three exports, a new order, and editing again.
    fn guide(app: &App, out: &Out) {
        let background = App(Command::new(std::env::current_exe().unwrap()).arg("--pattern").spawn().unwrap());
        wait("pattern", out, || (at(&grab(), 300, 200) == wanted(300, 200)).then_some(()));
        ms(300);
        for (a, b) in [((100, 100), (899, 599)), ((200, 200), (799, 499))] {
            app.capture(out);
            ms(200);
            out.shot(&format!("guide-row-{}", a.0));
            drag(a, b);
            press(&[VK_N]);
            click((a.0 + 100, a.1 + 100));
            click((a.0 + 200, a.1 + 100));
            press(&[VK_G]);
            wait("the message about the new capture", out, || (app.windows().len() == 1 && !app.overlay()).then_some(()));
        }
        out.shot("guide-toast");
        drop(background); // it would lie in front of the guide
        assert!(Command::new(EXE).arg("--guide").status().unwrap().success());
        let hwnd = wait("the guide", out, || {
            app.windows().into_iter().find(|(h, r)| r.right - r.left > 700 && unsafe { GetForegroundWindow() } == *h).map(|w| w.0)
        });
        ms(700);
        let press_part = |part: GuidePart| {
            let mut r = RECT::default();
            let _ = unsafe { GetClientRect(hwnd, &mut r) };
            let parts = layout::guide((r.right as f64, r.bottom as f64), scale(), true, 2, 0.0);
            let c = parts.iter().find(|(p, _)| *p == part).unwrap().1.center();
            let mut p = POINT { x: c.x as i32, y: c.y as i32 };
            let _ = unsafe { ClientToScreen(hwnd, &mut p) };
            click((p.x, p.y));
            ms(150);
        };
        press_part(GuidePart::GuideTitle);
        type_text("شرح البرنامج");
        press_part(GuidePart::Shot(0));
        press_part(GuidePart::Number);
        press(&[VK_CONTROL, VK_A]);
        type_text("7");
        press_part(GuidePart::Title);
        type_text("First <step>");
        press(&[VK_TAB]);
        type_text("اضغط هنا");
        press(&[VK_RETURN]);
        type_text("ثم هنا");
        press(&[VK_TAB]);
        type_text("example.com/a?b=1");
        ms(300);
        out.shot("guide");
        let export = |part: GuidePart, name: &str| {
            let file = quick().join(name);
            press_part(part);
            wait("save dialog", out, || (app.windows().len() == 2).then_some(()));
            ms(1200);
            press(&[VK_CONTROL, VK_A]);
            type_text(&file.display().to_string());
            press(&[VK_RETURN]);
            wait("exported file", out, || (app.windows().len() == 1 && file.exists()).then_some(()));
            ms(200);
            std::fs::read(&file).unwrap()
        };
        std::fs::create_dir_all(quick()).unwrap();
        let count = |data: &[u8], what: &str| data.windows(what.len()).filter(|w| *w == what.as_bytes()).count();
        let page = export(GuidePart::Html, "guide.html");
        assert_eq!((count(&page, "data:image/png;base64,"), count(&page, "<a href=\"https://example.com/a?b=1\"")), (2, 1));
        assert_eq!((count(&page, "<b>7</b>First &lt;step&gt;</h2>"), count(&page, "اضغط هنا\nثم هنا"), count(&page, "<h1 dir=\"auto\">شرح البرنامج")), (1, 1, 1));
        let doc = export(GuidePart::Pdf, "guide.pdf");
        assert_eq!((count(&doc, "/URI(https://example.com/a?b=1)"), count(&doc, "/Type/Page/")), (1, 1));
        export(GuidePart::Png, "guide.png");
        let long = read_png(&quick().join("guide.png"));
        assert_eq!(long.width, 800 + 32);
        // The first capture lies in it unchanged, apart from its two numbers.
        let top = (0..long.height as i32 - 500).find(|y| (0..40).all(|x| at(&long, 16 + x, y + 5) == wanted(100 + x, 105))).expect("the first capture in the long image");
        for y in 200..500 {
            assert_eq!(at(&long, 16 + 700, top + y), wanted(800, 100 + y));
        }
        if let Some(d) = &out.0 {
            for f in ["guide.html", "guide.pdf", "guide.png"] {
                std::fs::copy(quick().join(f), d.join(f)).unwrap();
            }
        }

        press_part(GuidePart::Down); // the first capture becomes the second
        ms(400);
        out.shot("guide-moved");
        press_part(GuidePart::Edit);
        wait("the capture for editing", out, || app.overlay().then_some(()));
        ms(500);
        out.shot("guide-edit");
        press(&[VK_N]);
        click((500, 500));
        press(&[VK_G]);
        wait("the guide again", out, || (!app.overlay()).then_some(()));
        ms(500);
        out.shot("guide-edited");
        press_part(GuidePart::Delete);
        agree(app, 2, out);
        ms(300);
        let page = export(GuidePart::Html, "after.html");
        assert_eq!((count(&page, "data:image/png;base64,"), count(&page, "<a ")), (1, 0), "one capture is left");
        press_part(GuidePart::Preview);
        press(&[VK_ESCAPE]);
        app.gone(out);
        std::fs::remove_dir_all(quick()).unwrap();
        println!("ok  guide: two captures, texts, links, PDF, HTML and long image, new order, editing again");
    }

    fn read_png(file: &Path) -> Frame {
        let mut reader = png::Decoder::new(std::io::BufReader::new(std::fs::File::open(file).unwrap())).read_info().unwrap();
        let mut data = vec![0; reader.output_buffer_size().unwrap()];
        let info = reader.next_frame(&mut data).unwrap();
        let rgba = data.chunks(3).flat_map(|p| [p[0], p[1], p[2], 255]).collect();
        Frame { width: info.width, height: info.height, rgba }
    }

    /// The command Windows runs at sign-in.
    fn starts_with_windows() -> Option<String> {
        let (mut data, mut size) = ([0u16; 1024], 2048);
        let key = w!("Software\\Microsoft\\Windows\\CurrentVersion\\Run");
        let r = unsafe { RegGetValueW(HKEY_CURRENT_USER, key, w!("UniSnap"), RRF_RT_REG_SZ, None, Some(data.as_mut_ptr() as _), Some(&mut size)) };
        r.is_ok().then(|| String::from_utf16_lossy(&data[..size as usize / 2 - 1]))
    }

    fn settings(folder: &Path, out: &Out) {
        let _ = std::fs::remove_dir_all(folder);
        let app = App::start();
        let hwnd = wait("settings on the first start", out, || app.windows().first().map(|w| w.0));
        ms(700);
        out.shot("settings-ar");
        assert!(starts_with_windows().is_some_and(|c| c.contains("uni-snap.exe")), "autostart is on by default");
        let config = || Config::parse(&std::fs::read_to_string(folder.join("config.json")).unwrap_or_default());
        let mut rtl = true;
        let mut press_part = |part: Part| {
            let (parts, _) = layout::settings(scale(), rtl, false);
            let c = parts.iter().find(|(p, _)| *p == part).unwrap().1.center();
            let mut p = POINT { x: c.x as i32, y: c.y as i32 };
            let _ = unsafe { ClientToScreen(hwnd, &mut p) };
            click((p.x, p.y));
            ms(200);
            if let Part::Lang(l) = part {
                rtl = l == Lang::Ar;
            }
        };
        press_part(Part::Autostart);
        assert_eq!(starts_with_windows(), None, "autostart can be turned off");
        press_part(Part::Lang(Lang::En));
        press_part(Part::Theme(Theme::Dark));
        assert_eq!((config().lang, config().theme), (Lang::En, Theme::Dark));
        out.shot("settings-en-dark");
        press_part(Part::HotkeyButton);
        press(&[VK_K]);
        out.shot("settings-invalid");
        press(&[VK_CONTROL, VK_SHIFT, VK_K]);
        ms(200);
        assert_eq!(config().hotkey, "Ctrl+Shift+KeyK");
        press_part(Part::HotkeyButton);
        press(&[VK_CONTROL, VK_MENU, VK_S]);
        ms(200);
        assert_eq!(config().hotkey, "Ctrl+Alt+KeyS");
        press_part(Part::Theme(Theme::Light));
        press_part(Part::Lang(Lang::Ar));
        assert!(!config().auto_update);
        press(&[VK_ESCAPE]);
        app.gone(out);
        println!("ok  settings: autostart, language, theme and hotkey change and are stored");
    }

    pub fn all(dir: Option<PathBuf>) {
        let _ = unsafe { SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2) };
        if let Some(d) = &dir {
            std::fs::create_dir_all(d).unwrap();
        }
        let out = Out(dir);
        let folder = PathBuf::from(std::env::var_os("APPDATA").unwrap()).join("iq.unitoolapp.snap");
        settings(&folder, &out);

        let _ = std::fs::remove_dir_all(quick());
        let file = folder.join("config.json");
        let config = Config { save_folder: quick().display().to_string(), ..Config::parse(&std::fs::read_to_string(&file).unwrap()) };
        std::fs::write(&file, config.to_json()).unwrap();
        let app = App::start();
        ms(1500);
        assert!(app.windows().is_empty(), "only the tray icon");
        assert_eq!(starts_with_windows(), None, "a new start must not undo the user's choice");
        println!("idle before any capture: {:.2}% of one core, {:.1} MB", app.cpu(5), app.memory());
        let mut failed = Vec::new();
        for percent in [100, 125, 150, 175, 200] {
            if !set_scale(percent) {
                println!("SKIPPED {percent}%: this display does not offer it");
            } else if std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| at_scale(&app, percent, &out))).is_err() {
                failed.push(percent);
                (0..3).for_each(|_| {
                    press(&[VK_ESCAPE]);
                    ms(400);
                });
            }
        }
        set_scale(100);
        ms(1000);
        guide(&app, &out);
        long_page(&app, &out);
        read_text(&app, &out, "english", "Hello Uni Snap 2026");
        read_text(&app, &out, "arabic", "مرحبا بكم في البرنامج");
        let (cpu, memory) = (app.cpu(5), app.memory());
        println!("idle after all captures: {cpu:.2}% of one core, {memory:.1} MB");
        assert!(failed.is_empty(), "failed at {failed:?}");
        assert!(cpu < 1.0, "not idle in the tray");
        let files: Vec<_> = std::fs::read_dir(&folder).unwrap().map(|f| f.unwrap().file_name()).collect();
        assert_eq!(files, ["config.json"], "captures must not leave files behind");

        // A second start only shows the settings of the first.
        let mut second = App::start();
        assert!(second.0.wait().unwrap().success());
        wait("settings after a second start", &out, || (app.windows().len() == 1).then_some(()));
        drop(app);

        unsafe { RegisterHotKey(None, 1, MOD_CONTROL | MOD_ALT, VK_S.0 as u32) }.expect("take the hotkey");
        let app = App::start();
        wait("settings when the hotkey is taken", &out, || (!app.windows().is_empty()).then_some(()));
        ms(500);
        out.shot("hotkey-taken");
        println!("ok  one running copy, and a taken hotkey is reported");
    }
}
