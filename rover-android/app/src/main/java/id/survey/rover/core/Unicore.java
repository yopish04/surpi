package id.survey.rover.core;

import java.util.ArrayList;
import java.util.List;
import java.util.Locale;

/**
 * Unicore UM980 / UM982 / UM960 (and receivers built on them) ASCII commands, from the Unicore
 * reference command manual for N4 high-precision products. Output commands without a port name
 * apply to the port the command arrives on (the Bluetooth port).
 */
public final class Unicore {
    private Unicore() {}

    private static String period(int hz) {
        if (hz <= 1) return "1";
        return String.format(Locale.US, "%.2f", 1.0 / hz).replaceAll("0+$", "");
    }

    private static void nmea(List<String> c, int hz) {
        String p = period(hz);
        for (String m : new String[]{"GPGGA", "GPGSA", "GPGSV", "GPRMC", "GPGST"}) c.add(m + " " + p);
    }

    public static List<String> rover(int hz, boolean save) {
        List<String> c = new ArrayList<>();
        c.add("UNLOG");
        c.add("MODE ROVER");
        nmea(c, hz);
        if (save) c.add("SAVECONFIG");
        return c;
    }

    private static void rtcm(List<String> c) {
        c.add("RTCM1006 10");
        c.add("RTCM1033 10");
        for (String t : new String[]{"RTCM1074", "RTCM1084", "RTCM1094", "RTCM1124"}) c.add(t + " 1");
    }

    public static List<String> baseSurveyIn(int seconds, double hStd, double vStd, boolean save) {
        List<String> c = new ArrayList<>();
        c.add("UNLOG");
        c.add(String.format(Locale.US, "MODE BASE TIME %d %.2f %.2f", seconds, hStd, vStd));
        rtcm(c);
        c.add("GPGGA 1");
        if (save) c.add("SAVECONFIG");
        return c;
    }

    public static List<String> baseFixed(double lat, double lon, double hEll, boolean save) {
        List<String> c = new ArrayList<>();
        c.add("UNLOG");
        c.add(String.format(Locale.US, "MODE BASE %.10f %.10f %.4f", lat, lon, hEll));
        rtcm(c);
        c.add("GPGGA 1");
        if (save) c.add("SAVECONFIG");
        return c;
    }

    /** Raw observations for static / post-processing as RTCM 3 MSM7 + ephemerides (RTKLIB convbin turns them into RINEX). */
    public static List<String> staticRaw(boolean on, int hz) {
        List<String> c = new ArrayList<>();
        String p = on ? period(hz) : "0";
        for (String t : new String[]{"RTCM1077", "RTCM1087", "RTCM1097", "RTCM1127"}) c.add(on ? t + " " + p : "UNLOG " + t);
        for (String t : new String[]{"RTCM1019", "RTCM1020", "RTCM1042", "RTCM1046"}) c.add(on ? t + " 60" : "UNLOG " + t);
        return c;
    }
}
