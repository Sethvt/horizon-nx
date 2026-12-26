package dev.alwaysandforever.love;

import android.content.SharedPreferences;

import org.json.JSONArray;
import org.json.JSONObject;

import java.io.File;
import java.io.IOException;
import java.util.ArrayList;
import java.util.Collections;
import java.util.List;
import java.util.Locale;

/**
 * Finding and installing mods, shader packs and resource packs from the two sources the PC
 * launcher's browser uses (launcher/src/browser.rs `sources()`):
 * <ul>
 * <li>Modrinth's public API, api.modrinth.com/v2/search, with the PC launcher's facets
 *     (browser/modrinth.rs `facets`): mods `project_type:mod` + `versions:<GAME>` +
 *     `server_side:required` + loaders neoforge/fabric/forge/quilt; resource packs
 *     `project_type:resourcepack` + `versions:<GAME>` + `categories!=modded`; shaders
 *     `project_type:shader` + loaders iris/optifine. Sorted by downloads with no text, by
 *     relevance with text. Files are checked against Modrinth's SHA-512.</li>
 * <li>Horizon's registry, the index.json horizon-rust/horizon-mods publishes
 *     (https://horizon-rust.github.io/horizon-mods/index.json): the newest version for the chosen game (26.4.1 or 26.3)
 *     that isn't revoked (and, for a Horizon shader pack, made for shader API 0.2). Files are
 *     checked against the index's size and SHA-256.</li>
 * </ul>
 * Java mods from Modrinth are ported by the PC launcher (horizon-port-pack, Rust): the phone lists
 * them but can't install them. Native registry mods are compiled into the game by the PC
 * launcher, so the phone can't install those either.
 */
final class Catalog {
    /** The Minecraft version mods and packs must be made for: the launcher's chosen game version. */
    static volatile String GAME = "26.4.1";
    static final String SHADER_API = "0.2";
    static final String MODRINTH = "https://api.modrinth.com/v2";
    static final String REGISTRY = "https://horizon-rust.github.io/horizon-mods/index.json";
    static final int PAGE = 20;
    private static final String[] JAVA_LOADERS = {"neoforge", "fabric", "forge", "quilt"};
    private static final String[] SHADER_LOADERS = {"iris", "optifine"};
    private static final long FRESH_MS = 10 * 60 * 1000;

    enum Source { HORIZON, MODRINTH }

    static final class Hit {
        Source source;
        GameFiles.Kind kind;
        String id;
        String title;
        String author = "";
        String summary = "";
        long downloads;
        String icon;
        String page;
        /** Why the phone can't install it; null when it can. */
        String blocked;
        /** A registry hit's chosen version and file. */
        JSONObject version;
        JSONObject file;
    }

    static final class Page {
        final List<Hit> hits = new ArrayList<>();
        int nextOffset = -1;
    }

    private static JSONObject index;
    private static long indexAt;

    private final File cacheDir;
    private final SharedPreferences prefs;

    Catalog(File cacheDir, SharedPreferences prefs) {
        this.cacheDir = cacheDir;
        this.prefs = prefs;
    }

    Page search(Source source, GameFiles.Kind kind, String text, int offset) throws Exception {
        return source == Source.MODRINTH ? modrinth(kind, text, offset) : horizon(kind, text, offset);
    }

    // ------------------------------------------------------------------ Modrinth

    static String facets(GameFiles.Kind kind) {
        JSONArray all = new JSONArray();
        switch (kind) {
            case MOD:
                all.put(new JSONArray().put("project_type:mod"));
                all.put(new JSONArray().put("versions:" + GAME));
                all.put(new JSONArray().put("server_side:required"));
                JSONArray loaders = new JSONArray();
                for (String l : JAVA_LOADERS) loaders.put("categories:" + l);
                all.put(loaders);
                break;
            case RESOURCE:
                all.put(new JSONArray().put("project_type:resourcepack"));
                all.put(new JSONArray().put("versions:" + GAME));
                all.put(new JSONArray().put("categories!=modded"));
                break;
            case SHADER:
                all.put(new JSONArray().put("project_type:shader"));
                JSONArray shaders = new JSONArray();
                for (String l : SHADER_LOADERS) shaders.put("categories:" + l);
                all.put(shaders);
                break;
        }
        return all.toString().replace("\\/", "/");
    }

