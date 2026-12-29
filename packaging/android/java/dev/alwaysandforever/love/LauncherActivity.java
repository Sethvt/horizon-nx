package dev.alwaysandforever.love;

import android.app.Activity;
import android.app.AlertDialog;
import android.content.ClipData;
import android.content.ClipboardManager;
import android.content.Context;
import android.content.Intent;
import android.content.SharedPreferences;
import android.content.res.Configuration;
import android.graphics.Color;
import android.graphics.drawable.ColorDrawable;
import android.net.Uri;
import android.os.Bundle;
import android.text.InputType;
import android.util.DisplayMetrics;
import android.view.Gravity;
import android.view.View;
import android.view.ViewGroup;
import android.view.WindowManager;
import android.view.inputmethod.InputMethodManager;
import android.widget.Button;
import android.widget.EditText;
import android.widget.FrameLayout;
import android.widget.HorizontalScrollView;
import android.widget.ImageView;
import android.widget.LinearLayout;
import android.widget.PopupWindow;
import android.widget.ScrollView;
import android.widget.TextView;
import android.widget.Toast;

import org.json.JSONObject;

import java.io.BufferedInputStream;
import java.io.File;
import java.io.FileInputStream;
import java.io.FileOutputStream;
import java.io.IOException;
import java.io.InputStream;
import java.io.OutputStream;
import java.util.ArrayList;
import java.util.List;
import java.util.zip.ZipEntry;
import java.util.zip.ZipInputStream;

/**
 * Always and Forever's launcher on the phone, drawn as the PC launcher's love edition
 * (launcher/src/love_chrome.rs): the couple's scene behind everything, the dark sidebar with the
 * name, the pages (Play, Versions, Mods, Servers, Skins, Settings) and the player's card with its
 * menu of accounts above it; Play's "Welcome back / Ready to play?" with the instance picker and
 * PLAY along the bottom. In portrait the sidebar folds into a bar on top.
 *
 * <p>Play renews the active Ely.by account, writes files/session.json and files/launch-args.txt
 * and opens GameActivity in its own process (crates/horizon-android reads them).
 */
public class LauncherActivity extends Activity {
    static final int PICK_ZIP = 4101;

    enum Page {
        PLAY("Play"), VERSIONS("Versions"), MODS("Mods"), SERVERS("Servers"), SKINS("Skins"), SETTINGS("Settings");
        final String title;

        Page(String title) {
            this.title = title;
        }
    }

    SharedPreferences prefs;
    Ui ui;
    Images images;
    Accounts accounts;
    GameFiles game;
    Catalog catalog;

    private Page page = Page.PLAY;
    private FrameLayout root;
    private FrameLayout content;
    private TextView status;
    private Button playButton;
    private PopupWindow menu;
    boolean busy;
    /** The last line said, so a rebuilt screen shows it again. */
    private String lastSaid = "";

    ModsPage modsPage;
    SettingsPage settingsPage;

    @Override
    protected void onCreate(Bundle savedInstanceState) {
        super.onCreate(savedInstanceState);
        prefs = getSharedPreferences("love", MODE_PRIVATE);
        ui = new Ui(this);
        images = new Images(this);
        accounts = new Accounts(prefs);
        Catalog.GAME = selectedVersion();
        openGameFolder();
        catalog = new Catalog(getCacheDir(), prefs);
        modsPage = new ModsPage(this);
        settingsPage = new SettingsPage(this);
        getWindow().setSoftInputMode(WindowManager.LayoutParams.SOFT_INPUT_ADJUST_RESIZE);
        ensureTouchControls();
        rebuild();
        prepareGameFolder(selectedVersion());
    }

    // ---------------------------------------------------------------- the game version (26.3 / 26.4.1)

    /** The Minecraft version Always and Forever plays by default: upstream Horizon's current one. */
    static final String NEW_VERSION = "26.4.1";
    /** The version the phone played before 26.4.1, kept to switch back to (libhorizon_android_263.so). */
    static final String OLD_VERSION = "26.3";
    /** Every game version this launcher knows, oldest first: a new one carries the last one's things forward. */
    static final String[] VERSIONS = {OLD_VERSION, NEW_VERSION};
    /** Marks a game folder whose carry-forward from the version before it finished. ".from-26.3" is
     * the name 26.4.1 folders were marked with before (Dec 26), so they are never copied twice. */
    private static final String CARRIED = ".carried-forward";
    private static final String COPIED_263 = ".from-26.3";
    private volatile boolean copyingWorlds;

    static boolean isOld(String version) {
        return OLD_VERSION.equals(version);
    }

    /** The game version Play starts, 26.4.1 unless the player chose 26.3. */
    String selectedVersion() {
        return isOld(prefs.getString("gameVersion", NEW_VERSION)) ? OLD_VERSION : NEW_VERSION;
    }

    /** A preference of one version's game files: 26.3 keeps the names it always had. */
    String slotKey(String key, String version) {
        return isOld(version) ? key : key + "@" + version;
    }

    /** Where a version's imported game files go. */
    File resourcesBase(String version) {
        return new File(getFilesDir(), isOld(version) ? "resources" : "resources-" + version);
    }

    /** A version's game folder (worlds, options, servers, mods): 26.3 keeps files/game. */
    File gameDirFor(String version) {
        return new File(getFilesDir(), isOld(version) ? "game" : "game-" + version);
    }

    /** The game's own settings folder for a version (HORIZON_HOME, set by its library). */
    File homeDirFor(String version) {
        return new File(getFilesDir(), isOld(version) ? "home" : "home-" + version);
    }

    void openGameFolder() {
        File dir = gameDirFor(selectedVersion());
        dir.mkdirs();
        game = new GameFiles(dir);
    }

    /** Switches Play, the worlds, servers and mods to `version`; remembered between runs. */
    void selectVersion(String version) {
        if (busy || version.equals(selectedVersion())) return;
        prefs.edit().putString("gameVersion", isOld(version) ? OLD_VERSION : NEW_VERSION).apply();
        Catalog.GAME = selectedVersion();
        openGameFolder();
        say("Game version: Minecraft " + selectedVersion());
        rebuild();
        prepareGameFolder(selectedVersion());
    }

