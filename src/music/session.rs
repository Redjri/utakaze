//! Membaca lagu dari Windows Media Session, yaitu info lagu yang juga tampil di kontrol
//! media Windows. Hanya membaca: tidak login ke Spotify dan tidak mengubah pemutaran.
use super::Session;
use std::{collections::HashMap, thread, time::Duration};
use windows::{
    core::Result,
    Media::Control::{
        GlobalSystemMediaTransportControlsSessionManager as Manager,
        GlobalSystemMediaTransportControlsSessionPlaybackStatus as PlaybackStatus,
    },
    Win32::System::WinRT::{RoInitialize, RO_INIT_MULTITHREADED},
};

struct Media {
    updated_at: i64,
    title: String,
    artist: String,
    album: String,
}

fn read(manager: &Manager, known: &mut HashMap<String, Media>, refresh: bool) -> Result<Vec<Session>> {
    let mut sessions = Vec::new();
    for source in manager.GetSessions()? {
        // Pemutar yang baru saja ditutup menghasilkan kesalahan. Lewati saja.
        let mut one = || -> Result<Session> {
            let app = source.SourceAppUserModelId()?.to_string_lossy();
            let timeline = source.GetTimelineProperties()?;
            let updated_at = timeline.LastUpdatedTime()?.unix_millis();
            // Judul cukup dibaca saat posisi diperbarui atau sesekali
            if refresh || known.get(&app).is_none_or(|media| media.updated_at != updated_at) {
                let media = source.TryGetMediaPropertiesAsync()?.join()?;
                let (title, artist, album) = (media.Title()?.to_string_lossy(), media.Artist()?.to_string_lossy(), media.AlbumTitle()?.to_string_lossy());
                known.insert(app.clone(), Media { updated_at, title, artist, album });
            }
            let media = &known[&app];
            let playback = source.GetPlaybackInfo()?;
            Ok(Session {
                title: media.title.clone(),
                artist: media.artist.clone(),
                album: media.album.clone(),
                playing: playback.PlaybackStatus()? == PlaybackStatus::Playing,
                position: timeline.Position()?.duration as f64 / 1e7,
                duration: timeline.EndTime()?.duration as f64 / 1e7,
                rate: playback.PlaybackRate().and_then(|rate| rate.Value()).unwrap_or(1.0),
                updated_at,
                app,
            })
        };
        if let Ok(session) = one() {
            sessions.push(session);
        }
    }
    Ok(sessions)
}

/// Menjalankan pembaca di thread sendiri. `send` dipanggil hanya jika ada yang berubah.
pub fn watch(send: impl Fn(Vec<Session>) + Send + 'static) {
    thread::spawn(move || {
        unsafe { let _ = RoInitialize(RO_INIT_MULTITHREADED); }
        loop {
            let _ = follow(&send);
            // Media Session tidak tersedia. Coba lagi sebentar lagi.
            send(Vec::new());
            thread::sleep(Duration::from_secs(5));
        }
    });
}

fn follow(send: &impl Fn(Vec<Session>)) -> Result<()> {
    let manager = Manager::RequestAsync()?.join()?;
    let mut known = HashMap::new();
    let mut last = Vec::new();
    for turn in 0u64.. {
        let sessions = read(&manager, &mut known, turn % 2 == 0)?;
        let playing = sessions.iter().any(|session| session.playing);
        if sessions != last {
            send(sessions.clone());
            last = sessions;
        }
        // Saat tidak ada musik, periksa lebih jarang supaya hemat
        thread::sleep(Duration::from_millis(if playing { 250 } else { 500 }));
    }
    Ok(())
}
