"""
How long after a key the list on the screen changes: the Kojast try-out window and Everything's
own window, timed the same way in one session.

NOT PORTED: the try-out window this script drives was `spikes/ui`, which the desktop window in
`desktop/` has replaced (finding X85). That window writes other lines to its timing log
(`--timing-log`, not KOJAST_UI_LOG) and has another layout, so this script does not run against
it as it is. The window's own figures come from its `--script` and `--timing-log`.

  python bench/windows/gui_latency.py --root C:\\Code --report bench/results/raw/NAME.log [--video FILE]

Keys are posted to each window (the keyboard is not taken) and the part of the screen that shows
the list is copied again and again; a copy that differs from the one before is a change. The
display shows a new picture only at its refresh, so nothing finer than one refresh can be seen.
The Kojast window also writes its own times (KOJAST_UI_LOG), which splits its delay into the
engine, the reading of the answer, and the drawing.

It opens a new Everything window and closes it again; no setting of Everything is changed, and its
window is put back where it was before it is closed. It makes and removes small files under
target/ (git-ignored). The mouse pointer is moved to a corner. Needs numpy.

The output holds counts and timings only: no result name or path. A video, if asked for, shows
the lists, so it belongs in private/.
"""
import argparse
import ctypes
import os
import statistics
import subprocess
import sys
import tempfile
import time
from ctypes import c_int, c_long, c_size_t, c_uint32, c_void_p, c_wchar_p, wintypes

import numpy

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import everything_ipc as ev  # noqa: E402
import kojast_vs_everything as engine  # noqa: E402
from everything_ipc import require, say  # noqa: E402

REPEATS = 5
user32 = ctypes.WinDLL("user32")
gdi32 = ctypes.WinDLL("gdi32")
kernel32 = ctypes.WinDLL("kernel32")
WNDENUMPROC = ctypes.WINFUNCTYPE(c_int, c_void_p, c_void_p)
for function, result, arguments in (
    (user32.EnumWindows, c_int, (WNDENUMPROC, c_void_p)),
    (user32.EnumChildWindows, c_int, (c_void_p, WNDENUMPROC, c_void_p)),
    (user32.GetWindowThreadProcessId, c_uint32, (c_void_p, ctypes.POINTER(c_uint32))),
    (user32.GetWindowTextW, c_int, (c_void_p, c_wchar_p, c_int)),
    (user32.GetClassNameW, c_int, (c_void_p, c_wchar_p, c_int)),
    (user32.GetWindowRect, c_int, (c_void_p, ctypes.POINTER(wintypes.RECT))),
    (user32.GetClientRect, c_int, (c_void_p, ctypes.POINTER(wintypes.RECT))),
    (user32.ClientToScreen, c_int, (c_void_p, ctypes.POINTER(wintypes.POINT))),
    (user32.PostMessageW, c_int, (c_void_p, c_uint32, c_size_t, c_size_t)),
    (user32.SendMessageTimeoutW, c_size_t, (c_void_p, c_uint32, c_size_t, c_void_p, c_uint32, c_uint32, ctypes.POINTER(c_size_t))),
    (user32.SetWindowPos, c_int, (c_void_p, c_void_p, c_int, c_int, c_int, c_int, c_uint32)),
    (user32.ShowWindow, c_int, (c_void_p, c_int)),
    (user32.IsWindow, c_int, (c_void_p,)),
    (user32.GetDC, c_void_p, (c_void_p,)),
    (user32.MapVirtualKeyW, c_uint32, (c_uint32, c_uint32)),
    (user32.GetWindowPlacement, c_int, (c_void_p, c_void_p)),
    (user32.SetWindowPlacement, c_int, (c_void_p, c_void_p)),
    (gdi32.CreateCompatibleDC, c_void_p, (c_void_p,)),
    (gdi32.CreateDIBSection, c_void_p, (c_void_p, c_void_p, c_uint32, ctypes.POINTER(c_void_p), c_void_p, c_uint32)),
    (gdi32.SelectObject, c_void_p, (c_void_p, c_void_p)),
    (gdi32.BitBlt, c_int, (c_void_p, c_int, c_int, c_int, c_int, c_void_p, c_int, c_int, c_uint32)),
):
    function.restype, function.argtypes = result, arguments

