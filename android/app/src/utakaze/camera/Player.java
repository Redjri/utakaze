package utakaze.camera;

import android.app.Notification;
import android.app.NotificationManager;
import android.app.PendingIntent;
import android.app.Service;
import android.content.Context;
import android.content.Intent;
import android.media.MediaMetadata;
import android.media.session.MediaSession;
import android.media.session.PlaybackState;
import android.os.IBinder;
import android.util.Log;

/**
 * Menjaga lagu dari koleksi tetap berbunyi saat aplikasinya tidak terlihat, dan menampilkan tombolnya
 * di notifikasi serta layar kunci. Suaranya sendiri diputar oleh halaman web.
 */
public class Player extends Service {
    private static final String CHANNEL = "player";
    private static final int NOTE = 7;
    private static final String[] BUTTONS = {"previous", "play", "next"};

    private static boolean on;
    private static String title = "", artist = "";
    private static boolean playing;

    private MediaSession session;

    static boolean isOn() {
        return on;
    }

    static void show(Context context, String title, String artist, boolean playing) {
        Player.title = title;
        Player.artist = artist;
        Player.playing = playing;
        try {
            context.startService(new Intent(context, Player.class));
            on = true;
        } catch (RuntimeException refused) {
            // Android menolak layanan dari latar belakang. Lagunya tetap jalan selama aplikasinya terbuka.
            Log.w("Utakaze", refused);
        }
    }

    static void close(Context context) {
        on = false;
        context.stopService(new Intent(context, Player.class));
    }

    @Override
    public void onCreate() {
        super.onCreate();
        session = new MediaSession(this, "Utakaze");
        session.setFlags(MediaSession.FLAG_HANDLES_MEDIA_BUTTONS | MediaSession.FLAG_HANDLES_TRANSPORT_CONTROLS);
        session.setCallback(new MediaSession.Callback() {
            @Override
            public void onPlay() {
                press("play");
            }

            @Override
            public void onPause() {
                press("pause");
            }

            @Override
            public void onSkipToNext() {
                press("next");
            }

            @Override
            public void onSkipToPrevious() {
                press("previous");
            }
        });
        session.setActive(true);
    }

    private static void press(String button) {
        MainActivity.tell("window.playerButton && playerButton('" + button + "')");
    }

    @Override
    public int onStartCommand(Intent intent, int flags, int id) {
        String button = intent == null ? null : intent.getAction();
        if (button != null) {
            press(button.equals("play") && playing ? "pause" : button);
            return START_NOT_STICKY;
        }
        if (!on && title.isEmpty()) {
            stopSelf();
            return START_NOT_STICKY;
        }
        session.setMetadata(new MediaMetadata.Builder().putString(MediaMetadata.METADATA_KEY_TITLE, title).putString(MediaMetadata.METADATA_KEY_ARTIST, artist).build());
        session.setPlaybackState(new PlaybackState.Builder()
            .setActions(PlaybackState.ACTION_PLAY | PlaybackState.ACTION_PAUSE | PlaybackState.ACTION_PLAY_PAUSE | PlaybackState.ACTION_SKIP_TO_NEXT | PlaybackState.ACTION_SKIP_TO_PREVIOUS)
            .setState(playing ? PlaybackState.STATE_PLAYING : PlaybackState.STATE_PAUSED, PlaybackState.PLAYBACK_POSITION_UNKNOWN, 1).build());
        try {
            startForeground(NOTE, note());
        } catch (RuntimeException refused) {
            Log.w("Utakaze", refused);
        }
        return START_NOT_STICKY;
    }

    private Notification note() {
        Intent home = new Intent(this, MainActivity.class).addFlags(Intent.FLAG_ACTIVITY_SINGLE_TOP);
        Notification.Builder note = new Notification.Builder(this)
            .setSmallIcon(android.R.drawable.ic_media_play)
            .setContentTitle(title)
            .setContentText(artist)
            .setVisibility(Notification.VISIBILITY_PUBLIC)
            .setShowWhen(false)
            .setOngoing(playing)
            .setContentIntent(PendingIntent.getActivity(this, 0, home, PendingIntent.FLAG_IMMUTABLE));
        int[] icons = {android.R.drawable.ic_media_previous, playing ? android.R.drawable.ic_media_pause : android.R.drawable.ic_media_play, android.R.drawable.ic_media_next};
        for (int i = 0; i < BUTTONS.length; i++) {
            PendingIntent press = PendingIntent.getService(this, i + 1, new Intent(this, Player.class).setAction(BUTTONS[i]), PendingIntent.FLAG_IMMUTABLE);
            note.addAction(new Notification.Action.Builder(icons[i], BUTTONS[i], press).build());
        }
        note.setStyle(new Notification.MediaStyle().setMediaSession(session.getSessionToken()).setShowActionsInCompactView(0, 1, 2));
        try {
            // Saluran notifikasi baru ada sejak Android 8, jadi dipanggil lewat namanya
            Class<?> kind = Class.forName("android.app.NotificationChannel");
            Object channel = kind.getConstructor(String.class, CharSequence.class, int.class).newInstance(CHANNEL, "Utakaze", 2);
            NotificationManager.class.getMethod("createNotificationChannel", kind).invoke(getSystemService(NOTIFICATION_SERVICE), channel);
            Notification.Builder.class.getMethod("setChannelId", String.class).invoke(note, CHANNEL);
        } catch (Exception old) {
            Log.w("Utakaze", old);
        }
        return note.build();
    }

    /** Aplikasinya digeser keluar dari daftar aplikasi terbaru. */
    @Override
    public void onTaskRemoved(Intent root) {
        on = false;
        stopSelf();
    }

    @Override
    public void onDestroy() {
        on = false;
        title = "";
        session.release();
        super.onDestroy();
    }

    @Override
    public IBinder onBind(Intent intent) {
        return null;
    }
}
