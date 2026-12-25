"""Drives the real UniSnap.exe on a Windows desktop and compares its output with the screen, pixel by pixel.

    python tests/windows_e2e.py path\\to\\uni-snap.exe output_folder

It moves the mouse, types keys, uses the clipboard and changes the display scale, so run it on a test
machine. It stops UniSnap and deletes UniSnap's own settings. Needs: pip install pillow psutil
"""
import base64, ctypes, io, json, os, shutil, subprocess, sys, tempfile, time, traceback, winreg
from ctypes import wintypes as w
from pathlib import Path

import psutil
from PIL import Image, ImageChops, ImageGrab

u = ctypes.WinDLL("user32", use_last_error=True)
u.SetProcessDpiAwarenessContext(ctypes.c_void_p(-4))  # per monitor v2: real pixels everywhere

if sys.argv[1] == "--pattern":  # child process: a full-screen window in which every pixel differs
    import tkinter as tk
    from PIL import ImageTk
    root = tk.Tk()
    W, H = u.GetSystemMetrics(0), u.GetSystemMetrics(1)
    img = Image.new("RGB", (W, H))
    img.putdata([(x & 255, y & 255, (x >> 8) << 4 | y >> 8) for y in range(H) for x in range(W)])
    root.overrideredirect(True)
    root.attributes("-topmost", True)  # other windows must not come forward between two captures
    root.geometry(f"{W}x{H}+0+0")
    photo = ImageTk.PhotoImage(img)
    tk.Label(root, image=photo, bd=0, highlightthickness=0).place(x=0, y=0)
    root.mainloop()
    sys.exit()

EXE, OUT = Path(sys.argv[1]).resolve(), Path(sys.argv[2]).resolve()
OUT.mkdir(parents=True, exist_ok=True)
CONFIG = Path(os.environ["APPDATA"]) / "iq.unitoolapp.snap"
CTRL, ALT, ENTER, ESC, S = 0x11, 0x12, 0x0D, 0x1B, 0x53