WM_SETTEXT, WM_GETTEXT, WM_CLOSE, WM_KEYDOWN, WM_KEYUP, WM_CHAR = 0x0C, 0x0D, 0x10, 0x100, 0x101, 0x102
EM_SETSEL, LVM_GETITEMCOUNT = 0xB1, 0x1004
# Heights, in points, of what lies above and below the list in the Kojast window.
TOP, BOTTOM = 56, 30
VK = {"\b": 0x08, "\x1b": 0x1B, ".": 0xBE, " ": 0x20, "pagedown": 0x22}


def wall_us():
    """The system's clock in microseconds since 1970, as finely as the Kojast window's log reads it."""
    stamp = ctypes.c_uint64()
    kernel32.GetSystemTimePreciseAsFileTime(ctypes.byref(stamp))
    return (stamp.value - 116444736000000000) // 10


def windows_of(test):
    found = []

    def each(handle, _):
        if test(handle):
            found.append(handle)
        return 1

    user32.EnumWindows(WNDENUMPROC(each), None)
    return found


def text_of(handle, ask=user32.GetWindowTextW):
    buffer = ctypes.create_unicode_buffer(512)
    ask(handle, buffer, 512)
    return buffer.value


def child(parent, class_name):
    found = []

    def each(handle, _):
        if text_of(handle, user32.GetClassNameW) == class_name:
            found.append(handle)
        return 1

    user32.EnumChildWindows(parent, WNDENUMPROC(each), None)
    require(found, f"the window has no {class_name}")
    return found[0]


def send(handle, message, first=0, second=None):
    result = c_size_t()
    ok = user32.SendMessageTimeoutW(handle, message, first, second, 2, 5000, ctypes.byref(result))  # SMTO_ABORTIFHUNG
    require(ok, f"a window did not answer message {message:#x} within 5 s")
    return result.value


def screen_rect(handle):
    rect = wintypes.RECT()
    user32.GetWindowRect(handle, ctypes.byref(rect))
    return rect.left, rect.top, rect.right, rect.bottom


class Region:
    """A part of the screen, copied into memory on request."""

    def __init__(self, left, top, right, bottom):
        self.left, self.top, self.width, self.height = left, top, right - left, bottom - top
        require(self.width > 50 and self.height > 50, "the part of the screen to watch is too small")
        header = (c_uint32 * 10)(40, self.width, c_uint32(-self.height).value, 1 | (32 << 16), 0, 0, 0, 0, 0, 0)
        self.screen = user32.GetDC(None)
        self.memory = gdi32.CreateCompatibleDC(self.screen)
        bits = c_void_p()
        bitmap = gdi32.CreateDIBSection(self.screen, header, 0, ctypes.byref(bits), None, 0)
        require(bitmap and bits, "no memory for the copy of the screen")
        gdi32.SelectObject(self.memory, bitmap)
        size = self.width * self.height * 4
        self.pixels = numpy.ctypeslib.as_array((ctypes.c_ubyte * size).from_address(bits.value))

    def copy(self):
        gdi32.BitBlt(self.memory, 0, 0, self.width, self.height, self.screen, self.left, self.top, 0x00CC0020)
        return self.pixels


def watch(region, actions, quiet=0.45, limit=12.0, need_change=True):
    """Does `actions`, a list of (seconds from the start, function), and watches the region.
    Returns the moments, in seconds from the start, of each action (in the order of `by_time`) and of
    each change seen, and the system's clock at the start. Ends when nothing has changed for `quiet`
    seconds after the last action and the first change."""
    last_picture = region.copy().copy()
    actions = by_time(actions)
    done, changes = [], []
    start, start_wall = time.perf_counter(), wall_us()
    while True:
        now = time.perf_counter() - start
        while len(done) < len(actions) and now >= actions[len(done)][0]:
            actions[len(done)][1]()
            done.append(time.perf_counter() - start)
        picture = region.copy()
        seen = time.perf_counter() - start
        if not numpy.array_equal(picture, last_picture):
            last_picture = picture.copy()
            changes.append(seen)
        if len(done) == len(actions):
            since = seen - max(changes[-1] if changes else 0, done[-1] if done else 0)
            if since > quiet and (changes or not need_change):
                break
            if seen - (done[-1] if done else 0) > limit:
                break
    return done, changes, start_wall


