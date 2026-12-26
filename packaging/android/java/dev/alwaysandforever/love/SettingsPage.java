package dev.alwaysandforever.love;

import android.content.SharedPreferences;
import android.graphics.Color;
import android.graphics.Typeface;
import android.text.Editable;
import android.text.TextWatcher;
import android.view.View;
import android.view.WindowManager;
import android.widget.Button;
import android.widget.EditText;
import android.widget.HorizontalScrollView;
import android.widget.ImageView;
import android.widget.LinearLayout;
import android.widget.ScrollView;
import android.widget.SeekBar;
import android.widget.Switch;
import android.widget.TextView;

import java.io.File;
import java.text.DateFormat;
import java.util.ArrayList;
import java.util.Date;
import java.util.List;
import java.util.Locale;

/**
 * Settings: the Ely.by accounts (add, use, refresh, remove: the PC's "Manage accounts"), the game
 * options the game takes as arguments (--render-distance, and extra arguments as the PC
 * launcher's "Game arguments"), the touch controls (written to files/touch-controls.txt, which
 * the game reads as it starts), keeping the screen on, and the last run's log with Copy, for
 * finding out why a start failed.
 */
final class SettingsPage {
    private static final int MAX_DISTANCE = 32;
    private final LauncherActivity a;
    private final Ui ui;
    private TextView logView;
    private TextView logInfo;

    SettingsPage(LauncherActivity a) {
        this.a = a;
        this.ui = a.ui;
    }

    View build() {
        ScrollView scroll = new ScrollView(a);
        LinearLayout list = ui.column();
        scroll.addView(list);
        accounts(list);
        game(list);
        controls(list);
        graphics(list);
        launcher(list);
        logs(list);
        about(list);
        return scroll;
    }

    // ------------------------------------------------------------------ accounts

    private void accounts(LinearLayout list) {
        list.addView(ui.heading("Ely.by accounts"));
        Accounts.Account active = a.accounts.active();
        for (final Accounts.Account acc : a.accounts.list()) {
            boolean on = active != null && active.uuid.equals(acc.uuid);
            LinearLayout row = ui.card();
            if (on) row.setBackground(ui.round(0x664C2A85, 12, Ui.PILL_EDGE));
            ImageView face = new ImageView(a);
            face.setScaleType(ImageView.ScaleType.FIT_XY);
            a.images.face(face, acc.name, 64);
            LinearLayout.LayoutParams fp = new LinearLayout.LayoutParams(ui.dp(40), ui.dp(40));
            fp.rightMargin = ui.dp(12);
            row.addView(face, fp);
            LinearLayout text = ui.column();
            text.addView(ui.oneLine(ui.bold(acc.name, 16, Color.WHITE)));
            LinearLayout line = ui.row();
            line.addView(ui.dot(acc.needsSignIn ? Ui.WARN : Ui.ONLINE, 8));
            line.addView(ui.text(acc.needsSignIn ? "Sign in again" : (on ? "Plays  \u00B7  Ely.by" : "Ely.by"), 12,
                    acc.needsSignIn ? Ui.WARN : Ui.LAVENDER));
            text.addView(line);
            row.addView(text, ui.weight());

            HorizontalScrollView buttonsScroll = new HorizontalScrollView(a);
            buttonsScroll.setHorizontalScrollBarEnabled(false);
            LinearLayout buttons = ui.row();
            if (!on) {
                Button use = ui.button("Use", Ui.Kind.PRIMARY);
                use.setOnClickListener(v -> {
                    a.accounts.setActive(acc.uuid);
                    a.go(LauncherActivity.Page.SETTINGS);
                });
                buttons.addView(use, ui.margins(ui.wrap(), 0, 0, 6, 0));
            }
            if (acc.needsSignIn) {
                Button again = ui.button("Sign in", Ui.Kind.PRIMARY);
                again.setOnClickListener(v -> a.signInDialog(acc));
                buttons.addView(again, ui.margins(ui.wrap(), 0, 0, 6, 0));
            } else {
                final Button refresh = ui.button("Refresh", Ui.Kind.GLASS);
                refresh.setOnClickListener(v -> {
                    refresh.setEnabled(false);
                    refresh.setText("\u2026");
                    new Thread(() -> {
                        final String problem = a.accounts.refresh(acc);
                        a.runOnUiThread(() -> {
                            a.toast(problem == null ? acc.name + " is signed in." : problem);
                            a.go(LauncherActivity.Page.SETTINGS);
                        });
                    }).start();
                });
                buttons.addView(refresh, ui.margins(ui.wrap(), 0, 0, 6, 0));
            }
            Button remove = ui.button("Remove", Ui.Kind.DANGER);
            remove.setOnClickListener(v -> a.confirm("Remove " + acc.name + "?",
                    "It is signed out and taken off this phone. Sign in again to play as it.", "Remove", () -> {
                        a.accounts.remove(acc);
                        a.go(LauncherActivity.Page.SETTINGS);
                    }));
            buttons.addView(remove);
            buttonsScroll.addView(buttons);
            row.addView(buttonsScroll);
            list.addView(row, ui.margins(ui.fill(), 0, 0, 0, 8));
        }
        Button add = ui.button(a.accounts.list().isEmpty() ? "Sign in with Ely.by" : "Add another account", Ui.Kind.GLASS);
        add.setOnClickListener(v -> a.signInDialog(null));
        list.addView(add, ui.wrap());
    }

