"""Musi-Co's own title bar on Windows.

The window keeps its normal Windows frame on the left, right and bottom (so resizing, snapping, the shadow and the
minimize/maximize animations stay native), but the caption strip at the top is removed: the page's top bar takes
its place and draws the app name and the minimize / maximize / close buttons itself.

- Dragging: the page marks its top bar with the CSS `app-region: drag`; WebView2 then treats it as the title bar
  (drag, Aero snap, double-click to maximize, right-click for the system menu). Older WebView2 runtimes fall back
  to pywebview's drag region.
- Resizing from the top edge: a thin strip of the window itself stays above the page and answers as the top border.
- The buttons call `action()` through the server, which posts the same system commands the native buttons send,
  so closing still asks about unsaved changes.

Everything here is a no-op on other systems, and any failure leaves the normal Windows title bar in place.
"""
import sys

WIN = sys.platform == "win32"

WM_SIZE, WM_NCDESTROY, WM_NCCALCSIZE, WM_NCHITTEST = 0x0005, 0x0082, 0x0083, 0x0084
WM_SYSCOMMAND = 0x0112
SC_MINIMIZE, SC_MAXIMIZE, SC_RESTORE, SC_CLOSE = 0xF020, 0xF030, 0xF120, 0xF060
HTCLIENT, HTTOP, HTTOPLEFT, HTTOPRIGHT = 1, 12, 13, 14
GWLP_WNDPROC = -4
SWP_NOSIZE, SWP_NOMOVE, SWP_NOZORDER, SWP_NOACTIVATE, SWP_FRAMECHANGED = 0x1, 0x2, 0x4, 0x10, 0x20
SIZE_MAXIMIZED = 2
TOP_STRIP = 4  # logical pixels of window kept above the page for resizing from the top edge

if WIN:
    import ctypes
    from ctypes import wintypes

    u32 = ctypes.WinDLL("user32", use_last_error=True)
    LRESULT = ctypes.c_ssize_t
    LONG_PTR = ctypes.c_ssize_t
    WPARAM, LPARAM = ctypes.c_size_t, ctypes.c_ssize_t
    WNDPROC = ctypes.WINFUNCTYPE(LRESULT, wintypes.HWND, ctypes.c_uint, WPARAM, LPARAM)
    u32.SetWindowLongPtrW.restype = LONG_PTR
    u32.SetWindowLongPtrW.argtypes = [wintypes.HWND, ctypes.c_int, LONG_PTR]
    u32.CallWindowProcW.restype = LRESULT
    u32.CallWindowProcW.argtypes = [LONG_PTR, wintypes.HWND, ctypes.c_uint, WPARAM, LPARAM]
    u32.PostMessageW.argtypes = [wintypes.HWND, ctypes.c_uint, WPARAM, LPARAM]
    u32.IsZoomed.argtypes = [wintypes.HWND]
    u32.IsIconic.argtypes = [wintypes.HWND]
    u32.GetWindowRect.argtypes = [wintypes.HWND, ctypes.POINTER(wintypes.RECT)]
    u32.SetWindowPos.argtypes = [wintypes.HWND, wintypes.HWND, ctypes.c_int, ctypes.c_int, ctypes.c_int, ctypes.c_int, ctypes.c_uint]
    try:
        u32.GetDpiForWindow.argtypes = [wintypes.HWND]
        u32.GetDpiForWindow.restype = ctypes.c_uint
    except AttributeError:
        pass


class _F:
    hwnd = 0
    form = None          # the pywebview WinForms form
    old = 0              # the window procedure we wrap
    proc = None          # our ctypes callback (kept alive here)
    on = False           # Musi-Co's title bar is active
    native_drag = False  # WebView2 handles app-region: drag
    error = ""


def _scale() -> float:
    try:
        return (u32.GetDpiForWindow(_F.hwnd) or 96) / 96
    except Exception:
        return 1.0


def _strip_px() -> int:
    return max(2, round(TOP_STRIP * _scale()))


def _set_strip(maximized: bool):
    """Keep a few pixels of window above the page (for top-edge resizing), none when maximized."""
    form = _F.form
    if form is None:
        return
    try:
        from System.Windows.Forms import Padding
        top = 0 if maximized else _strip_px()
        if form.Padding.Top != top:
            form.Padding = Padding(0, top, 0, 0)
    except Exception as e:
        print("titlebar strip:", e, flush=True)


