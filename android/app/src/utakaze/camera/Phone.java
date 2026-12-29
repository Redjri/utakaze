package utakaze.camera;

import android.Manifest;
import android.app.Activity;
import android.content.ComponentName;
import android.content.ContentValues;
import android.content.Context;
import android.content.Intent;
import android.content.pm.ActivityInfo;
import android.content.pm.PackageManager;
import android.media.MediaActionSound;
import android.media.MediaMetadata;
import android.media.MediaScannerConnection;
import android.media.session.MediaController;
import android.media.session.MediaSessionManager;
import android.media.session.PlaybackState;
import android.net.Uri;
import android.os.Build;
import android.os.Environment;
import android.os.SystemClock;
import android.provider.MediaStore;
import android.provider.Settings;
import android.util.Base64;
import android.util.Log;
import android.webkit.JavascriptInterface;
import android.webkit.WebView;
import java.io.ByteArrayOutputStream;
import java.io.File;
import java.io.FileOutputStream;
import java.io.IOException;
import java.io.InputStream;
import java.io.OutputStream;
import java.net.HttpURLConnection;
import java.net.URL;
import java.util.HashMap;
import java.util.Locale;
import java.util.Map;
import java.util.concurrent.Callable;
import java.util.concurrent.ExecutorService;
import java.util.concurrent.Executors;
import java.util.concurrent.FutureTask;
import java.util.concurrent.TimeUnit;
import org.json.JSONArray;
import org.json.JSONException;
import org.json.JSONObject;

/** Yang tidak bisa dilakukan halaman web sendiri: membaca lagu, menyimpan ke Galeri, dan mengambil lirik. */
public class Phone {
    private static final String FOLDER = "Utakaze";
    private static final String LATEST = "latest";
    /** Nama kolom Android 10 ke atas. Ditulis di sini karena pustaka yang dipakai menyusun lebih tua. */
    private static final String RELATIVE_PATH = "relative_path", IS_PENDING = "is_pending";

    private static class Saving {
        OutputStream out;
        Uri uri;
        File file;
        String type;
    }

    private final Activity activity;
    private final WebView web;
    private final Map<Integer, Saving> savings = new HashMap<Integer, Saving>();
    private final ExecutorService workers = Executors.newFixedThreadPool(4);
    private final MediaActionSound sounds = new MediaActionSound();
    private int count;
    private volatile Uri last;
    private volatile String lastType;

    Phone(Activity activity, WebView web) {
        this.activity = activity;
        this.web = web;
        sounds.load(MediaActionSound.SHUTTER_CLICK);
    }

    @JavascriptInterface
    public String language() {
        return Locale.getDefault().getLanguage();
    }

    @JavascriptInterface
    public void click() {
        sounds.play(MediaActionSound.SHUTTER_CLICK);
    }

    @JavascriptInterface
    public boolean canFloat() {
        return MainActivity.canFloat();
    }

    /** Bentuk gambar kamera, dan apakah ikut melayang setiap pindah aplikasi. */
    @JavascriptInterface
    public void shape(final int width, final int height, final boolean always) {
        activity.runOnUiThread(new Runnable() {
            @Override
            public void run() {
                ((MainActivity) activity).setShape(width, height, always);
            }
        });
    }

    /** Menjadi jendela kecil di atas aplikasi lain. Salah kalau tidak diizinkan. */
    @JavascriptInterface
    public boolean shrink() {
        FutureTask<Boolean> task = new FutureTask<Boolean>(new Callable<Boolean>() {
            @Override
            public Boolean call() {
                return ((MainActivity) activity).enterFloat();
            }
        });
        activity.runOnUiThread(task);
        try {
            return task.get(2, TimeUnit.SECONDS);
        } catch (Exception slow) {
            return false;
        }
    }

    /** Arah layar: "auto" mengikuti HP, "tall" tegak, "wide" mendatar, "hold" tetap seperti sekarang. */
    @JavascriptInterface
    public void turn(String way) {
        final int mode = way.equals("tall") ? ActivityInfo.SCREEN_ORIENTATION_PORTRAIT
            : way.equals("wide") ? ActivityInfo.SCREEN_ORIENTATION_SENSOR_LANDSCAPE
            : way.equals("hold") ? ActivityInfo.SCREEN_ORIENTATION_LOCKED
            : ActivityInfo.SCREEN_ORIENTATION_FULL_SENSOR;
        activity.runOnUiThread(new Runnable() {
            @Override
            public void run() {
                activity.setRequestedOrientation(mode);
            }
        });
    }

    // ---------- Lagu ----------

    /** Lagu dari koleksi sedang diputar halaman ini. Judul kosong = pemutarnya ditutup. */
    @JavascriptInterface
    public void playing(final String title, final String artist, final boolean on) {
        activity.runOnUiThread(new Runnable() {
            @Override
            public void run() {
                if (title.isEmpty()) {
                    Player.close(activity);
                } else {
                    Player.show(activity, title, artist, on);
                }
            }
        });
    }

    private ComponentName access() {
        return new ComponentName(activity, MusicAccess.class);
    }

