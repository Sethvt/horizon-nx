package dev.alwaysandforever.love;

import android.app.AlertDialog;
import android.graphics.Color;
import android.text.InputType;
import android.view.Gravity;
import android.view.View;
import android.widget.Button;
import android.widget.EditText;
import android.widget.LinearLayout;
import android.widget.ScrollView;
import android.widget.TextView;

import java.util.List;

/**
 * Servers: the game's own server list (servers.dat in the game folder, which the in-game
 * Multiplayer screen reads and writes too). Add and remove entries; Play joins one straight
 * away with the game's --server option.
 */
final class ServersPage {
    private final LauncherActivity a;
    private final Ui ui;

    ServersPage(LauncherActivity a) {
        this.a = a;
        this.ui = a.ui;
    }

    View build() {
        LinearLayout column = ui.column();
        LinearLayout top = ui.row();
        top.addView(ui.text("The same list as the game's Multiplayer screen.", 13, Ui.LAVENDER), ui.weight());
        Button add = ui.button("Add server", Ui.Kind.PRIMARY);
        add.setOnClickListener(v -> addDialog());
        top.addView(add);
        column.addView(top, ui.margins(ui.fill(), 0, 0, 0, 10));

        ScrollView scroll = new ScrollView(a);
        LinearLayout list = ui.column();
        scroll.addView(list);
        column.addView(scroll, new LinearLayout.LayoutParams(-1, 0, 1f));

        List<GameFiles.Server> servers = a.game.servers();
        if (servers.isEmpty()) {
            list.addView(ui.text("No servers yet. Add one with its address (host or host:port).", 14, Color.WHITE));
        }
        for (final GameFiles.Server s : servers) {
            LinearLayout row = ui.card();
            LinearLayout text = ui.column();
            text.addView(ui.oneLine(ui.bold(s.name.isEmpty() ? s.ip : s.name, 16, Color.WHITE)));
            text.addView(ui.oneLine(ui.text(s.ip, 13, Ui.LAVENDER)));
            row.addView(text, ui.weight());
            Button remove = ui.button("Remove", Ui.Kind.DANGER);
            remove.setOnClickListener(v -> a.confirm("Remove " + (s.name.isEmpty() ? s.ip : s.name) + "?",
                    "It goes from the game's server list too.", "Remove", () -> {
                        try {
                            a.game.removeServer(s);
                        } catch (Exception e) {
                            a.toast("Couldn't change servers.dat: " + e.getMessage());
                        }
                        a.show(LauncherActivity.Page.SERVERS);
                    }));
            row.addView(remove, ui.margins(ui.wrap(), 0, 0, 8, 0));
            Button play = ui.button("Play", Ui.Kind.PRIMARY);
            play.setOnClickListener(v -> a.play(s.ip, null));
            row.addView(play);
            list.addView(row, ui.margins(ui.fill(), 0, 0, 0, 8));
        }
        return column;
    }

    private void addDialog() {
        LinearLayout box = ui.column();
        box.setPadding(ui.dp(20), ui.dp(16), ui.dp(20), ui.dp(8));
        box.addView(ui.bold("Add server", 20, Color.WHITE));
        final EditText name = ui.field("Name (as the list shows it)", InputType.TYPE_CLASS_TEXT);
        final EditText ip = ui.field("Address, like play.example.com or 1.2.3.4:25565", InputType.TYPE_CLASS_TEXT | InputType.TYPE_TEXT_VARIATION_URI);
        box.addView(name, ui.margins(ui.fill(), 0, 12, 0, 8));
        box.addView(ip, ui.margins(ui.fill(), 0, 0, 0, 8));
        final TextView note = ui.text("", 13, Ui.WARN);
        box.addView(note);
        LinearLayout buttons = ui.row();
        buttons.setGravity(Gravity.END);
        Button cancel = ui.button("Cancel", Ui.Kind.PLAIN);
        Button save = ui.button("Add", Ui.Kind.PRIMARY);
        buttons.addView(cancel, ui.margins(ui.wrap(), 0, 0, 8, 0));
        buttons.addView(save);
        box.addView(buttons, ui.margins(ui.fill(), 0, 12, 0, 8));
        final AlertDialog dialog = new AlertDialog.Builder(a, android.R.style.Theme_Material_Dialog_NoActionBar)
                .setView(box).create();
        dialog.getWindow().setBackgroundDrawable(ui.round(Ui.MENU, 16, 0x26FFFFFF));
        cancel.setOnClickListener(v -> dialog.dismiss());
        save.setOnClickListener(v -> {
            String address = ip.getText().toString().trim();
            String label = name.getText().toString().trim();
            if (address.isEmpty() || address.contains(" ")) {
                note.setText("Enter the server's address.");
                return;
            }
            try {
                a.game.addServer(label.isEmpty() ? "Minecraft Server" : label, address);
                dialog.dismiss();
                a.show(LauncherActivity.Page.SERVERS);
            } catch (Exception e) {
                note.setText("Couldn't write servers.dat: " + e.getMessage());
            }
        });
        dialog.show();
    }
}
