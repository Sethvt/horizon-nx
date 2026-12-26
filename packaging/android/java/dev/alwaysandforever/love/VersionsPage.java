package dev.alwaysandforever.love;

import android.graphics.Color;
import android.view.View;
import android.widget.Button;
import android.widget.LinearLayout;
import android.widget.ScrollView;
import android.widget.TextView;

import java.io.File;
import java.text.DateFormat;
import java.util.Arrays;
import java.util.Date;

/**
 * Versions: the game version the phone plays (26.3 or 26.4.1, each its own game library), the game
 * files imported from the PC, importing or replacing them (export-game-files.ps1 makes the zip),
 * and the worlds in the game folder, each of which can be opened straight from here.
 */
final class VersionsPage {
    private final LauncherActivity a;
    private final Ui ui;

    VersionsPage(LauncherActivity a) {
        this.a = a;
        this.ui = a.ui;
    }

    View build() {
        ScrollView scroll = new ScrollView(a);
        LinearLayout list = ui.column();
        scroll.addView(list);

        list.addView(a.versionSwitch(false), ui.margins(ui.wrap(), 0, 0, 0, ui.dp(12)));
        final String selected = a.selectedVersion();
        File resources = a.resourcesDir();
        String version = a.gameVersion();
        LinearLayout card = ui.card();
        card.setOrientation(LinearLayout.VERTICAL);
        card.setPadding(ui.dp(18), ui.dp(14), ui.dp(18), ui.dp(14));
        LinearLayout top = ui.row();
        LinearLayout names = ui.column();
        names.addView(ui.bold("Always and Forever \u00B7 " + selected, 20, Color.WHITE));
        names.addView(ui.text(resources == null ? "Game files not imported yet"
                : "Minecraft " + (version == null ? "(version unknown)" : version), 14, Ui.SUB_TEXT));
        top.addView(names, ui.weight());
        TextView state = ui.bold(resources == null ? "Not ready" : "\u2713 Ready", 14, resources == null ? Ui.WARN : Ui.ONLINE);
        top.addView(state);
        card.addView(top, ui.fill());

        long at = a.prefs.getLong(a.slotKey("importedAt", selected), 0);
        if (resources != null && at > 0) {
            int files = a.prefs.getInt(a.slotKey("importedFiles", selected), 0);
            card.addView(ui.text("Imported " + DateFormat.getDateTimeInstance(DateFormat.MEDIUM, DateFormat.SHORT).format(new Date(at))
                    + (files > 0 ? "  \u00B7  " + files + " files" : ""), 13, Ui.LAVENDER), ui.margins(ui.fill(), 0, 6, 0, 0));
        }
        card.addView(ui.text("The game files come from your PC: in the PC launcher pick Game version " + selected
                + " and press Play once, then run packaging\\android\\export-game-files.ps1 -Version " + selected
                + ". Copy \"Always and Forever game files " + selected + ".zip\" to the phone and import it here. "
                + "Each game version keeps its own game files, worlds and settings.", 13, 0xCCFFFFFF),
                ui.margins(ui.fill(), 0, 10, 0, 0));

        LinearLayout buttons = ui.row();
        Button importButton = ui.button(resources == null ? "Import game files" : "Replace game files", Ui.Kind.PRIMARY);
        importButton.setTextSize(15);
        importButton.setEnabled(!a.busy);
        importButton.setOnClickListener(v -> a.pickZip());
        buttons.addView(importButton, ui.margins(ui.wrap(), 0, 0, 10, 0));
        if (resources != null) {
            Button remove = ui.button("Remove", Ui.Kind.DANGER);
            remove.setOnClickListener(v -> a.confirm("Remove the game files?",
                    "Your worlds, mods and settings stay. You'll need to import the game files again to play.",
                    "Remove", () -> {
                        a.removeGameFiles();
                        a.show(LauncherActivity.Page.VERSIONS);
                    }));
            buttons.addView(remove);
        }
        card.addView(buttons, ui.margins(ui.fill(), 0, 14, 0, 0));
        list.addView(card, ui.fill());

        // Worlds of saves/.
        list.addView(ui.heading("Worlds"));
        File[] saves = new File(a.game.dir, "saves").listFiles(File::isDirectory);
        if (saves == null || saves.length == 0) {
            list.addView(ui.text("No worlds yet: make one in the game.", 14, Ui.LAVENDER));
        } else {
            Arrays.sort(saves, (x, y) -> Long.compare(y.lastModified(), x.lastModified()));
            for (final File world : saves) {
                LinearLayout row = ui.card();
                LinearLayout text = ui.column();
                text.addView(ui.oneLine(ui.bold(world.getName(), 16, Color.WHITE)));
                text.addView(ui.text("Played " + DateFormat.getDateInstance(DateFormat.MEDIUM).format(new Date(world.lastModified())), 12, Ui.LAVENDER));
                row.addView(text, ui.weight());
                Button play = ui.button("Play", Ui.Kind.PRIMARY);
                play.setOnClickListener(v -> a.play(null, world.getName()));
                row.addView(play);
                list.addView(row, ui.margins(ui.fill(), 0, 0, 0, 8));
            }
        }
        return scroll;
    }
}