    /**
     * The first time a newer game version's folder is used (game-26.4.1, and any later one), it is
     * filled from the newest older version that has a folder: worlds, options.txt, servers.dat,
     * horizon-mods, resourcepacks, shaderpacks and the rest, plus that version's home folder (the
     * game's own settings). It only merges: a file already in the new folder is never overwritten,
     * the older version's files are only read, and every copy is the app's to write. Updates of the
     * app never touch any of this (same package, same key: Android keeps files/ and the settings).
     */
    void prepareGameFolder(final String version) {
        if (copyingWorlds) return;
        final File target = gameDirFor(version);
        if (new File(target, CARRIED).isFile() || new File(target, COPIED_263).isFile()) return;
        final String from = previousVersion(version);
        if (from == null) return;
        final File source = gameDirFor(from);
        final File sourceHome = homeDirFor(from);
        copyingWorlds = true;
        setBusy(true);
        say("Bringing your worlds, mods, packs and settings to Minecraft " + version + "\u2026");
        new Thread(() -> {
            String problem = null;
            try {
                target.mkdirs();
                copyTree(source, target);
                copyTree(sourceHome, homeDirFor(version));
                writeText(new File(target, CARRIED), "carried forward from " + source.getName() + "\n");
            } catch (Exception e) {
                problem = e.getMessage();
            }
            final String failed = problem;
            runOnUiThread(() -> {
                copyingWorlds = false;
                setBusy(false);
                openGameFolder();
                say(failed == null ? "" : "Couldn't bring everything over: " + failed);
                rebuild();
            });
        }).start();
    }

    /** The newest version older than `version` that has a game folder to carry forward, or null. */
    String previousVersion(String version) {
        int at = -1;
        for (int i = 0; i < VERSIONS.length; i++) if (VERSIONS[i].equals(version)) at = i;
        for (int i = at - 1; i >= 0; i--) {
            File dir = gameDirFor(VERSIONS[i]);
            String[] inside = dir.list();
            if (inside != null && inside.length > 0) return VERSIONS[i];
        }
        return null;
    }

    /**
     * files/touch-controls.txt belongs to the game's own Settings > Touch Controls page now, which
     * writes it while playing. The launcher only makes it when it's missing (a fresh install), from
     * the choices the old launcher page saved, so earlier settings carry over and are never undone.
     */
    void ensureTouchControls() {
        File file = new File(getFilesDir(), "touch-controls.txt");
        if (file.isFile()) return;
        try {
            writeText(file, SettingsPage.touchControlsText(prefs));
        } catch (Exception ignored) {
        }
    }

    /** Copies `from` into `to` (merging), leaving out logs and caches. */
    static void copyTree(File from, File to) throws IOException {
        if (!from.exists()) {
            to.mkdirs();
            return;
        }
        if (from.isDirectory()) {
            String name = from.getName();
            if (name.equals("logs") || name.equals(".horizon-cache") || name.equals("crash-reports")) return;
            to.mkdirs();
            ownerWritable(to, true);
            File[] children = from.listFiles();
            if (children == null) return;
            for (File child : children) copyTree(child, new File(to, child.getName()));
            return;
        }
        String fileName = from.getName();
        // Markers and half-made copies belong to the folder they're in, never carried along.
        if (fileName.equals(CARRIED) || fileName.equals(COPIED_263) || fileName.endsWith(".af-part")) return;
        if (to.exists()) {
            ownerWritable(to, false);
            return;
        }
        to.getParentFile().mkdirs();
        byte[] buffer = new byte[1 << 16];
        // Only `from` is read: the older version's originals are never written, renamed or
        // re-permissioned. The copy lands under a temporary name first, so a copy cut short
        // (the app closed mid-way) is never mistaken for a finished file and is simply redone.
        File part = new File(to.getParentFile(), to.getName() + ".af-part");
        try (InputStream in = new FileInputStream(from); OutputStream out = new FileOutputStream(part)) {
            int n;
            while ((n = in.read(buffer)) > 0) out.write(buffer, 0, n);
        }
        part.setLastModified(from.lastModified());
        if (!part.renameTo(to)) {
            part.delete();
            throw new IOException("couldn't copy " + from.getName());
        }
        // The copy is the 26.4.1 game's own: it upgrades and saves the worlds in place, so every
        // file must be the app's to write whatever the original's mode was (the native library
        // repairs older copies the same way at launch: horizon-android `repair_writable`).
        ownerWritable(to, false);
    }

    /** Makes `f` readable and writable by the app (and enterable, for a folder). */
    static void ownerWritable(File f, boolean folder) {
        f.setReadable(true, true);
        f.setWritable(true, true);
        if (folder) f.setExecutable(true, true);
    }

    @Override
    protected void onResume() {
        super.onResume();
        setBusy(false);
        if (prefs.getBoolean("keepScreenOn", false)) {
            getWindow().addFlags(WindowManager.LayoutParams.FLAG_KEEP_SCREEN_ON);
        } else {
            getWindow().clearFlags(WindowManager.LayoutParams.FLAG_KEEP_SCREEN_ON);
        }
        showCrashIfAny();
        if (page == Page.SETTINGS) show(Page.SETTINGS);
    }

    @Override
    public void onConfigurationChanged(Configuration newConfig) {
        super.onConfigurationChanged(newConfig);
        rebuild();
    }

    @Override
    public void onBackPressed() {
        if (page != Page.PLAY) show(Page.PLAY);
        else super.onBackPressed();
    }

    // ---------------------------------------------------------------- frame

    boolean portrait() {
        DisplayMetrics m = getResources().getDisplayMetrics();
        return m.heightPixels > m.widthPixels;
    }

    /** A short landscape screen (a phone on its side): everything a little smaller. */
    boolean compact() {
        DisplayMetrics m = getResources().getDisplayMetrics();
        return Math.min(m.heightPixels, m.widthPixels) / m.density < 520;
    }

    private void rebuild() {
        dismissMenu();
        root = new FrameLayout(this);
        root.setBackgroundColor(0xFF0A0919);
        ImageView scene = new ImageView(this);
        scene.setImageResource(R.drawable.love_scene);
        scene.setScaleType(ImageView.ScaleType.CENTER_CROP);
        root.addView(scene, new FrameLayout.LayoutParams(-1, -1));

        content = new FrameLayout(this);
        if (portrait()) {
            LinearLayout column = ui.column();
            column.addView(topBar(), ui.fill());
            column.addView(content, new LinearLayout.LayoutParams(-1, 0, 1f));
            root.addView(column, new FrameLayout.LayoutParams(-1, -1));
        } else {
            LinearLayout row = new LinearLayout(this);
            row.setOrientation(LinearLayout.HORIZONTAL);
            row.addView(sidebar(), new LinearLayout.LayoutParams(sideWidth(), -1));
            row.addView(content, new LinearLayout.LayoutParams(0, -1, 1f));
            root.addView(row, new FrameLayout.LayoutParams(-1, -1));
        }
        setContentView(root);
        show(page);
    }

