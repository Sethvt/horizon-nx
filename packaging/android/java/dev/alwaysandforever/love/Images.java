package dev.alwaysandforever.love;

import android.app.Activity;
import android.graphics.Bitmap;
import android.graphics.BitmapFactory;
import android.graphics.Canvas;
import android.graphics.Rect;
import android.util.LruCache;
import android.widget.ImageView;

import java.io.File;
import java.io.FileOutputStream;
import java.util.concurrent.ExecutorService;
import java.util.concurrent.Executors;

/** Icons from Modrinth and the registry, and players' faces from Ely.by's skins, off the UI thread. */
final class Images {
    private final Activity activity;
    private final File cacheDir;
    private final LruCache<String, Bitmap> memory = new LruCache<String, Bitmap>(12 * 1024 * 1024) {
        @Override
        protected int sizeOf(String key, Bitmap value) {
            return value.getByteCount();
        }
    };
    private final ExecutorService pool = Executors.newFixedThreadPool(4);

    Images(Activity activity) {
        this.activity = activity;
        this.cacheDir = new File(activity.getCacheDir(), "faces");
    }

    /** Loads `url` into `view` at about `px` square, unless the view was reused meanwhile. */
    void icon(final ImageView view, final String url, final int px) {
        view.setTag(url);
        if (url == null) return;
        Bitmap hit = memory.get(url);
        if (hit != null) {
            view.setImageBitmap(hit);
            return;
        }
        pool.execute(() -> {
            try {
                byte[] bytes = Net.getBytes(url, 4 * 1024 * 1024);
                BitmapFactory.Options bounds = new BitmapFactory.Options();
                bounds.inJustDecodeBounds = true;
                BitmapFactory.decodeByteArray(bytes, 0, bytes.length, bounds);
                BitmapFactory.Options o = new BitmapFactory.Options();
                o.inSampleSize = 1;
                while (bounds.outWidth / (o.inSampleSize * 2) >= px && bounds.outHeight / (o.inSampleSize * 2) >= px) {
                    o.inSampleSize *= 2;
                }
                final Bitmap b = BitmapFactory.decodeByteArray(bytes, 0, bytes.length, o);
                if (b == null) return;
                memory.put(url, b);
                activity.runOnUiThread(() -> {
                    if (url.equals(view.getTag())) view.setImageBitmap(b);
                });
            } catch (Exception ignored) {
            }
        });
    }

    /** The player's face (the skin's head with its hat layer), crisp, as the PC card draws it. */
    void face(final ImageView view, final String name, final int px) {
        final String key = "face:" + name;
        view.setTag(key);
        Bitmap hit = memory.get(key);
        if (hit != null) {
            view.setImageBitmap(hit);
            return;
        }
        pool.execute(() -> {
            File cached = new File(cacheDir, name.replaceAll("[^A-Za-z0-9_]", "_") + ".png");
            Bitmap skin = null;
            try {
                byte[] bytes = Net.getBytes("https://skinsystem.ely.by/skins/" + Net.encode(name) + ".png", 1024 * 1024);
                skin = BitmapFactory.decodeByteArray(bytes, 0, bytes.length);
                if (skin != null) {
                    cacheDir.mkdirs();
                    try (FileOutputStream out = new FileOutputStream(cached)) {
                        out.write(bytes);
                    }
                }
            } catch (Exception e) {
                if (cached.isFile()) skin = BitmapFactory.decodeFile(cached.getAbsolutePath());
            }
            if (skin == null || skin.getWidth() < 64) return;
            int unit = skin.getWidth() / 64;
            Bitmap face = Bitmap.createBitmap(px, px, Bitmap.Config.ARGB_8888);
            Canvas c = new Canvas(face);
            android.graphics.Paint paint = new android.graphics.Paint();
            paint.setFilterBitmap(false);
            Rect dst = new Rect(0, 0, px, px);
            c.drawBitmap(skin, new Rect(8 * unit, 8 * unit, 16 * unit, 16 * unit), dst, paint);
            c.drawBitmap(skin, new Rect(40 * unit, 8 * unit, 48 * unit, 16 * unit), dst, paint);
            memory.put(key, face);
            final Bitmap done = face;
            activity.runOnUiThread(() -> {
                if (key.equals(view.getTag())) view.setImageBitmap(done);
            });
        });
    }
}
