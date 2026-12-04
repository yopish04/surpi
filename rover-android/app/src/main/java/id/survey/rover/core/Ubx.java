package id.survey.rover.core;

import java.io.ByteArrayOutputStream;
import java.util.ArrayList;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Map;

/**
 * u-blox UBX protocol (ZED-F9P / F9R and other generation-9 receivers): frames, configuration with
 * CFG-VALSET (key/value database of the u-blox interface description; every key id is cross-checked
 * against the open-source pyubx2 database in CI), and decoding of
 * the replies the app uses (ACK / NAK and NAV-SVIN survey-in progress).
 */
public final class Ubx {
    private Ubx() {}

    public static final int LAYER_RAM = 1, LAYER_BBR = 2, LAYER_FLASH = 4;

    /** Configuration keys used by the app (name as in the interface description, with '_' for '-'). */
    public static final Map<String, Long> KEYS = new LinkedHashMap<>();
    static {
        k("CFG_RATE_MEAS", 0x30210001L);
        k("CFG_TMODE_MODE", 0x20030001L);
        k("CFG_TMODE_POS_TYPE", 0x20030002L);
        k("CFG_TMODE_LAT", 0x40030009L);
        k("CFG_TMODE_LON", 0x4003000aL);
        k("CFG_TMODE_HEIGHT", 0x4003000bL);
        k("CFG_TMODE_LAT_HP", 0x2003000cL);
        k("CFG_TMODE_LON_HP", 0x2003000dL);
        k("CFG_TMODE_HEIGHT_HP", 0x2003000eL);
        k("CFG_TMODE_FIXED_POS_ACC", 0x4003000fL);
        k("CFG_TMODE_SVIN_MIN_DUR", 0x40030010L);
        k("CFG_TMODE_SVIN_ACC_LIMIT", 0x40030011L);
        String[] ports = {"I2C", "UART1", "UART2", "USB"};
        long[][] msgout = {
                {0x209100baL}, // NMEA GGA
                {0x209100bfL}, // NMEA GSA
                {0x209100c4L}, // NMEA GSV
                {0x209100abL}, // NMEA RMC
                {0x209100d3L}, // NMEA GST
                {0x209102bdL}, // RTCM 1005
                {0x2091035eL}, // RTCM 1074
                {0x20910363L}, // RTCM 1084
                {0x20910368L}, // RTCM 1094
                {0x2091036dL}, // RTCM 1124
                {0x20910303L}, // RTCM 1230
                {0x209102a4L}, // UBX RXM-RAWX
                {0x20910231L}, // UBX RXM-SFRBX
                {0x20910088L}, // UBX NAV-SVIN
        };
        String[] names = {"NMEA_ID_GGA", "NMEA_ID_GSA", "NMEA_ID_GSV", "NMEA_ID_RMC", "NMEA_ID_GST",
                "RTCM_3X_TYPE1005", "RTCM_3X_TYPE1074", "RTCM_3X_TYPE1084", "RTCM_3X_TYPE1094", "RTCM_3X_TYPE1124", "RTCM_3X_TYPE1230",
                "UBX_RXM_RAWX", "UBX_RXM_SFRBX", "UBX_NAV_SVIN"};
        for (int i = 0; i < names.length; i++)
            for (int p = 0; p < ports.length; p++) k("CFG_MSGOUT_" + names[i] + "_" + ports[p], msgout[i][0] + p);
        String[] outs = {"UART1", "UART2", "USB"};
        long[] base = {0x10740000L, 0x10760000L, 0x10780000L};
        for (int p = 0; p < outs.length; p++) {
            k("CFG_" + outs[p] + "OUTPROT_UBX", base[p] + 1);
            k("CFG_" + outs[p] + "OUTPROT_NMEA", base[p] + 2);
            k("CFG_" + outs[p] + "OUTPROT_RTCM3X", base[p] + 4);
        }
    }

    private static void k(String n, long id) { KEYS.put(n, id); }

    public static long key(String name) {
        Long v = KEYS.get(name);
        if (v == null) throw new IllegalArgumentException("Kunci tidak dikenal: " + name);
        return v;
    }

