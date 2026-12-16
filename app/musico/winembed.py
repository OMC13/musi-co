"""Showing a plugin's own window inside the Musi-Co window (Windows).

The plugin's editor is a normal Windows window that lives in the plugin's helper process. Musi-Co makes it a
child of its main window, takes away its frame, and keeps it over the right place in the page: the page sends
where its plugin area is, and this moves and clips the window there. If that can't be done, the editor floats
above Musi-Co as a window that belongs to it (Musi-Co's icon and name, no extra taskbar button).

Everything here is a no-op on other systems, so the rest of Musi-Co can call it anywhere.
"""
import os
import sys
import time

WIN = sys.platform == "win32"

GWL_STYLE, GWL_EXSTYLE, GWLP_HWNDPARENT = -16, -20, -8
WS_CHILD, WS_POPUP, WS_VISIBLE = 0x40000000, 0x80000000, 0x10000000
WS_CAPTION, WS_THICKFRAME, WS_SYSMENU = 0x00C00000, 0x00040000, 0x00080000
WS_MINIMIZEBOX, WS_MAXIMIZEBOX, WS_CLIPSIBLINGS, WS_CLIPCHILDREN = 0x00020000, 0x00010000, 0x04000000, 0x02000000
WS_EX_APPWINDOW, WS_EX_TOOLWINDOW, WS_EX_WINDOWEDGE, WS_EX_DLGMODALFRAME = 0x40000, 0x80, 0x100, 0x1
WS_EX_CLIENTEDGE, WS_EX_STATICEDGE, WS_EX_TOPMOST = 0x200, 0x20000, 0x8
SWP_NOSIZE, SWP_NOMOVE, SWP_NOZORDER, SWP_NOACTIVATE = 0x1, 0x2, 0x4, 0x10
SWP_FRAMECHANGED, SWP_SHOWWINDOW, SWP_HIDEWINDOW, SWP_NOOWNERZORDER, SWP_ASYNC = 0x20, 0x40, 0x80, 0x200, 0x4000
HWND_TOP = 0
SW_HIDE, SW_SHOWNOACTIVATE = 0, 4
WM_SETICON = 0x80

if WIN:
    import ctypes
    from ctypes import wintypes

    u32 = ctypes.WinDLL("user32", use_last_error=True)
    g32 = ctypes.WinDLL("gdi32", use_last_error=True)
    LONG_PTR = ctypes.c_ssize_t
    HWND = wintypes.HWND
    u32.GetWindowLongPtrW.restype = LONG_PTR
    u32.GetWindowLongPtrW.argtypes = [HWND, ctypes.c_int]
    u32.SetWindowLongPtrW.restype = LONG_PTR
    u32.SetWindowLongPtrW.argtypes = [HWND, ctypes.c_int, LONG_PTR]
    u32.SetParent.restype = HWND
    u32.SetParent.argtypes = [HWND, HWND]
    u32.SetWindowPos.argtypes = [HWND, HWND, ctypes.c_int, ctypes.c_int, ctypes.c_int, ctypes.c_int, ctypes.c_uint]
    u32.GetClientRect.argtypes = [HWND, ctypes.POINTER(wintypes.RECT)]
    u32.GetWindowRect.argtypes = [HWND, ctypes.POINTER(wintypes.RECT)]
    u32.ScreenToClient.argtypes = [HWND, ctypes.POINTER(wintypes.POINT)]
    u32.IsWindow.argtypes = [HWND]
    u32.IsWindowVisible.argtypes = [HWND]
    u32.ShowWindow.argtypes = [HWND, ctypes.c_int]
    u32.GetWindowThreadProcessId.argtypes = [HWND, ctypes.POINTER(wintypes.DWORD)]
    u32.GetClassNameW.argtypes = [HWND, wintypes.LPWSTR, ctypes.c_int]
    u32.SetWindowTextW.argtypes = [HWND, wintypes.LPCWSTR]
    u32.SetWindowRgn.argtypes = [HWND, ctypes.c_void_p, wintypes.BOOL]
    u32.SendMessageW.argtypes = [HWND, ctypes.c_uint, ctypes.c_void_p, ctypes.c_void_p]
    u32.LoadImageW.restype = ctypes.c_void_p
    u32.LoadImageW.argtypes = [ctypes.c_void_p, wintypes.LPCWSTR, ctypes.c_uint, ctypes.c_int, ctypes.c_int, ctypes.c_uint]
    g32.CreateRectRgn.restype = ctypes.c_void_p
    g32.CreateRectRgn.argtypes = [ctypes.c_int] * 4
    ENUMPROC = ctypes.WINFUNCTYPE(wintypes.BOOL, HWND, wintypes.LPARAM)
    u32.EnumWindows.argtypes = [ENUMPROC, wintypes.LPARAM]
    u32.EnumChildWindows.argtypes = [HWND, ENUMPROC, wintypes.LPARAM]