    private int sideWidth() {
        DisplayMetrics m = getResources().getDisplayMetrics();
        float widthDp = m.widthPixels / m.density;
        return ui.dp(Math.max(190, Math.min(240, widthDp * 0.28f)));
    }

    private List<Page> pages() {
        List<Page> out = new ArrayList<>();
        for (Page p : Page.values()) out.add(p);
        return out;
    }

    /** The PC sidebar: the name, the pages, then the player's card at its foot. */
    private View sidebar() {
        boolean compact = compact();
        LinearLayout side = ui.column();
        side.setBackgroundColor(Ui.PANEL_GLASS);

        ScrollView scroll = new ScrollView(this);
        scroll.setVerticalScrollBarEnabled(false);
        LinearLayout top = ui.column();
        scroll.addView(top, new ViewGroup.LayoutParams(-1, -2));
        side.addView(scroll, new LinearLayout.LayoutParams(-1, 0, 1f));

        TextView name = ui.bold("Always and Forever", compact ? 22 : 28, Color.WHITE);
        name.setLineSpacing(0, 0.95f);
        name.setPadding(ui.dp(compact ? 22 : 30), ui.dp(compact ? 16 : 26), ui.dp(16), 0);
        top.addView(name);
        TextView edition = ui.text("\u2665 Love edition", compact ? 13 : 15, Ui.LAVENDER);
        edition.setPadding(ui.dp(compact ? 22 : 30), ui.dp(6), 0, 0);
        top.addView(edition);

        LinearLayout nav = ui.column();
        nav.setPadding(ui.dp(16), ui.dp(compact ? 18 : 40), ui.dp(16), ui.dp(8));
        for (final Page p : pages()) {
            LinearLayout.LayoutParams lp = new LinearLayout.LayoutParams(-1, ui.dp(compact ? 38 : 46));
            lp.bottomMargin = ui.dp(compact ? 4 : 10);
            nav.addView(navRow(p, compact), lp);
        }
        top.addView(nav, ui.fill());

        side.addView(accountCard(compact, false), ui.margins(ui.fill(), 16, 8, 16, 16));
        return side;
    }

    private View navRow(final Page p, boolean compact) {
        boolean on = p == page;
        FrameLayout frame = new FrameLayout(this);
        LinearLayout row = ui.row();
        row.setPadding(ui.dp(20), 0, ui.dp(12), 0);
        row.addView(ui.navSquare());
        TextView label = on ? ui.bold(p.title, compact ? 15 : 17, Color.WHITE) : ui.text(p.title, compact ? 15 : 17, Ui.NAV_TEXT);
        row.addView(label);
        frame.addView(row, new FrameLayout.LayoutParams(-1, -1));
        if (on) {
            frame.setBackground(Ui.round(Ui.PILL, ui.dp(10)));
            View edge = new View(this);
            edge.setBackground(Ui.round(Ui.PILL_EDGE, ui.dp(2)));
            FrameLayout.LayoutParams ep = new FrameLayout.LayoutParams(ui.dp(4), -1, Gravity.START);
            ep.topMargin = ui.dp(6);
            ep.bottomMargin = ui.dp(6);
            frame.addView(edge, ep);
        } else {
            frame.setBackground(ui.pressable(null, 0x14FFFFFF, 10));
        }
        frame.setClickable(true);
        frame.setOnClickListener(v -> go(p));
        return frame;
    }

    /** Portrait: the name and the player's card on top, the pages in a row under them. */
    private View topBar() {
        LinearLayout bar = ui.column();
        bar.setBackgroundColor(Ui.PANEL_GLASS);
        LinearLayout head = ui.row();
        head.setPadding(ui.dp(18), ui.dp(14), ui.dp(12), ui.dp(6));
        LinearLayout brand = ui.column();
        brand.addView(ui.oneLine(ui.bold("Always and Forever", 22, Color.WHITE)));
        brand.addView(ui.text("\u2665 Love edition", 13, Ui.LAVENDER));
        head.addView(brand, ui.weight());
        head.addView(accountCard(true, true), new LinearLayout.LayoutParams(ui.dp(170), ui.dp(60)));
        bar.addView(head, ui.fill());

        HorizontalScrollView scroll = new HorizontalScrollView(this);
        scroll.setHorizontalScrollBarEnabled(false);
        LinearLayout nav = ui.row();
        nav.setPadding(ui.dp(12), ui.dp(4), ui.dp(12), ui.dp(10));
        for (final Page p : pages()) {
            boolean on = p == page;
            TextView pill = on ? ui.bold(p.title, 15, Color.WHITE) : ui.text(p.title, 15, Ui.NAV_TEXT);
            pill.setGravity(Gravity.CENTER);
            pill.setPadding(ui.dp(16), ui.dp(8), ui.dp(16), ui.dp(8));
            pill.setBackground(on ? ui.round(Ui.PILL, 10, Ui.PILL_EDGE) : ui.pressable(null, 0x14FFFFFF, 10));
            pill.setOnClickListener(v -> go(p));
            nav.addView(pill, ui.margins(ui.wrap(), 0, 0, 6, 0));
        }
        scroll.addView(nav);
        bar.addView(scroll, ui.fill());
        return bar;
    }

    void go(Page p) {
        dismissMenu();
        if (p == Page.SKINS) {
            openUrl("https://ely.by/skins");
            return;
        }
        page = p;
        rebuild();
    }

    void openUrl(String url) {
        try {
            startActivity(new Intent(Intent.ACTION_VIEW, Uri.parse(url)));
        } catch (Exception e) {
            toast("No browser to open " + url);
        }
    }

    /** Shows a page in the content area. */
    void show(Page p) {
        page = p;
        content.removeAllViews();
        status = null;
        playButton = null;
        if (p == Page.PLAY) {
            content.addView(playPage(), new FrameLayout.LayoutParams(-1, -1));
            return;
        }
        View body;
        switch (p) {
            case VERSIONS: body = new VersionsPage(this).build(); break;
            case MODS: body = modsPage.build(); break;
            case SERVERS: body = new ServersPage(this).build(); break;
            default: body = settingsPage.build(); break;
        }
        content.addView(plate(p.title, body), new FrameLayout.LayoutParams(-1, -1));
    }