    /** Bytes of a value for a key: from the size field (bits 28..30) of the key id. */
    static int valueSize(long key) {
        switch ((int) ((key >> 28) & 7)) {
            case 1: case 2: return 1;
            case 3: return 2;
            case 4: return 4;
            case 5: return 8;
            default: throw new IllegalArgumentException("Ukuran kunci tidak dikenal");
        }
    }

    public static byte[] frame(int cls, int id, byte[] payload) {
        byte[] f = new byte[8 + payload.length];
        f[0] = (byte) 0xB5; f[1] = 0x62; f[2] = (byte) cls; f[3] = (byte) id;
        f[4] = (byte) (payload.length & 0xff); f[5] = (byte) (payload.length >> 8);
        System.arraycopy(payload, 0, f, 6, payload.length);
        int a = 0, b = 0;
        for (int i = 2; i < 6 + payload.length; i++) { a = (a + (f[i] & 0xff)) & 0xff; b = (b + a) & 0xff; }
        f[6 + payload.length] = (byte) a; f[7 + payload.length] = (byte) b;
        return f;
    }

    /** CFG-VALSET messages (at most 64 values each) for the given key = value pairs. */
    public static List<byte[]> valset(int layers, Map<String, Long> values) {
        List<byte[]> out = new ArrayList<>();
        List<Map.Entry<String, Long>> all = new ArrayList<>(values.entrySet());
        for (int s = 0; s < all.size(); s += 64) {
            ByteArrayOutputStream p = new ByteArrayOutputStream();
            p.write(0); p.write(layers); p.write(0); p.write(0);
            for (int i = s; i < Math.min(all.size(), s + 64); i++) {
                long key = key(all.get(i).getKey());
                long v = all.get(i).getValue();
                for (int b = 0; b < 4; b++) p.write((int) (key >> (8 * b)) & 0xff);
                int n = valueSize(key);
                for (int b = 0; b < n; b++) p.write((int) (v >> (8 * b)) & 0xff);
            }
            out.add(frame(0x06, 0x8A, p.toByteArray()));
        }
        return out;
    }

    /** Ports the receiver's Bluetooth / radio may be wired to. */
    public static String[] portNames(int port) {
        switch (port) {
            case 1: return new String[]{"UART1"};
            case 2: return new String[]{"UART2"};
            case 3: return new String[]{"USB"};
            default: return new String[]{"UART1", "UART2", "USB"};
        }
    }

    private static void nmea(Map<String, Long> m, String[] ports, int on) {
        for (String p : ports) {
            for (String id : new String[]{"GGA", "GSA", "GSV", "RMC", "GST"}) m.put("CFG_MSGOUT_NMEA_ID_" + id + "_" + p, (long) on);
            m.put("CFG_" + p + "OUTPROT_NMEA", 1L);
        }
    }

    private static void rtcm(Map<String, Long> m, String[] ports, boolean on) {
        for (String p : ports) {
            m.put("CFG_" + p + "OUTPROT_RTCM3X", 1L);
            m.put("CFG_MSGOUT_RTCM_3X_TYPE1005_" + p, on ? 5L : 0L);
            for (String t : new String[]{"1074", "1084", "1094", "1124"}) m.put("CFG_MSGOUT_RTCM_3X_TYPE" + t + "_" + p, on ? 1L : 0L);
            m.put("CFG_MSGOUT_RTCM_3X_TYPE1230_" + p, on ? 5L : 0L);
        }
    }

    /** Rover: NMEA GGA/GSA/GSV/RMC/GST every epoch, no base, no RTCM output, rate in Hz. */
    public static Map<String, Long> rover(int port, int hz) {
        Map<String, Long> m = new LinkedHashMap<>();
        String[] ports = portNames(port);
        m.put("CFG_TMODE_MODE", 0L);
        m.put("CFG_RATE_MEAS", (long) Math.max(25, 1000 / Math.max(1, hz)));
        nmea(m, ports, 1);
        rtcm(m, ports, false);
        for (String p : ports) m.put("CFG_MSGOUT_UBX_NAV_SVIN_" + p, 0L);
        return m;
    }

