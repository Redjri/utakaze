package utakaze.camera;

import android.Manifest;
import android.app.Activity;
import android.content.ActivityNotFoundException;
import android.content.ClipData;
import android.content.Intent;
import android.content.pm.PackageManager;
import android.content.res.Configuration;
import android.net.Uri;
import android.os.Build;
import android.os.Bundle;
import android.util.Log;
import android.util.Rational;
import android.view.View;
import android.view.WindowManager;
import android.webkit.PermissionRequest;
import android.webkit.ValueCallback;
import android.webkit.WebChromeClient;
import android.webkit.WebResourceRequest;
import android.webkit.WebResourceResponse;
import android.webkit.WebSettings;
import android.webkit.WebView;
import android.webkit.WebViewClient;
import java.io.ByteArrayInputStream;
import java.io.File;
import java.io.FileInputStream;
import java.io.IOException;
import java.io.InputStream;
import java.util.ArrayList;
import java.util.List;

/** Jendela aplikasi. Tampilannya halaman web di dalam APK, dan halaman lain tidak pernah dibuka. */
public class MainActivity extends Activity {
    /** Alamat khusus milik Android untuk berkas di dalam aplikasi. Tidak pernah lewat internet. */
    private static final String HOME = "https://appassets.androidplatform.net/";
    private static final int ASK_MEDIA = 1, PICK = 2, MOST = 9;

    private static MainActivity now;

    private WebView web;
    private PermissionRequest waiting;
    private ValueCallback<Uri[]> picking;
    /** Bentuk gambar kameranya, dan apakah ikut melayang setiap pengguna pindah aplikasi. */
    private Rational shape = new Rational(9, 16);
    private boolean follow;

    @Override
    protected void onCreate(Bundle state) {
        super.onCreate(state);
        now = this;
        getWindow().addFlags(WindowManager.LayoutParams.FLAG_KEEP_SCREEN_ON);
        web = new WebView(this);
        web.setBackgroundColor(0xff10171b);
        web.setOverScrollMode(WebView.OVER_SCROLL_NEVER);
        setContentView(web);

        WebSettings settings = web.getSettings();
        settings.setJavaScriptEnabled(true);
        settings.setDomStorageEnabled(true);
        settings.setMediaPlaybackRequiresUserGesture(false);
        settings.setAllowFileAccess(false);
        // Diperlukan untuk membaca foto yang dipilih dari galeri. Tidak ada halaman luar yang pernah dibuka di sini.
        settings.setAllowContentAccess(true);
        settings.setTextZoom(100);
        web.addJavascriptInterface(new Phone(this, web), "Android");
        web.setWebViewClient(new Files());
        web.setWebChromeClient(new WebChromeClient() {
            @Override
            public void onPermissionRequest(final PermissionRequest request) {
                runOnUiThread(new Runnable() {
                    @Override
                    public void run() {
                        ask(request);
                    }
                });
            }

            @Override
            public boolean onShowFileChooser(WebView view, ValueCallback<Uri[]> answer, FileChooserParams params) {
                boolean photos = false;
                for (String kind : params.getAcceptTypes()) {
                    photos |= kind.startsWith("image");
                }
                pick(answer, params.getMode() == FileChooserParams.MODE_OPEN_MULTIPLE, photos);
                return true;
            }

            @Override
            public void onPermissionRequestCanceled(PermissionRequest request) {
                waiting = null;
            }
        });
        onConfigurationChanged(getResources().getConfiguration());
        web.loadUrl(HOME + "index.html");
    }

    /** Saat mendatar layarnya pendek, jadi jam dan baterainya disembunyikan supaya gambarnya lebih besar. */
    @Override
    public void onConfigurationChanged(Configuration now) {
        super.onConfigurationChanged(now);
        boolean wide = now.orientation == Configuration.ORIENTATION_LANDSCAPE;
        getWindow().getDecorView().setSystemUiVisibility(wide ? View.SYSTEM_UI_FLAG_FULLSCREEN | View.SYSTEM_UI_FLAG_IMMERSIVE_STICKY : 0);
    }

    /** Menjalankan sebuah perintah di halaman, kalau aplikasinya sedang terbuka. */
    static void tell(String script) {
        if (now != null) {
            now.web.evaluateJavascript(script, null);
        }
    }

    /** Halaman meminta kamera atau mikrofon: tanyakan ke pengguna kalau belum pernah diizinkan. */
    private void ask(PermissionRequest request) {
        List<String> missing = new ArrayList<String>();
        for (String resource : request.getResources()) {
            String name = permission(resource);
            if (name != null && checkSelfPermission(name) != PackageManager.PERMISSION_GRANTED) {
                missing.add(name);
            }
        }
        if (missing.isEmpty()) {
            answer(request);
        } else {
            waiting = request;
            requestPermissions(missing.toArray(new String[0]), ASK_MEDIA);
        }
    }

