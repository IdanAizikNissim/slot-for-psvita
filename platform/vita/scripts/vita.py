#!/usr/bin/env python3
"""Dev-loop helper for slot on a real PS Vita.

Needs vitacompanion on the Vita (FTP :1337, commands :1338) and, for `shot`,
the udcd_uvc plugin with the Vita on USB (it shows up as the webcam "PSVita").

    VITA_IP=<the Vita's address> vita.py <command> [args]

Commands:
    ping                     check vitacompanion's FTP answers (exit 1 if unreachable)
    cmd "<commands>"         raw vitacompanion command line, e.g. "press cross; wait 100ms; release cross"
    install [build_dir|vpk]  upload an unpacked VPK and `promote` it (default build/vita/slot.vpk)
    deploy <build_dir>       replace ux0:app/<TITLEID>/eboot.bin and relaunch
    launch | quit [TITLEID]  start / stop the app (default slot's)
    ls <remote_dir>          list a directory, e.g. ux0:data/slot/Logs
    get <remote> [local]     download a file
    put <local> <remote>     upload a file
    log [name]               print ux0:data/slot/Logs/<name> (default vita.log)
    shot [out.png]           grab one frame from the "PSVita" UVC webcam (VITA_SHOT_SIZE, default 1280x720)
    press <btn> [ms]         hold a button (cross, circle, up, start, l1, r1, ...) for ms (default 120);
                             menu = front-screen tap, rewind / ff = rear-pad left / right half
"""
import ftplib
import io
import os
import socket
import struct
import subprocess
import sys
import time
import zipfile
from pathlib import Path

TITLE_ID = os.environ.get("VITA_TITLEID", "SLOT00001")
FTP_PORT = 1337
CMD_PORT = 1338
TIMEOUT = float(os.environ.get("VITA_TIMEOUT", "8"))


def ip() -> str:
    addr = os.environ.get("VITA_IP")
    if not addr:
        sys.exit("set VITA_IP to the Vita's address (vitacompanion must be running)")
    return addr


def command(line: str, timeout: float = TIMEOUT) -> str:
    """Sends one vitacompanion command line and returns its reply."""
    with socket.create_connection((ip(), CMD_PORT), timeout=timeout) as s:
        s.sendall(line.strip().encode() + b"\n")
        s.shutdown(socket.SHUT_WR)
        chunks = []
        deadline = time.monotonic() + timeout
        while time.monotonic() < deadline:
            try:
                data = s.recv(4096)
            except socket.timeout:
                break
            if not data:
                break
            chunks.append(data)
        return b"".join(chunks).decode(errors="replace")


def ftp() -> ftplib.FTP:
    f = ftplib.FTP()
    f.connect(ip(), FTP_PORT, timeout=TIMEOUT)
    f.login()
    return f


def vita_path(remote: str) -> str:
    # vitacompanion takes "/ux0:/dir/file" style absolute paths.
    remote = remote.replace(":/", ":").replace(":", ":/", 1)
    return remote if remote.startswith("/") else "/" + remote


def mkdirs(f: ftplib.FTP, remote_dir: str) -> None:
    dev, _, rest = vita_path(remote_dir).lstrip("/").partition("/")
    cur = "/" + dev
    for part in [p for p in rest.split("/") if p]:
        cur += "/" + part
        try:
            f.mkd(cur)
        except ftplib.error_perm:
            pass


def put_bytes(f: ftplib.FTP, data: bytes, remote: str) -> None:
    f.storbinary("STOR " + vita_path(remote), io.BytesIO(data))


def get_bytes(remote: str) -> bytes:
    buf = io.BytesIO()
    with ftp() as f:
        f.retrbinary("RETR " + vita_path(remote), buf.write)
    return buf.getvalue()


def sfo_title_id(sfo: bytes) -> str:
    _, _, keys, data, count = struct.unpack_from("<4sIIII", sfo)
    for i in range(count):
        key_off, _, length, _, data_off = struct.unpack_from("<HHIII", sfo, 20 + 16 * i)
        key = sfo[keys + key_off:sfo.index(b"\0", keys + key_off)]
        if key == b"TITLE_ID":
            return sfo[data + data_off:data + data_off + length].rstrip(b"\0").decode()
    raise ValueError("param.sfo has no TITLE_ID")


