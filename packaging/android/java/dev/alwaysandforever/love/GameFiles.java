package dev.alwaysandforever.love;

import org.json.JSONArray;

import java.io.File;
import java.io.FileInputStream;
import java.io.FileOutputStream;
import java.io.IOException;
import java.io.InputStream;
import java.io.OutputStream;
import java.nio.charset.StandardCharsets;
import java.util.ArrayList;
import java.util.Arrays;
import java.util.Enumeration;
import java.util.List;
import java.util.Locale;
import java.util.Map;
import java.util.regex.Matcher;
import java.util.regex.Pattern;
import java.util.zip.ZipEntry;
import java.util.zip.ZipFile;

/**
 * The game folder (files/game, the game's --game-dir) laid out as the PC launcher lays out an
 * instance's (launcher/src/packs.rs, browser/java.rs, server_list.rs):
 * <ul>
 * <li>Horizon mods: `horizon-mods/` (`<id>.hmod` files, or folders), switched on as
 *     `mod.<id>:true` lines in `horizon-mods.txt`, which the game's Options > Mods reads.</li>
 * <li>Resource packs: `resourcepacks/` (a .zip, or a folder with pack.mcmeta); the ones on are
 *     options.txt's `resourcePacks` list ("file/<name>", bottom first; a pack turned on goes on top).</li>
 * <li>Shader packs: `shaderpacks/` (.zip in the shaders/ format, .hshader, or a folder); one at
 *     most is on, `pickedShaderPack` in horizon-graphics.txt ("horizon:<id>" for a Horizon pack).</li>
 * <li>Servers: `servers.dat`, vanilla's NBT list the game's Multiplayer screen shares.</li>
 * </ul>
 * Every other line of every file is written back as it was.
 */
final class GameFiles {
    enum Kind {
        MOD("horizon-mods", "Mods"),
        SHADER("shaderpacks", "Shader packs"),
        RESOURCE("resourcepacks", "Resource packs");

        final String folder;
        final String label;

        Kind(String folder, String label) {
            this.folder = folder;
            this.label = label;
        }
    }

    static final String OPTIONS = "options.txt";
    static final String GRAPHICS = "horizon-graphics.txt";
    static final String MODS_LIST = "horizon-mods.txt";
    static final String SERVERS = "servers.dat";

    static final class Item {
        Kind kind;
        File file;
        /** Its file or folder name. */
        String name;
        String title;
        String detail = "";
        /** A mod's id, a shader pack's picked key. */
        String key;
        boolean on;
        long size;
    }

    static final class Server {
        String name;
        String ip;
    }

    final File dir;

    GameFiles(File dir) {
        this.dir = dir;
    }

    File folder(Kind kind) {
        return new File(dir, kind.folder);
    }

    // ------------------------------------------------------------------ listing

    List<Item> list(Kind kind) {
        List<Item> out = new ArrayList<>();
        File[] files = folder(kind).listFiles();
        if (files == null) return out;
        Arrays.sort(files, (a, b) -> a.getName().compareToIgnoreCase(b.getName()));
        String options = readText(new File(dir, OPTIONS));
        List<String> packs = optionList(options);
        String picked = lineValue(readText(new File(dir, GRAPHICS)), "pickedShaderPack");
        String mods = readText(new File(dir, MODS_LIST));
        for (File f : files) {
            String name = f.getName();
            if (name.startsWith(".") || name.endsWith(".part") || name.endsWith(".txt")) continue;
            String lower = name.toLowerCase(Locale.ROOT);
            Item item = new Item();
            item.kind = kind;
            item.file = f;
            item.name = name;
            item.title = name;
            item.size = f.isFile() ? f.length() : 0;
            switch (kind) {
                case MOD: {
                    if (!(f.isDirectory() || lower.endsWith(".hmod"))) continue;
                    String toml = entryText(f, "horizon-mod.toml");
                    String id = tomlValue(toml, "id");
                    if (id == null) id = lower.endsWith(".hmod") ? name.substring(0, name.length() - 5) : name;
                    item.key = id;
                    String title = tomlValue(toml, "name");
                    String version = tomlValue(toml, "version");
                    item.title = (title != null ? title : id) + (version != null ? " " + version : "");
                    item.detail = toml.contains("[native]")
                            ? "Native mod: runs only in a game the PC launcher built with it"
                            : (f.isDirectory() ? "Ported mod (folder)" : "Horizon mod");
                    item.on = mods.contains("\nmod." + id + ":true") || mods.startsWith("mod." + id + ":true");
                    break;
                }
                case RESOURCE: {
                    boolean pack = (f.isFile() && lower.endsWith(".zip"))
                            || (f.isDirectory() && new File(f, "pack.mcmeta").isFile());
                    if (!pack) continue;
                    item.key = "file/" + name;
                    item.on = packs.contains(item.key);
                    item.detail = descriptionOf(f);
                    break;
                }
                case SHADER: {
                    boolean pack = f.isDirectory() || lower.endsWith(".zip") || lower.endsWith(".hshader");
                    if (!pack) continue;
                    String manifest = entryText(f, "horizon-shaders.toml");
                    String id = manifest.isEmpty() ? null : tomlValue(manifest, "id");
                    item.key = id != null ? "horizon:" + id : name;
                    String title = manifest.isEmpty() ? null : tomlValue(manifest, "name");
                    if (title != null) item.title = title;
                    item.detail = id != null ? "Horizon shader pack" : "Iris / OptiFine shader pack";
                    item.on = picked != null && (picked.equals(item.key) || picked.equals(name));
                    break;
                }
            }
            out.add(item);
        }
        return out;
    }