    // ------------------------------------------------------------------ game

    private void game(LinearLayout list) {
        list.addView(ui.heading("Game"));
        LinearLayout card = ui.card();
        card.setOrientation(LinearLayout.VERTICAL);

        int distance = a.prefs.getInt("renderDistance", 0);
        LinearLayout head = ui.row();
        LinearLayout labels = ui.column();
        labels.addView(ui.bold("Render distance", 15, Color.WHITE));
        final TextView value = ui.text(distanceText(distance), 13, Ui.LAVENDER);
        labels.addView(value);
        head.addView(labels, ui.weight());
        final Switch own = new Switch(a);
        own.setText("Set here  ");
        own.setTextColor(Ui.LAVENDER);
        own.setChecked(distance >= 2);
        head.addView(own);
        card.addView(head, ui.fill());
        final SeekBar bar = new SeekBar(a);
        bar.setMax(MAX_DISTANCE - 2);
        bar.setProgress(Math.max(0, (distance >= 2 ? distance : 8) - 2));
        bar.setEnabled(distance >= 2);
        bar.setOnSeekBarChangeListener(new SeekBar.OnSeekBarChangeListener() {
            @Override
            public void onProgressChanged(SeekBar s, int progress, boolean fromUser) {
                if (!fromUser) return;
                a.prefs.edit().putInt("renderDistance", progress + 2).apply();
                value.setText(distanceText(progress + 2));
            }

            @Override
            public void onStartTrackingTouch(SeekBar s) {
            }

            @Override
            public void onStopTrackingTouch(SeekBar s) {
            }
        });
        own.setOnCheckedChangeListener((b, checked) -> {
            int d = checked ? bar.getProgress() + 2 : 0;
            a.prefs.edit().putInt("renderDistance", d).apply();
            bar.setEnabled(checked);
            value.setText(distanceText(d));
        });
        card.addView(bar, ui.margins(ui.fill(), 0, 6, 0, 10));

        card.addView(ui.bold("Game arguments", 15, Color.WHITE));
        card.addView(ui.text("Extra arguments for the game, passed through as-is (quotes group a word with spaces). "
                + "Applies the next time the game starts.", 12, Ui.LAVENDER));
        final EditText args = ui.textField("For example --creative");
        args.setText(a.prefs.getString("gameArgs", ""));
        args.addTextChangedListener(new TextWatcher() {
            @Override
            public void beforeTextChanged(CharSequence s, int start, int count, int after) {
            }

            @Override
            public void onTextChanged(CharSequence s, int start, int before, int count) {
            }

            @Override
            public void afterTextChanged(Editable s) {
                a.prefs.edit().putString("gameArgs", s.toString()).apply();
            }
        });
        card.addView(args, ui.margins(ui.fill(), 0, 6, 0, 0));
        list.addView(card, ui.fill());
    }

