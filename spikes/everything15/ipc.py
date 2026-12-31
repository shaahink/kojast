"""
Asks a running Everything, of any instance name, over its window messages. The library that
bench/windows/everything_ipc.py uses reaches only the unnamed instance, and `es.exe` adds the start of a
program to every question. This way both versions are asked by the same code.

Standard library only, Windows only. Nothing here changes a setting of Everything or ends it.
"""
import ctypes
import struct
import time
from ctypes import wintypes as w

user32, kernel32 = ctypes.WinDLL("user32", use_last_error=True), ctypes.WinDLL("kernel32", use_last_error=True)
LRESULT = ctypes.c_ssize_t
WNDPROC = ctypes.WINFUNCTYPE(LRESULT, w.HWND, w.UINT, w.WPARAM, w.LPARAM)

CLASS = "EVERYTHING_TASKBAR_NOTIFICATION"
WM_COPYDATA, WM_IPC = 0x4A, 0x400
QUERY2_UNICODE = 18
VERSION, IS_LOADED, IS_BUSY, IS_ADMIN, IS_FAST_SORT = range(4), 401, 402, 403, 410
NAME, PATH, SIZE = 1, 2, 16  # what a reply holds of each row, in this order
BY_NAME, BY_PATH, BY_SIZE_DOWN, BY_TIME_DOWN = 1, 3, 6, 14
ALL = 0xFFFFFFFF


class CopyData(ctypes.Structure):
    _fields_ = [("kind", ctypes.c_size_t), ("size", w.DWORD), ("data", ctypes.c_void_p)]


class WindowClass(ctypes.Structure):
    _fields_ = [("style", w.UINT), ("procedure", WNDPROC), ("a", ctypes.c_int), ("b", ctypes.c_int),
                ("instance", w.HINSTANCE), ("icon", w.HANDLE), ("cursor", w.HANDLE), ("brush", w.HANDLE),
                ("menu", w.LPCWSTR), ("name", w.LPCWSTR)]


kernel32.GetModuleHandleW.restype, kernel32.GetModuleHandleW.argtypes = w.HMODULE, (w.LPCWSTR,)
user32.CreateWindowExW.restype = w.HWND
user32.CreateWindowExW.argtypes = (w.DWORD, w.LPCWSTR, w.LPCWSTR, w.DWORD, *[ctypes.c_int] * 4, w.HWND, w.HMENU,
                                   w.HINSTANCE, w.LPVOID)
user32.DefWindowProcW.restype, user32.DefWindowProcW.argtypes = LRESULT, (w.HWND, w.UINT, w.WPARAM, w.LPARAM)
user32.FindWindowW.restype, user32.FindWindowW.argtypes = w.HWND, (w.LPCWSTR, w.LPCWSTR)
user32.SendMessageTimeoutW.restype = LRESULT
user32.SendMessageTimeoutW.argtypes = (w.HWND, w.UINT, w.WPARAM, w.LPARAM, w.UINT, w.UINT,
                                       ctypes.POINTER(ctypes.c_size_t))
user32.PeekMessageW.argtypes = (ctypes.POINTER(w.MSG), w.HWND, w.UINT, w.UINT, w.UINT)
user32.MsgWaitForMultipleObjects.argtypes = (w.DWORD, w.LPVOID, w.BOOL, w.DWORD, w.DWORD)
user32.GetWindowThreadProcessId.argtypes = (w.HWND, ctypes.POINTER(w.DWORD))


class NoAnswer(Exception):
    pass


