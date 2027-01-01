#!/usr/bin/env python3
"""Uses the program like a person would, in a KWin of its own: types, clicks, and looks at what arrives in
another window. No window appears, and neither your session nor your files are touched.

    tests/session.py [--program <path>] [test names and options of unittest]

The default is /usr/bin/rusty-emoji. The program needs its .desktop file, because KWin's permission to insert is
tested too. So install the package first, or run tools/install-local.sh. On top of what the program needs, this
needs kwin-wayland, qt6-wayland, dbus-daemon and python3-pyqt6.

Plasma's clipboard is part of the panel, which does not run here. So nobody tests that the old content comes back.
"""
import json, os, pathlib, re, shutil, signal, socket, struct, subprocess, sys, tempfile, threading, time, unittest
from unittest import mock

PATIENCE = 15  # seconds, only used up if something is broken
SCREEN = (1280, 800)
MEMORY_LIMIT = 40  # MB, from AGENTS.md
SOCKET = "rusty-emoji-test"

# From linux/input-event-codes.h
KEYS = {"esc": 1, "backspace": 14, "enter": 28, "ctrl": 29, "shift": 42, "comma": 51, "space": 57, "up": 103, "right": 106, "down": 108}
for first, row in ((16, "qwertyuiop"), (30, "asdfghjkl"), (44, "zxcvbnm")):
    KEYS.update({letter: first + i for i, letter in enumerate(row)})
LEFT_BUTTON = 0x110

# Where things are, see cpp/ui.cpp. The window is in the middle of the screen.
WINDOW = (460, 475)
FIRST_CELL = (40, 125)

# The window that gets the emojis. It prints its whole text after each change.
TARGET = """
import json, sys
from PyQt6.QtCore import QEvent, Qt
from PyQt6.QtWidgets import QApplication, QPlainTextEdit

def tell(**what):
    print(json.dumps(what), flush=True)

class Target(QPlainTextEdit):
    def focusInEvent(self, event):
        super().focusInEvent(event)
        tell(focus=True)
    def focusOutEvent(self, event):
        super().focusOutEvent(event)
        tell(focus=False)
    def event(self, event):
        # Comes before shortcuts and paste. If a test fails, this shows how far the keys got.
        if event.type() == QEvent.Type.ShortcutOverride:
            tell(key=event.key(), modifiers=event.modifiers().value, active=self.isActiveWindow())
        return super().event(event)
    def keyPressEvent(self, event):
        # Like a terminal. Not a QShortcut: on a very busy system, Qt ignores one that comes right after the focus.
        both = Qt.KeyboardModifier.ControlModifier | Qt.KeyboardModifier.ShiftModifier
        if event.key() == Qt.Key.Key_V and event.modifiers() == both:
            tell(terminal=True)
            self.paste()
        else:
            super().keyPressEvent(event)

app = QApplication(sys.argv)
target = Target()
target.textChanged.connect(lambda: tell(text=target.toPlainText()))
target.showMaximized()
app.exec()
"""


class Lines:
    """Collects the output of a process, so that we can wait for a line."""

    def __init__(self, stream):
        self.lines, self.changed, self.ended = [], threading.Condition(), False
        threading.Thread(target=self._read, args=(stream,), daemon=True).start()

    def _read(self, stream):
        with stream:
            for line in stream:
                with self.changed:
                    self.lines.append(line.rstrip("\n"))
                    self.changed.notify_all()
        with self.changed:
            self.ended = True
            self.changed.notify_all()

    def wait(self, fits, what, start=0):
        with self.changed:
            found = lambda: any(fits(line) for line in self.lines[start:])
            self.changed.wait_for(lambda: found() or self.ended, PATIENCE)
            if not found():
                raise AssertionError(f"no {what} in:\n" + "\n".join(self.lines[start:]))