    // ---------- Jendela kecil di atas aplikasi lain (gambar dalam gambar) ----------
    // Pustaka yang dipakai menyusun lebih tua dari fitur ini, jadi dipanggil lewat namanya.

    static boolean canFloat() {
        return now != null && now.getPackageManager().hasSystemFeature("android.software.picture_in_picture");
    }

    void setShape(int width, int height, boolean always) {
        // Android hanya menerima bentuk dari 1:2,39 sampai 2,39:1
        shape = width > height * 2.3 ? new Rational(23, 10) : height > width * 2.3 ? new Rational(10, 23) : new Rational(width, height);
        follow = always;
        if (isFloating()) {
            try {
                Object params = shapeParams();
                Activity.class.getMethod("setPictureInPictureParams", params.getClass()).invoke(this, params);
            } catch (Exception old) {
                Log.w("Utakaze", old);
            }
        }
    }

    boolean enterFloat() {
        try {
            Object params = shapeParams();
            return (Boolean) Activity.class.getMethod("enterPictureInPictureMode", params.getClass()).invoke(this, params);
        } catch (Exception refused) {
            // Dimatikan pengguna di pengaturan, atau HP-nya tidak mendukung
            Log.w("Utakaze", refused);
            return false;
        }
    }

    private Object shapeParams() throws Exception {
        Class<?> kind = Class.forName("android.app.PictureInPictureParams$Builder");
        Object builder = kind.newInstance();
        kind.getMethod("setAspectRatio", Rational.class).invoke(builder, shape);
        return kind.getMethod("build").invoke(builder);
    }

    private boolean isFloating() {
        try {
            return (Boolean) Activity.class.getMethod("isInPictureInPictureMode").invoke(this);
        } catch (Exception old) {
            return false;
        }
    }

    /** Dipanggil Android 8 ke atas. */
    public void onPictureInPictureModeChanged(boolean small) {
        tell("window.floating && floating(" + small + ")");
    }

    /** Pengguna menekan tombol beranda atau pindah aplikasi. */
    @Override
    protected void onUserLeaveHint() {
        super.onUserLeaveHint();
        if (follow && waiting == null && canFloat()) {
            enterFloat();
        }
    }

    /** Membuka galeri atau pengaturan dari sini bukan pindah aplikasi. */
    @Override
    public void startActivityForResult(Intent intent, int code, Bundle options) {
        super.startActivityForResult(intent.addFlags(Intent.FLAG_ACTIVITY_NO_USER_ACTION), code, options);
    }

    /** Membuka galeri untuk mode edit, atau pemilih berkas untuk lagu. Hanya yang dipilih yang bisa dibaca. */
    private void pick(ValueCallback<Uri[]> answer, boolean many, boolean photos) {
        if (picking != null) {
            picking.onReceiveValue(null);
        }
        picking = answer;
        Intent files = new Intent(Intent.ACTION_GET_CONTENT).addCategory(Intent.CATEGORY_OPENABLE).setType("*/*").putExtra(Intent.EXTRA_ALLOW_MULTIPLE, many);
        if (photos) {
            files.putExtra(Intent.EXTRA_MIME_TYPES, new String[] {"image/*", "video/*"});
        }
        try {
            if (photos && Build.VERSION.SDK_INT >= 33) {
                // Pemilih foto bawaan Android 13 ke atas
                Intent gallery = new Intent("android.provider.action.PICK_IMAGES");
                if (many) {
                    gallery.putExtra("android.provider.extra.PICK_IMAGES_MAX", MOST);
                }
                try {
                    startActivityForResult(gallery, PICK);
                    return;
                } catch (ActivityNotFoundException missing) {
                    // HP ini tidak punya, pakai pemilih berkas biasa
                }
            }
            startActivityForResult(files, PICK);
        } catch (ActivityNotFoundException missing) {
            picking.onReceiveValue(null);
            picking = null;
        }
    }

    @Override
    protected void onActivityResult(int code, int result, Intent data) {
        super.onActivityResult(code, result, data);
        if (code != PICK || picking == null) {
            return;
        }
        List<Uri> chosen = new ArrayList<Uri>();
        if (result == RESULT_OK && data != null) {
            ClipData many = data.getClipData();
            for (int i = 0; many != null && i < many.getItemCount(); i++) {
                chosen.add(many.getItemAt(i).getUri());
            }
            if (chosen.isEmpty() && data.getData() != null) {
                chosen.add(data.getData());
            }
        }
        picking.onReceiveValue(chosen.isEmpty() ? null : chosen.toArray(new Uri[0]));
        picking = null;
    }

    private static String permission(String resource) {
        if (PermissionRequest.RESOURCE_VIDEO_CAPTURE.equals(resource)) {
            return Manifest.permission.CAMERA;
        }
        return PermissionRequest.RESOURCE_AUDIO_CAPTURE.equals(resource) ? Manifest.permission.RECORD_AUDIO : null;
    }