def by_time(actions):
    return sorted(actions, key=lambda action: action[0])


def key_moments(actions, done):
    """The moments at which keys went down: an action with a third part that is False is not one."""
    return [moment for action, moment in zip(by_time(actions), done) if len(action) < 3 or action[2]]


def refresh_time(region):
    """How long one copy of the region takes, in milliseconds: the step of this script's clock."""
    begin = time.perf_counter()
    for _ in range(50):
        region.copy()
    return (time.perf_counter() - begin) * 1000 / 50


class KojastWindow:
    name = "kojast"

    def __init__(self, program, root, place):
        self.log_path = os.path.join(tempfile.gettempdir(), f"kojast-ui-{os.getpid()}.log")
        self.process = subprocess.Popen([program, "--root", root], env={**os.environ, "KOJAST_UI_LOG": self.log_path})
        self.log = None
        self.handle = None
        for _ in range(100):
            found = windows_of(lambda handle: self.owner(handle) == self.process.pid and text_of(handle).startswith("Kojast"))
            if found:
                self.handle = found[0]
                break
            time.sleep(0.1)
        require(self.handle, "the Kojast window did not appear")
        user32.SetWindowPos(self.handle, c_void_p(-1), *place, 0x0010)  # topmost, not activated
        self.log = open(self.log_path, encoding="utf-8")
        self.lines = []
        began = time.perf_counter()
        while not any(line[1] == "status" and line[2] == "live" for line in self.read_log()):
            require(self.process.poll() is None, "the Kojast window ended")
            require(time.perf_counter() - began < 600, "Kojast was not live within 10 minutes")
            time.sleep(0.5)
        self.ready = time.perf_counter() - began
        child_pid = subprocess.run(
            ["pwsh", "-NoProfile", "-Command",
             f"(Get-CimInstance Win32_Process -Filter \"ParentProcessId={self.process.pid} AND Name='kojast.exe'\").ProcessId"],
            capture_output=True, text=True).stdout.strip()
        self.pids = {"kojast-ui (the window)": self.process.pid, "kojast (its engine)": int(child_pid)}
        left, top = wintypes.POINT(0, 0), None
        user32.ClientToScreen(self.handle, ctypes.byref(left))
        client = wintypes.RECT()
        user32.GetClientRect(self.handle, ctypes.byref(client))
        # The list only: not the bar with the search box above it, nor the line of figures below it.
        scale = user32.GetDpiForWindow(c_void_p(self.handle)) / 96
        self.region = Region(left.x, left.y + round(TOP * scale), left.x + client.right,
                             left.y + client.bottom - round(BOTTOM * scale))

    @staticmethod
    def owner(handle):
        pid = c_uint32()
        user32.GetWindowThreadProcessId(handle, ctypes.byref(pid))
        return pid.value

    def read_log(self):
        new = [line.rstrip("\n").split("\t") for line in self.log.readlines()]
        self.lines += new
        return new

    def key(self, code):
        """A key going down now; it is let go 35 ms later, as a finger does."""
        scan = user32.MapVirtualKeyW(code, 0)
        extended = (1 << 24) if 0x21 <= code <= 0x28 else 0
        down = 1 | (scan << 16) | extended
        user32.PostMessageW(self.handle, WM_KEYDOWN, code, down)
        return lambda: user32.PostMessageW(self.handle, WM_KEYUP, code, down | (1 << 30) | (1 << 31))

    def typing(self, text, gap):
        actions = []
        for place, letter in enumerate(text):
            code = VK.get(letter, ord(letter.upper()))
            ups = []
            actions.append((place * gap, lambda code=code, ups=ups: ups.append(self.key(code))))
            actions.append((place * gap + 0.035, lambda ups=ups: ups.pop(0)(), False))
        return actions

    def clear(self):
        return self.typing("\x1b", 0.05)

    def page_down(self):
        return self.typing(["pagedown"], 0.05)

    def text(self):
        typed = [line for line in self.lines if line[1] == "typed"]
        return typed[-1][2] if typed and len(typed[-1]) > 2 else ""

    def drawn(self, text, lines):
        """The log's lines for the last list made for `text` among `lines`, if it was drawn: (listing, drawn)."""
        lists = [line for line in lines if line[1] == "listing" and line[3] == text]
        drawn = [line for line in lines if lists and line[1] == "drawn" and line[2] == lists[-1][2]]
        return (lists[-1], drawn[-1]) if drawn else None

    def wait_empty(self):
        """After the box was emptied: until the list of everything is drawn, which takes over a second."""
        self.read_log()
        mark = max((place for place, line in enumerate(self.lines) if line[1] == "typed"), default=-1)
        if mark < 0 or self.text() != "":
            return
        began = time.perf_counter()
        while not self.drawn("", self.lines[mark:]) and time.perf_counter() - began < 15:
            time.sleep(0.05)
            self.read_log()
        time.sleep(0.3)

    def close(self):
        user32.PostMessageW(self.handle, WM_CLOSE, 0, 0)
        self.process.wait(timeout=30)
        self.log.close()
        os.remove(self.log_path)


