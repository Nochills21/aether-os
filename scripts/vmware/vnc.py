#!/usr/bin/env python3
"""Drive a VMware Workstation guest through the built-in VNC console.

VMware's VNC server (RemoteDisplay.vnc.enabled in the .vmx) shows exactly what
the guest's display shows, so screenshots taken here are what a user sees.

Usage:
  vnc.py [--port N] [--password P] shot out.png
  vnc.py move X Y
  vnc.py click X Y [right|middle]
  vnc.py dclick X Y
  vnc.py drag X1 Y1 X2 Y2
  vnc.py scroll X Y up|down [N]
  vnc.py type "text"
  vnc.py key enter|tab|escape|super|ctrl+a|alt+f4|...
  vnc.py size

Only the Raw encoding is used: every VNC server implements it.
"""
import argparse
import socket
import struct
import sys
import time

KEYSYMS = {
    "enter": 0xFF0D, "return": 0xFF0D, "tab": 0xFF09, "escape": 0xFF1B, "esc": 0xFF1B,
    "backspace": 0xFF08, "delete": 0xFFFF, "home": 0xFF50, "end": 0xFF57,
    "left": 0xFF51, "up": 0xFF52, "right": 0xFF53, "down": 0xFF54,
    "pageup": 0xFF55, "pagedown": 0xFF56, "space": 0x20,
    "shift": 0xFFE1, "ctrl": 0xFFE3, "alt": 0xFFE9, "super": 0xFFEB,
    **{f"f{i}": 0xFFBD + i for i in range(1, 13)},
}
SHIFTED = '~!@#$%^&*()_+{}|:"<>?'
UNSHIFTED = "`1234567890-=[]\\;',./"


def recv_exact(s, n):
    buf = bytearray()
    while len(buf) < n:
        chunk = s.recv(n - len(buf))
        if not chunk:
            raise SystemExit("vnc: connection closed")
        buf += chunk
    return bytes(buf)


def des_encrypt(key, block):
    try:
        import pyDes  # type: ignore
        return pyDes.des(key, pyDes.ECB, padmode=None).encrypt(block)
    except ImportError:
        from Crypto.Cipher import DES  # type: ignore
        return DES.new(key, DES.MODE_ECB).encrypt(block)


def connect(host, port, password):
    s = socket.create_connection((host, port), timeout=30)
    if not recv_exact(s, 12).startswith(b"RFB"):
        raise SystemExit("vnc: not an RFB server")
    s.sendall(b"RFB 003.008\n")
    count = recv_exact(s, 1)[0]
    if count == 0:
        raise SystemExit("vnc: server refused the connection")
    types = recv_exact(s, count)
    if 1 in types:
        s.sendall(bytes([1]))
    elif 2 in types:
        s.sendall(bytes([2]))
        challenge = recv_exact(s, 16)
        key = bytes(int(f"{b:08b}"[::-1], 2) for b in password.encode()[:8].ljust(8, b"\0"))
        s.sendall(des_encrypt(key, challenge))
    else:
        raise SystemExit(f"vnc: unsupported security types {list(types)}")
    if struct.unpack(">I", recv_exact(s, 4))[0] != 0:
        raise SystemExit("vnc: authentication failed")
    s.sendall(bytes([1]))  # shared session
    width, height = struct.unpack(">HH", recv_exact(s, 4))
    recv_exact(s, 16)
    recv_exact(s, struct.unpack(">I", recv_exact(s, 4))[0])
    # 32 bpp true colour, little endian, red shift 16, green 8, blue 0.
    s.sendall(bytes([0, 0, 0, 0, 32, 24, 0, 1]) + struct.pack(">HHHBBB", 255, 255, 255, 16, 8, 0) + b"\0\0\0")
    s.sendall(bytes([2, 0]) + struct.pack(">Hi", 1, 0))  # Raw only
    return s, width, height