    private static String distanceText(int d) {
        return d >= 2 ? d + " chunks (passed as --render-distance)" : "The game's own setting (Options > Video)";
    }

    // ------------------------------------------------------------------ controls

    /** The control styles, as touch-controls.txt names them (the engine's Mode). */
    static final String[] MODES = {"crosshair", "tap", "dpad"};
    private static final String[] MODE_NAMES = {
            "Joystick + crosshair buttons",
            "Joystick + tap to use, hold to break",
            "D-pad"};

    /** A switch's touch-controls.txt key, launcher label, explanation, factory value, and the
     * control styles it applies to (null: all). Defaults match android_controls.rs Settings. */
    private static final class Toggle {
        final String key, title, help;
        final boolean def;
        final String[] modes;

        Toggle(String key, String title, String help, boolean def, String... modes) {
            this.key = key;
            this.title = title;
            this.help = help;
            this.def = def;
            this.modes = modes.length == 0 ? null : modes;
        }
    }

    static final Toggle[] TOGGLES = {
            new Toggle("dynamic_joystick", "Dynamic joystick",
                    "The joystick appears under your thumb anywhere in the left side.", true, "crosshair", "tap"),
            new Toggle("sprint_button", "Sprint button", "Show a Sprint button.", true, "crosshair", "tap"),
            new Toggle("sprint_toggle", "Tap Sprint to toggle", "Sprint stays on until you tap it again.", false,
                    "crosshair", "tap"),
            new Toggle("sprint_with_joystick", "Sprint by pushing the joystick fully",
                    "Push past the joystick's edge to sprint (hides the Sprint button).", false, "crosshair", "tap"),
            new Toggle("swap_jump_sneak", "Swap Jump and Sneak", "Puts Sneak where Jump is on the D-pad.", false, "dpad"),
            new Toggle("toggle_sneak", "Toggle sneak",
                    "Tap Sneak to crouch and tap again to stand (double tap on the D-pad).", false),
            new Toggle("split_controls", "Attack and Use buttons",
                    "Show the crosshair's Attack and Use buttons with tap controls too.", false, "tap", "dpad"),
            new Toggle("crosshair_gestures", "Tap and hold the world",
                    "Tap to use and hold to break with crosshair buttons too.", false, "crosshair"),
            new Toggle("attack_button_look", "Look while holding Attack or Use",
                    "Dragging a finger on Attack or Use also turns the camera.", true),
            new Toggle("invert_y", "Invert look up and down", "Dragging up looks down.", false),
            new Toggle("left_handed", "Left-handed", "Mirrors the buttons left to right.", false),
            new Toggle("shield_button", "Shield button", "A Use button while holding a shield.", true),
            new Toggle("offhand_button", "Swap hands button", "Swaps the items in your hands.", false),
            new Toggle("chat_button", "Chat button", "Show the Chat button at the top.", true),
            new Toggle("perspective_button", "Perspective button", "Show the camera view button at the top.", true),
    };

    /** A slider's key, label, range and factory value, in percent (100 = the factory value). */
    private static final class Slider {
        final String key, title;
        final int min, max, def;

        Slider(String key, String title, int min, int max, int def) {
            this.key = key;
            this.title = title;
            this.min = min;
            this.max = max;
            this.def = def;
        }
    }

    static final Slider[] SLIDERS = {
            new Slider("sensitivity", "Camera sensitivity", 10, 300, 100),
            new Slider("button_scale", "Button size", 50, 200, 100),
            new Slider("button_opacity", "Button opacity", 10, 100, 100),
    };

    private static String pref(String key) {
        return "tc_" + key;
    }

    static String mode(SharedPreferences prefs) {
        String m = prefs.getString(pref("mode"), MODES[0]);
        for (String known : MODES) if (known.equals(m)) return m;
        return MODES[0];
    }

    private final List<Runnable> modeWatchers = new ArrayList<>();