class EverythingWindow:
    name = "everything"

    def __init__(self, place, prefix=""):
        program = subprocess.run(["pwsh", "-NoProfile", "-Command",
                                  "(Get-Process Everything | Where-Object Path | Select-Object -First 1).Path"],
                                 capture_output=True, text=True).stdout.strip()
        require(program, "the running Everything's program file was not found")
        is_main = lambda handle: text_of(handle, user32.GetClassNameW) == "EVERYTHING"  # noqa: E731
        before = set(windows_of(is_main))
        subprocess.Popen([program, "-newwindow"])
        self.handle = None
        for _ in range(100):
            new = [handle for handle in windows_of(is_main) if handle not in before]
            if new:
                self.handle = new[0]
                break
            time.sleep(0.1)
        require(self.handle, "Everything did not open a new window; its own window is left alone")
        self.placement = (c_uint32 * 11)(44)
        user32.GetWindowPlacement(self.handle, self.placement)
        user32.ShowWindow(self.handle, 1)
        user32.SetWindowPos(self.handle, c_void_p(-1), *place, 0x0010)
        time.sleep(1.0)
        self.edit = child(self.handle, "Edit")
        self.list = child(self.handle, "SysListView32")
        self.prefix = prefix
        self.region = Region(*screen_rect(self.list))
        pid = c_uint32()
        user32.GetWindowThreadProcessId(self.handle, ctypes.byref(pid))
        self.pids = {"Everything (its window's process)": pid.value}

    def typing(self, text, gap):
        return [(place * gap, lambda letter=letter: user32.PostMessageW(self.edit, WM_CHAR, ord(letter), 1))
                for place, letter in enumerate(text)]

    def clear(self):
        def empty():
            send(self.edit, WM_SETTEXT, 0, ctypes.cast(ctypes.c_wchar_p(self.prefix), c_void_p))
            send(self.edit, EM_SETSEL, len(self.prefix), c_void_p(len(self.prefix)))
        return [(0, empty)]

    def page_down(self):
        return [(0, lambda: user32.PostMessageW(self.list, WM_KEYDOWN, 0x22, 1 | (0x51 << 16) | (1 << 24))),
                (0.035, lambda: user32.PostMessageW(self.list, WM_KEYUP, 0x22, 0xC1510001 | (1 << 24)))]

    def text(self):
        buffer = ctypes.create_unicode_buffer(512)
        send(self.edit, WM_GETTEXT, 512, ctypes.cast(buffer, c_void_p))
        return buffer.value[len(self.prefix):] if buffer.value.startswith(self.prefix) else buffer.value

    def rows(self):
        return send(self.list, LVM_GETITEMCOUNT)

    def read_log(self):
        return []

    def wait_empty(self):
        pass

    def close(self):
        user32.SetWindowPos(self.handle, c_void_p(-2), 0, 0, 0, 0, 0x0013)  # no longer topmost
        user32.SetWindowPlacement(self.handle, self.placement)
        user32.PostMessageW(self.handle, WM_CLOSE, 0, 0)


