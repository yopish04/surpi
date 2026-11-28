"""A u-blox ZED-F9P stand-in for testing the rover app in the Android emulator, built on the
open-source pyubx2 / pyrtcm libraries, plus a small NTRIP caster that accepts a base upload.

Receiver (TCP 5018): sends NMEA (Fixed RTK near Jakarta) every second; reads what the app sends with
pyubx2, logs every CFG-VALSET value and answers ACK-ACK; when the app switches it to survey-in base
(CFG_TMODE_MODE = 1) it also sends NAV-SVIN progress and RTCM 3 frames (1005, 1074, 1084, 1094, 1124, 1230)
whose CRC is made by pyrtcm.
Caster (TCP 2102): accepts "SOURCE pass /mount", reads the uploaded stream with pyrtcm and logs the types.
Logs: /tmp/vr_log.txt and /tmp/caster_log.txt
"""
import socket
import threading
import time
import random
from datetime import datetime, timezone

from pyubx2 import UBXMessage, UBXReader, GET, SET
from pyrtcm import RTCMReader
from pyrtcm.rtcmhelpers import calc_crc24q

LOG = open("/tmp/vr_log.txt", "a", buffering=1)
CLOG = open("/tmp/caster_log.txt", "a", buffering=1)
state = {"mode": 0, "svin_start": 0.0}


def nmea(body):
    cs = 0
    for c in body:
        cs ^= ord(c)
    return f"${body}*{cs:02X}\r\n".encode()


def rtcm_frame(msg_type, size=40, payload=None):
    if payload is None:
        body = bytearray(random.getrandbits(8) for _ in range(size))
        body[0] = (msg_type >> 4) & 0xFF
        body[1] = ((msg_type & 0x0F) << 4) | (body[1] & 0x0F)
        payload = bytes(body)
    head = bytes([0xD3, (len(payload) >> 8) & 0x03, len(payload) & 0xFF]) + payload
    return head + calc_crc24q(head).to_bytes(3, "big")


# the classic 1005 example frame (reference station position), checked with pyrtcm
R1005 = bytes.fromhex("d300133ed7d30202980edeef34b4bd62ac0941986f33360b98")


def sender(conn):
    k = 0
    while True:
        k += 1
        t = datetime.now(timezone.utc).strftime("%H%M%S.00")
        lat, lon = 6.20015 * 60, 106.81665
        out = nmea(f"GNGGA,{t},0612.0090,S,10649.0000,E,4,24,0.6,12.110,M,27.512,M,1.0,0001")
        out += nmea(f"GNGST,{t},0.9,0.011,0.009,25.0,0.008,0.007,0.013")
        out += nmea("GNGSA,A,3,02,05,07,09,13,15,18,20,21,26,29,30,1.2,0.6,1.0,1")
        out += nmea("GPGSV,3,1,11,02,40,045,45,05,60,120,47,07,30,200,40,09,25,300,38")
        if state["mode"] == 1:
            dur = int(time.time() - state["svin_start"])
            acc = max(0.4, 5.0 / (1 + dur / 4))
            valid = 1 if dur >= 20 and acc < 2.0 else 0
            out += UBXMessage("NAV", "NAV-SVIN", GET, version=0, iTOW=k * 1000, dur=dur, meanAcc=int(acc * 10000),
                              obs=dur, valid=valid, active=1 - valid).serialize()
            if valid:
                out += R1005
                for mt in (1074, 1084, 1094, 1124):
                    out += rtcm_frame(mt, 60)
                if k % 5 == 0:
                    out += rtcm_frame(1230, 8)
        try:
            conn.sendall(out)
        except OSError:
            return
        time.sleep(1)


def receiver_client(conn):
    LOG.write("CONNECT\n")
    threading.Thread(target=sender, args=(conn,), daemon=True).start()
    rd = UBXReader(conn.makefile("rb"), msgmode=SET, quitonerror=0)
    for raw, msg in rd:
        if msg is None:
            continue
        LOG.write(f"MSG {msg.identity}\n")
        if msg.identity == "CFG-VALSET":
            for k, v in msg.__dict__.items():
                if k.startswith("CFG_"):
                    LOG.write(f"CFG {k}={int(v)}\n")
            mode = getattr(msg, "CFG_TMODE_MODE", None)
            if mode is not None:
                state["mode"] = int(mode)
                state["svin_start"] = time.time()
            conn.sendall(UBXMessage("ACK", "ACK-ACK", GET, clsID=0x06, msgID=0x8A).serialize())


def caster_client(conn):
    f = conn.makefile("rb")
    first = f.readline().decode(errors="replace").strip()
    CLOG.write(f"REQUEST {first}\n")
    while f.readline().strip():
        pass
    conn.sendall(b"ICY 200 OK\r\n")
    while True:
        b = f.read(1)
        if not b:
            return
        if b[0] != 0xD3:
            continue
        hdr = f.read(2)
        n = ((hdr[0] & 0x03) << 8) | hdr[1]
        rest = f.read(n + 3)
        frame = b + hdr + rest
        ok = calc_crc24q(frame[:-3]) == int.from_bytes(frame[-3:], "big")
        mtype = (frame[3] << 4) | (frame[4] >> 4)
        name = str(mtype)
        if mtype == 1005:
            try:
                m = RTCMReader.parse(frame)
                name = f"{m.identity} ECEF X={m.DF025:.4f}"
            except Exception as e:  # pragma: no cover
                name += f" (pyrtcm: {e})"
        CLOG.write(f"RTCM {name} crc={'OK' if ok else 'SALAH'}\n")


def serve(port, handler):
    s = socket.socket()
    s.setsockopt(socket.SOL_SOCKET, socket.SO_REUSEADDR, 1)
    s.bind(("0.0.0.0", port))
    s.listen(4)
    while True:
        c, _ = s.accept()
        threading.Thread(target=handler, args=(c,), daemon=True).start()


if __name__ == "__main__":
    threading.Thread(target=serve, args=(2102, caster_client), daemon=True).start()
    serve(5018, receiver_client)
