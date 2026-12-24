package dev.alwaysandforever.love;

import android.content.Context;
import android.graphics.Color;
import android.graphics.Typeface;
import android.graphics.drawable.ColorDrawable;
import android.graphics.drawable.Drawable;
import android.graphics.drawable.GradientDrawable;
import android.graphics.drawable.RippleDrawable;
import android.graphics.drawable.StateListDrawable;
import android.content.res.ColorStateList;
import android.text.InputType;
import android.text.TextUtils;
import android.view.Gravity;
import android.view.View;
import android.view.ViewGroup;
import android.widget.Button;
import android.widget.EditText;
import android.widget.LinearLayout;
import android.widget.TextView;

/**
 * The love edition's colours and widgets, taken from the PC launcher's frame
 * (launcher/src/love_chrome.rs): the dark violet sidebar, the lavender text, the violet pill of
 * the page that is open with its edge, the account card, the menus, the green "online" dot.
 */
final class Ui {
    // love_chrome.rs
    static final int PANEL = 0xFF140B20;        // the sidebar (drawn at 0xEB alpha)
    static final int PANEL_GLASS = 0xEB140B20;
    static final int LAVENDER = 0xFFC4B5FD;
    static final int PILL = 0xFF4C2A85;         // the open page's row
    static final int PILL_EDGE = 0xFFA78BFA;    // its edge, and ticks
    static final int CARD = 0xFF5B2D9E;         // the account card
    static final int CARD_HOVER = 0xFF6A36B4;
    static final int ONLINE = 0xFF4ADE80;
    static final int OFFLINE = 0xFF9CA3AF;
    static final int MENU = 0xFF1C1030;         // the menus above the card and the picker
    static final int NAV_TEXT = 0xFFE4DEFA;
    static final int SUB_TEXT = 0xFFD8CCF5;     // the picker's second line
    static final int WARN = 0xFFFBBF24;         // "Sign in again"
    static final int DANGER = 0xFFFF8A8A;       // horizon-theme glass DANGER
    static final int ACCENT = 0xFF8B46F0;       // Play, as the mockup draws it
    static final int ACCENT_TOP = 0xFF9D5CFF;
    // Page plates over the scene.
    static final int PLATE = 0xD9140B20;
    static final int ROW = 0x1FFFFFFF;
    static final int ROW_EDGE = 0x2EFFFFFF;

    final Context cx;
    final float density;

    Ui(Context cx) {
        this.cx = cx;
        this.density = cx.getResources().getDisplayMetrics().density;
    }

    int dp(float v) {
        return Math.round(v * density);
    }

    TextView text(CharSequence value, float sp, int color) {
        TextView v = new TextView(cx);
        v.setText(value);
        v.setTextSize(sp);
        v.setTextColor(color);
        v.setIncludeFontPadding(true);
        return v;
    }

    TextView bold(CharSequence value, float sp, int color) {
        TextView v = text(value, sp, color);
        v.setTypeface(Typeface.DEFAULT_BOLD);
        return v;
    }

    TextView oneLine(TextView v) {
        v.setSingleLine(true);
        v.setEllipsize(TextUtils.TruncateAt.END);
        return v;
    }

    /** A small capitals section heading. */
    TextView heading(String value) {
        TextView v = text(value.toUpperCase(), 11, 0xFF9C8FB8);
        v.setLetterSpacing(0.12f);
        v.setPadding(0, dp(14), 0, dp(6));
        return v;
    }

    static GradientDrawable round(int color, float radiusPx) {
        GradientDrawable g = new GradientDrawable();
        g.setColor(color);
        g.setCornerRadius(radiusPx);
        return g;
    }

    GradientDrawable round(int color, float radiusDp, int stroke) {
        GradientDrawable g = round(color, dp(radiusDp));
        if (stroke != 0) g.setStroke(Math.max(1, dp(1)), stroke);
        return g;
    }

    /** A background that lights up while pressed, as the PC rows do on hover. */
    Drawable pressable(Drawable normal, int pressedColor, float radiusDp) {
        StateListDrawable s = new StateListDrawable();
        s.addState(new int[]{android.R.attr.state_pressed}, round(pressedColor, dp(radiusDp)));
        s.addState(new int[]{}, normal == null ? new ColorDrawable(Color.TRANSPARENT) : normal);
        return s;
    }

    Drawable ripple(Drawable content, float radiusDp) {
        return new RippleDrawable(ColorStateList.valueOf(0x33FFFFFF), content,
                round(Color.WHITE, dp(radiusDp)));
    }

    enum Kind { PRIMARY, GLASS, DANGER, PLAIN }

