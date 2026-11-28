package id.survey.rover.core;

/**
 * Antenna height: from what was measured in the field to the height of the antenna reference point
 * (ARP, the bottom of the receiver / the thread on the pole) and of the L1 phase centre.
 *
 *   method 0 – vertical to the ARP (pole height):          ARP = measured
 *   method 1 – slant to the measuring line (tripod):        ARP = √(measured² − R²) − H
 *   method 2 – vertical to the measuring line:              ARP = measured − H
 *   phase centre = ARP + L1 (or L2)
 *
 * R: radius from the antenna axis to the measuring line; H: measuring line above the ARP;
 * L1 / L2: phase centres above the ARP (all in metres), from the receiver or antenna manual.
 */
public final class Antenna {
    private Antenna() {}

    public static final int VERTICAL_ARP = 0, SLANT_LINE = 1, VERTICAL_LINE = 2;

    public static final String[] METHODS = {
            "Tegak ke dasar receiver (ARP) — tongkat",
            "Miring ke garis ukur — tripod",
            "Tegak ke garis ukur"};

    public static final String[] SHORT = {"tegak ARP", "miring", "tegak garis ukur"};

    public static double arp(int method, double measured, double r, double h) {
        if (Double.isNaN(measured)) throw new IllegalArgumentException("Isi tinggi antena");
        switch (method) {
            case SLANT_LINE:
                if (r <= 0) throw new IllegalArgumentException("Ukur miring butuh jari-jari R: pilih model antena (tambah di Perangkat → Antena)");
                if (measured <= r) throw new IllegalArgumentException("Tinggi miring harus lebih besar dari jari-jari R");
                return Math.sqrt(measured * measured - r * r) - h;
            case VERTICAL_LINE:
                return measured - h;
            default:
                return measured;
        }
    }
}