    /** The names of the files in a kind's folder, to mark what the browser already installed. */
    List<String> fileNames(Kind kind) {
        List<String> names = new ArrayList<>();
        String[] list = folder(kind).list();
        if (list != null) names.addAll(Arrays.asList(list));
        return names;
    }

    // ------------------------------------------------------------------ switching

    void setOn(Item item, boolean on) throws IOException {
        switch (item.kind) {
            case MOD:
                setModOn(item.key, on);
                break;
            case RESOURCE: {
                File options = new File(dir, OPTIONS);
                List<String> list = optionList(readText(options));
                list.remove(item.key);
                if (list.isEmpty()) list.add("vanilla");
                if (on) list.add(item.key);
                setLine(options, "resourcePacks", jsonList(list));
                break;
            }
            case SHADER:
                setLine(new File(dir, GRAPHICS), "pickedShaderPack", on ? item.key : "");
                break;
        }
    }

    void setModOn(String id, boolean on) throws IOException {
        File file = new File(dir, MODS_LIST);
        String text = readText(file);
        StringBuilder out = new StringBuilder();
        for (String line : text.split("\n", -1)) {
            if (line.isEmpty()) continue;
            if (line.startsWith("mod." + id + ":")) continue;
            out.append(line).append('\n');
        }
        if (on) out.append("mod.").append(id).append(":true\n");
        writeText(file, out.toString());
    }

    void delete(Item item) throws IOException {
        if (item.on) setOn(item, false);
        deleteTree(item.file);
        if (item.file.exists()) throw new IOException("couldn't delete " + item.name);
    }

    // ------------------------------------------------------------------ servers.dat

    List<Server> servers() {
        List<Server> out = new ArrayList<>();
        try {
            Nbt.Tag root = Nbt.read(new File(dir, SERVERS));
            Nbt.Tag list = root.compound().get("servers");
            if (list == null || list.type != Nbt.LIST) return out;
            for (Nbt.Tag t : list.list().items) {
                if (t.type != Nbt.COMPOUND) continue;
                Map<String, Nbt.Tag> c = t.compound();
                Nbt.Tag hidden = c.get("hidden");
                if (hidden != null && hidden.value instanceof Number && ((Number) hidden.value).byteValue() != 0) continue;
                Server s = new Server();
                s.name = str(c.get("name"));
                s.ip = str(c.get("ip"));
                out.add(s);
            }
        } catch (IOException ignored) {
        }
        return out;
    }

    void addServer(String name, String ip) throws IOException {
        File file = new File(dir, SERVERS);
        Nbt.Tag root = Nbt.read(file);
        Nbt.Tag list = root.compound().get("servers");
        if (list == null || list.type != Nbt.LIST) {
            list = new Nbt.Tag(Nbt.LIST, new Nbt.ListTag());
            root.compound().put("servers", list);
        }
        list.list().elementType = Nbt.COMPOUND;
        Nbt.Tag entry = Nbt.compound();
        entry.compound().put("name", Nbt.string(name));
        entry.compound().put("ip", Nbt.string(ip));
        entry.compound().put("hidden", new Nbt.Tag(Nbt.BYTE, (byte) 0));
        list.list().items.add(entry);
        Nbt.write(file, root);
    }

    void removeServer(Server server) throws IOException {
        File file = new File(dir, SERVERS);
        Nbt.Tag root = Nbt.read(file);
        Nbt.Tag list = root.compound().get("servers");
        if (list == null || list.type != Nbt.LIST) return;
        for (int i = 0; i < list.list().items.size(); i++) {
            Nbt.Tag t = list.list().items.get(i);
            if (t.type != Nbt.COMPOUND) continue;
            if (server.ip.equals(str(t.compound().get("ip"))) && server.name.equals(str(t.compound().get("name")))) {
                list.list().items.remove(i);
                break;
            }
        }
        Nbt.write(file, root);
    }