def shot(name):
    """Saves a screenshot, and prints a small copy so it can also be seen from the log alone."""
    image = ImageGrab.grab().convert("RGB")
    image.save(OUT / f"{name}.png")
    small, data = image.resize((800, 800 * image.height // image.width)), io.BytesIO()
    small.save(data, "JPEG", quality=45)
    print(f"IMAGE {name} {base64.b64encode(data.getvalue()).decode()}", flush=True)


def wait(what, test, seconds=20):
    end = time.perf_counter() + seconds
    while time.perf_counter() < end:
        got = test()
        if got:
            return got
        time.sleep(0.005)
    shot("failure")
    raise AssertionError(f"timed out: {what}")


def press(*keys):
    for k in keys:
        u.keybd_event(k, 0, 0, 0)
    for k in reversed(keys):
        u.keybd_event(k, 0, 2, 0)


def click(x, y):
    u.SetCursorPos(int(x), int(y))
    time.sleep(0.2)
    u.mouse_event(2, 0, 0, 0, 0)
    u.mouse_event(4, 0, 0, 0, 0)
    time.sleep(0.3)


class KeyInput(ctypes.Structure):
    class Key(ctypes.Structure):
        _fields_ = [("vk", w.WORD), ("scan", w.WORD), ("flags", w.DWORD), ("time", w.DWORD), ("extra", ctypes.c_void_p), ("pad", ctypes.c_byte * 8)]
    _fields_ = [("type", w.DWORD), ("ki", Key)]


def type_text(text):
    """Types letters of any language, whatever the keyboard layout is."""
    for ch in text:
        for flags in (4, 6):
            i = KeyInput(1, KeyInput.Key(0, ord(ch), flags, 0, None))
            assert u.SendInput(1, ctypes.byref(i), ctypes.sizeof(i)) == 1, "SendInput failed"
        time.sleep(0.02)


def drag(a, b):
    u.SetCursorPos(*a)
    time.sleep(0.1)
    u.mouse_event(2, 0, 0, 0, 0)
    for i in range(1, 11):
        u.SetCursorPos(*(a[n] + (b[n] - a[n]) * i // 10 for n in (0, 1)))
        time.sleep(0.02)
    time.sleep(0.1)
    u.mouse_event(4, 0, 0, 0, 0)
    time.sleep(0.2)


def windows(pid):
    """Uni Snap's windows on screen: [(title, (left, top, right, bottom))]. Its libraries also keep
    tiny helper windows without this title, which draw nothing."""
    found = []

    @ctypes.WINFUNCTYPE(w.BOOL, w.HWND, w.LPARAM)
    def each(h, _):
        owner = w.DWORD()
        u.GetWindowThreadProcessId(h, ctypes.byref(owner))
        if owner.value == pid and u.IsWindowVisible(h):
            r, t = w.RECT(), ctypes.create_unicode_buffer(200)
            u.GetWindowRect(h, ctypes.byref(r))
            u.GetWindowTextW(h, t, 200)
            if r.right > r.left and t.value == "Uni Snap":
                found.append((t.value, (r.left, r.top, r.right, r.bottom)))
        return True

    u.EnumWindows(each, 0)
    return found


def screen():
    return u.GetSystemMetrics(0), u.GetSystemMetrics(1)


class App:
    def __enter__(self):
        self.p = subprocess.Popen([str(EXE)])
        return self

    def __exit__(self, *_):
        for c in psutil.Process(self.p.pid).children(recursive=True):
            c.kill()
        self.p.kill()
        self.p.wait()

    def overlay(self):
        return any(r == (0, 0, *screen()) for _, r in windows(self.p.pid))

    def settings(self):
        return [r for t, r in windows(self.p.pid) if t == "Uni Snap" and r != (0, 0, *screen())]

    def capture(self):
        t = time.perf_counter()
        press(CTRL, ALT, S)
        wait("overlay to appear", self.overlay)
        ms = (time.perf_counter() - t) * 1000
        time.sleep(0.5)
        assert self.overlay(), f"the overlay moved: {windows(self.p.pid)}"
        return ms

    def gone(self):
        wait("overlay to hide", lambda: not self.overlay(), 5)

    def cpu(self, seconds):
        root = psutil.Process(self.p.pid)
        def used():
            return sum(sum(p.cpu_times()[:2]) for p in [root, *root.children(recursive=True)])
        a = used()
        time.sleep(seconds)
        return (used() - a) / seconds * 100


def same(got, want, what):
    got, want = got.convert("RGB"), want.convert("RGB")
    assert got.size == want.size, f"{what}: size {got.size}, expected {want.size}"
    box = ImageChops.difference(got, want).getbbox()
    if box:
        got.save(OUT / "got.png"), want.save(OUT / "want.png")
    assert box is None, f"{what}: pixels differ in {box}"


def starts_with_windows():
    """The command Windows runs at sign-in, or None."""
    try:
        with winreg.OpenKey(winreg.HKEY_CURRENT_USER, r"Software\Microsoft\Windows\CurrentVersion\Run") as k:
            return winreg.QueryValueEx(k, "UniSnap")[0]
    except FileNotFoundError:
        return None


def set_scale(percent):
    """Changes the primary display's scale the way Windows Settings does (an undocumented call)."""
    steps = [100, 125, 150, 175, 200, 225, 250, 300, 350]

    class Get(ctypes.Structure):
        _pack_ = 4
        _fields_ = [("type", ctypes.c_int), ("size", w.UINT), ("adapter", ctypes.c_int64), ("id", w.UINT),
                    ("min", ctypes.c_int), ("cur", ctypes.c_int), ("max", ctypes.c_int)]

    class Set(ctypes.Structure):
        _pack_ = 4
        _fields_ = Get._fields_[:4] + [("rel", ctypes.c_int)]

    paths, modes = w.UINT(), w.UINT()
    u.GetDisplayConfigBufferSizes(2, ctypes.byref(paths), ctypes.byref(modes))
    pbuf, mbuf = (ctypes.c_ubyte * (72 * paths.value))(), (ctypes.c_ubyte * (64 * modes.value))()
    if u.QueryDisplayConfig(2, ctypes.byref(paths), pbuf, ctypes.byref(modes), mbuf, None):
        return False
    adapter = int.from_bytes(bytes(pbuf[:8]), "little", signed=True)
    source = int.from_bytes(bytes(pbuf[8:12]), "little")
    g = Get(-3, ctypes.sizeof(Get), adapter, source)
    if u.DisplayConfigGetDeviceInfo(ctypes.byref(g)):
        return False
    rel = steps.index(percent) + g.min
    if not g.min <= rel <= g.max:
        return False
    s = Set(-4, ctypes.sizeof(Set), adapter, source, rel)
    if u.DisplayConfigSetDeviceInfo(ctypes.byref(s)):
        return False
    time.sleep(2)
    return u.GetDpiForSystem() is not None and monitor_dpi() == percent * 96 // 100


def monitor_dpi():
    x, y = w.UINT(), w.UINT()
    u.MonitorFromPoint.restype = ctypes.c_void_p
    m = u.MonitorFromPoint(w.POINT(0, 0), 1)
    ctypes.windll.shcore.GetDpiForMonitor(ctypes.c_void_p(m), 0, ctypes.byref(x), ctypes.byref(y))
    return x.value


def round_trip(app, percent, folder):
    pattern = subprocess.Popen([sys.executable, __file__, "--pattern"])
    try:
        wait("pattern", lambda: ImageGrab.grab().getpixel((300, 200)) == (44, 200, 16))
        before = ImageGrab.grab()
        W, H = screen()
        a, b = (103, 57), (W - 211, H - 173)
        area = (a[0], a[1], b[0] + 1, b[1] + 1)

        ms = app.capture()
        drag(a, b)
        shot(f"overlay-{percent}")
        press(ENTER)
        app.gone()
        same(ImageGrab.grabclipboard(), before.crop(area), f"copy at {percent}%")
        same(ImageGrab.grab(), before, f"screen after copy at {percent}%")

        app.capture()
        drag((0, 0), (W - 1, H - 1))
        press(CTRL, S)
        # The first dialog on a cold machine can take seconds. Keys typed before it would be lost.
        wait("save dialog", lambda: u.IsWindowVisible(u.FindWindowW("#32770", "Save As")))
        time.sleep(1.5)
        shot(f"save-dialog-{percent}")
        target = folder / f"full-{percent}.png"
        press(CTRL, 0x41)
        for ch in str(target):
            vk = u.VkKeyScanW(ord(ch))
            press(*([0x10] if vk >> 8 & 1 else []), vk & 255)
        press(ENTER)
        wait("saved file", target.exists)
        app.gone()
        time.sleep(0.3)
        same(Image.open(target), before, f"save at {percent}%")

        # An arrow: clicks the tool in the Arabic toolbar (second from the right, 63 px into an 801 px wide bar), draws, copies.
        app.capture()
        drag(a, b)
        dpr = monitor_dpi() / 96
        u.SetCursorPos(int(a[0] + 738 * dpr), int(b[1] + 33 * dpr))
        time.sleep(0.2)
        u.mouse_event(2, 0, 0, 0, 0), u.mouse_event(4, 0, 0, 0, 0)
        time.sleep(0.2)
        tail, tip = (a[0] + 200, a[1] + 400), (a[0] + 700, a[1] + 400)
        drag(tail, tip)
        shot(f"arrow-{percent}")
        press(ENTER)  # the spring may still be moving: the copy must have the settled shape
        app.gone()
        got, want = ImageGrab.grabclipboard().convert("RGB"), before.crop(area).convert("RGB")
        assert got.size == want.size
        box = ImageChops.difference(got, want).getbbox()
        if not box or box[0] < 100:
            got.save(OUT / "got.png"), want.save(OUT / "want.png")
        assert box, f"no arrow in the copy at {percent}%"
        # 500 px long, bent 90 px upwards at its middle.
        assert abs(box[0] - 200) < 8 and abs(box[2] - 700) < 8 and 290 < box[1] < 312, f"arrow at {box}"
        r, g, _ = got.getpixel((450, 310))
        assert r > 200 and g < 90, "the settled middle is not painted"

        # Pixelate and Arabic text, the tools at 223 and 103 px from the right end of the toolbar.
        app.capture()
        drag(a, b)
        tool = lambda offset: click(a[0] + (801 - offset) * dpr, b[1] + 33 * dpr)
        tool(223)
        drag((a[0] + 100, a[1] + 100), (a[0] + 499, a[1] + 299))
        tool(103)
        click(a[0] + 1200, a[1] + 500)
        type_text("السلام Uni")
        press(0x2E)  # Delete belongs to the text: nothing to the right of the caret, nothing lost
        press(ESC)
        time.sleep(0.4)
        shot(f"tools-{percent}")
        press(ENTER)
        app.gone()
        got, want = ImageGrab.grabclipboard().convert("RGB"), before.crop(area).convert("RGB")
        block = int(18 * dpr + 0.5)
        for x in range(100, 500, block):
            for y in range(100, 300, block):
                cell = got.crop((x, y, min(x + block, 500), min(y + block, 300)))
                assert len(cell.getcolors()) == 1, f"the block at {x},{y} is not flat"
        changed = ImageChops.difference(got, want)
        text = changed.crop((501, 0, *got.size)).getbbox()
        assert text and text[2] + 501 <= 1203 and text[0] + 501 < 1200 - 60 * dpr, f"Arabic text at {text}"
        changed.paste((0, 0, 0), (100, 100, 500, 300))
        changed.paste((0, 0, 0), (text[0] + 501, text[1], text[2] + 501, text[3]))
        assert changed.getbbox() is None and text[3] - text[1] < 60 * dpr, "something else changed"

        app.capture()
        press(ESC)
        app.gone()
        print(f"ok  {W}x{H} at {percent}% (dpi {monitor_dpi()}): copy, save and cancel are exact, arrow, pixelate and Arabic text are in place; overlay opened in {ms:.0f} ms", flush=True)
    finally:
        pattern.kill()


shutil.rmtree(CONFIG, ignore_errors=True)
with App() as app:
    wait("the settings window on first start", app.settings)
    time.sleep(2)
    shot("first-start")
    # Positions in the 620 px wide settings window at 100%, measured in Arabic, then in English.
    left, top = app.settings()[0][:2]
    assert (starts_with_windows() or "").strip('"').lower() == str(EXE).lower(), f"autostart: {starts_with_windows()}"
    click(left + 528, top + 496)
    wait("autostart to be off", lambda: starts_with_windows() is None, 5)
    lang = lambda: json.loads((CONFIG / "config.json").read_text("utf-8"))["lang"]
    assert lang() == "ar"
    click(left + 179, top + 365)
    wait("English to be stored", lambda: lang() == "en", 5)
    click(left + 310, top + 447)  # dark
    time.sleep(0.6)
    shot("settings-dark-en")
    assert sum(ImageGrab.grab().convert("L").getpixel((left + 12, top + 300 + i)) for i in range(5)) < 5 * 60, "not dark"
    click(left + 135, top + 447)  # light
    click(left + 179, top + 365)
    wait("Arabic to be stored", lambda: lang() == "ar", 5)
print("ok  first start shows the settings; language, theme and autostart change", flush=True)

files_before = set(CONFIG.iterdir())
with App() as app, tempfile.TemporaryDirectory() as tmp:
    time.sleep(4)
    assert starts_with_windows() is None, "a new start must not undo the user's choice"
    assert not windows(app.p.pid), f"nothing should be visible: {windows(app.p.pid)}"
    start = [app.cpu(5) for _ in range(5)]
    print("idle CPU from 4 s after the start, every 5 s:", " ".join(f"{x:.2f}%" for x in start), "of one core", flush=True)
    assert min(start[-2:]) < 1, "not idle in the tray after starting"
    done, failed = [], []
    for percent in (100, 125, 150, 175, 200):
        if monitor_dpi() != percent * 96 // 100 and not set_scale(percent):
            print(f"SKIPPED {percent}%: this display does not offer it", flush=True)
            continue
        try:
            round_trip(app, percent, Path(tmp))
            done.append(percent)
        except Exception:
            traceback.print_exc()
            failed.append(percent)
            for _ in range(3):  # close a dialog or a capture that is still open
                press(ESC)
                time.sleep(0.5)
    set_scale(100)
    time.sleep(3)
    idle = app.cpu(10)
    print(f"idle CPU after captures: {idle:.2f}% of one core", flush=True)
    assert idle < 1, "not idle in the tray"
    assert done and not failed, f"passed at {done}, failed at {failed}"
assert set(CONFIG.iterdir()) == files_before, "captures must not leave files behind"

assert u.RegisterHotKey(None, 1, 3, S), "could not take the hotkey for the test"
with App() as app:
    wait("the settings window when the hotkey is taken", app.settings)
    time.sleep(2)
    shot("hotkey-taken")
u.UnregisterHotKey(None, 1)
print("ok  a taken hotkey opens the settings window", flush=True)