    /** The other pages: their title over a dark glass plate on the scene. */
    private View plate(String title, View body) {
        boolean compact = compact() || portrait();
        LinearLayout column = ui.column();
        int pad = ui.dp(compact ? 14 : 28);
        column.setPadding(pad, ui.dp(compact ? 12 : 30), pad, pad);
        TextView head = ui.bold(title, compact ? 24 : 32, Color.WHITE);
        column.addView(head);
        FrameLayout plate = new FrameLayout(this);
        plate.setBackground(ui.round(Ui.PLATE, 16, Ui.ROW_EDGE));
        plate.setPadding(ui.dp(compact ? 12 : 20), ui.dp(compact ? 10 : 16), ui.dp(compact ? 12 : 20), ui.dp(compact ? 10 : 16));
        plate.addView(body, new FrameLayout.LayoutParams(-1, -1));
        column.addView(plate, ui.margins(new LinearLayout.LayoutParams(-1, 0, 1f), 0, compact ? 8 : 16, 0, 0));
        return column;
    }

    // ---------------------------------------------------------------- Play

    private View playPage() {
        boolean compact = compact() || portrait();
        int left = ui.dp(compact ? 22 : 50);
        // One column, top to bottom: the greeting, the couple's art in whatever room is left, then
        // the game version row and the picker with PLAY. Nothing is layered, so the art can never
        // cover the controls, and the controls never sit on the characters.
        LinearLayout column = ui.column();
        column.setPadding(left, ui.dp(compact ? 14 : 40), left, ui.dp(compact ? 14 : 32));

        LinearLayout head = ui.column();
        head.addView(ui.text("Welcome back", compact ? 14 : 16, Ui.LAVENDER));
        TextView ready = ui.bold("Ready to play?", compact ? 26 : 36, Color.WHITE);
        ready.setPadding(0, ui.dp(2), 0, 0);
        head.addView(ready);
        status = ui.text(lastSaid, 14, Color.WHITE);
        status.setPadding(ui.dp(14), ui.dp(8), ui.dp(14), ui.dp(8));
        status.setBackground(ui.round(0xB31C1030, 10, Ui.ROW_EDGE));
        status.setVisibility(lastSaid.isEmpty() ? View.GONE : View.VISIBLE);
        head.addView(status, ui.margins(ui.wrap(), 0, 8, 0, 0));
        String need = needs();
        if (need != null) {
            TextView notice = ui.text(need, 14, Ui.WARN);
            notice.setPadding(ui.dp(14), ui.dp(8), ui.dp(14), ui.dp(8));
            notice.setBackground(ui.round(0xB31C1030, 10, 0x55FBBF24));
            notice.setOnClickListener(v -> {
                if (accounts.active() == null || accounts.active().needsSignIn) signInDialog(accounts.active());
                else go(Page.VERSIONS);
            });
            head.addView(notice, ui.margins(ui.wrap(), 0, 8, 0, 0));
        }
        column.addView(head, ui.fill());

        // The two of them on the obsidian, as large as the room between the greeting and the
        // controls allows (cut out of the approved art, so the stars behind show around them).
        ImageView hero = new ImageView(this);
        hero.setImageResource(R.drawable.love_hero);
        hero.setScaleType(ImageView.ScaleType.FIT_CENTER);
        hero.setImportantForAccessibility(View.IMPORTANT_FOR_ACCESSIBILITY_NO);
        column.addView(hero, ui.margins(new LinearLayout.LayoutParams(-1, 0, 1f), 0, 6, 0, 8));

        // The controls: never wider than the PC's (310 dp picker + 260 dp PLAY), and on a narrow
        // screen they share the width, so PLAY is always whole.
        final int maxWidth = ui.dp(310 + 260 + (compact ? 12 : 20));
        LinearLayout bottom = new LinearLayout(this) {
            @Override
            protected void onMeasure(int widthSpec, int heightSpec) {
                int w = View.MeasureSpec.getSize(widthSpec);
                if (View.MeasureSpec.getMode(widthSpec) == View.MeasureSpec.UNSPECIFIED || w > maxWidth) {
                    widthSpec = View.MeasureSpec.makeMeasureSpec(maxWidth, View.MeasureSpec.AT_MOST);
                }
                super.onMeasure(widthSpec, heightSpec);
            }
        };
        bottom.setOrientation(LinearLayout.VERTICAL);
        bottom.addView(versionSwitch(compact), ui.margins(ui.wrap(), 0, 0, 0, compact ? 8 : 10));
        int gap = ui.dp(compact ? 12 : 20);
        int height = ui.dp(compact ? 58 : 64);
        LinearLayout bar = ui.row();
        bar.addView(picker(), new LinearLayout.LayoutParams(0, height, 310f));
        playButton = ui.playButton("PLAY");
        playButton.setSingleLine(true);
        playButton.setOnClickListener(v -> play(null, null));
        playButton.setEnabled(!busy);
        LinearLayout.LayoutParams pp = new LinearLayout.LayoutParams(0, height + ui.dp(4), 260f);
        pp.leftMargin = gap;
        bar.addView(playButton, pp);
        // Explicit full width: a default child of a wrap-content column is cut to the widest
        // sibling (the game version row), which is what clipped PLAY on the phone.
        bottom.addView(bar, new LinearLayout.LayoutParams(-1, -2));
        column.addView(bottom, new LinearLayout.LayoutParams(-1, -2));
        return column;
    }