def settle(window):
    """Empties the box and waits until the list has stopped changing."""
    watch(window.region, window.clear(), quiet=0.8, limit=6.0, need_change=False)
    window.wait_empty()
    window.read_log()


def median_line(label, values, unit="ms"):
    values = [value for value in values if value is not None]
    if not values:
        say(f"    {label:<44} no change seen")
        return None
    shown = " ".join(f"{value:.0f}" for value in values)
    say(f"    {label:<44} median {statistics.median(values):7.0f} {unit}   runs {shown}")
    return statistics.median(values)


def typed_scenario(window, title, text, gap):
    say(f"  {title}: {text!r}, {'keys 5 ms apart' if gap < 0.02 else f'one key every {gap * 1000:.0f} ms'}")
    first, last, updates, wrong, missing = [], [], [], 0, 0
    inner = {"engine": [], "reading and sorting the answer": [], "last key to the text in the box": [],
             "last key to the list laid out": []}
    for _ in range(REPEATS):
        settle(window)
        actions = window.typing(text, gap)
        done, changes, start_wall = watch(window.region, actions, quiet=1.5)
        keys = key_moments(actions, done)
        first.append((changes[0] - keys[0]) * 1000 if changes else None)
        last.append((changes[-1] - keys[-1]) * 1000 if changes else None)
        updates.append(len(changes))
        lines = window.read_log()
        if window.text() != text:
            wrong += 1
        if window.name != "kojast":
            continue
        # The Kojast window's own account of the list for the whole text.
        typed = [line for line in lines if line[1] == "typed" and line[2:3] == [text]]
        shown = window.drawn(text, lines)
        if not typed or not shown:
            missing += 1
            continue
        listing, drawn = shown
        since_key = lambda line: (int(line[0]) - start_wall) / 1000 - keys[-1] * 1000  # noqa: E731
        inner["engine"].append(int(listing[6]) / 1000)
        inner["reading and sorting the answer"].append((int(listing[7]) - int(listing[6])) / 1000)
        inner["last key to the text in the box"].append(since_key(typed[-1]))
        inner["last key to the list laid out"].append(since_key(drawn))
    result = {
        "first": median_line("first key to first change on screen", first),
        "last": median_line("last key to last change on screen", last),
    }
    say(f"    {'changes of the list seen':<44} {' '.join(map(str, updates))}")
    if wrong:
        say(f"    NOTE: in {wrong} of {REPEATS} runs the box did not end with the whole text")
    if missing:
        say(f"    NOTE: in {missing} of {REPEATS} runs its log shows no list drawn for the whole text")
    for label, values in inner.items():
        if values:
            result[label] = median_line(f"its own log: {label}", values)
    return result


def scroll_scenario(window):
    say("  page down, 15 times, 150 ms apart, in the list of everything")
    settle(window)
    times = []
    for _ in range(15):
        done, changes, _ = watch(window.region, window.page_down(), quiet=0.12, limit=1.0)
        times.append((changes[0] - done[0]) * 1000 if changes else None)
    return median_line("key to first change on screen", times)


def live_scenario(window, folder):
    say("  a file whose name matches the search is made, then removed")
    settle(window)
    watch(window.region, window.typing("kojastlivegui", 0.005), quiet=1.5, limit=6.0, need_change=False)
    time.sleep(2.5)
    made, removed = [], []
    for number in range(REPEATS):
        path = os.path.join(folder, f"kojastlivegui-{os.getpid()}-{number}.tmp")
        for times, act in ((made, lambda: open(path, "wb").close()), (removed, lambda: os.remove(path))):
            done, changes, _ = watch(window.region, [(0.2, act)], quiet=1.0, limit=20.0)
            times.append((changes[0] - done[0]) * 1000 if changes else None)
            time.sleep(1.0)
    return median_line("file made to the row on screen", made), median_line("file removed to the row gone", removed)


def memory(label, windows):
    say(label)
    facts = {}
    for window in windows:
        for name, pid in window.pids.items():
            facts[name] = engine.memory_line(name, [pid])
    return facts


