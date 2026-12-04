package id.survey.rover.core;

import java.util.ArrayList;
import java.util.List;
import java.util.Locale;
import java.util.Map;

/**
 * Checks what a receiver actually sends over the link, for receivers of any brand (CHC, Hi-Target,
 * eSurvey, FOIF, Toknav...): which NMEA sentences arrive and how often, whether corrections sent from
 * the phone are used, and whether the receiver sends its own binary format instead of NMEA.
 * Each finding: {level, text} with level "OK", "PERINGATAN" or "MASALAH".
 */
public final class RxCheck {
    private RxCheck() {}

    public static final String OK = "OK", WARN = "PERINGATAN", BAD = "MASALAH";

    public static double rate(long[] st) {
        if (st == null || st[0] < 2 || st[2] <= st[1]) return Double.NaN;
        return (st[0] - 1) * 1000.0 / (st[2] - st[1]);
    }

    /**
     * @param stats       sentence type → {count, first ms, last ms} (Nmea.stats())
     * @param fix         latest fix
     * @param otherBin    binary bytes outside RTCM/UBX frames
     * @param ntripBytes  correction bytes received from the caster and passed to the receiver (0 = NTRIP off)
     */
    public static List<String[]> check(Map<String, long[]> stats, long now, Nmea.Fix fix, long otherBin, long ntripBytes, Map<Integer, Long> rtcmOut) {
        List<String[]> out = new ArrayList<>();
        long latest = 0;
        for (long[] st : stats.values()) latest = Math.max(latest, st[2]);
        if (stats.isEmpty() || now - latest > 5000) {
            if (otherBin > 500)
                out.add(new String[]{BAD, "Receiver mengirim data biner format pabrik, bukan NMEA. Aktifkan output NMEA (GGA, GSA, GSV, GST, RMC, 1 Hz) ke port Bluetooth lewat Web UI atau aplikasi bawaan receiver."});
            else
                out.add(new String[]{BAD, stats.isEmpty() ? "Belum ada data dari receiver. Cek koneksi Bluetooth, lalu aktifkan output NMEA ke Bluetooth di receiver."
                        : "Data dari receiver berhenti lebih dari 5 detik."});
            return out;
        }
        long[] gga = stats.get("GGA");
        if (gga == null) out.add(new String[]{BAD, "GGA tidak ada. GGA wajib (posisi, solusi, umur koreksi): aktifkan di receiver."});
        else if (now - gga[2] > 5000) out.add(new String[]{BAD, "GGA berhenti."});
        else out.add(new String[]{OK, String.format(Locale.US, "GGA %s", hz(rate(gga)))});
        long[] gst = stats.get("GST");
        out.add(gst == null ? new String[]{WARN, "GST tidak ada: HRMS/VRMS tidak terbaca, jadi syarat ketelitian tidak bisa dicek (rekam tetap jalan). Aktifkan GST bila receiver punya."}
                : new String[]{OK, "GST " + hz(rate(gst)) + " (HRMS/VRMS terbaca)"});
        long[] gsa = stats.get("GSA");
        out.add(gsa == null ? new String[]{WARN, "GSA tidak ada: PDOP tidak terbaca."} : new String[]{OK, "GSA " + hz(rate(gsa)) + " (PDOP)"});
        if (stats.get("GSV") == null) out.add(new String[]{WARN, "GSV tidak ada: jumlah satelit terlihat tidak tampil (tidak wajib)."});
        for (String t : stats.keySet()) if (t.startsWith("P")) out.add(new String[]{OK, "Kalimat khusus pabrik: $" + t + " (diabaikan)"});
        if (fix != null && now - fix.ggaAtMs < 5000) {
            String sol = Nmea.qualityLabel(fix.quality);
            if (fix.quality == Nmea.Q_FIXED) out.add(new String[]{OK, "Solusi " + sol});
            else if (fix.quality == Nmea.Q_FLOAT) out.add(new String[]{WARN, "Solusi Float: tunggu Fixed, atau cek koreksi."});
            else out.add(new String[]{WARN, "Solusi " + sol + ": belum RTK."});
            if (ntripBytes > 0) {
                if (Double.isNaN(fix.age))
                    out.add(new String[]{BAD, "Koreksi NTRIP dari HP sudah dikirim ke receiver, tetapi receiver tidak memakainya (umur koreksi kosong). Atur sumber koreksi (datalink) receiver ke Bluetooth / controller / \"PDA network\"."});
                else if (fix.age > 10)
                    out.add(new String[]{WARN, String.format(Locale.US, "Umur koreksi %.0f s (terlalu lama). Cek sinyal internet HP.", fix.age)});
                else
                    out.add(new String[]{OK, String.format(Locale.US, "Koreksi dari HP dipakai receiver (umur %.0f s).", fix.age)});
            } else if (!Double.isNaN(fix.age)) {
                out.add(new String[]{OK, String.format(Locale.US, "Receiver mendapat koreksi sendiri (radio / modem internal), umur %.0f s.", fix.age)});
            }
        }
        if (rtcmOut != null && !rtcmOut.isEmpty()) out.add(new String[]{OK, "Receiver juga mengirim RTCM (mode base): " + rtcmOut.keySet()});
        else if (otherBin > 2000) out.add(new String[]{WARN, "Ada juga data biner format pabrik di aliran yang sama (tidak dipakai aplikasi ini)."});
        return out;
    }

    private static String hz(double r) {
        if (Double.isNaN(r)) return "(baru 1 kali)";
        if (r >= 0.9) return String.format(Locale.US, "%.0f Hz", r);
        return String.format(Locale.US, "tiap %.0f s", 1 / r);
    }
}
