//! Memutar berkas musik milik pengguna, memakai pemutar bawaan Windows (Media Foundation).
use std::{sync::mpsc::{channel, RecvTimeoutError, Sender}, thread, time::{Duration, Instant}};
use windows::{
    core::{s, w, Error, Result, BOOL, GUID, HRESULT, PCWSTR},
    Win32::{
        Foundation::E_NOTIMPL,
        Media::MediaFoundation::*,
        System::{LibraryLoader::{GetProcAddress, LoadLibraryW}, Com::{CoInitializeEx, StructuredStorage::PROPVARIANT, COINIT_MULTITHREADED}, Variant::VT_I8},
    },
};

pub enum Order {
    /// Memutar berkas ini dari awal.
    Open(String),
    Toggle,
    Seek(f64),
    Volume(f32),
}

/// Kabar dari pemutar, beberapa kali per detik.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct State {
    pub playing: bool,
    pub position: f64,
    pub duration: f64,
    pub ended: bool,
    /// Berkasnya hilang atau formatnya tidak dikenal Windows.
    pub failed: bool,
}

const TICKS: f64 = 1e7;

fn time(value: f64) -> PROPVARIANT {
    let mut out = PROPVARIANT::default();
    // Aman: jenisnya ditulis bersama isinya
    unsafe {
        (*out.Anonymous.Anonymous).vt = VT_I8;
        (*out.Anonymous.Anonymous).Anonymous.hVal = (value * TICKS) as i64;
    }
    out
}

fn seconds(value: Result<PROPVARIANT>) -> f64 {
    value.ok().map_or(0.0, |value| unsafe { value.Anonymous.Anonymous.Anonymous.hVal as f64 / TICKS })
}

/// Pemutarnya berjalan di thread sendiri, dan berhenti saat pengirimnya dilepas.
pub fn start(volume: f32, tell: impl Fn(State) + Send + 'static) -> Sender<Order> {
    let (sender, receiver) = channel();
    thread::spawn(move || unsafe {
        let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
        let mut player: Option<IMFPMediaPlayer> = None;
        let (mut volume, mut started, mut last, mut quiet) = (volume, false, State::default(), 0);
        let mut told = Instant::now();
        loop {
            let wait = Duration::from_millis(if player.is_some() { 60 } else { 5000 });
            match receiver.recv_timeout(wait) {
                Ok(Order::Open(file)) => {
                    if let Some(old) = player.take() {
                        let _ = old.Shutdown();
                    }
                    (started, last) = (false, State::default());
                    match open(&file, volume) {
                        Ok(new) => player = Some(new),
                        Err(_) => tell(State { failed: true, ..State::default() }),
                    }
                }
                Ok(Order::Toggle) => if let Some(player) = &player {
                    let playing = player.GetState().is_ok_and(|state| state == MFP_MEDIAPLAYER_STATE_PLAYING);
                    let _ = if playing { player.Pause() } else { player.Play() };
                },
                Ok(Order::Seek(position)) => if let Some(player) = &player {
                    let _ = player.SetPosition(&GUID::zeroed(), &time(position));
                },
                Ok(Order::Volume(new)) => {
                    volume = new;
                    if let Some(player) = &player {
                        let _ = player.SetVolume(loudness(volume));
                    }
                }
                Err(RecvTimeoutError::Timeout) => {}
                Err(RecvTimeoutError::Disconnected) => break,
            }
            let Some(now) = &player else { continue };
            let state = now.GetState().unwrap_or(MFP_MEDIAPLAYER_STATE_EMPTY);
            let playing = state == MFP_MEDIAPLAYER_STATE_PLAYING;
            started |= playing;
            quiet = if started { 0 } else { quiet + 1 };
            let news = State {
                playing,
                position: seconds(now.GetPosition(&GUID::zeroed())),
                duration: seconds(now.GetDuration(&GUID::zeroed())),
                ended: started && state == MFP_MEDIAPLAYER_STATE_STOPPED,
                // Tiga detik tanpa suara berarti berkasnya tidak bisa diputar
                failed: state == MFP_MEDIAPLAYER_STATE_SHUTDOWN || quiet > 50,
            };
            // Selama lagunya berjalan sesuai perkiraan, posisinya cukup dikabarkan sesekali
            let passed = told.elapsed().as_secs_f64();
            let expected = last.position + if last.playing { passed } else { 0.0 };
            let jumped = (news.position - expected).abs() > 0.25 || news.playing && passed > 5.0;
            if news.playing != last.playing || news.duration != last.duration || news.ended || news.failed || jumped {
                tell(news);
                (last, told) = (news, Instant::now());
            }
            if news.ended || news.failed {
                if let Some(old) = player.take() {
                    let _ = old.Shutdown();
                }
                quiet = 0;
            }
        }
        if let Some(old) = player.take() {
            let _ = old.Shutdown();
        }
    });
    sender
}

/// Telinga mendengar perubahan kecil di suara pelan, jadi garisnya tidak lurus.
fn loudness(percent: f32) -> f32 {
    (percent / 100.0).clamp(0.0, 1.0).powi(2)
}

unsafe fn open(file: &str, volume: f32) -> Result<IMFPMediaPlayer> {
    let address = super::wide(file);
    let mut player = None;
    // Dicari saat dipakai, karena Windows edisi N tidak punya pustaka ini. Utakaze tetap bisa dibuka di sana.
    let library = LoadLibraryW(w!("mfplay.dll"))?;
    let create = GetProcAddress(library, s!("MFPCreateMediaPlayer")).ok_or_else(|| Error::from(E_NOTIMPL))?;
    type Create = unsafe extern "system" fn(PCWSTR, BOOL, i32, *mut std::ffi::c_void, *mut std::ffi::c_void, *mut Option<IMFPMediaPlayer>) -> HRESULT;
    let create: Create = std::mem::transmute(create);
    create(PCWSTR::null(), false.into(), MFP_OPTION_FREE_THREADED_CALLBACK.0, std::ptr::null_mut(), std::ptr::null_mut(), &mut player).ok()?;
    let player: IMFPMediaPlayer = player.ok_or_else(Error::from_thread)?;
    let mut item = None;
    player.CreateMediaItemFromURL(PCWSTR(address.as_ptr()), true, 0, Some(&mut item))?;
    let item: IMFPMediaItem = item.ok_or_else(Error::from_thread)?;
    player.SetMediaItem(&item)?;
    let _ = player.SetVolume(loudness(volume));
    player.Play()?;
    Ok(player)
}

