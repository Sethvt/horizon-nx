package dev.alwaysandforever.love;

import android.graphics.Color;
import android.text.TextUtils;
import android.view.Gravity;
import android.view.KeyEvent;
import android.view.View;
import android.view.inputmethod.EditorInfo;
import android.widget.Button;
import android.widget.EditText;
import android.widget.HorizontalScrollView;
import android.widget.ImageView;
import android.widget.LinearLayout;
import android.widget.ScrollView;
import android.widget.Switch;
import android.widget.TextView;

import java.util.ArrayList;
import java.util.List;

/**
 * Mods, shader packs and resource packs: what is installed in the game folder (on/off, delete),
 * and Browse, which searches Horizon's registry or Modrinth as the PC launcher does (Catalog)
 * and installs into the folder the game reads (GameFiles).
 */
final class ModsPage {
    private final LauncherActivity a;
    private final Ui ui;

    private GameFiles.Kind kind = GameFiles.Kind.MOD;
    private boolean browse;
    private Catalog.Source source = Catalog.Source.HORIZON;
    private String query = "";
    private final List<Catalog.Hit> hits = new ArrayList<>();
    private int nextOffset = -1;
    private String error;
    private boolean searching;
    /** Which search the results are for, so a late answer to an older one is dropped. */
    private int generation;
    private String searchedFor;

    private LinearLayout resultsBox;
    private Button moreButton;
    private TextView browseNote;

    ModsPage(LauncherActivity a) {
        this.a = a;
        this.ui = a.ui;
    }

    View build() {
        LinearLayout column = ui.column();

        HorizontalScrollView tabsScroll = new HorizontalScrollView(a);
        tabsScroll.setHorizontalScrollBarEnabled(false);
        LinearLayout tabs = ui.row();
        for (final GameFiles.Kind k : GameFiles.Kind.values()) {
            tabs.addView(pill(k.label, k == kind, v -> {
                if (kind == k) return;
                kind = k;
                source = k == GameFiles.Kind.MOD ? Catalog.Source.HORIZON : Catalog.Source.MODRINTH;
                hits.clear();
                searchedFor = null;
                a.show(LauncherActivity.Page.MODS);
            }), ui.margins(ui.wrap(), 0, 0, 8, 0));
        }
        tabsScroll.addView(tabs);
        column.addView(tabsScroll, ui.fill());

        LinearLayout modes = ui.row();
        modes.addView(pill("Installed", !browse, v -> {
            browse = false;
            a.show(LauncherActivity.Page.MODS);
        }), ui.margins(ui.wrap(), 0, 0, 8, 0));
        modes.addView(pill("Browse", browse, v -> {
            browse = true;
            a.show(LauncherActivity.Page.MODS);
        }), ui.margins(ui.wrap(), 0, 0, 8, 0));
        if (browse) {
            modes.addView(ui.space(12, 1));
            modes.addView(ui.text("From", 13, Ui.LAVENDER), ui.margins(ui.wrap(), 0, 0, 8, 0));
            for (final Catalog.Source s : Catalog.Source.values()) {
                modes.addView(chip(s == Catalog.Source.HORIZON ? "Horizon" : "Modrinth", s == source, v -> {
                    if (source == s) return;
                    source = s;
                    hits.clear();
                    searchedFor = null;
                    a.show(LauncherActivity.Page.MODS);
                }), ui.margins(ui.wrap(), 0, 0, 6, 0));
            }
        }
        HorizontalScrollView modesScroll = new HorizontalScrollView(a);
        modesScroll.setHorizontalScrollBarEnabled(false);
        modesScroll.addView(modes);
        column.addView(modesScroll, ui.margins(ui.fill(), 0, 10, 0, 10));

        column.addView(browse ? browseView() : installedView(), new LinearLayout.LayoutParams(-1, 0, 1f));
        return column;
    }

    private TextView pill(String label, boolean on, View.OnClickListener click) {
        TextView t = on ? ui.bold(label, 15, Color.WHITE) : ui.text(label, 15, Ui.NAV_TEXT);
        t.setGravity(Gravity.CENTER);
        t.setPadding(ui.dp(16), ui.dp(8), ui.dp(16), ui.dp(8));
        t.setBackground(on ? ui.round(Ui.PILL, 10, Ui.PILL_EDGE) : ui.pressable(ui.round(0x14FFFFFF, 10, 0), 0x29FFFFFF, 10));
        t.setOnClickListener(click);
        return t;
    }

    private TextView chip(String label, boolean on, View.OnClickListener click) {
        TextView t = ui.text(label, 13, on ? Color.WHITE : Ui.LAVENDER);
        t.setPadding(ui.dp(12), ui.dp(5), ui.dp(12), ui.dp(5));
        t.setBackground(on ? ui.round(Ui.CARD, 14, Ui.PILL_EDGE) : ui.round(0x14FFFFFF, 14, Ui.ROW_EDGE));
        t.setOnClickListener(click);
        return t;
    }

