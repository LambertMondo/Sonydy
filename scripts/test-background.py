"""Linux test: needs a graphical session, dbus-run-session, busctl and an audio output."""
import argparse
import json
import os
import select
import shutil
import sqlite3
from pathlib import Path
import subprocess
import sys
import tempfile
import time
import wave

BINARY = Path("target/release/sonydy").resolve()
APP = "io.github.LambertMondo.Sonydy"
MPRIS = "org.mpris.MediaPlayer2"
PLAYER = [MPRIS + ".sonydy", "/org/mpris/MediaPlayer2", MPRIS]
MENU = [APP, "/MenuBar", "com.canonical.dbusmenu"]


def bus(*args):
    return subprocess.check_output(
        ["busctl", "--user", "--timeout=2", *args], text=True,
        stderr=subprocess.PIPE, timeout=4,
    ).strip()


def click(item):
    bus("call", *MENU, "Event", "isvu", str(item), "clicked", "i", "0", "0")


def wait_for(predicate):
    for _ in range(100):
        try:
            if predicate():
                return
        except subprocess.CalledProcessError:
            pass
        time.sleep(.1)
    raise AssertionError(f"Timed out waiting for {predicate}")


def window(visible):
    expected = "v b true" if visible else "v b false"
    wait_for(lambda: bus("call", *MENU, "GetProperty", "is", "3", "visible") == expected)


def position():
    value = bus("get-property", *PLAYER[:2], MPRIS + ".Player", "Position")
    return int(value.split()[1])


def measure(pid):
    threads = list(Path(f"/proc/{pid}/task").glob("*/comm"))
    workers = sum(t.read_text().startswith("Worker-") for t in threads if t.exists())
    rss = Path(f"/proc/{pid}/smaps_rollup").read_text().split("Rss:")[1].split()[0]
    print(f"PID {pid}, {workers} GPUI workers, RSS {rss} KiB", flush=True)
    return workers


def exercise(process, root, log):
    window(True)
    assert bus("get-property", *PLAYER, "CanRaise") == "b true"
    assert bus("get-property", *PLAYER, "DesktopEntry") == f's "{APP}"'
    label = "Show Sonydy" if os.getenv("SONYDY_TEST_LANG") == "en" else "Afficher Sonydy"
    assert label in bus("call", *MENU, "GetProperty", "is", "11", "label")
    wait_for(lambda: "silence" in bus("call", *MENU, "GetProperty", "is", "1", "label"))
    bus("call", *PLAYER[:2], MPRIS + ".Player", "Play")
    wait_for(lambda: position() > 0)
    workers = measure(process.pid)
    assert workers > 0
    for method in ("menu", "dock", "MPRIS"):
        click(3)
        window(False)
        start = position()
        wait_for(lambda: position() > start)
        print(f"Background, then back through {method}")
        assert measure(process.pid) == workers
        if method == "menu":
            click(11)
        elif method == "dock":
            subprocess.run(["dbus-run-session", "--", BINARY], check=True, timeout=5)
        else:
            bus("call", *PLAYER, "Raise")
        window(True)
        wait_for(lambda: position() > start + 1_000_000)
        assert measure(process.pid) == workers
    # A known file must keep its library ID, so marking it as a favorite persists.
    subprocess.run([BINARY, root / "music" / "silence.wav"], check=True, timeout=5)
    wait_for(lambda: 0 < position() < 2_000_000)
    click(8)
    db = root / "data" / "sonydy" / "library.db"
    with sqlite3.connect(f"file:{db}?mode=ro", uri=True) as conn:
        wait_for(lambda: conn.execute("SELECT is_favorite FROM tracks").fetchone() == (1,))
    # Playback and reopening must not trigger a second scan.
    assert log.read_text().count("Scan finished") == 1, log.read_text()
    folder = root / "music"
    shutil.copyfile(folder / "silence.wav", folder / "suite.wav")
    with sqlite3.connect(f"file:{db}?mode=ro", uri=True) as conn:
        wait_for(lambda: conn.execute("SELECT count(*) FROM tracks").fetchone()[0] == 2)
    # Volume changes must reach MPRIS while paused.
    bus("call", *PLAYER[:2], MPRIS + ".Player", "Pause")
    volume = [*PLAYER[:2], MPRIS + ".Player", "Volume"]
    bus("set-property", *volume, "d", "0.25")
    wait_for(lambda: bus("get-property", *volume) == "d 0.25")
    bus("set-property", *volume, "d", "0")
    click(3)
    window(False)
    click(10)
    assert process.wait(timeout=5) == 0