    private boolean isAllowed() {
        String all = Settings.Secure.getString(activity.getContentResolver(), "enabled_notification_listeners");
        if (all != null) {
            for (String name : all.split(":")) {
                if (access().equals(ComponentName.unflattenFromString(name))) {
                    return true;
                }
            }
        }
        return false;
    }

    /** Lagu di setiap pemutar yang sedang aktif. Yang dibaca hanya judul, artis, album, dan posisinya. */
    @JavascriptInterface
    public String music() throws JSONException {
        JSONObject answer = new JSONObject();
        JSONArray sessions = new JSONArray();
        answer.put("allowed", isAllowed());
        answer.put("sessions", sessions);
        if (!isAllowed()) {
            return answer.toString();
        }
        try {
            MediaSessionManager manager = (MediaSessionManager) activity.getSystemService(Context.MEDIA_SESSION_SERVICE);
            for (MediaController player : manager.getActiveSessions(access())) {
                MediaMetadata song = player.getMetadata();
                PlaybackState state = player.getPlaybackState();
                if (song == null || state == null) {
                    continue;
                }
                boolean playing = state.getState() == PlaybackState.STATE_PLAYING;
                double position = state.getPosition();
                if (playing && state.getLastPositionUpdateTime() > 0) {
                    position += (SystemClock.elapsedRealtime() - state.getLastPositionUpdateTime()) * (double) state.getPlaybackSpeed();
                }
                String title = text(song, MediaMetadata.METADATA_KEY_TITLE, MediaMetadata.METADATA_KEY_DISPLAY_TITLE);
                JSONObject one = new JSONObject();
                one.put("app", player.getPackageName());
                one.put("title", title);
                one.put("artist", text(song, MediaMetadata.METADATA_KEY_ARTIST, MediaMetadata.METADATA_KEY_ALBUM_ARTIST));
                one.put("album", text(song, MediaMetadata.METADATA_KEY_ALBUM, MediaMetadata.METADATA_KEY_ALBUM));
                one.put("duration", Math.max(0, song.getLong(MediaMetadata.METADATA_KEY_DURATION)) / 1000.0);
                one.put("position", Math.max(0, position) / 1000.0);
                one.put("playing", playing);
                sessions.put(one);
            }
        } catch (SecurityException notYet) {
            answer.put("allowed", false); // Izinnya baru saja dicabut
        }
        return answer.toString();
    }

    private static String text(MediaMetadata song, String key, String other) {
        CharSequence found = song.getText(key);
        if (found == null || found.length() == 0) {
            found = song.getText(other);
        }
        return found == null ? "" : found.toString();
    }

    @JavascriptInterface
    public void allowMusic() {
        Intent direct = new Intent("android.settings.NOTIFICATION_LISTENER_DETAIL_SETTINGS")
            .putExtra("android.provider.extra.NOTIFICATION_LISTENER_COMPONENT_NAME", access().flattenToString());
        if (Build.VERSION.SDK_INT < 30 || !open(direct)) {
            open(new Intent("android.settings.ACTION_NOTIFICATION_LISTENER_SETTINGS"));
        }
    }

    @JavascriptInterface
    public void appInfo() {
        open(new Intent(Settings.ACTION_APPLICATION_DETAILS_SETTINGS, Uri.parse("package:" + activity.getPackageName())));
    }

    private boolean open(Intent intent) {
        try {
            activity.startActivity(intent);
            return true;
        } catch (RuntimeException missing) {
            return false; // Tidak ada aplikasi yang bisa membukanya
        }
    }

    // ---------- Lirik ----------

    /** Hanya boleh ke LRCLIB, atau "latest" untuk versi terbaru Utakaze di GitHub. Jawabannya dikirim ke fungsi `answer` di halaman. Kode 0 = gagal. */
    @JavascriptInterface
    public void fetch(final int id, final String path) {
        workers.execute(new Runnable() {
            @Override
            public void run() {
                int code = 0;
                String body = "";
                HttpURLConnection connection = null;
                try {
                    if (!path.startsWith("/api/") && !path.equals(LATEST)) {
                        throw new IOException(path);
                    }
                    connection = (HttpURLConnection) new URL(path.equals(LATEST) ? Updates.LATEST : "https://lrclib.net" + path).openConnection();
                    connection.setConnectTimeout(10000);
                    connection.setReadTimeout(20000);
                    connection.setRequestProperty("User-Agent", "Utakaze Camera for Android");
                    int status = connection.getResponseCode();
                    InputStream in = status < 400 ? connection.getInputStream() : connection.getErrorStream();
                    body = in == null ? "" : read(in);
                    code = status;
                } catch (IOException failed) {
                    Log.w(FOLDER, "Lirik tidak bisa diambil", failed);
                } finally {
                    if (connection != null) {
                        connection.disconnect();
                    }
                }
                answer(id, code, body);
            }
        });
    }

    private void answer(int id, int code, String body) {
        final String call = "answer(" + id + "," + code + "," + JSONObject.quote(body) + ")";
        activity.runOnUiThread(new Runnable() {
            @Override
            public void run() {
                web.evaluateJavascript(call, null);
            }
        });
    }