def match_dpi(parent: int) -> str:
    """Make this process see pixels the way the Musi-Co window does (call before the plugin opens any window).
    Windows refuses to put a window inside one that counts pixels differently."""
    if not WIN:
        return ""
    try:
        ctx = None
        if parent:
            u32.GetWindowDpiAwarenessContext.restype = ctypes.c_void_p
            u32.GetWindowDpiAwarenessContext.argtypes = [HWND]
            ctx = u32.GetWindowDpiAwarenessContext(parent)
        u32.SetProcessDpiAwarenessContext.argtypes = [ctypes.c_void_p]
        if ctx and u32.SetProcessDpiAwarenessContext(ctx):
            return "matched"
        if u32.SetProcessDpiAwarenessContext(ctypes.c_void_p(-4)):  # per-monitor v2, like WebView2 hosts
            return "pmv2"
    except Exception:
        pass
    return ""


def _class(hwnd) -> str:
    buf = ctypes.create_unicode_buffer(128)
    u32.GetClassNameW(hwnd, buf, 128)
    return buf.value


def _rect(hwnd, client=False):
    r = wintypes.RECT()
    (u32.GetClientRect if client else u32.GetWindowRect)(hwnd, ctypes.byref(r))
    return r.left, r.top, r.right - r.left, r.bottom - r.top


def find_own_window(timeout: float = 10.0, stop=None) -> int:
    """The plugin editor: the biggest visible top-level window of this process."""
    if not WIN:
        return 0
    pid = os.getpid()
    end = time.time() + timeout
    while time.time() < end and not (stop and stop.is_set()):
        found = []

        def cb(hwnd, _):
            p = wintypes.DWORD()
            u32.GetWindowThreadProcessId(hwnd, ctypes.byref(p))
            if p.value == pid and u32.IsWindowVisible(hwnd):
                _, _, w, h = _rect(hwnd)
                if w > 40 and h > 40:
                    found.append((w * h, hwnd))
            return True
        u32.EnumWindows(ENUMPROC(cb), 0)
        if found:
            return max(found)[1]
        time.sleep(0.05)
    return 0


def client_size(hwnd) -> tuple[int, int]:
    if not WIN or not hwnd:
        return 0, 0
    _, _, w, h = _rect(hwnd, client=True)
    return w, h


def alive(hwnd) -> bool:
    return bool(WIN and hwnd and u32.IsWindow(hwnd))


def page_origin(parent: int) -> tuple[int, int]:
    """Where the page (the browser view) starts inside the Musi-Co window, in its client pixels."""
    if not WIN or not parent:
        return 0, 0
    best = []

    def cb(hwnd, _):
        c = _class(hwnd)
        if c.startswith("Chrome_RenderWidgetHostHWND") or c.startswith("Chrome_WidgetWin"):
            x, y, w, h = _rect(hwnd)
            best.append((0 if c.startswith("Chrome_RenderWidgetHostHWND") else 1, -w * h, x, y))
        return True
    u32.EnumChildWindows(parent, ENUMPROC(cb), 0)
    if not best:
        return 0, 0
    _, _, x, y = min(best)
    pt = wintypes.POINT(x, y)
    u32.ScreenToClient(parent, ctypes.byref(pt))
    return pt.x, pt.y