    /** "Game version: 26.3 | 26.4.1", over Play: which Minecraft Play starts. */
    View versionSwitch(boolean compact) {
        LinearLayout row = ui.row();
        row.setGravity(Gravity.CENTER_VERTICAL);
        row.setPadding(ui.dp(12), ui.dp(4), ui.dp(4), ui.dp(4));
        row.setBackground(ui.round(0xB31C1030, 12, Ui.ROW_EDGE));
        row.addView(ui.text("Game version", compact ? 13 : 14, Ui.LAVENDER), ui.margins(ui.wrap(), 0, 0, 10, 0));
        String selected = selectedVersion();
        for (final String version : new String[] {OLD_VERSION, NEW_VERSION}) {
            boolean on = version.equals(selected);
            TextView pill = ui.bold(version, compact ? 14 : 15, on ? Color.WHITE : Ui.NAV_TEXT);
            pill.setPadding(ui.dp(14), ui.dp(6), ui.dp(14), ui.dp(6));
            pill.setBackground(on ? ui.round(Ui.ACCENT, 10, Ui.PILL_EDGE)
                    : ui.ripple(ui.round(0x00000000, 10, 0x00000000), 10));
            pill.setOnClickListener(v -> selectVersion(version));
            row.addView(pill, ui.margins(ui.wrap(), ui.dp(2), 0, ui.dp(2), 0));
        }
        return row;
    }

    /** What Play still waits for, or null. */
    private String needs() {
        Accounts.Account a = accounts.active();
        if (a == null) return "Sign in with Ely.by to play. Tap here.";
        if (a.needsSignIn) return a.name + "'s sign-in ran out. Tap to sign in again.";
        if (resourcesDir() == null) return "Import the Minecraft " + selectedVersion() + " game files first (Versions). Tap here.";
        return null;
    }

    /** The PC picker: the instance's name and version; its list opens above it. */
    private View picker() {
        final LinearLayout picker = ui.row();
        picker.setPadding(ui.dp(20), 0, ui.dp(18), 0);
        picker.setBackground(ui.ripple(ui.round(0x1FFFFFFF, 12, Ui.ROW_EDGE), 12));
        LinearLayout text = ui.column();
        text.addView(ui.oneLine(ui.bold("Always and Forever", 17, Color.WHITE)));
        final String selected = selectedVersion();
        text.addView(ui.oneLine(ui.text("Minecraft " + selected, 13, Ui.SUB_TEXT)));
        picker.addView(text, ui.weight());
        picker.addView(ui.text("\u25BC", 13, Color.WHITE));
        picker.setOnClickListener(v -> {
            LinearLayout list = menuColumn();
            for (final String version : new String[] {NEW_VERSION, OLD_VERSION}) {
                boolean on = version.equals(selected);
                LinearLayout row = menuRow("Minecraft " + version,
                        resourcesDir(version) == null ? "Game files not imported" : "Ready", on);
                if (on) row.setBackground(Ui.round(Ui.PILL, ui.dp(8)));
                row.setOnClickListener(x -> {
                    dismissMenu();
                    selectVersion(version);
                });
                list.addView(row, new LinearLayout.LayoutParams(-1, ui.dp(48)));
            }
            LinearLayout edit = menuRow("Edit this instance\u2026", null, false);
            ((TextView) ((LinearLayout) edit.getChildAt(0)).getChildAt(0)).setTextColor(Ui.LAVENDER);
            edit.setOnClickListener(x -> go(Page.VERSIONS));
            list.addView(edit, new LinearLayout.LayoutParams(-1, ui.dp(42)));
            showMenuAbove(picker, list, picker.getWidth());
        });
        return picker;
    }

    // ---------------------------------------------------------------- the account card

    /** The player's card: their face, name and "Ely.by". Signed out it signs in; else it opens the menu. */
    private View accountCard(boolean compact, boolean small) {
        final Accounts.Account a = accounts.active();
        final LinearLayout card = ui.row();
        card.setPadding(ui.dp(small ? 8 : 14), 0, ui.dp(10), 0);
        card.setMinimumHeight(ui.dp(small ? 56 : (compact ? 70 : 86)));
        card.setBackground(ui.ripple(ui.round(Ui.CARD, small ? 12 : 14, Ui.ROW_EDGE), 14));
        int face = ui.dp(small ? 38 : (compact ? 40 : 48));
        ImageView picture = new ImageView(this);
        picture.setScaleType(ImageView.ScaleType.FIT_XY);
        picture.setBackground(Ui.round(0x33000000, ui.dp(4)));
        picture.setClipToOutline(true);
        if (a != null) images.face(picture, a.name, 64);
        LinearLayout.LayoutParams fp = new LinearLayout.LayoutParams(face, face);
        fp.rightMargin = ui.dp(small ? 10 : 14);
        card.addView(picture, fp);
        LinearLayout text = ui.column();
        text.addView(ui.oneLine(ui.bold(a == null ? "Sign in" : a.name, small ? 15 : 18, Color.WHITE)));
        LinearLayout line = ui.row();
        line.addView(ui.dot(a == null ? Ui.OFFLINE : (a.needsSignIn ? Ui.WARN : Ui.ONLINE), 9));
        line.addView(ui.text("Ely.by", small ? 12 : 14, Ui.LAVENDER));
        text.addView(line);
        card.addView(text, ui.weight());
        card.setOnClickListener(v -> {
            if (a == null) signInDialog(null);
            else accountMenu(card);
        });
        return card;
    }

    /** Who can play, above the card: pick one, sign in with another, or manage them in Settings. */
    private void accountMenu(View anchor) {
        LinearLayout list = menuColumn();
        Accounts.Account now = accounts.active();
        for (final Accounts.Account a : accounts.list()) {
            boolean chosen = now != null && now.uuid.equals(a.uuid);
            LinearLayout row = menuRow(a.name, a.needsSignIn ? "Sign in again" : "Ely.by", chosen);
            if (a.needsSignIn) {
                ((TextView) ((LinearLayout) row.getChildAt(0)).getChildAt(1)).setTextColor(Ui.WARN);
            }
            row.setOnClickListener(v -> {
                dismissMenu();
                accounts.setActive(a.uuid);
                if (a.needsSignIn) signInDialog(a);
                rebuild();
            });
            list.addView(row, new LinearLayout.LayoutParams(-1, ui.dp(48)));
        }
        LinearLayout add = menuRow("Sign in with Ely.by", null, false);
        add.setOnClickListener(v -> {
            dismissMenu();
            signInDialog(null);
        });
        list.addView(add, new LinearLayout.LayoutParams(-1, ui.dp(42)));
        LinearLayout manage = menuRow("Manage accounts", null, false);
        manage.setOnClickListener(v -> go(Page.SETTINGS));
        list.addView(manage, new LinearLayout.LayoutParams(-1, ui.dp(42)));
        showMenuAbove(anchor, list, Math.max(anchor.getWidth(), ui.dp(220)));
    }