class Input:
    """Presses keys and mouse buttons through KWin's private interface, in Wayland's own format.

    There is no library for that in the distributions, and all we need is a handful of messages.
    """

    def __init__(self, path):
        self.socket = socket.socket(socket.AF_UNIX)
        self.socket.settimeout(PATIENCE)
        self.socket.connect(path)
        self.buffer = b""
        registry, done, self.fake = 2, 3, 4
        self._send(1, 1, struct.pack("=I", registry))
        self._send(1, 0, struct.pack("=I", done))
        name = None
        while True:
            sender, event, data = self._receive()
            if sender == registry and event == 0:
                size = struct.unpack_from("=I", data, 4)[0]
                if data[8 : 8 + size - 1] == b"org_kde_kwin_fake_input":
                    name = struct.unpack_from("=I", data)[0]
            elif sender == done:
                break
        if name is None:
            raise RuntimeError("KWin does not let the test press keys")
        self._send(registry, 0, struct.pack("=I", name) + self._text("org_kde_kwin_fake_input") + struct.pack("=II", 4, self.fake))
        self._send(self.fake, 0, self._text("test") + self._text("test"))

    @staticmethod
    def _text(text):
        data = text.encode() + b"\0"
        return struct.pack("=I", len(data)) + data + b"\0" * (-len(data) % 4)

    def _send(self, target, request, data):
        self.socket.sendall(struct.pack("=II", target, (len(data) + 8) << 16 | request) + data)

    def _take(self, size):
        while len(self.buffer) < size:
            data = self.socket.recv(65536)
            if not data:
                raise RuntimeError("KWin has closed the connection")
            self.buffer += data
        data, self.buffer = self.buffer[:size], self.buffer[size:]
        return data

    def _receive(self):
        sender, rest = struct.unpack("=II", self._take(8))
        return sender, rest & 0xFFFF, self._take((rest >> 16) - 8)

    def key(self, name, pressed):
        self._send(self.fake, 10, struct.pack("=II", KEYS[name], pressed))

    def press(self, *names):
        """One key, or several together such as press("ctrl", "d")."""
        for name in names:
            self.key(name, 1)
        for name in reversed(names):
            self.key(name, 0)

    def type(self, text):
        for letter in text:
            self.press("space" if letter == " " else letter)

    def click(self, x, y):
        self._send(self.fake, 9, struct.pack("=ii", int(x * 256), int(y * 256)))
        for pressed in (1, 0):
            self._send(self.fake, 2, struct.pack("=II", LEFT_BUTTON, pressed))


def wait_until(condition, what):
    end = time.monotonic() + PATIENCE
    while not condition():
        if time.monotonic() > end:
            raise AssertionError(f"timeout: {what}")
        time.sleep(0.01)


def is_listening(path):
    # The file is there a moment before KWin listens.
    with socket.socket(socket.AF_UNIX) as client:
        return client.connect_ex(str(path)) == 0


def start_session():
    global folder, environment, kwin, keys
    folder = pathlib.Path(tempfile.mkdtemp(prefix="rusty-emoji-test-"))
    unittest.addModuleCleanup(shutil.rmtree, folder, ignore_errors=True)
    for name in ("runtime", "home", "kwin", "data/applications", "etc/menus", "cache"):
        (folder / name).mkdir(parents=True, mode=0o700)
    home_data = os.environ.get("XDG_DATA_HOME") or os.path.expanduser("~/.local/share")
    system_data = os.environ.get("XDG_DATA_DIRS") or "/usr/local/share:/usr/share"
    environment = {
        "PATH": os.environ["PATH"],
        "LANG": "C.UTF-8",
        "HOME": str(folder / "home"),
        "XDG_RUNTIME_DIR": str(folder / "runtime"),
        "XDG_DATA_HOME": str(folder / "data"),
        "XDG_DATA_DIRS": f"{home_data}:{system_data}",
        "XDG_CONFIG_HOME": str(folder / "home/.config"),
        "XDG_CONFIG_DIRS": str(folder / "etc"),
        "XDG_CACHE_HOME": str(folder / "cache"),
        "WAYLAND_DISPLAY": SOCKET,
    }
    if "LD_BIND_NOW" in os.environ:
        environment["LD_BIND_NOW"] = os.environ["LD_BIND_NOW"]
    # The test needs the same permission as the program. Turning KWin's check off would hide a broken .desktop file.
    # KWin takes the first entry for a path. Ubuntu has one for Python, which the same name hides.
    python = pathlib.Path(sys.executable).resolve()
    (folder / f"data/applications/{python.name}.desktop").write_text(
        "[Desktop Entry]\nType=Application\nName=rusty-emoji test\n"
        f"Exec={python}\nX-KDE-Wayland-Interfaces=org_kde_kwin_fake_input\n"
    )
    # Comes with Plasma. KDE ignores every .desktop file that is in no menu.
    (folder / "etc/menus/applications.menu").write_text(
        "<Menu><Name>Applications</Name><DefaultAppDirs/><DefaultDirectoryDirs/><Include><All/></Include></Menu>\n"
    )
    offscreen = environment | {"QT_QPA_PLATFORM": "offscreen"}
    subprocess.run(["kbuildsycoca6"], env=offscreen, check=True, capture_output=True)

    log = open(folder / "kwin.log", "w+")
    unittest.addModuleCleanup(log.close)
    size = ["--width", str(SCREEN[0]), "--height", str(SCREEN[1])]
    command = ["dbus-run-session", "--", "kwin_wayland", "--virtual", *size, "--no-lockscreen", "--socket", SOCKET]
    session = {name: value for name, value in environment.items() if name != "WAYLAND_DISPLAY"}
    # Painting without a graphics card. A session of its own, so that we can end all of it.
    session["KWIN_COMPOSE"] = "Q"
    # KWin writes its settings whenever it likes, and the tests empty the other folder.
    session |= {"HOME": str(folder / "kwin"), "XDG_CONFIG_HOME": str(folder / "kwin/.config")}
    kwin = subprocess.Popen(command, env=session, stdout=log, stderr=log, start_new_session=True)
    unittest.addModuleCleanup(stop_session)
    path = folder / "runtime" / SOCKET
    try:
        wait_until(lambda: is_listening(path) or kwin.poll() is not None, "KWin does not start")
        keys = Input(str(path))
        unittest.addModuleCleanup(keys.socket.close)
    except Exception as error:
        log.seek(0)
        raise RuntimeError(f"no session: {error}\n{log.read()}") from error