    private Page modrinth(GameFiles.Kind kind, String text, int offset) throws Exception {
        String url = MODRINTH + "/search?facets=" + Net.encode(facets(kind))
                + "&index=" + (text.isEmpty() ? "downloads" : "relevance")
                + "&offset=" + offset + "&limit=" + PAGE;
        if (!text.isEmpty()) url += "&query=" + Net.encode(text);
        JSONObject found = new JSONObject(Net.get(url));
        JSONArray hits = found.getJSONArray("hits");
        Page page = new Page();
        for (int i = 0; i < hits.length(); i++) {
            JSONObject h = hits.getJSONObject(i);
            Hit hit = new Hit();
            hit.source = Source.MODRINTH;
            hit.kind = kind;
            hit.id = h.optString("project_id");
            hit.title = h.optString("title");
            hit.author = h.optString("author");
            hit.summary = h.optString("description");
            hit.downloads = h.optLong("downloads");
            String icon = h.optString("icon_url", "");
            hit.icon = icon.isEmpty() || "null".equals(icon) ? null : icon;
            hit.page = "https://modrinth.com/" + h.optString("project_type") + "/" + h.optString("slug");
            if (kind == GameFiles.Kind.MOD) {
                hit.blocked = "Java mods are ported by the PC launcher. Install it there.";
            }
            page.hits.add(hit);
        }
        int next = offset + hits.length();
        if (hits.length() == PAGE && next < found.optInt("total_hits", Integer.MAX_VALUE)) page.nextOffset = next;
        return page;
    }

    // ------------------------------------------------------------------ Horizon's registry

    private synchronized JSONObject index() throws Exception {
        long now = System.currentTimeMillis();
        if (index != null && now - indexAt < FRESH_MS) return index;
        File cached = new File(cacheDir, "horizon-index.json");
        String text;
        try {
            text = Net.get(REGISTRY);
            GameFiles.writeText(cached, text);
        } catch (IOException e) {
            if (index != null) return index;
            text = GameFiles.readText(cached);
            if (text.isEmpty()) throw e;
        }
        JSONObject parsed = new JSONObject(text);
        if (parsed.optInt("schema", 1) > 1) throw new IOException("Horizon's registry is newer than this launcher: update the app.");
        index = parsed;
        indexAt = now;
        return index;
    }

    private static boolean revoked(JSONObject idx, String id, String sha256) {
        JSONArray revoked = idx.optJSONArray("revoked");
        if (revoked == null) return false;
        for (int i = 0; i < revoked.length(); i++) {
            JSONObject r = revoked.optJSONObject(i);
            if (r == null || !id.equals(r.optString("id"))) continue;
            String hash = r.optString("sha256", "");
            if (hash.isEmpty() || hash.equalsIgnoreCase(sha256)) return true;
        }
        return false;
    }

    private static boolean kindMatches(GameFiles.Kind kind, String k) {
        switch (kind) {
            case MOD: return "mod".equals(k) || "native-mod".equals(k);
            case SHADER: return "shader".equals(k) || "shaderpack".equals(k);
            default: return "resourcepack".equals(k);
        }
    }

