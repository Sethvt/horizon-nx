package dev.alwaysandforever.love;

import org.json.JSONObject;

import java.io.ByteArrayOutputStream;
import java.io.File;
import java.io.FileOutputStream;
import java.io.IOException;
import java.io.InputStream;
import java.io.OutputStream;
import java.net.HttpURLConnection;
import java.net.URL;
import java.nio.charset.StandardCharsets;
import java.security.MessageDigest;

/** HTTP for the launcher screen. Every call blocks: run it on a background thread. */
final class Net {
    /** Modrinth asks every client for a User-Agent that names it. */
    static final String AGENT = "AlwaysAndForever-Android/1 (Horizon Ely launcher)";

    static final class Reply {
        final int code;
        final String body;

        Reply(int code, String body) {
            this.code = code;
            this.body = body;
        }
    }

    private Net() {
    }

    private static HttpURLConnection open(String url) throws IOException {
        HttpURLConnection http = (HttpURLConnection) new URL(url).openConnection();
        http.setConnectTimeout(15000);
        http.setReadTimeout(30000);
        http.setRequestProperty("User-Agent", AGENT);
        http.setInstanceFollowRedirects(true);
        return http;
    }

    static Reply postJson(String url, JSONObject body) throws IOException {
        HttpURLConnection http = open(url);
        http.setRequestMethod("POST");
        http.setDoOutput(true);
        http.setRequestProperty("Content-Type", "application/json");
        try (OutputStream out = http.getOutputStream()) {
            out.write(body.toString().getBytes(StandardCharsets.UTF_8));
        }
        int code = http.getResponseCode();
        InputStream in = code >= 400 ? http.getErrorStream() : http.getInputStream();
        String text = in == null ? "" : readAll(in);
        http.disconnect();
        return new Reply(code, text);
    }

    /** GET as text; a status of 400 or more is an error naming the host. */
    static String get(String url) throws IOException {
        HttpURLConnection http = open(url);
        try {
            int code = http.getResponseCode();
            if (code == 429) throw new IOException(host(url) + " asks to slow down: try again in a minute.");
            if (code >= 400) throw new IOException(host(url) + " answered " + code + ".");
            return readAll(http.getInputStream());
        } finally {
            http.disconnect();
        }
    }

    /**
     * Bytes of a small file (an icon, a skin), following redirects by hand: Android refuses plain
     * http, so an http redirect (Ely.by's skins do that) is taken over https instead.
     */
    static byte[] getBytes(String url, int max) throws IOException {
        for (int hop = 0; hop < 5; hop++) {
            HttpURLConnection http = open(url);
            http.setInstanceFollowRedirects(false);
            try {
                int code = http.getResponseCode();
                if (code >= 300 && code < 400) {
                    String next = http.getHeaderField("Location");
                    if (next == null) throw new IOException("redirect without a place");
                    next = new URL(new URL(url), next).toString();
                    if (next.startsWith("http://")) next = "https://" + next.substring(7);
                    url = next;
                    continue;
                }
                if (code >= 400) throw new IOException(host(url) + " answered " + code + ".");
                InputStream in = http.getInputStream();
                ByteArrayOutputStream out = new ByteArrayOutputStream();
                byte[] buffer = new byte[8192];
                int n;
                while ((n = in.read(buffer)) > 0) {
                    out.write(buffer, 0, n);
                    if (out.size() > max) throw new IOException("too large");
                }
                in.close();
                return out.toByteArray();
            } finally {
                http.disconnect();
            }
        }
        throw new IOException("too many redirects");
    }

    interface Progress {
        void at(long done, long total);
    }

    /**
     * Downloads to `target` through a `.part` file, checked against the expected size (when
     * above zero) and digest (`algorithm` like "SHA-512", `hex` lowercase; null skips it).
     */
    static void download(String url, File target, long size, String algorithm, String hex, Progress progress)
            throws Exception {
        if (!url.startsWith("https://")) throw new IOException("refused a download that isn't https: " + url);
        File part = new File(target.getParentFile(), "." + target.getName() + ".part");
        target.getParentFile().mkdirs();
        MessageDigest digest = algorithm == null ? null : MessageDigest.getInstance(algorithm);
        HttpURLConnection http = open(url);
        long done = 0;
        try {
            int code = http.getResponseCode();
            if (code >= 400) throw new IOException(host(url) + " answered " + code + ".");
            long total = size > 0 ? size : http.getContentLengthLong();
            try (InputStream in = http.getInputStream(); OutputStream out = new FileOutputStream(part)) {
                byte[] buffer = new byte[1 << 16];
                int n;
                long lastTick = 0;
                while ((n = in.read(buffer)) > 0) {
                    out.write(buffer, 0, n);
                    if (digest != null) digest.update(buffer, 0, n);
                    done += n;
                    if (size > 0 && done > size) throw new IOException("the download is larger than it should be");
                    if (progress != null && done - lastTick > 256 * 1024) {
                        lastTick = done;
                        progress.at(done, total);
                    }
                }
            }
        } catch (Exception e) {
            part.delete();
            throw e;
        } finally {
            http.disconnect();
        }
        if (size > 0 && done != size) {
            part.delete();
            throw new IOException("the download is " + done + " bytes, not " + size);
        }
        if (digest != null && hex != null) {
            String got = toHex(digest.digest());
            if (!got.equalsIgnoreCase(hex)) {
                part.delete();
                throw new IOException("the download's checksum doesn't match: refused");
            }
        }
        if (target.exists() && !target.delete()) {
            part.delete();
            throw new IOException("couldn't replace " + target.getName());
        }
        if (!part.renameTo(target)) {
            part.delete();
            throw new IOException("couldn't move the download into place");
        }
    }

    static String toHex(byte[] bytes) {
        StringBuilder s = new StringBuilder(bytes.length * 2);
        for (byte b : bytes) s.append(String.format("%02x", b & 0xff));
        return s.toString();
    }

    static String host(String url) {
        try {
            return new URL(url).getHost();
        } catch (Exception e) {
            return "The server";
        }
    }

    static String encode(String s) {
        try {
            return java.net.URLEncoder.encode(s, "UTF-8").replace("+", "%20");
        } catch (Exception e) {
            return s;
        }
    }

    static String readAll(InputStream in) throws IOException {
        ByteArrayOutputStream out = new ByteArrayOutputStream();
        byte[] buffer = new byte[16384];
        int n;
        while ((n = in.read(buffer)) > 0) out.write(buffer, 0, n);
        in.close();
        return new String(out.toByteArray(), StandardCharsets.UTF_8);
    }
}