    Button button(String value, Kind kind) {
        Button b = new Button(cx);
        b.setText(value);
        b.setAllCaps(false);
        b.setTextSize(15);
        b.setTextColor(kind == Kind.DANGER ? DANGER : Color.WHITE);
        b.setStateListAnimator(null);
        b.setMinHeight(0);
        b.setMinimumHeight(0);
        b.setPadding(dp(16), dp(8), dp(16), dp(8));
        GradientDrawable shape;
        if (kind == Kind.PRIMARY) {
            shape = new GradientDrawable(GradientDrawable.Orientation.TOP_BOTTOM, new int[]{ACCENT_TOP, ACCENT});
            shape.setCornerRadius(dp(12));
            shape.setStroke(dp(2), LAVENDER);
        } else if (kind == Kind.DANGER) {
            shape = round(0x1FFF6B6B, 12, 0x55FF8A8A);
        } else if (kind == Kind.PLAIN) {
            shape = round(Color.TRANSPARENT, 12, 0);
        } else {
            shape = round(ROW, 12, ROW_EDGE);
        }
        b.setBackground(ripple(shape, 12));
        return b;
    }

    /** The PLAY button of the mockup: bright violet, a lavender edge, big bold capitals. */
    Button playButton(String value) {
        Button b = button(value, Kind.PRIMARY);
        b.setTextSize(26);
        b.setTypeface(Typeface.DEFAULT_BOLD);
        b.setLetterSpacing(0.04f);
        return b;
    }

    EditText field(String hint, int type) {
        EditText e = new EditText(cx);
        e.setHint(hint);
        e.setHintTextColor(0x99FFFFFF);
        e.setTextColor(Color.WHITE);
        e.setTextSize(15);
        e.setSingleLine(true);
        e.setInputType(type);
        e.setBackground(round(0x26FFFFFF, 10, ROW_EDGE));
        e.setPadding(dp(12), dp(10), dp(12), dp(10));
        return e;
    }

    EditText textField(String hint) {
        return field(hint, InputType.TYPE_CLASS_TEXT);
    }

    LinearLayout column() {
        LinearLayout l = new LinearLayout(cx);
        l.setOrientation(LinearLayout.VERTICAL);
        return l;
    }

    LinearLayout row() {
        LinearLayout l = new LinearLayout(cx);
        l.setOrientation(LinearLayout.HORIZONTAL);
        l.setGravity(Gravity.CENTER_VERTICAL);
        return l;
    }

    /** A rounded glass row, as the PC launcher's lists draw them. */
    LinearLayout card() {
        LinearLayout l = row();
        l.setBackground(round(ROW, 12, ROW_EDGE));
        l.setPadding(dp(14), dp(10), dp(14), dp(10));
        return l;
    }

    LinearLayout.LayoutParams wrap() {
        return new LinearLayout.LayoutParams(ViewGroup.LayoutParams.WRAP_CONTENT, ViewGroup.LayoutParams.WRAP_CONTENT);
    }

    LinearLayout.LayoutParams fill() {
        return new LinearLayout.LayoutParams(ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.WRAP_CONTENT);
    }

    LinearLayout.LayoutParams weight() {
        return new LinearLayout.LayoutParams(0, ViewGroup.LayoutParams.WRAP_CONTENT, 1f);
    }

    LinearLayout.LayoutParams margins(LinearLayout.LayoutParams p, int l, int t, int r, int b) {
        p.setMargins(dp(l), dp(t), dp(r), dp(b));
        return p;
    }

    View space(int w, int h) {
        View v = new View(cx);
        v.setLayoutParams(new LinearLayout.LayoutParams(dp(w), dp(h)));
        return v;
    }

    /** The PC sidebar's glyph before each page: a small hollow square. */
    View navSquare() {
        View v = new View(cx);
        GradientDrawable g = new GradientDrawable();
        g.setColor(Color.TRANSPARENT);
        g.setStroke(dp(2), 0xD9FFFFFF);
        v.setBackground(g);
        LinearLayout.LayoutParams p = new LinearLayout.LayoutParams(dp(15), dp(15));
        p.rightMargin = dp(16);
        v.setLayoutParams(p);
        return v;
    }

    View dot(int color, int sizeDp) {
        View v = new View(cx);
        GradientDrawable g = new GradientDrawable();
        g.setShape(GradientDrawable.OVAL);
        g.setColor(color);
        v.setBackground(g);
        LinearLayout.LayoutParams p = new LinearLayout.LayoutParams(dp(sizeDp), dp(sizeDp));
        p.rightMargin = dp(6);
        v.setLayoutParams(p);
        return v;
    }

    static String count(long n) {
        if (n >= 1_000_000) return String.format(java.util.Locale.US, "%.1fM", n / 1e6);
        if (n >= 1_000) return String.format(java.util.Locale.US, "%.1fk", n / 1e3);
        return Long.toString(n);
    }

    static String bytes(long n) {
        if (n < 1_000_000) return ((n + 999) / 1000) + " kB";
        if (n < 1_000_000_000) return String.format(java.util.Locale.US, "%.1f MB", n / 1e6);
        return String.format(java.util.Locale.US, "%.2f GB", n / 1e9);
    }
}