    private void controls(LinearLayout list) {
        list.addView(ui.heading("Controls"));
        LinearLayout card = ui.card();
        card.setOrientation(LinearLayout.VERTICAL);
        modeWatchers.clear();

        card.addView(ui.bold("Control style", 15, Color.WHITE));
        card.addView(ui.text("How you move and aim with touch. Applies the next time the game starts. "
                + "A controller plugged in still works when the game's Controllers option is on.", 12, Ui.LAVENDER));
        LinearLayout modes = ui.column();
        final List<Button> modeButtons = new ArrayList<>();
        for (int i = 0; i < MODES.length; i++) {
            final String m = MODES[i];
            Button b = ui.button(MODE_NAMES[i], Ui.Kind.GLASS);
            b.setOnClickListener(v -> {
                a.prefs.edit().putString(pref("mode"), m).apply();
                for (Runnable r : modeWatchers) r.run();
            });
            modeButtons.add(b);
            modes.addView(b, ui.margins(ui.fill(), 0, 6, 0, 0));
        }
        modeWatchers.add(() -> {
            String now = mode(a.prefs);
            for (int i = 0; i < MODES.length; i++) {
                Button b = modeButtons.get(i);
                boolean on = MODES[i].equals(now);
                b.setBackground(ui.ripple(on ? ui.round(0x664C2A85, 12, Ui.PILL_EDGE) : ui.round(Ui.ROW, 12, Ui.ROW_EDGE), 12));
                b.setTypeface(on ? Typeface.DEFAULT_BOLD : Typeface.DEFAULT);
            }
        });
        card.addView(modes, ui.margins(ui.fill(), 0, 4, 0, 10));

        for (final Toggle t : TOGGLES) {
            final LinearLayout row = ui.row();
            LinearLayout text = ui.column();
            text.addView(ui.bold(t.title, 15, Color.WHITE));
            text.addView(ui.text(t.help, 12, Ui.LAVENDER));
            row.addView(text, ui.weight());
            final Switch sw = new Switch(a);
            sw.setChecked(a.prefs.getBoolean(pref(t.key), t.def));
            sw.setOnCheckedChangeListener((b, on) -> a.prefs.edit().putBoolean(pref(t.key), on).apply());
            row.addView(sw);
            card.addView(row, ui.margins(ui.fill(), 0, 6, 0, 6));
            if (t.modes != null) {
                modeWatchers.add(() -> {
                    boolean applies = false;
                    String now = mode(a.prefs);
                    for (String m : t.modes) applies |= m.equals(now);
                    sw.setEnabled(applies);
                    row.setAlpha(applies ? 1f : 0.45f);
                });
            }
        }

        for (final Slider sl : SLIDERS) {
            int value = clamp(a.prefs.getInt(pref(sl.key), sl.def), sl.min, sl.max);
            LinearLayout head = ui.row();
            head.addView(ui.bold(sl.title, 15, Color.WHITE), ui.weight());
            final TextView shown = ui.text(value + "%", 13, Ui.LAVENDER);
            head.addView(shown);
            card.addView(head, ui.margins(ui.fill(), 0, 8, 0, 0));
            SeekBar bar = new SeekBar(a);
            bar.setMax(sl.max - sl.min);
            bar.setProgress(value - sl.min);
            bar.setOnSeekBarChangeListener(new SeekBar.OnSeekBarChangeListener() {
                @Override
                public void onProgressChanged(SeekBar s, int progress, boolean fromUser) {
                    if (!fromUser) return;
                    a.prefs.edit().putInt(pref(sl.key), progress + sl.min).apply();
                    shown.setText((progress + sl.min) + "%");
                }

                @Override
                public void onStartTrackingTouch(SeekBar s) {
                }

                @Override
                public void onStopTrackingTouch(SeekBar s) {
                }
            });
            card.addView(bar, ui.margins(ui.fill(), 0, 2, 0, 2));
        }

        Button reset = ui.button("Reset controls", Ui.Kind.GLASS);
        reset.setOnClickListener(v -> a.confirm("Reset controls?", "Every control setting goes back to its factory value.",
                "Reset", () -> {
                    SharedPreferences.Editor e = a.prefs.edit();
                    e.remove(pref("mode"));
                    for (Toggle t : TOGGLES) e.remove(pref(t.key));
                    for (Slider sl : SLIDERS) e.remove(pref(sl.key));
                    e.apply();
                    a.go(LauncherActivity.Page.SETTINGS);
                }));
        card.addView(reset, ui.margins(ui.wrap(), 0, 10, 0, 0));
        for (Runnable r : modeWatchers) r.run();
        list.addView(card, ui.fill());
    }

