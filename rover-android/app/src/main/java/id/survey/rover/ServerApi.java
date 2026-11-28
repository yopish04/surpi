package id.survey.rover;

import org.json.JSONArray;
import org.json.JSONObject;

import java.io.ByteArrayOutputStream;
import java.io.IOException;
import java.io.InputStream;
import java.io.OutputStream;
import java.net.HttpURLConnection;
import java.net.URL;
import java.nio.charset.StandardCharsets;

/** Calls the survey server's RPC functions (Supabase PostgREST /rest/v1/rpc/...). */
public final class ServerApi {

    public static final class ServerException extends IOException {
        public final int code;
        public ServerException(int code, String msg) { super(msg); this.code = code; }
    }

    private final String baseUrl;
    private final String apiKey;
    private final String token;

    public ServerApi(String baseUrl, String apiKey, String token) {
        this.baseUrl = baseUrl.endsWith("/") ? baseUrl.substring(0, baseUrl.length() - 1) : baseUrl;
        this.apiKey = apiKey;
        this.token = token;
    }

    /** Calls fn with p_token plus the given parameters; returns the raw JSON text. */
    public String call(String fn, JSONObject params) throws IOException {
        try {
            JSONObject body = params == null ? new JSONObject() : new JSONObject(params.toString());
            body.put("p_token", token);
            HttpURLConnection c = (HttpURLConnection) new URL(baseUrl + "/rest/v1/rpc/" + fn).openConnection();
            c.setConnectTimeout(15000);
            c.setReadTimeout(30000);
            c.setRequestMethod("POST");
            c.setDoOutput(true);
            c.setRequestProperty("apikey", apiKey);
            c.setRequestProperty("Authorization", "Bearer " + apiKey);
            c.setRequestProperty("Content-Type", "application/json");
            c.setRequestProperty("Accept", "application/json");
            byte[] data = body.toString().getBytes(StandardCharsets.UTF_8);
            try (OutputStream o = c.getOutputStream()) { o.write(data); }
            int code = c.getResponseCode();
            InputStream in = code >= 400 ? c.getErrorStream() : c.getInputStream();
            String text = in == null ? "" : read(in);
            c.disconnect();
            if (code >= 400) {
                String msg = text;
                try { msg = new JSONObject(text).optString("message", text); } catch (Exception ignored) {}
                throw new ServerException(code, msg);
            }
            return text;
        } catch (org.json.JSONException e) {
            throw new IOException(e.getMessage());
        }
    }

    public JSONObject callObject(String fn, JSONObject params) throws IOException {
        String t = call(fn, params);
        try { return t.isEmpty() || t.equals("null") ? new JSONObject() : new JSONObject(t); }
        catch (org.json.JSONException e) { throw new IOException("Jawaban server tidak terbaca: " + e.getMessage()); }
    }

    public JSONArray callArray(String fn, JSONObject params) throws IOException {
        String t = call(fn, params);
        try { return t.isEmpty() || t.equals("null") ? new JSONArray() : new JSONArray(t); }
        catch (org.json.JSONException e) { throw new IOException("Jawaban server tidak terbaca: " + e.getMessage()); }
    }

    private static String read(InputStream in) throws IOException {
        ByteArrayOutputStream b = new ByteArrayOutputStream();
        byte[] buf = new byte[8192];
        int n;
        while ((n = in.read(buf)) > 0) b.write(buf, 0, n);
        in.close();
        return b.toString("UTF-8");
    }

    public static JSONObject p(Object... kv) {
        JSONObject o = new JSONObject();
        try {
            for (int i = 0; i + 1 < kv.length; i += 2) o.put((String) kv[i], kv[i + 1] == null ? JSONObject.NULL : kv[i + 1]);
        } catch (org.json.JSONException ignored) {}
        return o;
    }
}