    // ------------------------------------------------------------------ installed

    private View installedView() {
        ScrollView scroll = new ScrollView(a);
        LinearLayout list = ui.column();
        scroll.addView(list);
        List<GameFiles.Item> items = a.game.list(kind);
        if (items.isEmpty()) {
            list.addView(ui.text("No " + kind.label.toLowerCase() + " installed. Find some in Browse.", 14, Color.WHITE));
        }
        if (kind == GameFiles.Kind.SHADER && !items.isEmpty()) {
            list.addView(ui.text("One shader pack at most is on.", 13, Ui.LAVENDER), ui.margins(ui.fill(), 0, 0, 0, 8));
        }
        for (final GameFiles.Item item : items) {
            LinearLayout row = ui.card();
            LinearLayout text = ui.column();
            text.addView(ui.oneLine(ui.bold(item.title, 16, Color.WHITE)));
            String detail = item.detail;
            if (item.size > 0) detail = (detail.isEmpty() ? "" : detail + "  \u00B7  ") + Ui.bytes(item.size);
            if (!item.title.equals(item.name)) detail = item.name + (detail.isEmpty() ? "" : "  \u00B7  " + detail);
            TextView d = ui.text(detail, 12, Ui.LAVENDER);
            d.setMaxLines(2);
            d.setEllipsize(TextUtils.TruncateAt.END);
            text.addView(d);
            row.addView(text, ui.weight());
            final Switch on = new Switch(a);
            on.setChecked(item.on);
            on.setOnCheckedChangeListener((b, checked) -> {
                try {
                    a.game.setOn(item, checked);
                    if (kind == GameFiles.Kind.SHADER && checked) a.show(LauncherActivity.Page.MODS);
                } catch (Exception e) {
                    a.toast("Couldn't switch it: " + e.getMessage());
                }
            });
            row.addView(on, ui.margins(ui.wrap(), 8, 0, 8, 0));
            Button delete = ui.button("Delete", Ui.Kind.DANGER);
            delete.setOnClickListener(v -> a.confirm("Delete " + item.title + "?", "It is removed from the game folder.", "Delete", () -> {
                try {
                    a.game.delete(item);
                } catch (Exception e) {
                    a.toast(e.getMessage());
                }
                a.show(LauncherActivity.Page.MODS);
            }));
            row.addView(delete);
            list.addView(row, ui.margins(ui.fill(), 0, 0, 0, 8));
        }
        return scroll;
    }

    // ------------------------------------------------------------------ browse

    private View browseView() {
        LinearLayout column = ui.column();
        LinearLayout search = ui.row();
        final EditText field = ui.textField("Search " + kind.label.toLowerCase()
                + (source == Catalog.Source.HORIZON ? " in Horizon's registry" : " on Modrinth"));
        field.setText(query);
        field.setImeOptions(EditorInfo.IME_ACTION_SEARCH);
        search.addView(field, ui.weight());
        Button go = ui.button("Search", Ui.Kind.PRIMARY);
        search.addView(go, ui.margins(ui.wrap(), 8, 0, 0, 0));
        Runnable run = () -> {
            query = field.getText().toString().trim();
            a.hideKeyboard(field);
            search(0);
        };
        go.setOnClickListener(v -> run.run());
        field.setOnEditorActionListener((v, actionId, event) -> {
            if (actionId == EditorInfo.IME_ACTION_SEARCH
                    || (event != null && event.getKeyCode() == KeyEvent.KEYCODE_ENTER && event.getAction() == KeyEvent.ACTION_DOWN)) {
                run.run();
                return true;
            }
            return false;
        });
        column.addView(search, ui.fill());

        browseNote = ui.text("", 13, Ui.LAVENDER);
        column.addView(browseNote, ui.margins(ui.fill(), 0, 6, 0, 6));

        ScrollView scroll = new ScrollView(a);
        LinearLayout inner = ui.column();
        resultsBox = ui.column();
        inner.addView(resultsBox, ui.fill());
        moreButton = ui.button("Load more", Ui.Kind.GLASS);
        moreButton.setOnClickListener(v -> search(nextOffset));
        inner.addView(moreButton, ui.margins(ui.wrap(), 0, 4, 0, 8));
        scroll.addView(inner);
        column.addView(scroll, new LinearLayout.LayoutParams(-1, 0, 1f));

        String key = key();
        if (!key.equals(searchedFor)) search(0);
        else drawResults();
        return column;
    }

    private String key() {
        return kind + "|" + source + "|" + query;
    }