    LinearLayout menuColumn() {
        LinearLayout list = ui.column();
        list.setPadding(ui.dp(6), ui.dp(6), ui.dp(6), ui.dp(6));
        list.setBackground(ui.round(Ui.MENU, 12, 0x26FFFFFF));
        return list;
    }

    LinearLayout menuRow(String title, String sub, boolean tick) {
        LinearLayout row = ui.row();
        row.setPadding(ui.dp(12), 0, ui.dp(12), 0);
        row.setBackground(ui.pressable(null, 0x17FFFFFF, 8));
        LinearLayout text = ui.column();
        TextView t = ui.oneLine(sub == null ? ui.text(title, 14, Color.WHITE) : ui.bold(title, 15, Color.WHITE));
        text.addView(t);
        if (sub != null) text.addView(ui.oneLine(ui.text(sub, 12, Ui.LAVENDER)));
        row.addView(text, ui.weight());
        if (tick) row.addView(ui.bold("\u2713", 15, Ui.PILL_EDGE));
        return row;
    }

    private void showMenuAbove(View anchor, View list, int width) {
        dismissMenu();
        ScrollView scroll = new ScrollView(this);
        scroll.addView(list);
        menu = new PopupWindow(scroll, width, ViewGroup.LayoutParams.WRAP_CONTENT, true);
        menu.setBackgroundDrawable(new ColorDrawable(Color.TRANSPARENT));
        menu.setOutsideTouchable(true);
        menu.setElevation(ui.dp(8));
        scroll.measure(View.MeasureSpec.makeMeasureSpec(width, View.MeasureSpec.EXACTLY),
                View.MeasureSpec.makeMeasureSpec(0, View.MeasureSpec.UNSPECIFIED));
        int[] at = new int[2];
        anchor.getLocationInWindow(at);
        int h = Math.min(scroll.getMeasuredHeight(), Math.max(ui.dp(120), at[1] - ui.dp(16)));
        menu.setHeight(h);
        if (at[1] - h - ui.dp(8) > 0) {
            menu.showAtLocation(root, Gravity.TOP | Gravity.START, at[0], at[1] - h - ui.dp(8));
        } else {
            menu.showAsDropDown(anchor, 0, ui.dp(6));
        }
    }

    void dismissMenu() {
        if (menu != null) menu.dismiss();
        menu = null;
    }

    // ---------------------------------------------------------------- Ely.by sign-in

    /** Signs an account in (a new one, or `again` whose sign-in ran out). Two-factor aware. */
    void signInDialog(final Accounts.Account again) {
        dismissMenu();
        LinearLayout box = ui.column();
        box.setPadding(ui.dp(20), ui.dp(16), ui.dp(20), ui.dp(8));
        box.setBackgroundColor(Ui.MENU);
        TextView title = ui.bold(again != null ? "Sign in again" : "Sign in with Ely.by", 20, Color.WHITE);
        box.addView(title);
        box.addView(ui.text("Your Ely.by username or email and password.", 13, Ui.LAVENDER), ui.margins(ui.fill(), 0, 4, 0, 10));
        final EditText login = ui.field("Ely.by username or email", InputType.TYPE_CLASS_TEXT | InputType.TYPE_TEXT_VARIATION_EMAIL_ADDRESS);
        if (again != null) login.setText(again.login.isEmpty() ? again.name : again.login);
        final EditText password = ui.field("Password", InputType.TYPE_CLASS_TEXT | InputType.TYPE_TEXT_VARIATION_PASSWORD);
        final EditText code = ui.field("Two-factor code", InputType.TYPE_CLASS_NUMBER);
        code.setVisibility(View.GONE);
        box.addView(login, ui.margins(ui.fill(), 0, 0, 0, 8));
        box.addView(password, ui.margins(ui.fill(), 0, 0, 0, 8));
        box.addView(code, ui.margins(ui.fill(), 0, 0, 0, 8));
        final TextView note = ui.text("", 13, Ui.WARN);
        box.addView(note);
        LinearLayout buttons = ui.row();
        buttons.setGravity(Gravity.END);
        Button cancel = ui.button("Cancel", Ui.Kind.PLAIN);
        final Button go = ui.button("Sign in", Ui.Kind.PRIMARY);
        buttons.addView(cancel, ui.margins(ui.wrap(), 0, 0, 8, 0));
        buttons.addView(go);
        box.addView(buttons, ui.margins(ui.fill(), 0, 12, 0, 8));
        ScrollView scroll = new ScrollView(this);
        scroll.addView(box);
        final AlertDialog dialog = new AlertDialog.Builder(this, android.R.style.Theme_Material_Dialog_NoActionBar)
                .setView(scroll).create();
        dialog.getWindow().setBackgroundDrawable(ui.round(Ui.MENU, 16, 0x26FFFFFF));
        cancel.setOnClickListener(v -> dialog.dismiss());
        go.setOnClickListener(v -> {
            final String l = login.getText().toString().trim();
            final String p = password.getText().toString();
            final String c = code.getVisibility() == View.VISIBLE ? code.getText().toString().trim() : "";
            if (l.isEmpty() || p.isEmpty()) {
                note.setText("Enter your Ely.by login and password.");
                return;
            }
            go.setEnabled(false);
            note.setTextColor(Ui.LAVENDER);
            note.setText("Asking Ely.by\u2026");
            new Thread(() -> {
                final Accounts.Result r = accounts.signIn(l, p, c);
                runOnUiThread(() -> {
                    go.setEnabled(true);
                    if (r.account != null) {
                        dialog.dismiss();
                        if (again != null && !again.uuid.equals(r.account.uuid)) {
                            // Signed in as someone else: the old entry stays as it was.
                            toast("Signed in as " + r.account.name + ".");
                        } else {
                            toast("Signed in as " + r.account.name + ".");
                        }
                        rebuild();
                        return;
                    }
                    note.setTextColor(Ui.WARN);
                    note.setText(r.error);
                    if (r.needsCode) {
                        code.setVisibility(View.VISIBLE);
                        code.requestFocus();
                    }
                });
            }).start();
        });
        dialog.show();
    }

    // ---------------------------------------------------------------- Play