    private static int clamp(int v, int lo, int hi) {
        return Math.max(lo, Math.min(hi, v));
    }

    /** The controls as files/touch-controls.txt: key=value lines the game reads as it starts
     * (android_controls.rs Settings::apply_text). Sliders are written as multipliers. */
    static String touchControlsText(SharedPreferences prefs) {
        StringBuilder out = new StringBuilder("# Always and Forever touch controls (Settings > Controls)\n");
        out.append("mode=").append(mode(prefs)).append('\n');
        for (Toggle t : TOGGLES) out.append(t.key).append('=').append(prefs.getBoolean(pref(t.key), t.def)).append('\n');
        for (Slider sl : SLIDERS) {
            int v = clamp(prefs.getInt(pref(sl.key), sl.def), sl.min, sl.max);
            out.append(sl.key).append('=').append(String.format(Locale.ROOT, "%.2f", v / 100f)).append('\n');
        }
        return out.toString();
    }

    // ------------------------------------------------------------------ graphics (26.4.1)

    /**
     * Rendering choices for the Minecraft 26.4.1 build, written to files/render-settings.txt as
     * HORIZON_ variables its library sets before the game starts. All off is the safe path that
     * matches the 26.3 build on Adreno (Dec 26: the 26.4.1 build drew scrambled terrain there).
     */
    static final String[][] RENDER = {
            {"renderNarrow", "HORIZON_NARROW_QUADS=1", "Compact terrain records (experimental)",
                    "26.4.1's 12-byte terrain records. Less memory, but scrambled terrain on Adreno."},
            {"renderGpuCulling", "HORIZON_ANDROID_GPU_CULLING=1", "Offer GPU Culling (experimental)",
                    "Lets the game's GPU Culling setting turn on. Off matches the 26.3 build."},
            {"renderWide", "HORIZON_PACKED_QUADS=0", "Wide terrain vertices",
                    "Try this if terrain still looks wrong: the older layout, uses more memory."},
    };

    static String renderSettingsText(SharedPreferences prefs) {
        StringBuilder out = new StringBuilder("# Written by the launcher (Settings > Graphics).\n");
        for (String[] r : RENDER) if (prefs.getBoolean(r[0], false)) out.append(r[1]).append('\n');
        return out.toString();
    }

    private void graphics(LinearLayout list) {
        list.addView(ui.heading("Graphics (Minecraft 26.4.1)"));
        for (final String[] r : RENDER) {
            LinearLayout card = ui.card();
            LinearLayout text = ui.column();
            text.addView(ui.bold(r[2], 15, Color.WHITE));
            text.addView(ui.text(r[3], 12, Ui.LAVENDER));
            card.addView(text, ui.weight());
            Switch sw = new Switch(a);
            sw.setChecked(a.prefs.getBoolean(r[0], false));
            sw.setOnCheckedChangeListener((b, on) -> {
                a.prefs.edit().putBoolean(r[0], on).apply();
                try {
                    LauncherActivity.writeText(new File(a.getFilesDir(), "render-settings.txt"), renderSettingsText(a.prefs));
                } catch (Exception ignored) {
                }
            });
            card.addView(sw);
            list.addView(card, ui.margins(ui.fill(), 0, 0, 0, ui.dp(8)));
        }
    }

    // ------------------------------------------------------------------ launcher

