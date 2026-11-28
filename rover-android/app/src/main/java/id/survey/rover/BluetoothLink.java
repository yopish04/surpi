package id.survey.rover;

import android.annotation.SuppressLint;
import android.bluetooth.BluetoothAdapter;
import android.bluetooth.BluetoothDevice;
import android.bluetooth.BluetoothSocket;

import java.io.IOException;
import java.io.InputStream;
import java.io.OutputStream;
import java.lang.reflect.Method;
import java.util.UUID;

/**
 * Classic Bluetooth serial (SPP) link to a GNSS receiver. Every survey receiver brand
 * (CHC, South, Hi-Target, Stonex, ComNav, Emlid, Unistrong, Trimble, Leica...) exposes NMEA on
 * an SPP port and accepts RTCM on the same port, so one link handles both directions.
 * Pair the receiver in Android Bluetooth settings first.
 */
@SuppressLint("MissingPermission")
public final class BluetoothLink {

    public interface Listener {
        void onBytes(byte[] buf, int len);
        void onState(String state, boolean connected);
    }

    private static final UUID SPP = UUID.fromString("00001101-0000-1000-8000-00805F9B34FB");

    private final Listener listener;
    private volatile BluetoothSocket socket;
    private volatile OutputStream out;
    private volatile boolean wanted = false;
    private volatile boolean connected = false;
    private volatile String address = "";
    private volatile String name = "";
    private volatile long bytesIn = 0, bytesOut = 0;
    private Thread thread;

    public BluetoothLink(Listener l) { listener = l; }

    public boolean isConnected() { return connected; }
    public boolean isWanted() { return wanted; }
    public String deviceName() { return name; }
    public String address() { return address; }
    public long bytesIn() { return bytesIn; }
    public long bytesOut() { return bytesOut; }

    public synchronized void connect(String mac, String displayName) {
        disconnect();
        address = mac;
        name = displayName == null ? mac : displayName;
        wanted = true;
        thread = new Thread(this::loop, "bt-link");
        thread.setDaemon(true);
        thread.start();
    }

    public synchronized void disconnect() {
        wanted = false;
        closeSocket();
        if (thread != null) thread.interrupt();
        thread = null;
        connected = false;
    }

    private void closeSocket() {
        BluetoothSocket s = socket;
        socket = null;
        out = null;
        if (s != null) try { s.close(); } catch (IOException ignored) {}
    }

    private BluetoothSocket open(BluetoothDevice dev) throws IOException {
        IOException last = null;
        try {
            BluetoothSocket s = dev.createRfcommSocketToServiceRecord(SPP);
            s.connect();
            return s;
        } catch (IOException e) { last = e; }
        try {
            BluetoothSocket s = dev.createInsecureRfcommSocketToServiceRecord(SPP);
            s.connect();
            return s;
        } catch (IOException e) { last = e; }
        try {
            // some receivers only answer on RFCOMM channel 1 without SDP
            Method m = dev.getClass().getMethod("createRfcommSocket", int.class);
            BluetoothSocket s = (BluetoothSocket) m.invoke(dev, 1);
            s.connect();
            return s;
        } catch (Exception e) {
            if (e instanceof IOException) last = (IOException) e;
        }
        throw last != null ? last : new IOException("Tidak bisa membuka port serial Bluetooth");
    }

    private void loop() {
        BluetoothAdapter ad = BluetoothAdapter.getDefaultAdapter();
        byte[] buf = new byte[4096];
        while (wanted) {
            try {
                if (ad == null || !ad.isEnabled()) throw new IOException("Bluetooth HP mati");
                listener.onState("Menghubungkan " + name + "…", false);
                ad.cancelDiscovery();
                BluetoothDevice dev = ad.getRemoteDevice(address);
                BluetoothSocket s = open(dev);
                socket = s;
                out = s.getOutputStream();
                InputStream in = s.getInputStream();
                connected = true;
                listener.onState("Terhubung: " + name, true);
                while (wanted) {
                    int n = in.read(buf);
                    if (n < 0) throw new IOException("Receiver memutus koneksi");
                    if (n > 0) { bytesIn += n; listener.onBytes(buf, n); }
                }
            } catch (SecurityException e) {
                listener.onState("Izin Bluetooth belum diberikan", false);
                wanted = false;
            } catch (IOException e) {
                if (wanted) listener.onState("Terputus (" + e.getMessage() + "), mencoba lagi…", false);
            } finally {
                connected = false;
                closeSocket();
            }
            if (!wanted) break;
            try { Thread.sleep(3000); } catch (InterruptedException e) { break; }
        }
        listener.onState("Tidak terhubung", false);
    }

    /** Send bytes to the receiver (RTCM corrections or configuration commands). */
    public boolean write(byte[] data, int len) {
        OutputStream o = out;
        if (o == null) return false;
        try {
            synchronized (this) { o.write(data, 0, len); o.flush(); }
            bytesOut += len;
            return true;
        } catch (IOException e) {
            return false;
        }
    }
}
