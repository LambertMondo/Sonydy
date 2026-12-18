"""Linux test: needs a graphical session, dbus-run-session, busctl and an audio output."""
import json
import os
import shutil
import sqlite3
from pathlib import Path
import subprocess
import sys
import tempfile
import time
import wave

BINARY = Path(sys.argv[1] if len(sys.argv) > 1 else "target/release/sonydy").resolve()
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
    # Playback and reopening must not trigger a second scan.
    assert log.read_text().count("Scan finished") == 1, log.read_text()
    folder = root / "music"
    shutil.copyfile(folder / "silence.wav", folder / "suite.wav")
    db = root / "data" / "sonydy" / "library.db"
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
    runtime = os.environ["XDG_RUNTIME_DIR"]
    if os.getenv("WAYLAND_DISPLAY"):
        os.environ["WAYLAND_DISPLAY"] = os.path.join(runtime, os.environ["WAYLAND_DISPLAY"])
    os.environ.update(XDG_RUNTIME_DIR=str(root), PIPEWIRE_RUNTIME_DIR=runtime,
                      XDG_CONFIG_HOME=str(config.parent), XDG_DATA_HOME=str(root / "data"))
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
    with tempfile.TemporaryDirectory() as temp:
        main(Path(temp))