def exercise_open_files(root):
    """A fresh install must play selections even before library setup."""
    entry = root / "data" / "applications" / (APP + ".desktop")
    subprocess.run([BINARY, "--install-desktop"], check=True)
    launcher = entry.read_text()
    assert "audio/mpeg;" in launcher and "video/" not in launcher
    assert not (root / "config" / "mimeapps.list").exists()
    first = root / "first été.wav"
    second = root / "second #1.wav"
    with wave.open(str(first), "wb") as wav:
        wav.setparams((1, 2, 48000, 0, "NONE", "NONE"))
        wav.writeframes(bytes(48000 * 2 * 60))
    shutil.copyfile(first, second)
    player = [*PLAYER[:2], MPRIS + ".Player"]

    def playing(title):
        window(True)
        wait_for(lambda: title in bus("get-property", *player, "Metadata"))
        wait_for(lambda: "Playing" in bus("get-property", *player, "PlaybackStatus"))
        wait_for(lambda: position() > 0)
        print(f"Playing {title}", flush=True)

    def player_pid():
        return int(bus("call", "org.freedesktop.DBus", "/org/freedesktop/DBus",
                       "org.freedesktop.DBus", "GetConnectionUnixProcessID", "s", APP).split()[1])

    try:
        subprocess.run(["gio", "launch", entry, first, second], check=True)
        playing("first")
        owner = player_pid()
        bus("call", *player, "Next")
        playing("second")
        click(3)
        window(False)
        subprocess.run(["gio", "launch", entry, first], check=True)
        playing("first")
        # Bypass the socket and exercise the D-Bus fallback.
        other = root / "other"
        other.mkdir(mode=0o700)
        subprocess.run([BINARY, second.name], cwd=root, check=True, timeout=5,
                       env=dict(os.environ, XDG_RUNTIME_DIR=str(other)))
        playing("second")
        bus("call", *player, "OpenUri", "s", first.as_uri())
        playing("first")
        assert player_pid() == owner
        assert entry.read_text() == launcher
        db = root / "data" / "sonydy" / "library.db"
        with sqlite3.connect(f"file:{db}?mode=ro", uri=True) as conn:
            assert conn.execute("SELECT count(*) FROM tracks").fetchone()[0] == 0
    finally:
        try:
            fd = os.pidfd_open(player_pid())
        except subprocess.CalledProcessError:
            pass
        else:
            try:
                click(10)
                assert select.select([fd], [], [], 5)[0], "Player did not quit"
            finally:
                os.close(fd)


def main(root):
    folder = root / "music"
    folder.mkdir()
    with wave.open(str(folder / "silence.wav"), "wb") as wav:
        wav.setparams((1, 2, 48000, 0, "NONE", "NONE"))
        wav.writeframes(bytes(48000 * 2 * 90))
    config = root / "config" / "sonydy"
    config.mkdir(parents=True)
    settings = dict(library_folders=[str(folder)], volume=0., watch_folders=True)
    if os.getenv("SONYDY_TEST_LANG") == "en":
        settings["language"] = "en"
    (config / "settings.json").write_text(json.dumps(settings))
    log = root / "player.log"
    os.environ["RUST_LOG"] = "sonydy=info"
    with log.open("w") as err, subprocess.Popen([BINARY], stderr=err) as process:
        try:
            exercise(process, root, log)
            print(log.read_text())
        except Exception:
            print(log.read_text(), file=sys.stderr)
            raise
        finally:
            if process.poll() is None:
                process.terminate()


if __name__ == "__main__":
    if os.environ.get("SONYDY_TEST_BUS") != "1":
        os.environ["SONYDY_TEST_BUS"] = "1"
        os.execvp("dbus-run-session", ["dbus-run-session", "--", sys.executable, *sys.argv])
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("binary", nargs="?", default=BINARY, type=Path)
    parser.add_argument("--open-files", action="store_true", help="Test the desktop launcher with GIO")
    args = parser.parse_args()
    BINARY = args.binary.resolve()
    with tempfile.TemporaryDirectory() as temp:
        root = Path(temp)
        runtime = os.environ["XDG_RUNTIME_DIR"]
        if os.getenv("WAYLAND_DISPLAY"):
            os.environ["WAYLAND_DISPLAY"] = os.path.join(runtime, os.environ["WAYLAND_DISPLAY"])
        os.environ.update(HOME=str(root), PIPEWIRE_RUNTIME_DIR=runtime, XDG_RUNTIME_DIR=str(root),
                          XDG_CONFIG_HOME=str(root / "config"), XDG_DATA_HOME=str(root / "data"),
                          XDG_CACHE_HOME=str(root / "cache"))
        if args.open_files:
            exercise_open_files(root)
        else:
            main(root)
