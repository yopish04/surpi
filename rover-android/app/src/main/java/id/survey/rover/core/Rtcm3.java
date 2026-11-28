package id.survey.rover.core;

import java.util.Map;
import java.util.TreeMap;

/**
 * Splits the receiver byte stream into RTCM 3 frames (0xD3, 10-bit length, CRC-24Q) and UBX frames
 * (0xB5 0x62, Fletcher checksum). NMEA text is left to the NMEA parser, which reads the same bytes.
 * Counts RTCM message types so the base page can show what the receiver sends.
 */
public final class Rtcm3 {

    public interface Listener {
        /** A complete, checked RTCM 3 frame (header, payload and CRC). */
        void onRtcm(int type, byte[] frame, int len);
        void onUbx(int cls, int id, byte[] payload);
    }

    private final Listener listener;
    private final byte[] buf = new byte[1100];
    private int n = 0, need = 0, kind = 0;     // kind 1 = RTCM, 2 = UBX
    private final Map<Integer, Long> counts = new TreeMap<>();
    private long frames = 0, bad = 0, otherBinary = 0;

    public Rtcm3(Listener l) { listener = l; }

    public static int crc24q(byte[] b, int off, int len) {
        int crc = 0;
        for (int i = off; i < off + len; i++) {
            crc ^= (b[i] & 0xff) << 16;
            for (int k = 0; k < 8; k++) {
                crc <<= 1;
                if ((crc & 0x1000000) != 0) crc ^= 0x1864CFB;
            }
        }
        return crc & 0xFFFFFF;
    }

    public static int type(byte[] f) { return ((f[3] & 0xff) << 4) | ((f[4] & 0xff) >> 4); }

    public synchronized void feed(byte[] data, int len) {
        for (int i = 0; i < len; i++) {
            int b = data[i] & 0xff;
            if (n == 0) {
                if (b == 0xD3) { kind = 1; buf[n++] = (byte) b; }
                else if (b == 0xB5) { kind = 2; buf[n++] = (byte) b; }
                else if (b >= 0x80 || (b < 0x20 && b != '\r' && b != '\n' && b != '\t')) otherBinary++;
                continue;
            }
            buf[n++] = (byte) b;
            if (kind == 1) {
                if (n == 3) {
                    int l = ((buf[1] & 0x03) << 8) | (buf[2] & 0xff);
                    if ((buf[1] & 0xFC) != 0 || l > 1023) { n = 0; continue; }
                    need = 3 + l + 3;
                }
                if (n >= 3 && n == need) {
                    int crc = ((buf[n - 3] & 0xff) << 16) | ((buf[n - 2] & 0xff) << 8) | (buf[n - 1] & 0xff);
                    if (crc == crc24q(buf, 0, n - 3)) {
                        int t = n >= 6 + 2 ? type(buf) : 0;
                        frames++;
                        Long c = counts.get(t);
                        counts.put(t, c == null ? 1 : c + 1);
                        if (listener != null) listener.onRtcm(t, buf, n);
                    } else bad++;
                    n = 0;
                }
            } else {
                if (n == 2 && b != 0x62) { n = 0; continue; }
                if (n == 6) {
                    int l = (buf[4] & 0xff) | (buf[5] & 0xff) << 8;
                    if (l > buf.length - 8) { n = 0; continue; }
                    need = 6 + l + 2;
                }
                if (n >= 6 && n == need) {
                    int a = 0, c = 0;
                    for (int k = 2; k < n - 2; k++) { a = (a + (buf[k] & 0xff)) & 0xff; c = (c + a) & 0xff; }
                    if (a == (buf[n - 2] & 0xff) && c == (buf[n - 1] & 0xff)) {
                        byte[] payload = new byte[n - 8];
                        System.arraycopy(buf, 6, payload, 0, payload.length);
                        if (listener != null) listener.onUbx(buf[2] & 0xff, buf[3] & 0xff, payload);
                    } else bad++;
                    n = 0;
                }
            }
            if (n >= buf.length) n = 0;
        }
    }

    public synchronized Map<Integer, Long> counts() { return new TreeMap<>(counts); }
    public synchronized long frames() { return frames; }
    public synchronized long bad() { return bad; }
    /** Binary bytes outside RTCM / UBX frames: a receiver sending its own proprietary format. */
    public synchronized long otherBinary() { return otherBinary; }
    public synchronized void reset() { counts.clear(); frames = 0; bad = 0; otherBinary = 0; }
}