def _wndproc(hwnd, msg, wp, lp):
    try:
        if msg == WM_NCCALCSIZE and wp:
            # Let Windows size the frame as usual, then give the caption (and the top border) to the page.
            rc = ctypes.cast(lp, ctypes.POINTER(wintypes.RECT))  # NCCALCSIZE_PARAMS starts with the new window rect
            top, bottom = rc[0].top, rc[0].bottom
            res = u32.CallWindowProcW(_F.old, hwnd, msg, wp, lp)
            border = bottom - rc[0].bottom  # how much Windows took for the bottom border
            # maximized windows hang over the screen edge by one border: keep that much off the top
            rc[0].top = top + (border if u32.IsZoomed(hwnd) else 0)
            return res
        if msg == WM_NCHITTEST:
            res = u32.CallWindowProcW(_F.old, hwnd, msg, wp, lp)
            if res == HTCLIENT and not u32.IsZoomed(hwnd):
                # only the strip above the page reaches the window itself: it is the top border
                y = ctypes.c_short((lp >> 16) & 0xFFFF).value
                x = ctypes.c_short(lp & 0xFFFF).value
                r = wintypes.RECT()
                u32.GetWindowRect(hwnd, ctypes.byref(r))
                if y < r.top + _strip_px() + 1:
                    corner = round(12 * _scale())
                    return HTTOPLEFT if x < r.left + corner else HTTOPRIGHT if x >= r.right - corner else HTTOP
            return res
        if msg == WM_SIZE:
            _set_strip(wp == SIZE_MAXIMIZED)
        if msg == WM_NCDESTROY:
            old = _F.old
            u32.SetWindowLongPtrW(hwnd, GWLP_WNDPROC, old)
            _F.on = False
            return u32.CallWindowProcW(old, hwnd, msg, wp, lp)
    except Exception as e:  # never let an error escape into the window procedure
        print("titlebar:", e, flush=True)
    return u32.CallWindowProcW(_F.old, hwnd, msg, wp, lp)


def enable_webview_drag():
    """Before the window opens: ask WebView2 to treat `app-region: drag` areas as the title bar."""
    if not WIN:
        return
    try:
        from webview.platforms import edgechromium
        cls = edgechromium.EdgeChrome
        if getattr(cls, "_musico_drag", False):
            return
        orig = cls.on_webview_ready

        def on_webview_ready(self, sender, args):
            try:
                if args.IsSuccess:
                    sender.CoreWebView2.Settings.IsNonClientRegionSupportEnabled = True
                    _F.native_drag = True
            except Exception as e:  # WebView2 runtime older than 123
                print("titlebar: WebView2 drag regions not available:", e, flush=True)
            return orig(self, sender, args)

        cls.on_webview_ready = on_webview_ready
        cls._musico_drag = True
    except Exception as e:
        print("titlebar: could not prepare WebView2:", e, flush=True)
    try:  # the fallback drag (older runtimes) should only start on the bar itself, never on its buttons or knobs
        import webview
        webview.settings["DRAG_REGION_DIRECT_TARGET_ONLY"] = True
    except Exception:
        pass


def install(win, hwnd: int) -> bool:
    """Called once the window is shown: replace the Windows caption with Musi-Co's own bar."""
    if not WIN or not hwnd or _F.on:
        return _F.on
    def setup():
        _F.proc = WNDPROC(_wndproc)
        addr = ctypes.cast(_F.proc, ctypes.c_void_p).value
        ctypes.set_last_error(0)
        old = u32.SetWindowLongPtrW(hwnd, GWLP_WNDPROC, addr)
        if not old:
            raise OSError(ctypes.get_last_error(), "SetWindowLongPtrW failed")
        _F.old = old
        _F.on = True
        if _F.form is not None:
            try:
                _set_strip(bool(u32.IsZoomed(hwnd)))
            except Exception as e:
                print("titlebar strip:", e, flush=True)
        # make Windows ask for the new frame size now
        u32.SetWindowPos(hwnd, None, 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE | SWP_FRAMECHANGED)

    try:
        _F.hwnd, _F.form = hwnd, getattr(win, "native", None)
        if _F.form is not None:
            # on the window's own thread, like every other change to the form
            from System import Func, Type
            _F.form.Invoke(Func[Type](lambda: setup()))
        else:
            setup()
        if not _F.on:
            raise OSError("the window did not take the new frame")
        print("titlebar: Musi-Co title bar on" + ("" if _F.native_drag else " (fallback drag)"), flush=True)
    except Exception as e:
        _F.on, _F.error = False, str(e)
        print("titlebar: keeping the Windows title bar:", e, flush=True)
    return _F.on


def set_color(color: str) -> None:
    """Paint the strip above the page in the top bar's colour (it follows the theme)."""
    form = _F.form
    if not (WIN and _F.on and form is not None and color):
        return
    try:
        from System import Func, Type
        from System.Drawing import ColorTranslator

        def apply():
            form.BackColor = ColorTranslator.FromHtml(color)
        form.Invoke(Func[Type](apply))
    except Exception as e:
        print("titlebar colour:", e, flush=True)


def state() -> dict:
    on = bool(WIN and _F.on and _F.hwnd)
    return {
        "custom": on,
        "native_drag": on and _F.native_drag,
        "maximized": bool(on and u32.IsZoomed(_F.hwnd)),
        "error": _F.error,
    }


def action(act: str) -> dict:
    """minimize · maximize (toggles) · close: the same system commands the Windows buttons send."""
    if not (WIN and _F.hwnd):
        return state()
    cmd = {"minimize": SC_MINIMIZE, "close": SC_CLOSE, "restore": SC_RESTORE, "maximize": SC_MAXIMIZE}.get(act)
    if act == "maximize" and u32.IsZoomed(_F.hwnd):
        cmd = SC_RESTORE
    if cmd:
        u32.PostMessageW(_F.hwnd, WM_SYSCOMMAND, cmd, 0)
    return state()