    private Page horizon(GameFiles.Kind kind, String text, int offset) throws Exception {
        JSONObject idx = index();
        JSONArray projects = idx.getJSONArray("projects");
        String q = text.toLowerCase(Locale.ROOT).trim();
        final List<Object[]> scored = new ArrayList<>();
        for (int i = 0; i < projects.length(); i++) {
            JSONObject p = projects.getJSONObject(i);
            String k = p.optString("kind");
            if (!kindMatches(kind, k)) continue;
            int score = 1;
            if (!q.isEmpty()) {
                score = 0;
                if (p.optString("name").toLowerCase(Locale.ROOT).contains(q)) score += 4;
                if (p.optString("id").toLowerCase(Locale.ROOT).contains(q)) score += 3;
                JSONArray tags = p.optJSONArray("tags");
                if (tags != null) for (int t = 0; t < tags.length(); t++) {
                    if (tags.optString(t).contains(q)) score += 2;
                }
                if (p.optString("summary").toLowerCase(Locale.ROOT).contains(q)) score += 1;
                if (score == 0) continue;
            }
            scored.add(new Object[]{score, p.optLong("downloads"), p});
        }
        Collections.sort(scored, (a, b) -> {
            int s = Integer.compare((Integer) b[0], (Integer) a[0]);
            return s != 0 ? s : Long.compare((Long) b[1], (Long) a[1]);
        });
        Page page = new Page();
        for (int i = offset; i < Math.min(scored.size(), offset + PAGE); i++) {
            JSONObject p = (JSONObject) scored.get(i)[2];
            page.hits.add(registryHit(idx, kind, p));
        }
        if (offset + PAGE < scored.size()) page.nextOffset = offset + PAGE;
        return page;
    }

    private static Hit registryHit(JSONObject idx, GameFiles.Kind kind, JSONObject p) {
        Hit hit = new Hit();
        hit.source = Source.HORIZON;
        hit.kind = kind;
        hit.id = p.optString("id");
        hit.title = p.optString("name", hit.id);
        JSONArray authors = p.optJSONArray("authors");
        if (authors != null) {
            StringBuilder a = new StringBuilder();
            for (int i = 0; i < authors.length(); i++) {
                if (i > 0) a.append(", ");
                a.append(authors.optString(i));
            }
            hit.author = a.toString();
        }
        hit.summary = p.optString("summary");
        hit.downloads = p.optLong("downloads");
        String icon = p.optString("icon", "");
        hit.icon = icon.startsWith("https://") ? icon : null;
        hit.page = "https://playhorizon.dev/mods/" + hit.id;
        String k = p.optString("kind");
        if ("native-mod".equals(k)) {
            hit.blocked = "Native mod: the PC launcher builds it into the game.";
            return hit;
        }
        JSONArray versions = p.optJSONArray("versions");
        boolean forGame = false;
        if (versions != null) {
            for (int i = 0; i < versions.length(); i++) {
                JSONObject v = versions.optJSONObject(i);
                if (v == null || !GAME.equals(v.optString("game"))) continue;
                forGame = true;
                JSONObject file = v.optJSONObject("file");
                if (file == null) continue;
                if (revoked(idx, hit.id, file.optString("sha256"))) continue;
                if ("shader".equals(k) && !SHADER_API.equals(v.optString("api"))) continue;
                JSONArray caps = v.optJSONArray("capabilities");
                boolean known = true;
                if (caps != null) for (int c = 0; c < caps.length(); c++) {
                    if (!"registries".equals(caps.optString(c))) known = false;
                }
                if (!known) continue;
                hit.version = v;
                hit.file = file;
                return hit;
            }
        }
        hit.blocked = forGame ? "No version this game can install (taken down or made for another API)."
                : "Not made for " + GAME + ".";
        return hit;
    }

    // ------------------------------------------------------------------ install

    /** The file name in its folder when installed, or null. */
    String installedName(Hit hit, GameFiles files) {
        String name;
        if (hit.source == Source.HORIZON) {
            if (hit.file == null) return null;
            name = hit.kind == GameFiles.Kind.MOD ? hit.id + ".hmod" : hit.file.optString("name");
        } else {
            name = prefs.getString("modrinth:" + hit.id, null);
            if (name == null) return null;
        }
        return new File(files.folder(hit.kind), name).exists() ? name : null;
    }

    /** Downloads and checks the hit's file into the game folder; returns its file name. */
    String install(Hit hit, GameFiles files, Net.Progress progress) throws Exception {
        if (hit.blocked != null) throw new IOException(hit.blocked);
        return hit.source == Source.HORIZON ? installRegistry(hit, files, progress) : installModrinth(hit, files, progress);
    }