    /**
     * Starts the game as the active account; `server` joins that server at start, `world` opens
     * that world of saves/ (the game's --server and --quickPlaySingleplayer).
     */
    void play(final String server, final String world) {
        if (busy) return;
        final Accounts.Account account = accounts.active();
        if (account == null) {
            signInDialog(null);
            return;
        }
        if (account.needsSignIn) {
            signInDialog(account);
            return;
        }
        if (copyingWorlds) return;
        final File resources = resourcesDir();
        final String version = selectedVersion();
        if (resources == null) {
            say("Import the Minecraft " + version + " game files first: Versions > Import game files.");
            return;
        }
        setBusy(true);
        say("Getting ready\u2026");
        new Thread(() -> {
            final String problem = accounts.refresh(account);
            if (problem != null) {
                runOnUiThread(() -> {
                    setBusy(false);
                    say(problem);
                    rebuild();
                    signInDialog(account);
                });
                return;
            }
            try {
                File session = new File(getFilesDir(), "session.json");
                JSONObject json = new JSONObject();
                json.put("name", account.name);
                json.put("uuid", account.uuid);
                json.put("access_token", account.accessToken);
                json.put("user_type", "mojang");
                writeText(session, json.toString());
                StringBuilder args = new StringBuilder();
                args.append("--resources\n").append(resources.getAbsolutePath()).append('\n')
                        .append("--game-dir\n").append(game.dir.getAbsolutePath()).append('\n')
                        .append("--session-file\n").append(session.getAbsolutePath()).append('\n')
                        .append("--fullscreen\n");
                int distance = prefs.getInt("renderDistance", 0);
                if (distance >= 2) args.append("--render-distance\n").append(distance).append('\n');
                if (server != null && !server.isEmpty()) args.append("--server\n").append(server).append('\n');
                else if (world != null && !world.isEmpty()) args.append("--quickPlaySingleplayer\n").append(world).append('\n');
                for (String extra : splitArgs(prefs.getString("gameArgs", ""))) args.append(extra).append('\n');
                writeText(new File(getFilesDir(), "launch-args.txt"), args.toString());
                ensureTouchControls();
                // Read by the 26.4.1 library only (horizon-android `render_settings`).
                writeText(new File(getFilesDir(), "render-settings.txt"), SettingsPage.renderSettingsText(prefs));
                runOnUiThread(() -> {
                    say("");
                    // Each version is its own game library: 26.3 is the build the phone played
                    // before (libhorizon_android_263.so), 26.4.1 upstream's current one.
                    startActivity(new Intent(this, isOld(version) ? GameActivity263.class : GameActivity.class));
                });
            } catch (Exception e) {
                runOnUiThread(() -> {
                    setBusy(false);
                    say("Couldn't start: " + e.getMessage());
                });
            }
        }).start();
    }

    /** Extra game arguments as the PC launcher reads them: spaces split, quotes group. */
    static List<String> splitArgs(String text) {
        List<String> out = new ArrayList<>();
        StringBuilder word = new StringBuilder();
        boolean quoted = false, any = false;
        for (char c : text.toCharArray()) {
            if (c == '"') {
                quoted = !quoted;
                any = true;
            } else if (Character.isWhitespace(c) && !quoted) {
                if (any || word.length() > 0) out.add(word.toString());
                word.setLength(0);
                any = false;
            } else {
                word.append(c);
            }
        }
        if (any || word.length() > 0) out.add(word.toString());
        return out;
    }

    private void showCrashIfAny() {
        final File crash = new File(getFilesDir(), "crash.txt");
        File log = new File(getFilesDir(), "last-run.log");
        if (!crash.isFile()) return;
        String text = readFileQuiet(crash);
        String tail = readFileQuiet(log);
        if (tail.length() > 4000) tail = tail.substring(tail.length() - 4000);
        crash.delete();
        final String report = text + "\n\n--- last-run.log (end) ---\n" + tail;
        TextView body = ui.text(report.length() > 6000 ? report.substring(0, 6000) : report, 12, Color.WHITE);
        body.setTextIsSelectable(true);
        body.setPadding(ui.dp(16), ui.dp(8), ui.dp(16), ui.dp(8));
        ScrollView scroll = new ScrollView(this);
        scroll.addView(body);
        new AlertDialog.Builder(this, android.R.style.Theme_Material_Dialog_Alert)
                .setTitle("The game closed with an error")
                .setView(scroll)
                .setPositiveButton("Copy", (d, w) -> copy("Always and Forever error", report))
                .setNegativeButton("Close", null)
                .show();
    }

    void copy(String label, String text) {
        ClipboardManager clip = (ClipboardManager) getSystemService(Context.CLIPBOARD_SERVICE);
        clip.setPrimaryClip(ClipData.newPlainText(label, text));
        toast("Copied");
    }

    // ---------------------------------------------------------------- game files

    void pickZip() {
        if (busy) return;
        Intent intent = new Intent(Intent.ACTION_OPEN_DOCUMENT);
        intent.addCategory(Intent.CATEGORY_OPENABLE);
        intent.setType("*/*");
        intent.putExtra(Intent.EXTRA_MIME_TYPES, new String[]{"application/zip", "application/x-zip-compressed", "application/octet-stream"});
        startActivityForResult(intent, PICK_ZIP);
    }

    @Override
    protected void onActivityResult(int requestCode, int resultCode, Intent data) {
        super.onActivityResult(requestCode, resultCode, data);
        if (requestCode != PICK_ZIP || resultCode != RESULT_OK || data == null || data.getData() == null) return;
        importZip(data.getData());
    }