    // ---------- Pembaruan ----------

    @JavascriptInterface
    public String version() throws PackageManager.NameNotFoundException {
        return activity.getPackageManager().getPackageInfo(activity.getPackageName(), 0).versionName;
    }

    /** Mengunduh versi baru ke tempat sementara. Kode 200 = sudah siap dipasang. */
    @JavascriptInterface
    public void download(final int id, final String url, final double size, final String digest) {
        workers.execute(new Runnable() {
            @Override
            public void run() {
                answer(id, Updates.download(activity, url, (long) size, digest) ? 200 : 0, "");
            }
        });
    }

    @JavascriptInterface
    public boolean install() {
        return Updates.install(activity);
    }

    private static String read(InputStream in) throws IOException {
        ByteArrayOutputStream all = new ByteArrayOutputStream();
        byte[] part = new byte[16384];
        for (int n; (n = in.read(part)) > 0;) {
            all.write(part, 0, n);
        }
        in.close();
        return all.toString("UTF-8");
    }

    // ---------- Menyimpan ke Galeri ----------

    /** Membuat berkas baru di DCIM/Utakaze. Hasilnya nomornya, atau 0 kalau gagal. */
    @JavascriptInterface
    public synchronized int open(String name, String type) {
        Saving saving = new Saving();
        saving.type = type;
        try {
            if (Build.VERSION.SDK_INT >= 29) {
                ContentValues values = new ContentValues();
                values.put(MediaStore.MediaColumns.DISPLAY_NAME, name);
                values.put(MediaStore.MediaColumns.MIME_TYPE, type);
                values.put(RELATIVE_PATH, Environment.DIRECTORY_DCIM + "/" + FOLDER);
                values.put(IS_PENDING, 1); // Belum tampil di Galeri sampai selesai
                Uri table = type.startsWith("video") ? MediaStore.Video.Media.EXTERNAL_CONTENT_URI : MediaStore.Images.Media.EXTERNAL_CONTENT_URI;
                saving.uri = activity.getContentResolver().insert(table, values);
                saving.out = saving.uri == null ? null : activity.getContentResolver().openOutputStream(saving.uri);
            } else {
                if (activity.checkSelfPermission(Manifest.permission.WRITE_EXTERNAL_STORAGE) != PackageManager.PERMISSION_GRANTED) {
                    activity.runOnUiThread(new Runnable() {
                        @Override
                        public void run() {
                            activity.requestPermissions(new String[] {Manifest.permission.WRITE_EXTERNAL_STORAGE}, 2);
                        }
                    });
                    return 0;
                }
                File folder = new File(Environment.getExternalStoragePublicDirectory(Environment.DIRECTORY_DCIM), FOLDER);
                folder.mkdirs();
                saving.file = new File(folder, name);
                saving.out = new FileOutputStream(saving.file);
            }
        } catch (IOException | RuntimeException failed) {
            Log.w(FOLDER, "Berkas tidak bisa dibuat", failed);
        }
        if (saving.out == null) {
            return 0;
        }
        savings.put(++count, saving);
        return count;
    }

    @JavascriptInterface
    public synchronized boolean write(int id, String base64) {
        Saving saving = savings.get(id);
        try {
            if (saving == null) {
                return false;
            }
            saving.out.write(Base64.decode(base64, Base64.DEFAULT));
            return true;
        } catch (IOException full) {
            Log.w(FOLDER, "Berkas tidak bisa ditulis", full);
            return false;
        }
    }

    /** Menyelesaikan berkasnya. Berkas yang gagal dihapus lagi. */
    @JavascriptInterface
    public synchronized boolean close(int id, boolean good) {
        Saving saving = savings.remove(id);
        if (saving == null) {
            return false;
        }
        try {
            saving.out.close();
        } catch (IOException full) {
            good = false;
        }
        if (saving.uri != null) {
            if (good) {
                ContentValues values = new ContentValues();
                values.put(IS_PENDING, 0);
                activity.getContentResolver().update(saving.uri, values, null, null);
                last = saving.uri;
                lastType = saving.type;
            } else {
                activity.getContentResolver().delete(saving.uri, null, null);
            }
        } else if (good) {
            final String type = saving.type;
            MediaScannerConnection.scanFile(activity, new String[] {saving.file.getPath()}, new String[] {type}, new MediaScannerConnection.OnScanCompletedListener() {
                @Override
                public void onScanCompleted(String path, Uri uri) {
                    last = uri;
                    lastType = type;
                }
            });
        } else {
            saving.file.delete();
        }
        return good;
    }

    /** Membuka hasil terakhir, atau aplikasi Galeri kalau belum ada. */
    @JavascriptInterface
    public void gallery() {
        if (last == null || !open(new Intent(Intent.ACTION_VIEW).setDataAndType(last, lastType).addFlags(Intent.FLAG_GRANT_READ_URI_PERMISSION))) {
            open(Intent.makeMainSelectorActivity(Intent.ACTION_MAIN, Intent.CATEGORY_APP_GALLERY));
        }
    }
}
