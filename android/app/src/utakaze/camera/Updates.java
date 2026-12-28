package utakaze.camera;

import android.app.Activity;
import android.app.PendingIntent;
import android.content.BroadcastReceiver;
import android.content.Context;
import android.content.Intent;
import android.content.pm.PackageInstaller;
import android.os.Build;
import android.util.Log;
import java.io.File;
import java.io.FileInputStream;
import java.io.FileOutputStream;
import java.io.IOException;
import java.io.InputStream;
import java.io.OutputStream;
import java.net.HttpURLConnection;
import java.net.URL;
import java.security.MessageDigest;
import java.security.NoSuchAlgorithmException;

/**
 * Mengunduh dan memasang versi baru dari halaman Releases. Sidik jarinya diperiksa dulu, dan Android
 * sendiri menolak APK yang tidak ditandatangani dengan kunci Utakaze.
 */
public class Updates extends BroadcastReceiver {
    static final String LATEST = "https://api.github.com/repos/Redjri/utakaze/releases/latest";
    private static final String HOME = "https://github.com/Redjri/utakaze/releases/download/";
    private static final String TAG = "Utakaze";
    private static final long LIMIT = 200L << 20;
    /** PendingIntent.FLAG_MUTABLE di Android 12 ke atas: Android perlu menambahkan jawabannya. */
    private static final int MUTABLE = 1 << 25;

    static File file(Context context) {
        return new File(context.getCacheDir(), "baru.apk");
    }

    static boolean download(Context context, String url, long size, String digest) {
        if (!url.startsWith(HOME) || url.contains("..") || size <= 0 || size > LIMIT) {
            return false;
        }
        File file = file(context);
        HttpURLConnection connection = null;
        try {
            MessageDigest print = MessageDigest.getInstance("SHA-256");
            connection = (HttpURLConnection) new URL(url).openConnection();
            connection.setConnectTimeout(15000);
            connection.setReadTimeout(30000);
            connection.setRequestProperty("User-Agent", "Utakaze Camera for Android");
            if (connection.getResponseCode() != 200) {
                return false;
            }
            long total = 0;
            InputStream in = connection.getInputStream();
            OutputStream out = new FileOutputStream(file);
            try {
                byte[] part = new byte[65536];
                for (int n; (n = in.read(part)) > 0 && total <= size;) {
                    out.write(part, 0, n);
                    print.update(part, 0, n);
                    total += n;
                }
            } finally {
                out.close();
                in.close();
            }
            StringBuilder found = new StringBuilder("sha256:");
            for (byte b : print.digest()) {
                found.append(String.format("%02x", b));
            }
            if (total == size && found.toString().equalsIgnoreCase(digest)) {
                return true;
            }
        } catch (IOException | NoSuchAlgorithmException failed) {
            Log.w(TAG, "Versi baru tidak bisa diunduh", failed);
        } finally {
            if (connection != null) {
                connection.disconnect();
            }
        }
        file.delete();
        return false;
    }

    static boolean install(Activity activity) {
        try {
            File file = file(activity);
            PackageInstaller installer = activity.getPackageManager().getPackageInstaller();
            PackageInstaller.SessionParams params = new PackageInstaller.SessionParams(PackageInstaller.SessionParams.MODE_FULL_INSTALL);
            params.setAppPackageName(activity.getPackageName());
            if (Build.VERSION.SDK_INT >= 31) {
                try {
                    // USER_ACTION_NOT_REQUIRED. Hanya berlaku kalau versi yang sekarang dipasang oleh Utakaze sendiri.
                    PackageInstaller.SessionParams.class.getMethod("setRequireUserAction", int.class).invoke(params, 2);
                } catch (ReflectiveOperationException old) {
                    Log.i(TAG, "Android akan bertanya dulu");
                }
            }
            int id = installer.createSession(params);
            PackageInstaller.Session session = installer.openSession(id);
            try {
                InputStream in = new FileInputStream(file);
                OutputStream out = session.openWrite("utakaze", 0, file.length());
                try {
                    byte[] part = new byte[65536];
                    for (int n; (n = in.read(part)) > 0;) {
                        out.write(part, 0, n);
                    }
                    session.fsync(out);
                } finally {
                    out.close();
                    in.close();
                }
                int flags = PendingIntent.FLAG_UPDATE_CURRENT | (Build.VERSION.SDK_INT >= 31 ? MUTABLE : 0);
                session.commit(PendingIntent.getBroadcast(activity, id, new Intent(activity, Updates.class), flags).getIntentSender());
            } finally {
                session.close();
            }
            return true;
        } catch (IOException | RuntimeException failed) {
            Log.w(TAG, "Versi baru tidak bisa dipasang", failed);
            return false;
        }
    }

    /** Jawaban dari pemasang Android. */
    @Override
    public void onReceive(Context context, Intent answer) {
        int status = answer.getIntExtra(PackageInstaller.EXTRA_STATUS, PackageInstaller.STATUS_FAILURE);
        if (status == PackageInstaller.STATUS_PENDING_USER_ACTION) {
            Intent question = answer.getParcelableExtra(Intent.EXTRA_INTENT);
            if (question != null) {
                context.startActivity(question.addFlags(Intent.FLAG_ACTIVITY_NEW_TASK));
            }
        } else if (status != PackageInstaller.STATUS_SUCCESS) {
            Log.w(TAG, "Pemasangan gagal: " + answer.getStringExtra(PackageInstaller.EXTRA_STATUS_MESSAGE));
            MainActivity.tell("updateFailed(" + (status == PackageInstaller.STATUS_FAILURE_ABORTED) + ")");
        }
    }
}