    private static String str(Nbt.Tag t) {
        return t != null && t.type == Nbt.STRING ? (String) t.value : "";
    }

    // ------------------------------------------------------------------ text files

    /** `key:value` in a key:value per line file. */
    static String lineValue(String text, String key) {
        for (String line : text.split("\n")) {
            if (line.startsWith(key + ":")) return line.substring(key.length() + 1).trim();
        }
        return null;
    }

    static List<String> optionList(String options) {
        List<String> out = new ArrayList<>();
        String value = lineValue(options, "resourcePacks");
        if (value == null) return out;
        try {
            JSONArray array = new JSONArray(value);
            for (int i = 0; i < array.length(); i++) out.add(array.getString(i));
        } catch (Exception ignored) {
        }
        return out;
    }

    static String jsonList(List<String> items) {
        StringBuilder s = new StringBuilder("[");
        for (int i = 0; i < items.size(); i++) {
            if (i > 0) s.append(',');
            s.append('"').append(items.get(i).replace("\\", "\\\\").replace("\"", "\\\"")).append('"');
        }
        return s.append(']').toString();
    }

    /** Sets `key:value`, or adds the line; every other line stays. */
    static void setLine(File file, String key, String value) throws IOException {
        String text = readText(file);
        StringBuilder out = new StringBuilder();
        boolean found = false;
        for (String line : text.split("\n", -1)) {
            if (line.isEmpty()) continue;
            if (!found && line.startsWith(key + ":")) {
                out.append(key).append(':').append(value).append('\n');
                found = true;
            } else {
                out.append(line).append('\n');
            }
        }
        if (!found) out.append(key).append(':').append(value).append('\n');
        writeText(file, out.toString());
    }

    static String readText(File file) {
        if (!file.isFile() || file.length() > 4 * 1024 * 1024) return "";
        try (InputStream in = new FileInputStream(file)) {
            return Net.readAll(in).replace("\r\n", "\n");
        } catch (IOException e) {
            return "";
        }
    }

    static void writeText(File file, String text) throws IOException {
        file.getParentFile().mkdirs();
        File part = new File(file.getParentFile(), "." + file.getName() + ".tmp");
        try (OutputStream out = new FileOutputStream(part)) {
            out.write(text.getBytes(StandardCharsets.UTF_8));
        }
        if (file.exists() && !file.delete()) throw new IOException("couldn't replace " + file.getName());
        if (!part.renameTo(file)) throw new IOException("couldn't write " + file.getName());
    }

    private static final Pattern SECTION = Pattern.compile("(?m)^\\s*\\[");

    /** A top-level `key = "value"` of a TOML file (before its first table). */
    static String tomlValue(String toml, String key) {
        if (toml == null || toml.isEmpty()) return null;
        Matcher section = SECTION.matcher(toml);
        String top = section.find() ? toml.substring(0, section.start()) : toml;
        Matcher m = Pattern.compile("(?m)^\\s*" + Pattern.quote(key) + "\\s*=\\s*\"([^\"]*)\"").matcher(top);
        return m.find() ? m.group(1) : null;
    }

    /** A small text file inside a zip (at its root or one folder down) or a folder. */
    static String entryText(File f, String entry) {
        try {
            if (f.isDirectory()) return readText(new File(f, entry));
            try (ZipFile zip = new ZipFile(f)) {
                ZipEntry found = zip.getEntry(entry);
                if (found == null) {
                    Enumeration<? extends ZipEntry> all = zip.entries();
                    while (all.hasMoreElements()) {
                        ZipEntry e = all.nextElement();
                        String n = e.getName().replace('\\', '/');
                        if (n.endsWith("/" + entry) && n.indexOf('/') == n.length() - entry.length() - 1) {
                            found = e;
                            break;
                        }
                    }
                }
                if (found == null || found.getSize() > 1024 * 1024) return "";
                return Net.readAll(zip.getInputStream(found));
            }
        } catch (Exception e) {
            return "";
        }
    }

    /** pack.mcmeta's description as plain text. */
    private static String descriptionOf(File f) {
        String meta = entryText(f, "pack.mcmeta");
        if (meta.isEmpty()) return "";
        try {
            Object d = new org.json.JSONObject(meta).getJSONObject("pack").opt("description");
            String s = d instanceof String ? (String) d : d instanceof org.json.JSONObject
                    ? ((org.json.JSONObject) d).optString("text", "") : "";
            return s.replaceAll("\u00A7.", "").replace('\n', ' ').trim();
        } catch (Exception e) {
            return "";
        }
    }

    static void deleteTree(File file) {
        if (!file.exists()) return;
        File[] children = file.listFiles();
        if (children != null) for (File child : children) deleteTree(child);
        file.delete();
    }
}