    private void search(final int offset) {
        final int gen = ++generation;
        final GameFiles.Kind k = kind;
        final Catalog.Source s = source;
        final String q = query;
        searchedFor = key();
        searching = true;
        error = null;
        if (offset == 0) {
            hits.clear();
            nextOffset = -1;
        }
        drawResults();
        new Thread(() -> {
            try {
                final Catalog.Page page = a.catalog.search(s, k, q, offset);
                a.runOnUiThread(() -> {
                    if (gen != generation) return;
                    searching = false;
                    hits.addAll(page.hits);
                    nextOffset = page.nextOffset;
                    drawResults();
                });
            } catch (Exception e) {
                a.runOnUiThread(() -> {
                    if (gen != generation) return;
                    searching = false;
                    error = e.getMessage() == null ? e.toString() : e.getMessage();
                    drawResults();
                });
            }
        }).start();
    }

    private void drawResults() {
        if (resultsBox == null) return;
        resultsBox.removeAllViews();
        String note;
        if (searching) note = "Searching\u2026";
        else if (error != null) note = "The search didn't go through: " + error;
        else if (hits.isEmpty()) note = "Nothing found.";
        else note = source == Catalog.Source.HORIZON
                ? "Horizon's registry: made for Horizon and reviewed."
                : (kind == GameFiles.Kind.MOD
                ? "Modrinth's Java mods for " + Catalog.GAME + ": the PC launcher ports them; the phone can't."
                : "From Modrinth, for " + (kind == GameFiles.Kind.SHADER ? "Iris and OptiFine" : Catalog.GAME) + ".");
        browseNote.setText(note);
        browseNote.setTextColor(error != null ? Ui.WARN : Ui.LAVENDER);
        for (Catalog.Hit hit : hits) resultsBox.addView(hitRow(hit), ui.margins(ui.fill(), 0, 0, 0, 8));
        moreButton.setVisibility(!searching && nextOffset > 0 ? View.VISIBLE : View.GONE);
    }

    private View hitRow(final Catalog.Hit hit) {
        LinearLayout row = ui.card();
        row.setGravity(Gravity.TOP);
        ImageView icon = new ImageView(a);
        icon.setScaleType(ImageView.ScaleType.CENTER_CROP);
        icon.setBackground(Ui.round(0x22FFFFFF, ui.dp(8)));
        icon.setClipToOutline(true);
        a.images.icon(icon, hit.icon, ui.dp(48));
        LinearLayout.LayoutParams ip = new LinearLayout.LayoutParams(ui.dp(48), ui.dp(48));
        ip.rightMargin = ui.dp(12);
        ip.topMargin = ui.dp(2);
        row.addView(icon, ip);

        LinearLayout text = ui.column();
        text.addView(ui.oneLine(ui.bold(hit.title, 16, Color.WHITE)));
        String by = (hit.author.isEmpty() ? "" : "by " + hit.author + "  \u00B7  ")
                + "\u2193 " + Ui.count(hit.downloads);
        text.addView(ui.oneLine(ui.text(by, 12, Ui.LAVENDER)));
        TextView summary = ui.text(hit.summary, 13, 0xD9FFFFFF);
        summary.setMaxLines(2);
        summary.setEllipsize(TextUtils.TruncateAt.END);
        text.addView(summary);
        if (hit.blocked != null) {
            TextView why = ui.text(hit.blocked, 12, Ui.WARN);
            why.setMaxLines(2);
            text.addView(why);
        }
        row.addView(text, ui.weight());
        row.setOnClickListener(v -> a.openUrl(hit.page));

        final Button install = ui.button("Install", Ui.Kind.PRIMARY);
        String installed = a.catalog.installedName(hit, a.game);
        if (hit.blocked != null) {
            install.setText(hit.source == Catalog.Source.MODRINTH ? "PC only" : "Can't install");
            install.setEnabled(false);
            install.setAlpha(0.55f);
        } else if (installed != null) {
            install.setText("Installed \u2713");
            install.setEnabled(false);
        } else if (a.catalog.outdated(hit, a.game) != null) {
            install.setText("Update");
        }
        install.setOnClickListener(v -> install(hit, install));
        row.addView(install, ui.margins(ui.wrap(), 8, 0, 0, 0));
        return row;
    }

    private void install(final Catalog.Hit hit, final Button button) {
        button.setEnabled(false);
        button.setText("Installing\u2026");
        new Thread(() -> {
            try {
                final String name = a.catalog.install(hit, a.game, (done, total) -> {
                    if (total > 0) {
                        final int pct = (int) (done * 100 / total);
                        a.runOnUiThread(() -> button.setText(pct + "%"));
                    }
                });
                a.runOnUiThread(() -> {
                    button.setText("Installed \u2713");
                    a.toast(hit.kind == GameFiles.Kind.MOD
                            ? hit.title + " is installed and on."
                            : name + " is installed. Turn it on in Installed (or in the game).");
                });
            } catch (Exception e) {
                a.runOnUiThread(() -> {
                    button.setEnabled(true);
                    button.setText("Install");
                    a.toast("Couldn't install " + hit.title + ": " + e.getMessage());
                });
            }
        }).start();
    }
}