    /** Base with survey-in: averages its own position for at least minDur seconds and until accuracy is under accM metres. */
    public static Map<String, Long> baseSurveyIn(int port, long minDur, double accM) {
        Map<String, Long> m = new LinkedHashMap<>();
        String[] ports = portNames(port);
        m.put("CFG_RATE_MEAS", 1000L);
        m.put("CFG_TMODE_MODE", 1L);
        m.put("CFG_TMODE_SVIN_MIN_DUR", minDur);
        m.put("CFG_TMODE_SVIN_ACC_LIMIT", Math.round(accM * 10000));    // 0.1 mm
        nmea(m, ports, 1);
        rtcm(m, ports, true);
        for (String p : ports) { m.put("CFG_" + p + "OUTPROT_UBX", 1L); m.put("CFG_MSGOUT_UBX_NAV_SVIN_" + p, 1L); }
        return m;
    }

    /** Base on a known position (latitude, longitude in degrees, ellipsoidal height in metres of the antenna reference point). */
    public static Map<String, Long> baseFixed(int port, double lat, double lon, double hEll, double accM) {
        Map<String, Long> m = new LinkedHashMap<>();
        String[] ports = portNames(port);
        m.put("CFG_RATE_MEAS", 1000L);
        m.put("CFG_TMODE_MODE", 2L);
        m.put("CFG_TMODE_POS_TYPE", 1L);
        long[] la = hp(lat * 1e7), lo = hp(lon * 1e7);
        m.put("CFG_TMODE_LAT", la[0]); m.put("CFG_TMODE_LAT_HP", la[1]);
        m.put("CFG_TMODE_LON", lo[0]); m.put("CFG_TMODE_LON_HP", lo[1]);
        long[] h = hp(hEll * 100);                                     // cm and 0.1 mm
        m.put("CFG_TMODE_HEIGHT", h[0]); m.put("CFG_TMODE_HEIGHT_HP", h[1]);
        m.put("CFG_TMODE_FIXED_POS_ACC", Math.round(accM * 10000));
        nmea(m, ports, 1);
        rtcm(m, ports, true);
        for (String p : ports) m.put("CFG_MSGOUT_UBX_NAV_SVIN_" + p, 0L);
        return m;
    }

    /** value in the main unit → {main part (truncated), high-precision part in 1/100 of the main unit, −99..99}. */
    public static long[] hp(double v) {
        long main = (long) v;                     // towards zero, as the HP part carries the same sign
        long frac = Math.round((v - main) * 100);
        if (frac >= 100) { main++; frac -= 100; } else if (frac <= -100) { main--; frac += 100; }
        return new long[]{main, frac};
    }

    /** Raw observations for static / post-processing (RXM-RAWX + RXM-SFRBX), keeping NMEA for the app. */
    public static Map<String, Long> staticRaw(int port, boolean on, int hz) {
        Map<String, Long> m = new LinkedHashMap<>();
        String[] ports = portNames(port);
        m.put("CFG_RATE_MEAS", (long) Math.max(50, 1000 / Math.max(1, hz)));
        for (String p : ports) {
            m.put("CFG_" + p + "OUTPROT_UBX", 1L);
            m.put("CFG_MSGOUT_UBX_RXM_RAWX_" + p, on ? 1L : 0L);
            m.put("CFG_MSGOUT_UBX_RXM_SFRBX_" + p, on ? 1L : 0L);
        }
        return m;
    }

    // ------------------------------------------------------------------ decoding
    public interface Handler { void onUbx(int cls, int id, byte[] payload); }

    static int u1(byte[] p, int o) { return p[o] & 0xff; }
    static long u4(byte[] p, int o) { return (p[o] & 0xffL) | (p[o + 1] & 0xffL) << 8 | (p[o + 2] & 0xffL) << 16 | (p[o + 3] & 0xffL) << 24; }
    static int i4(byte[] p, int o) { return (int) u4(p, o); }

    /** NAV-SVIN: {duration s, mean accuracy m, observations, valid 0/1, active 0/1}, or null. */
    public static double[] svin(byte[] p) {
        if (p.length < 40) return null;
        return new double[]{u4(p, 8), u4(p, 28) / 10000.0, u4(p, 32), u1(p, 36), u1(p, 37)};
    }

    public static String name(int cls, int id) {
        if (cls == 0x06 && id == 0x8A) return "CFG-VALSET";
        if (cls == 0x06 && id == 0x8B) return "CFG-VALGET";
        if (cls == 0x06 && id == 0x09) return "CFG-CFG";
        return String.format("0x%02X-0x%02X", cls, id);
    }
}