class Embed:
    """One plugin window shown inside the Musi-Co window (or floating above it)."""

    def __init__(self, hwnd: int, parent: int, title: str = "", icon: str = ""):
        self.hwnd, self.parent, self.title, self.icon = hwnd, parent, title, icon
        self.embedded = False
        self.visible = False
        self.style = self.exstyle = 0
        self.origin = (0, 0)
        self.origin_at = 0.0
        self.top_at = 0.0
        self.last = None
        if WIN and hwnd:
            self.style = u32.GetWindowLongPtrW(hwnd, GWL_STYLE)
            self.exstyle = u32.GetWindowLongPtrW(hwnd, GWL_EXSTYLE)

    def size(self) -> tuple[int, int]:
        return client_size(self.hwnd)

    def embed(self) -> bool:
        """Make the editor a frameless child of the Musi-Co window, hidden until the page says where it goes."""
        if not WIN or not self.hwnd or not self.parent:
            return False
        w, h = self.size()
        u32.ShowWindow(self.hwnd, SW_HIDE)
        st = (self.style & ~(WS_POPUP | WS_CAPTION | WS_THICKFRAME | WS_SYSMENU | WS_MINIMIZEBOX | WS_MAXIMIZEBOX | WS_VISIBLE)) | WS_CHILD | WS_CLIPSIBLINGS | WS_CLIPCHILDREN
        ex = self.exstyle & ~(WS_EX_APPWINDOW | WS_EX_WINDOWEDGE | WS_EX_DLGMODALFRAME | WS_EX_CLIENTEDGE | WS_EX_STATICEDGE | WS_EX_TOPMOST)
        u32.SetWindowLongPtrW(self.hwnd, GWL_STYLE, st)
        u32.SetWindowLongPtrW(self.hwnd, GWL_EXSTYLE, ex)
        ctypes.set_last_error(0)
        old = u32.SetParent(self.hwnd, self.parent)
        if not old and ctypes.get_last_error():
            # Windows said no (usually the two windows count pixels differently): float it instead
            u32.SetWindowLongPtrW(self.hwnd, GWL_STYLE, self.style)
            u32.SetWindowLongPtrW(self.hwnd, GWL_EXSTYLE, self.exstyle)
            return False
        u32.SetWindowPos(self.hwnd, HWND_TOP, -32000, -32000, w, h, SWP_FRAMECHANGED | SWP_NOACTIVATE)
        self.embedded = True
        self.visible = False
        self.last = None
        return True

    def place(self, x: int, y: int, cx: int, cy: int, cw: int, ch: int, vis: bool):
        """Put the editor's top-left at (x, y) of the page and show only the part (cx, cy, cw, ch) of it."""
        if not (WIN and self.embedded and alive(self.hwnd)):
            return
        if time.time() - self.origin_at > 1.0:
            self.origin = page_origin(self.parent)
            self.origin_at = time.time()
        ox, oy = self.origin
        vis = bool(vis and cw > 0 and ch > 0)
        key = (x + ox, y + oy, cx, cy, cw, ch, vis)
        if key == self.last:
            if vis and time.time() - self.top_at > 0.5:
                # keep it above the page's own windows (the browser view can reorder them when it resizes)
                u32.SetWindowPos(self.hwnd, HWND_TOP, 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE)
                self.top_at = time.time()
            return
        self.top_at = time.time()
        self.last = key
        if not vis:
            if self.visible:
                u32.ShowWindow(self.hwnd, SW_HIDE)
                self.visible = False
            return
        w, h = self.size()
        rgn = g32.CreateRectRgn(cx, cy, min(w, cx + cw), min(h, cy + ch))
        u32.SetWindowRgn(self.hwnd, rgn, True)  # Windows owns the region now
        u32.SetWindowPos(self.hwnd, HWND_TOP, x + ox, y + oy, 0, 0, SWP_NOSIZE | SWP_NOACTIVATE | (0 if self.visible else SWP_SHOWWINDOW))
        self.visible = True

    def float(self) -> bool:
        """Let the editor float above Musi-Co as its own window that belongs to Musi-Co."""
        if not WIN or not alive(self.hwnd):
            return False
        if self.embedded:
            u32.ShowWindow(self.hwnd, SW_HIDE)
            u32.SetWindowRgn(self.hwnd, None, True)
            u32.SetParent(self.hwnd, None)
            u32.SetWindowLongPtrW(self.hwnd, GWL_STYLE, self.style & ~WS_VISIBLE)
            u32.SetWindowLongPtrW(self.hwnd, GWL_EXSTYLE, self.exstyle)
            self.embedded = False
        if self.parent:
            u32.SetWindowLongPtrW(self.hwnd, GWLP_HWNDPARENT, self.parent)  # owner: stays above Musi-Co, no taskbar button
            ex = u32.GetWindowLongPtrW(self.hwnd, GWL_EXSTYLE) & ~WS_EX_APPWINDOW
            u32.SetWindowLongPtrW(self.hwnd, GWL_EXSTYLE, ex)
        if self.title:
            u32.SetWindowTextW(self.hwnd, self.title)
        if self.icon and os.path.exists(self.icon):
            big = u32.LoadImageW(None, self.icon, 1, 32, 32, 0x10)
            small = u32.LoadImageW(None, self.icon, 1, 16, 16, 0x10)
            if big:
                u32.SendMessageW(self.hwnd, WM_SETICON, ctypes.c_void_p(1), ctypes.c_void_p(big))
            if small:
                u32.SendMessageW(self.hwnd, WM_SETICON, ctypes.c_void_p(0), ctypes.c_void_p(small))
        # a little in from the Musi-Co window's top-left, so it doesn't open somewhere else on the screen
        x, y = 120, 120
        if self.parent:
            px, py, _, _ = _rect(self.parent)
            x, y = px + 160, py + 140
        u32.SetWindowPos(self.hwnd, HWND_TOP, x, y, 0, 0, SWP_NOSIZE | SWP_FRAMECHANGED | SWP_SHOWWINDOW)
        self.visible = True
        return True