class Client:
    """One instance of Everything; `instance` is its name, or empty for the unnamed one."""

    _reply = None
    _window = None

    def __init__(self, instance=""):
        self.name = f"{CLASS}_({instance})" if instance else CLASS
        self.serial = 0
        if Client._window is None:
            Client._make_window()

    @classmethod
    def _make_window(cls):
        def procedure(window, message, wparam, lparam):
            if message == WM_COPYDATA:
                data = ctypes.cast(lparam, ctypes.POINTER(CopyData)).contents
                cls._reply = (data.kind, ctypes.string_at(data.data, data.size))
                return 1
            return user32.DefWindowProcW(window, message, wparam, lparam)

        cls._procedure = WNDPROC(procedure)  # kept, or it would be freed while Windows still calls it
        module = kernel32.GetModuleHandleW(None)
        shape = WindowClass(procedure=cls._procedure, instance=module, name="KOJAST_E0_REPLY")
        if not user32.RegisterClassW(ctypes.byref(shape)):
            raise ctypes.WinError(ctypes.get_last_error())
        cls._window = user32.CreateWindowExW(0, shape.name, None, 0, 0, 0, 0, 0, w.HWND(-3), None, module, None)
        if not cls._window:
            raise ctypes.WinError(ctypes.get_last_error())

    def window(self):
        found = user32.FindWindowW(self.name, None)
        if not found:
            raise NoAnswer("no window of this instance")
        return found

    def is_there(self):
        return bool(user32.FindWindowW(self.name, None))

    def pid(self):
        pid = w.DWORD()
        user32.GetWindowThreadProcessId(self.window(), ctypes.byref(pid))
        return pid.value

    def _send(self, message, wparam, lparam, timeout=60_000):
        result = ctypes.c_size_t()
        if not user32.SendMessageTimeoutW(self.window(), message, wparam, lparam, 0, timeout, ctypes.byref(result)):
            raise NoAnswer("the message was not answered")
        return result.value

    def fact(self, what, detail=0):
        return self._send(WM_IPC, what, detail)

    def version(self):
        return ".".join(str(self.fact(part)) for part in VERSION)

    def query(self, search, most=100, order=BY_NAME, fields=NAME | PATH, timeout=120):
        """(milliseconds until the whole reply is in this process, the total, the reply)."""
        self.serial = self.serial % 1_000_000 + 1
        expected = 0x10000 + self.serial
        text = search.encode("utf-16-le") + b"\0\0"
        body = struct.pack("<7I", Client._window & 0xFFFFFFFF, expected, 0, 0, most, fields, order) + text
        buffer = ctypes.create_string_buffer(body, len(body))
        data = CopyData(QUERY2_UNICODE, len(body), ctypes.cast(buffer, ctypes.c_void_p))
        Client._reply = None
        begin = time.perf_counter_ns()
        if not self._send(WM_COPYDATA, Client._window, ctypes.addressof(data)):
            raise NoAnswer("the question was refused")
        message, limit = w.MSG(), time.monotonic() + timeout
        while Client._reply is None or Client._reply[0] != expected:
            user32.MsgWaitForMultipleObjects(0, None, False, 100, 0x04FF)
            while user32.PeekMessageW(ctypes.byref(message), None, 0, 0, 1):
                user32.DispatchMessageW(ctypes.byref(message))
            if time.monotonic() > limit:
                raise NoAnswer("no reply came")
        elapsed = (time.perf_counter_ns() - begin) / 1e6
        reply = Client._reply[1]
        total, count, _, got_fields, got_order = struct.unpack_from("<5I", reply)
        if count != min(total, most) or got_fields != fields:
            raise NoAnswer(f"a reply of another shape: {count} of {total} rows, fields {got_fields}")
        self.order_given = got_order
        return elapsed, total, reply

    def total(self, search):
        return self.query(search, 0)[1]


def rows(reply):
    """The full paths in a reply that was asked for name and path. For comparing in memory only."""
    count = struct.unpack_from("<I", reply, 4)[0]
    found = []
    for row in range(count):
        at = struct.unpack_from("<I", reply, 20 + 8 * row + 4)[0]
        parts = []
        for _ in range(2):
            length = struct.unpack_from("<I", reply, at)[0]
            parts.append(reply[at + 4:at + 4 + 2 * length].decode("utf-16-le", "surrogatepass"))
            at += 4 + 2 * (length + 1)
        found.append(parts[1].rstrip("\\") + "\\" + parts[0] if parts[1] else parts[0])
    return found