def install(target: Path) -> None:
    vpk = target if target.suffix == ".vpk" else target / "slot.vpk"
    with zipfile.ZipFile(vpk) as z:
        title_id = sfo_title_id(z.read("sce_sys/param.sfo"))
    staging = f"ux0:data/{title_id}_install"
    print(f"installing {vpk.name} as {title_id}")
    with zipfile.ZipFile(vpk) as z, ftp() as f:
        for info in z.infolist():
            if info.is_dir():
                continue
            remote = f"{staging}/{info.filename}"
            mkdirs(f, remote.rsplit("/", 1)[0])
            put_bytes(f, z.read(info), remote)
            print(f"  {info.filename} ({info.file_size} bytes)")
    print(command(f"promote {staging}", timeout=120))


def deploy(build: Path) -> None:
    eboot = (build / "eboot.bin").read_bytes()
    print(command(f"quit {TITLE_ID}"))
    time.sleep(1)
    with ftp() as f:
        put_bytes(f, eboot, f"ux0:app/{TITLE_ID}/eboot.bin")
    print(f"uploaded eboot.bin ({len(eboot)} bytes)")
    print(command(f"launch {TITLE_ID}"))


# udcd_uvc also offers 960x544, but that mode returned all-black frames for a
# vitaGL app (ShaRKBR33D) while 1280x720 (scaled) worked everywhere.
SHOT_SIZE = os.environ.get("VITA_SHOT_SIZE", "1280x720")


def shot(out: str) -> None:
    subprocess.run(
        ["ffmpeg", "-hide_banner", "-loglevel", "error", "-f", "avfoundation",
         "-framerate", "30", "-video_size", SHOT_SIZE, "-pixel_format", "nv12",
         "-i", "PSVita", "-vf", r"select=gte(n\,3)",
         "-frames:v", "1", "-y", out],
        check=True, timeout=30,
    )
    print(out)


def main(argv: list[str]) -> None:
    if not argv:
        sys.exit(__doc__)
    cmd, args = argv[0], argv[1:]
    if cmd == "ping":
        # vitacompanion has no version/no-op command; its FTP banner proves it is up.
        try:
            with ftp() as f:
                print(f.getwelcome())
        except (OSError, ftplib.Error) as e:
            sys.exit(f"unreachable: {e}")
    elif cmd == "cmd":
        print(command(" ".join(args)))
    elif cmd == "install":
        install(Path(args[0]) if args else Path("build/vita"))
    elif cmd == "deploy":
        deploy(Path(args[0]) if args else Path("build/vita"))
    elif cmd == "launch":
        print(command(f"launch {args[0] if args else TITLE_ID}"))
    elif cmd == "quit":
        print(command(f"quit {args[0] if args else TITLE_ID}"))
    elif cmd == "ls":
        # vitacompanion's LIST ignores a path argument and lists the cwd.
        with ftp() as f:
            f.cwd(vita_path(args[0]))
            f.retrlines("LIST")
    elif cmd == "get":
        data = get_bytes(args[0])
        out = args[1] if len(args) > 1 else Path(args[0]).name
        Path(out).write_bytes(data)
        print(f"{out} ({len(data)} bytes)")
    elif cmd == "put":
        with ftp() as f:
            mkdirs(f, args[1].rsplit("/", 1)[0])
            put_bytes(f, Path(args[0]).read_bytes(), args[1])
    elif cmd == "log":
        name = args[0] if args else "vita.log"
        sys.stdout.write(get_bytes(f"ux0:data/slot/Logs/{name}").decode(errors="replace"))
    elif cmd == "shot":
        shot(args[0] if args else "vita.png")
    elif cmd == "press":
        btn = args[0]
        ms = int(args[1]) if len(args) > 1 else 120
        # Touch stand-ins (crates/slot-vita/src/input.rs): front screen = Menu,
        # rear pad left half = L2 (rewind), right half = R2 (fast-forward).
        touch = {"menu": "front-touch 0 960 544", "rewind": "rear-touch 0 480 500",
                 "ff": "rear-touch 0 1440 500"}
        if btn in touch:
            target = touch[btn].rsplit(" ", 2)[0]
            line = f"press {touch[btn]}; wait {ms}ms; release {target}"
        else:
            line = f"press {btn}; wait {ms}ms; release {btn}"
        print(command(line).strip())
    else:
        sys.exit(__doc__)


if __name__ == "__main__":
    main(sys.argv[1:])