    private void importZip(final Uri uri) {
        setBusy(true);
        getWindow().addFlags(WindowManager.LayoutParams.FLAG_KEEP_SCREEN_ON);
        say("Importing game files\u2026");
        new Thread(() -> {
            File staging = new File(getFilesDir(), "resources-import");
            String slot = selectedVersion();
            try {
                deleteTree(staging);
                staging.mkdirs();
                String stagingRoot = staging.getCanonicalPath() + File.separator;
                int count = 0;
                byte[] buffer = new byte[1 << 16];
                try (InputStream raw = getContentResolver().openInputStream(uri);
                     ZipInputStream zip = new ZipInputStream(new BufferedInputStream(raw, 1 << 16))) {
                    ZipEntry entry;
                    while ((entry = zip.getNextEntry()) != null) {
                        // Windows zips can name entries with backslashes (assets\\minecraft\\...);
                        // Android would take those as one flat file name, so the game finds no textures.
                        String name = entry.getName().replace('\\', '/');
                        File out = new File(staging, name);
                        if (!out.getCanonicalPath().startsWith(stagingRoot)) continue; // no ../ escapes
                        if (entry.isDirectory() || name.endsWith("/")) {
                            out.mkdirs();
                            continue;
                        }
                        out.getParentFile().mkdirs();
                        try (OutputStream o = new FileOutputStream(out)) {
                            int n;
                            while ((n = zip.read(buffer)) > 0) o.write(buffer, 0, n);
                        }
                        count++;
                        if (count % 200 == 0) {
                            final int done = count;
                            runOnUiThread(() -> say("Importing game files\u2026 " + done + " files"));
                        }
                    }
                }
                File manifest = findManifest(staging, 4);
                if (manifest == null) {
                    deleteTree(staging);
                    throw new IOException("that zip has no horizon-resources.json. Use the zip export-game-files.ps1 makes.");
                }
                // The files say which Minecraft they are: they go to that version's place.
                String found = versionOf(manifest);
                if (OLD_VERSION.equals(found) || NEW_VERSION.equals(found)) slot = found;
                File target = resourcesBase(slot);
                deleteTree(target);
                if (!staging.renameTo(target)) throw new IOException("couldn't move the files into place");
                String relative = manifest.getParentFile().getCanonicalPath()
                        .substring(staging.getCanonicalPath().length());
                prefs.edit().putString(slotKey("resourcesRelative", slot), relative)
                        .putLong(slotKey("importedAt", slot), System.currentTimeMillis())
                        .putInt(slotKey("importedFiles", slot), count).apply();
                final int total = count;
                final String into = slot;
                runOnUiThread(() -> {
                    getWindow().clearFlags(WindowManager.LayoutParams.FLAG_KEEP_SCREEN_ON);
                    setBusy(false);
                    say("Imported " + total + " files for Minecraft " + into + "."
                            + (into.equals(selectedVersion()) ? "" : " Switch the game version to " + into + " to play them."));
                    if (page == Page.VERSIONS) show(Page.VERSIONS);
                });
            } catch (Exception e) {
                runOnUiThread(() -> {
                    getWindow().clearFlags(WindowManager.LayoutParams.FLAG_KEEP_SCREEN_ON);
                    setBusy(false);
                    say("Import failed: " + e.getMessage());
                });
            }
        }).start();
    }

    /** The folder holding horizon-resources.json, or null before an import. */
    File resourcesDir() {
        return resourcesDir(selectedVersion());
    }

    /** `version`'s folder holding horizon-resources.json, or null before its import. */
    File resourcesDir(String version) {
        File base = resourcesBase(version);
        String relative = prefs.getString(slotKey("resourcesRelative", version), null);
        if (relative == null) return null;
        File dir = new File(base.getAbsolutePath() + relative);
        return new File(dir, "horizon-resources.json").isFile() ? dir : null;
    }

    /** The Minecraft version the imported files were prepared from, when the manifest says. */
    String gameVersion() {
        File dir = resourcesDir();
        if (dir == null) return null;
        String slot = selectedVersion();
        String key = "gameVersionFor:" + slot + ":" + prefs.getLong(slotKey("importedAt", slot), 0);
        String cached = prefs.getString(key, null);
        if (cached != null) return cached.isEmpty() ? null : cached;
        String version = versionOf(new File(dir, "horizon-resources.json"));
        prefs.edit().putString(key, version).apply();
        return version.isEmpty() ? null : version;
    }

    /** The Minecraft version a horizon-resources.json was prepared from, or its folder's name. */
    String versionOf(File manifest) {
        String version = "";
        try {
            if (manifest.length() < 8 * 1024 * 1024) {
                JSONObject json = new JSONObject(readFileQuiet(manifest));
                JSONObject origin = json.optJSONObject("origin");
                if (origin != null) version = origin.optString("minecraft", "");
                if (version.isEmpty()) version = json.optString("minecraft", json.optString("version", ""));
            }
        } catch (Exception ignored) {
        }
        if (version.isEmpty()) version = manifest.getParentFile().getName();
        return version;
    }

    void removeGameFiles() {
        String slot = selectedVersion();
        deleteTree(resourcesBase(slot));
        prefs.edit().remove(slotKey("resourcesRelative", slot)).remove(slotKey("importedAt", slot))
                .remove(slotKey("importedFiles", slot)).apply();
    }

    private static File findManifest(File dir, int depth) {
        File here = new File(dir, "horizon-resources.json");
        if (here.isFile()) return here;
        if (depth == 0) return null;
        File[] children = dir.listFiles();
        if (children == null) return null;
        for (File child : children) {
            if (child.isDirectory()) {
                File found = findManifest(child, depth - 1);
                if (found != null) return found;
            }
        }
        return null;
    }

    // ---------------------------------------------------------------- helpers

    void setBusy(boolean value) {
        busy = value;
        if (playButton != null) playButton.setEnabled(!value);
    }

    /** A line for the player: under "Ready to play?" on Play, a toast elsewhere. */
    void say(String message) {
        lastSaid = message == null ? "" : message;
        if (status != null) {
            status.setText(lastSaid);
            status.setVisibility(lastSaid.isEmpty() ? View.GONE : View.VISIBLE);
        } else if (!lastSaid.isEmpty()) {
            toast(lastSaid);
        }
    }

    void toast(String message) {
        Toast.makeText(this, message, message.length() > 60 ? Toast.LENGTH_LONG : Toast.LENGTH_SHORT).show();
    }

    void hideKeyboard(View v) {
        InputMethodManager imm = (InputMethodManager) getSystemService(Context.INPUT_METHOD_SERVICE);
        if (imm != null) imm.hideSoftInputFromWindow(v.getWindowToken(), 0);
    }

    void confirm(String title, String message, String yes, Runnable then) {
        new AlertDialog.Builder(this, android.R.style.Theme_Material_Dialog_Alert)
                .setTitle(title).setMessage(message)
                .setPositiveButton(yes, (d, w) -> then.run())
                .setNegativeButton("Cancel", null)
                .show();
    }

    static String readFileQuiet(File file) {
        try (InputStream in = new java.io.FileInputStream(file)) {
            return Net.readAll(in);
        } catch (IOException e) {
            return "";
        }
    }

    static void writeText(File file, String text) throws IOException {
        try (OutputStream out = new FileOutputStream(file)) {
            out.write(text.getBytes(java.nio.charset.StandardCharsets.UTF_8));
        }
    }

    static void deleteTree(File file) {
        GameFiles.deleteTree(file);
    }
}