def screenshot(s, width, height, out):
    from PIL import Image

    s.sendall(b"\x03\x00" + struct.pack(">HHHH", 0, 0, width, height))
    while True:
        kind = recv_exact(s, 1)[0]
        if kind == 0:
            break
        if kind == 2:  # bell
            continue
        if kind == 3:  # server cut text
            recv_exact(s, 3)
            recv_exact(s, struct.unpack(">I", recv_exact(s, 4))[0])
            continue
        raise SystemExit(f"vnc: unexpected message {kind}")
    recv_exact(s, 1)
    nrects = struct.unpack(">H", recv_exact(s, 2))[0]
    img = Image.new("RGB", (width, height))
    for _ in range(nrects):
        x, y, w, h, enc = struct.unpack(">HHHHi", recv_exact(s, 12))
        if enc == -223:  # DesktopSize pseudo-encoding
            continue
        if enc != 0:
            raise SystemExit(f"vnc: unexpected encoding {enc}")
        data = recv_exact(s, w * h * 4)
        img.paste(Image.frombytes("RGB", (w, h), data, "raw", "BGRX"), (x, y))
    img.save(out)
    print(f"saved {out} {width}x{height}")


def pointer(s, x, y, mask=0):
    s.sendall(bytes([5, mask]) + struct.pack(">HH", x, y))


def keyev(s, sym, down):
    s.sendall(bytes([4, 1 if down else 0, 0, 0]) + struct.pack(">I", sym))


def press(s, sym):
    keyev(s, sym, True)
    time.sleep(0.03)
    keyev(s, sym, False)


def combo(s, spec):
    parts = spec.lower().split("+")
    syms = [KEYSYMS.get(p, ord(p) if len(p) == 1 else None) for p in parts]
    if None in syms:
        raise SystemExit(f"vnc: unknown key in {spec!r}")
    for sym in syms:
        keyev(s, sym, True)
        time.sleep(0.03)
    for sym in reversed(syms):
        keyev(s, sym, False)
        time.sleep(0.03)


def type_text(s, text):
    for ch in text:
        if ch == "\n":
            press(s, KEYSYMS["enter"])
        elif ch.isupper() or ch in SHIFTED:
            keyev(s, KEYSYMS["shift"], True)
            press(s, ord(ch))
            keyev(s, KEYSYMS["shift"], False)
        else:
            press(s, ord(ch))
        time.sleep(0.04)


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--host", default="127.0.0.1")
    ap.add_argument("--port", type=int, default=5910)
    ap.add_argument("--password", default="")
    ap.add_argument("action")
    ap.add_argument("args", nargs="*")
    a = ap.parse_args()
    s, width, height = connect(a.host, a.port, a.password)
    act, args = a.action, a.args
    if act == "shot":
        screenshot(s, width, height, args[0])
    elif act == "size":
        print(f"{width}x{height}")
    elif act == "move":
        pointer(s, int(args[0]), int(args[1]))
    elif act in ("click", "dclick"):
        x, y = int(args[0]), int(args[1])
        button = {"left": 1, "middle": 2, "right": 4}[args[2] if len(args) > 2 else "left"]
        pointer(s, x, y)
        time.sleep(0.15)
        for _ in range(2 if act == "dclick" else 1):
            pointer(s, x, y, button)
            time.sleep(0.08)
            pointer(s, x, y)
            time.sleep(0.08)
    elif act == "drag":
        x1, y1, x2, y2 = map(int, args[:4])
        pointer(s, x1, y1)
        time.sleep(0.15)
        pointer(s, x1, y1, 1)
        steps = 20
        for i in range(1, steps + 1):
            pointer(s, x1 + (x2 - x1) * i // steps, y1 + (y2 - y1) * i // steps, 1)
            time.sleep(0.02)
        pointer(s, x2, y2)
    elif act == "scroll":
        x, y = int(args[0]), int(args[1])
        mask = 8 if args[2] == "up" else 16
        for _ in range(int(args[3]) if len(args) > 3 else 3):
            pointer(s, x, y, mask)
            pointer(s, x, y)
            time.sleep(0.05)
    elif act == "type":
        type_text(s, " ".join(args))
    elif act == "key":
        for spec in args:
            combo(s, spec)
            time.sleep(0.1)
    else:
        raise SystemExit(f"vnc: unknown action {act}")
    time.sleep(0.2)
    s.close()


if __name__ == "__main__":
    sys.exit(main())