def stop_session():
    os.killpg(kwin.pid, signal.SIGTERM)
    try:
        kwin.wait(5)
    except subprocess.TimeoutExpired:
        os.killpg(kwin.pid, signal.SIGKILL)
        kwin.wait()


setUpModule = start_session


class Picker:
    """One start of the program, ready to use."""

    def __init__(self, test, program=None):
        self.process = subprocess.Popen(
            [program or PROGRAM, "--verbose"], env=environment, stderr=subprocess.PIPE, text=True
        )
        test.addCleanup(self._clean_up)
        test.picker = self
        self.output = Lines(self.process.stderr)
        self.output.wait(lambda line: "+++ App ready to use +++" in line, "ready message")

    def _clean_up(self):
        self.process.kill()
        self.process.wait()

    def wait_for_end(self):
        code = self.process.wait(PATIENCE)
        if code:
            raise AssertionError(f"exit code {code}:\n" + "\n".join(self.output.lines))


class SessionTest(unittest.TestCase):
    def setUp(self):
        shutil.rmtree(folder / "home")
        self.config = folder / "home/.config/rusty-emoji/config.json"
        self.recents = folder / "home/.local/state/rusty-emoji/recent.json"
        self.config.parent.mkdir(parents=True)
        process = subprocess.Popen(
            [sys.executable, "-c", TARGET],
            env=environment | {"QT_QPA_PLATFORM": "wayland"},
            stdout=subprocess.PIPE,
            text=True,
        )
        self.addCleanup(process.wait)
        self.addCleanup(process.kill)
        self.target = Lines(process.stdout)
        self.target.wait(lambda line: json.loads(line).get("focus"), "focus for the other window")

    def configure(self, **settings):
        self.config.write_text(json.dumps(settings))

    def saved(self, file):
        return json.loads(file.read_text())

    def text(self):
        texts = [json.loads(line).get("text") for line in self.target.lines]
        return next((text for text in reversed(texts) if text is not None), "")

    def assertArrives(self, text):
        try:
            wait_until(lambda: self.text() == text, f"expected {text!r}")
        except AssertionError as error:
            told = "\n".join([*self.target.lines, "and the program said:", *self.picker.output.lines])
            raise AssertionError(f"{error}, but the other window said:\n{told}") from None

    def assertNothingArrives(self):
        time.sleep(0.3)
        self.assertEqual(self.text(), "")

    def test_search_and_enter_inserts(self):
        picker = Picker(self)
        keys.type("thumbs up")
        keys.press("enter")
        self.assertArrives("👍")
        picker.wait_for_end()
        self.assertEqual(self.saved(self.recents), ["👍"])

    def test_german_search(self):
        picker = Picker(self)
        keys.type("hund")
        keys.press("enter")
        self.assertArrives("🐶")
        picker.wait_for_end()

    def test_grid_with_keyboard(self):
        picker = Picker(self)
        keys.press("down")
        keys.press("right")
        keys.press("enter")
        self.assertArrives("😃")
        picker.wait_for_end()

    def test_click(self):
        picker = Picker(self)
        left, top = ((space - size) // 2 for space, size in zip(SCREEN, WINDOW))
        keys.click(left + FIRST_CELL[0], top + FIRST_CELL[1])
        self.assertArrives("😀")
        picker.wait_for_end()

    def test_escape_inserts_nothing(self):
        picker = Picker(self)
        keys.type("dog")
        keys.press("esc")
        picker.wait_for_end()
        self.assertNothingArrives()
        self.assertFalse(self.recents.exists())

    def test_click_outside_closes(self):
        picker = Picker(self)
        keys.click(50, SCREEN[1] - 50)  # the other window fills the screen
        picker.wait_for_end()
        self.assertNothingArrives()

    def test_shift_collects_several(self):
        picker = Picker(self)
        keys.type("thumbs up")
        keys.key("shift", 1)
        keys.press("enter")
        keys.press("enter")
        keys.key("shift", 0)
        self.assertArrives("👍👍")
        picker.wait_for_end()

    def test_keep_open(self):
        self.configure(close_on_select=False)
        picker = Picker(self)
        keys.type("thumbs up")
        keys.press("enter")
        keys.press("enter")
        keys.press("esc")
        keys.press("esc")
        self.assertArrives("👍👍")
        picker.wait_for_end()

    def test_skin_tone(self):
        self.configure(skin_tone="dark")
        picker = Picker(self)
        keys.type("thumbs up")
        keys.press("enter")
        self.assertArrives("👍🏿")
        picker.wait_for_end()

    def test_shortcut_for_terminals(self):
        self.configure(paste_shortcut="ctrl+shift+v")
        picker = Picker(self)
        keys.type("thumbs up")
        keys.press("enter")
        self.assertArrives("👍")
        self.assertIn('{"terminal": true}', self.target.lines)
        picker.wait_for_end()

    def test_favourite_stays(self):
        self.configure(unknown="stays")
        picker = Picker(self)
        keys.press("down")
        keys.press("right")
        keys.press("ctrl", "d")
        keys.press("esc")
        picker.wait_for_end()
        self.assertEqual(self.saved(self.config)["favorites"], ["😃"])
        self.assertEqual(self.saved(self.config)["unknown"], "stays")
        # The next start opens on the favourites.
        picker = Picker(self)
        keys.press("down")
        keys.press("enter")
        self.assertArrives("😃")
        picker.wait_for_end()

    def test_broken_settings(self):
        self.config.write_text("{ broken")
        picker = Picker(self)
        keys.press("down")
        keys.press("ctrl", "d")
        keys.press("esc")
        picker.wait_for_end()
        self.assertEqual(self.saved(self.config)["favorites"], ["😀"])
        self.assertEqual(self.config.with_name("config.json.broken").read_text(), "{ broken")

    def test_browser_gets_dbus(self):
        # It is hidden from Qt, but the browser behind the link needs it.
        script, told = folder / "tools/xdg-open", folder / "browser"
        script.parent.mkdir()
        script.write_text(f'#!/bin/sh\necho "$DBUS_SESSION_BUS_ADDRESS $1" > {told}.new\nmv {told}.new {told}\n')
        script.chmod(0o755)
        bus = "unix:path=/only/for/this/test"
        path = f"{script.parent}:{os.environ['PATH']}"
        with mock.patch.dict(environment, PATH=path, DBUS_SESSION_BUS_ADDRESS=bus):
            Picker(self)
        keys.press("ctrl", "comma")
        for key in ("up", "right", "right", "down", "enter"):
            keys.press(key)
        wait_until(told.exists, "a browser")
        address, link = told.read_text().split()
        self.assertEqual(address, bus)
        self.assertTrue(link.startswith("https://"))

    def test_second_start_replaces_the_first(self):
        first = Picker(self)
        second = Picker(self)
        first.wait_for_end()
        keys.type("thumbs up")
        keys.press("enter")
        self.assertArrives("👍")
        second.wait_for_end()

    def test_copies_without_permission(self):
        # KWin knows the program by its path, and nothing registers this one.
        copy = folder / "unregistered"
        shutil.copy(PROGRAM, copy)
        picker = Picker(self, copy)
        start = len(self.target.lines)
        keys.type("thumbs up")
        keys.press("enter")
        self.target.wait(lambda line: json.loads(line).get("focus"), "focus back", start)
        picker.output.wait(lambda line: "on the clipboard" in line, "message about the clipboard")
        time.sleep(0.2)  # the message comes just before the text, which then stays for a second
        self.assertEqual(self.text(), "")
        keys.press("ctrl", "v")
        self.assertArrives("👍")
        picker.wait_for_end()

    def test_memory(self):
        Picker(self).process.kill()  # the first start also makes the images
        picker = Picker(self)
        time.sleep(0.5)
        memory = pathlib.Path(f"/proc/{picker.process.pid}/smaps_rollup").read_text()
        used = int(re.search(r"^Pss:\s+(\d+)", memory, re.M)[1]) / 1024
        self.assertLess(used, MEMORY_LIMIT)
        keys.press("esc")
        picker.wait_for_end()


if __name__ == "__main__":
    PROGRAM = "/usr/bin/rusty-emoji"
    if sys.argv[1:2] == ["--program"]:
        PROGRAM = os.path.realpath(sys.argv[2])
        del sys.argv[1:3]
    unittest.main(verbosity=2)