    private void launcher(LinearLayout list) {
        list.addView(ui.heading("Launcher"));
        LinearLayout card = ui.card();
        LinearLayout text = ui.column();
        text.addView(ui.bold("Keep the screen on", 15, Color.WHITE));
        text.addView(ui.text("While this launcher is open (the game always keeps it on).", 12, Ui.LAVENDER));
        card.addView(text, ui.weight());
        Switch keep = new Switch(a);
        keep.setChecked(a.prefs.getBoolean("keepScreenOn", false));
        keep.setOnCheckedChangeListener((b, on) -> {
            a.prefs.edit().putBoolean("keepScreenOn", on).apply();
            if (on) a.getWindow().addFlags(WindowManager.LayoutParams.FLAG_KEEP_SCREEN_ON);
            else a.getWindow().clearFlags(WindowManager.LayoutParams.FLAG_KEEP_SCREEN_ON);
        });
        card.addView(keep);
        list.addView(card, ui.fill());
    }

    // ------------------------------------------------------------------ logs

    private void logs(LinearLayout list) {
        list.addView(ui.heading("Logs"));
        LinearLayout card = ui.card();
        card.setOrientation(LinearLayout.VERTICAL);
        LinearLayout head = ui.row();
        LinearLayout text = ui.column();
        text.addView(ui.bold("Last run (last-run.log)", 15, Color.WHITE));
        logInfo = ui.text("", 12, Ui.LAVENDER);
        text.addView(logInfo);
        head.addView(text, ui.weight());
        Button reload = ui.button("Reload", Ui.Kind.GLASS);
        reload.setOnClickListener(v -> loadLog());
        head.addView(reload, ui.margins(ui.wrap(), 0, 0, 6, 0));
        Button copy = ui.button("Copy", Ui.Kind.PRIMARY);
        copy.setOnClickListener(v -> {
            File log = new File(a.getFilesDir(), "last-run.log");
            String all = LauncherActivity.readFileQuiet(log);
            if (all.isEmpty()) a.toast("The log is empty.");
            else a.copy("Always and Forever last-run.log", all);
        });
        head.addView(copy);
        card.addView(head, ui.fill());

        ScrollView box = new ScrollView(a);
        box.setBackground(ui.round(0xCC07050F, 10, Ui.ROW_EDGE));
        box.setPadding(ui.dp(10), ui.dp(8), ui.dp(10), ui.dp(8));
        HorizontalScrollView wide = new HorizontalScrollView(a);
        logView = ui.text("", 11, 0xFFE4DEFA);
        logView.setTypeface(Typeface.MONOSPACE);
        logView.setTextIsSelectable(true);
        wide.addView(logView);
        box.addView(wide);
        card.addView(box, ui.margins(new LinearLayout.LayoutParams(-1, ui.dp(300)), 0, 10, 0, 0));
        list.addView(card, ui.fill());
        loadLog();
        final ScrollView scroller = box;
        box.post(() -> scroller.fullScroll(View.FOCUS_DOWN));
    }

    private void loadLog() {
        File log = new File(a.getFilesDir(), "last-run.log");
        if (!log.isFile()) {
            logInfo.setText("No run yet.");
            logView.setText("The game writes its output here each time it starts.");
            return;
        }
        String all = LauncherActivity.readFileQuiet(log);
        logInfo.setText(Ui.bytes(log.length()) + "  \u00B7  "
                + DateFormat.getDateTimeInstance(DateFormat.MEDIUM, DateFormat.SHORT).format(new Date(log.lastModified())));
        // A TextView slows down with megabytes of text: the end is what explains a failure.
        final int keep = 60000;
        logView.setText(all.length() > keep ? "\u2026 (start cut: Copy takes the whole log)\n" + all.substring(all.length() - keep) : all);
    }

    // ------------------------------------------------------------------ about

    private void about(LinearLayout list) {
        list.addView(ui.heading("About"));
        String version = "";
        try {
            version = a.getPackageManager().getPackageInfo(a.getPackageName(), 0).versionName;
        } catch (Exception ignored) {
        }
        list.addView(ui.text("Always and Forever \u2665 Love edition " + version
                + "\nHorizon Ely for Android  \u00B7  Ely.by accounts only", 13, Ui.LAVENDER), ui.margins(ui.fill(), 0, 0, 0, 12));
    }
}