def video(path, windows, screen):
    say()
    say(f"VIDEO, not measured: the same keys to both windows at once, recorded to {os.path.basename(path)}")
    for window in windows:
        settle(window)
    recorder = subprocess.Popen(
        ["ffmpeg", "-y", "-loglevel", "error", "-f", "gdigrab", "-framerate", "30", "-offset_x", "0", "-offset_y", "0",
         "-video_size", f"{screen[0]}x{screen[1]}", "-i", "desktop", "-c:v", "libx264", "-preset", "veryfast",
         "-crf", "27", "-pix_fmt", "yuv420p", path], stdin=subprocess.PIPE)
    time.sleep(2.0)
    for text, gap, rest in (("readme", 0.15, 3.0), ("e", 0.15, 3.5), ("cargo.toml", 0.12, 3.0), ("zzqqxx", 0.12, 2.5)):
        actions = [action for window in windows for action in window.typing(text, gap)]
        watch(windows[0].region, actions, quiet=rest, limit=rest + 4, need_change=False)
        actions = [action for window in windows for action in window.clear()]
        watch(windows[0].region, actions, quiet=2.0, limit=6.0, need_change=False)
    recorder.communicate(b"q", timeout=60)
    say(f"  written: {os.path.getsize(path) / 1e6:.1f} MB" if os.path.isfile(path) else "  ffmpeg wrote nothing")


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("--root", required=True)
    parser.add_argument("--report", required=True)
    parser.add_argument("--kojast-ui", default=os.path.join("target", "release", "kojast-ui.exe"))
    parser.add_argument("--video", help="also record both windows side by side to this file (needs ffmpeg)")
    options = parser.parse_args()
    root = os.path.abspath(options.root)
    require(os.path.isfile(options.kojast_ui), f"{options.kojast_ui} is not built")
    user32.SetProcessDpiAwarenessContext(c_void_p(-4))  # this process counts in real pixels
    kernel32.SetThreadExecutionState(0x80000000 | 0x00000001 | 0x00000002)  # stay awake, display on
    width, height = user32.GetSystemMetrics(0), user32.GetSystemMetrics(1)
    half, tall = width // 2, height - 60
    user32.SetCursorPos(width - 1, height - 1)

    say("Kojast try-out window and Everything's window: from a key to the list on the screen")
    say()
    say("Counts and timings only. No result name or path is in this file.")
    say(f"command         python bench/windows/gui_latency.py --root {root} --report {options.report.replace(chr(92), '/')}"
        f"{' --video FILE' if options.video else ''}")
    say()
    say("MACHINE")
    say(f"started         {time.strftime('%Y-%m-%d %H:%M:%S %z')}")
    ev.say_state()
    mode = subprocess.run(["pwsh", "-NoProfile", "-Command",
                           "(Get-CimInstance Win32_VideoController | Where-Object CurrentRefreshRate | "
                           "ForEach-Object { \"$($_.CurrentHorizontalResolution)x$($_.CurrentVerticalResolution) at "
                           "$($_.CurrentRefreshRate) Hz\" }) -join ', '"], capture_output=True, text=True).stdout.strip()
    say(f"display         {mode}; windows {half}x{tall} pixels, side by side, kept on top")
    commit = subprocess.run(["git", "rev-parse", "--short", "HEAD"], capture_output=True, text=True).stdout.strip()
    say(f"kojast-ui       {options.kojast_ui}, {os.path.getsize(options.kojast_ui)} bytes, the try-out window as it is in the "
        f"working tree on top of commit {commit} (not committed)")

    kojast = KojastWindow(options.kojast_ui, root, (0, 0, half, tall))
    everything = EverythingWindow((half, 0, half, tall))
    windows = [kojast, everything]
    library = ev.Everything(ev.DLL)
    say(f"everything      {library.GetMajorVersion()}.{library.GetMinorVersion()}.{library.GetRevision()}."
        f"{library.GetBuildNumber()}, a new window; it searches all it holds, {library.total('')} entries")
    say(f"kojast          first scan of {root} finished {kojast.ready:.0f} s after its window appeared")
    say(f"clock           one copy of the watched part of the screen takes {refresh_time(kojast.region):.1f} ms (Kojast, "
        f"{kojast.region.width}x{kojast.region.height}) and {refresh_time(everything.region):.1f} ms (Everything, "
        f"{everything.region.width}x{everything.region.height}); a change shows at the display's next refresh")
    say()
    start = memory("MEMORY AND PROCESSOR at the start, both windows open and idle", windows)

    scenarios = [
        ("one letter, most entries match", "e", 0.005),
        ("a word typed", "readme", 0.12),
        ("a word, fast", "config", 0.005),
        ("a name with a dot, fast", "cargo.toml", 0.005),
        ("no match, fast", "zzqqxx", 0.005),
    ]
    table = {}
    for window in windows:
        say()
        say(f"{window.name.upper()}, milliseconds, {REPEATS} runs each, the box emptied before each")
        for title, text, gap in scenarios:
            table[(window.name, title)] = typed_scenario(window, title, text, gap)
        say("  emptying the box, back to the list of everything")
        times = []
        for _ in range(REPEATS):
            watch(window.region, window.typing("readme", 0.005), quiet=1.5, limit=8.0)
            done, changes, _ = watch(window.region, window.clear(), quiet=1.5, limit=8.0)
            times.append((changes[-1] - done[0]) * 1000 if changes else None)
        table[(window.name, "empty")] = median_line("key to last change on screen", times)
        table[(window.name, "scroll")] = scroll_scenario(window)

    say()
    say("EVERYTHING LIMITED TO THE ROOT, the same with a path term before the text")
    scoped = '"' + root.rstrip("\\") + '\\" '
    everything.prefix = scoped
    for title, text, gap in scenarios:
        table[("everything root", title)] = typed_scenario(everything, title, text, gap)
    everything.prefix = ""

    say()
    say("A CHANGE ON THE DISK, until the open list shows it")
    folder = os.path.join("target", "live-gui")
    made = []
    probe = folder
    while probe and not os.path.isdir(probe):
        made.append(probe)
        probe = os.path.dirname(probe)
    os.makedirs(folder, exist_ok=True)
    time.sleep(3)
    for window in windows:
        say(f" {window.name}")
        table[(window.name, "live")] = live_scenario(window, folder)
    for path in made:
        os.rmdir(path)

    say()
    end = memory("MEMORY AND PROCESSOR at the end", windows)
    say("Processor seconds used in between: " + ", ".join(
        f"{name} {end[name]['cpu'] - start[name]['cpu']:.1f}" for name in start))

    say()
    say("SUMMARY, medians in milliseconds, from the last key to the last change of the list on the screen")
    say(f"{'':<34} {'kojast':>8} {'everything':>11} {'everything, root':>17}")
    for title, text, _ in scenarios:
        cells = [table[(name, title)]["last"] for name in ("kojast", "everything", "everything root")]
        say(f"{title + ' (' + text + ')':<34} " + " ".join(
            f"{'-' if cell is None else format(cell, '.0f'):>{width}}" for cell, width in zip(cells, (8, 11, 17))))
    for label, key in (("emptying the box", "empty"), ("page down", "scroll")):
        cells = [table[(name, key)] for name in ("kojast", "everything")]
        say(f"{label:<34} " + " ".join(f"{'-' if cell is None else format(cell, '.0f'):>{width}}"
                                       for cell, width in zip(cells, (8, 11))))
    for place, label in enumerate(("file made, to the row on screen", "file removed, to the row gone")):
        cells = [table[(name, "live")][place] for name in ("kojast", "everything")]
        say(f"{label:<34} " + " ".join(f"{'-' if cell is None else format(cell, '.0f'):>{width}}"
                                       for cell, width in zip(cells, (8, 11))))

    if options.video:
        video(options.video, windows, (width, tall))
    for window in windows:
        settle(window)
        window.close()
    say()
    say("MACHINE AFTERWARDS")
    ev.say_state()
    say(f"ended           {time.strftime('%Y-%m-%d %H:%M:%S %z')}")
    with open(options.report, "x", encoding="utf-8", newline="\n") as file:
        file.write("\n".join(ev.lines) + "\n")


if __name__ == "__main__":
    main()