    private String installRegistry(Hit hit, GameFiles files, Net.Progress progress) throws Exception {
        JSONObject file = hit.file;
        String url = file.optString("url");
        if (!url.startsWith("https://github.com/")) throw new IOException("Refused a file from outside GitHub releases.");
        String plain = safeName(file.optString("name"));
        String name = hit.kind == GameFiles.Kind.MOD ? hit.id + ".hmod" : plain;
        if (name == null || !hit.id.matches("[a-z0-9_]{1,64}")) throw new IOException("The registry names that file oddly: refused.");
        long size = file.optLong("size");
        if (size <= 0 || size > 64L * 1024 * 1024) throw new IOException("The registry lists an odd size for that file.");
        Net.download(url, new File(files.folder(hit.kind), name), size, "SHA-256", file.optString("sha256"), progress);
        if (hit.kind == GameFiles.Kind.MOD) files.setModOn(hit.id, true);
        return name;
    }

    private String installModrinth(Hit hit, GameFiles files, Net.Progress progress) throws Exception {
        JSONArray all = new JSONArray(Net.get(MODRINTH + "/project/" + Net.encode(hit.id) + "/version"));
        List<JSONObject> versions = new ArrayList<>();
        for (int i = 0; i < all.length(); i++) {
            JSONObject v = all.getJSONObject(i);
            String status = v.optString("status", "listed");
            if (!status.isEmpty() && !"listed".equals(status)) continue;
            versions.add(v);
        }
        Collections.sort(versions, (a, b) -> b.optString("date_published").compareTo(a.optString("date_published")));
        JSONObject chosen = null;
        JSONObject chosenFile = null;
        for (JSONObject v : versions) {
            List<String> loaders = strings(v.optJSONArray("loaders"));
            List<String> games = strings(v.optJSONArray("game_versions"));
            JSONObject file = null;
            JSONArray fileList = v.optJSONArray("files");
            if (fileList == null) continue;
            if (hit.kind == GameFiles.Kind.SHADER) {
                if (!(loaders.contains("iris") || loaders.contains("optifine"))) continue;
                for (int i = 0; i < fileList.length(); i++) {
                    JSONObject f = fileList.getJSONObject(i);
                    if (!f.optString("filename").toLowerCase(Locale.ROOT).endsWith(".zip")) continue;
                    if (file == null || f.optBoolean("primary")) file = f;
                }
            } else {
                if (!games.contains(GAME) || loaders.contains("modded") || loaders.contains("core-shaders")) continue;
                for (int i = 0; i < fileList.length(); i++) {
                    JSONObject f = fileList.getJSONObject(i);
                    if (file == null || f.optBoolean("primary")) file = f;
                }
            }
            if (file != null) {
                chosen = v;
                chosenFile = file;
                break;
            }
        }
        if (chosen == null) {
            throw new IOException(hit.kind == GameFiles.Kind.SHADER
                    ? "No Iris or OptiFine .zip version of it."
                    : "No version made for " + GAME + ".");
        }
        String name = safeName(chosenFile.optString("filename"));
        if (name == null) throw new IOException("Modrinth names that file oddly: refused.");
        String sha512 = chosenFile.optJSONObject("hashes") == null ? null
                : chosenFile.getJSONObject("hashes").optString("sha512", null);
        if (sha512 == null) throw new IOException("Modrinth gave no checksum for that file: refused.");
        Net.download(chosenFile.getString("url"), new File(files.folder(hit.kind), name),
                chosenFile.optLong("size"), "SHA-512", sha512, progress);
        prefs.edit().putString("modrinth:" + hit.id, name).apply();
        return name;
    }

    private static List<String> strings(JSONArray a) {
        List<String> out = new ArrayList<>();
        if (a != null) for (int i = 0; i < a.length(); i++) out.add(a.optString(i));
        return out;
    }

    /** A file name kept only when it is one plain name (browser.rs `safe_name`). */
    static String safeName(String name) {
        if (name == null || name.isEmpty() || name.length() > 200 || name.startsWith(".")
                || name.endsWith(".") || name.endsWith(" ")) return null;
        for (char c : name.toCharArray()) {
            if (c < 0x20 || "/\\:*?\"<>|".indexOf(c) >= 0) return null;
        }
        return name;
    }
}