    private void answer(PermissionRequest request) {
        List<String> allowed = new ArrayList<String>();
        for (String resource : request.getResources()) {
            String name = permission(resource);
            if (name != null && checkSelfPermission(name) == PackageManager.PERMISSION_GRANTED) {
                allowed.add(resource);
            }
        }
        if (allowed.isEmpty()) {
            request.deny();
        } else {
            request.grant(allowed.toArray(new String[0]));
        }
    }

    @Override
    public void onRequestPermissionsResult(int code, String[] names, int[] results) {
        if (code == ASK_MEDIA && waiting != null) {
            answer(waiting);
            waiting = null;
        }
    }

    @Override
    public void onBackPressed() {
        web.evaluateJavascript("window.goBack ? goBack() : false", new ValueCallback<String>() {
            @Override
            public void onReceiveValue(String handled) {
                if (!"true".equals(handled)) {
                    // Lagu dari koleksi tetap berjalan di belakang
                    if (Player.isOn()) {
                        moveTaskToBack(true);
                    } else {
                        finish();
                    }
                }
            }
        });
    }

    @Override
    protected void onPause() {
        super.onPause();
        // Jendela izin juga menjeda aplikasi. Kameranya jangan ditutup, karena justru sedang diminta.
        // Jendela kecil di atas aplikasi lain juga tetap berjalan.
        if (waiting == null && !isFloating() && !Player.isOn()) {
            web.onPause();
        }
    }

    @Override
    protected void onStop() {
        super.onStop();
        if (!Player.isOn()) {
            web.onPause();
        }
    }

    @Override
    protected void onResume() {
        super.onResume();
        web.onResume();
    }

    @Override
    protected void onDestroy() {
        if (now == this) {
            now = null;
        }
        Player.close(this);
        web.destroy();
        super.onDestroy();
    }

    /** Menjawab permintaan halaman dari berkas di dalam APK, atau font bawaan HP. */
    private class Files extends WebViewClient {
        @Override
        public boolean shouldOverrideUrlLoading(WebView view, String url) {
            return !url.startsWith(HOME);
        }

        @Override
        public WebResourceResponse shouldInterceptRequest(WebView view, WebResourceRequest request) {
            String url = request.getUrl().toString();
            if (url.startsWith("blob:") || url.startsWith("data:")) {
                return null;
            }
            if (url.startsWith(HOME)) {
                try {
                    String path = request.getUrl().getPath().substring(1);
                    InputStream data = path.startsWith("font/") ? font(path.substring(5)) : getAssets().open("www/" + path);
                    if (data != null) {
                        return new WebResourceResponse(kind(path), path.endsWith(".js") || path.endsWith(".html") || path.endsWith(".css") ? "utf-8" : null, data);
                    }
                } catch (IOException missing) {
                    // Dijawab 404 di bawah
                }
            }
            return new WebResourceResponse("text/plain", "utf-8", 404, "Not Found", null, new ByteArrayInputStream(new byte[0]));
        }
    }

    private static String kind(String path) {
        if (path.endsWith(".html")) return "text/html";
        if (path.endsWith(".js")) return "text/javascript";
        if (path.endsWith(".css")) return "text/css";
        if (path.endsWith(".wasm")) return "application/wasm";
        return "application/octet-stream";
    }

    /** Font bawaan HP untuk huruf yang tidak ada di font Utakaze: "latin", "cjk", atau kode hurufnya. */
    private static InputStream font(String name) throws IOException {
        String[] starts;
        if (name.equals("latin")) {
            starts = new String[] {"Roboto-Regular", "RobotoStatic-Regular", "NotoSans-Regular", "DroidSans"};
        } else if (name.equals("cjk")) {
            starts = new String[] {"NotoSansCJK", "NotoSerifCJK", "SECCJK", "DroidSansFallback"};
        } else {
            int letter = Integer.parseInt(name);
            starts = letter < 0x600 ? new String[] {"NotoSansHebrew", "NotoSansArmenian"}
                : letter < 0x780 ? new String[] {"NotoNaskhArabic-Regular", "NotoNaskhArabic", "NotoSansArabic"}
                : letter >= 0x900 && letter < 0x980 ? new String[] {"NotoSansDevanagari"}
                : letter >= 0x980 && letter < 0xa00 ? new String[] {"NotoSansBengali"}
                : letter >= 0xb80 && letter < 0xc00 ? new String[] {"NotoSansTamil"}
                : letter >= 0xe00 && letter < 0xe80 ? new String[] {"NotoSansThai"}
                : new String[] {"NotoSansSymbols"};
        }
        String[] all = new File("/system/fonts").list();
        for (String start : starts) {
            for (String file : all == null ? new String[0] : all) {
                if (file.startsWith(start)) {
                    return new FileInputStream(new File("/system/fonts", file));
                }
            }
        }
        return null;
    }
}
