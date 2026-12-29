//! Memasukkan berkas musik dan playlist ke koleksi: memilih, menarik, dan membacanya.
use super::{http, ui::LOADED, wide, Window};
use crate::{
    library::{parse, List, Tune},
    lyrics::{service::LyricsService, Track},
    tags,
};
use std::{fs, os::windows::ffi::OsStringExt, path::{Path, PathBuf}, sync::Mutex, thread, time::Duration};
use windows::{
    core::{PCWSTR, PWSTR},
    Win32::{
        Foundation::{HGLOBAL, HWND, LPARAM, WPARAM},
        System::{Com::{CoCreateInstance, CoTaskMemFree, CLSCTX_INPROC_SERVER}, DataExchange::{CloseClipboard, GetClipboardData, OpenClipboard}, Memory::{GlobalLock, GlobalUnlock}, Ole::CF_UNICODETEXT},
        UI::{Controls::Dialogs::*, Shell::*, WindowsAndMessaging::PostMessageW},
    },
};

/// Kabar untuk jendela pengaturan.
#[derive(Default)]
pub struct Loaded {
    pub songs: Vec<Tune>,
    pub lists: Vec<List>,
    /// Masih membaca, atau tidak menemukan apa-apa.
    pub reading: bool,
    pub empty: bool,
    pub playlist: bool,
}

static INBOX: Mutex<Vec<Loaded>> = Mutex::new(Vec::new());

pub fn take() -> Vec<Loaded> {
    std::mem::take(&mut INBOX.lock().unwrap())
}

fn tell(window: Window, loaded: Loaded) {
    INBOX.lock().unwrap().push(loaded);
    unsafe { let _ = PostMessageW(Some(window.handle()), LOADED, WPARAM(0), LPARAM(0)); }
}

const MOST: usize = 20000;

fn kind(file: &Path) -> String {
    file.extension().map_or(String::new(), |kind| kind.to_string_lossy().to_lowercase())
}

fn gather(place: &Path, depth: usize, out: &mut Vec<PathBuf>) {
    if place.is_dir() {
        if depth < 10 {
            let mut inside: Vec<PathBuf> = fs::read_dir(place).into_iter().flatten().flatten().map(|item| item.path()).collect();
            inside.sort();
            inside.iter().for_each(|item| gather(item, depth + 1, out));
        }
    } else if out.len() < MOST && tags::KINDS.contains(&kind(place).as_str()) {
        out.push(place.to_path_buf());
    }
}

fn read(file: &Path) -> Option<Tune> {
    let name = file.file_name()?.to_string_lossy().into_owned();
    let tags = tags::read(std::io::BufReader::new(fs::File::open(file).ok()?), &name);
    Some(Tune { title: tags.title, artist: tags.artist, album: tags.album, duration: tags.duration, file: file.to_str()?.to_string() })
}

/// Membaca berkas atau folder pilihan di thread lain. Sesudahnya lirik setiap lagu baru diunduh
/// pelan-pelan, supaya sudah ada saat tidak ada internet.
pub fn load(places: Vec<PathBuf>, window: Window, cache: PathBuf) {
    tell(window, Loaded { reading: true, ..Loaded::default() });
    thread::spawn(move || {
        let is_list = |file: &PathBuf| file.is_file() && matches!(kind(file).as_str(), "json" | "csv" | "txt" | "m3u" | "m3u8");
        let (lists, places): (Vec<_>, Vec<_>) = places.into_iter().partition(is_list);
        let mut files = Vec::new();
        places.iter().for_each(|place| gather(place, 0, &mut files));
        let playlist = !lists.is_empty();
        let mut found = Vec::new();
        for file in &lists {
            let name = file.file_name().map_or(String::new(), |name| name.to_string_lossy().into_owned());
            let mut all = parse(&name, &fs::read(file).unwrap_or_default());
            // Alamat di M3U sering dihitung dari folder playlist-nya
            for song in all.iter_mut().flat_map(|list| &mut list.songs).filter(|song| !song.file.is_empty()) {
                let place = file.parent().map_or_else(|| PathBuf::from(&song.file), |folder| folder.join(&song.file));
                match place.is_file().then(|| read(&place)).flatten() {
                    Some(tune) => { *song = tune; files.push(place); }
                    None => song.file.clear(),
                }
            }
            found.append(&mut all);
        }
        let songs: Vec<Tune> = files.iter().filter_map(|file| read(file)).collect();
        let empty = songs.is_empty() && found.is_empty();
        tell(window, Loaded { songs: songs.clone(), lists: found, empty, playlist, reading: false });

        static BUSY: Mutex<()> = Mutex::new(());
        let _one_at_a_time = BUSY.lock();
        let service = LyricsService { cache_folder: cache, fetch: http::fetch };
        for tune in songs.into_iter().filter(|tune| !tune.artist.is_empty()) {
            let track = Track { title: tune.title, artist: tune.artist, album: tune.album, duration: tune.duration };
            if service.find(&track).is_err() {
                return; // Tidak ada internet. Dicari lagi saat lagunya diputar.
            }
            thread::sleep(Duration::from_millis(400));
        }
    });
}

/// Jendela memilih berkas bawaan Windows.
pub unsafe fn pick(owner: HWND, title: &str, kinds: &str, many: bool) -> Vec<PathBuf> {
    let mut names = vec![0u16; 1 << 16];
    let title = wide(title);
    let filter: Vec<u16> = format!("{kinds}\0{kinds}\0{}\0*.*\0\0", crate::language::t("Semua berkas")).encode_utf16().collect();
    let mut flags = OFN_FILEMUSTEXIST | OFN_PATHMUSTEXIST | OFN_NOCHANGEDIR | OFN_HIDEREADONLY | OFN_EXPLORER;
    if many {
        flags |= OFN_ALLOWMULTISELECT;
    }
    let mut dialog = OPENFILENAMEW {
        lStructSize: size_of::<OPENFILENAMEW>() as u32,
        hwndOwner: owner,
        lpstrFilter: PCWSTR(filter.as_ptr()),
        lpstrFile: PWSTR(names.as_mut_ptr()),
        nMaxFile: names.len() as u32,
        lpstrTitle: PCWSTR(title.as_ptr()),
        Flags: flags,
        ..Default::default()
    };
    if !GetOpenFileNameW(&mut dialog).as_bool() {
        return Vec::new();
    }
    // Satu berkas: alamat utuh. Beberapa: foldernya dulu, lalu nama setiap berkasnya.
    let parts: Vec<PathBuf> = names.split(|c| *c == 0).take_while(|part| !part.is_empty()).map(|part| PathBuf::from(std::ffi::OsString::from_wide(part))).collect();
    match parts.as_slice() {
        [folder, files @ ..] if !files.is_empty() => files.iter().map(|file| folder.join(file)).collect(),
        _ => parts,
    }
}

pub unsafe fn pick_folder(owner: HWND) -> Option<PathBuf> {
    let dialog: IFileOpenDialog = CoCreateInstance(&FileOpenDialog, None, CLSCTX_INPROC_SERVER).ok()?;
    dialog.SetOptions(dialog.GetOptions().ok()? | FOS_PICKFOLDERS | FOS_FORCEFILESYSTEM).ok()?;
    dialog.Show(Some(owner)).ok()?;
    let name = dialog.GetResult().ok()?.GetDisplayName(SIGDN_FILESYSPATH).ok()?;
    let path = name.to_string().ok().map(PathBuf::from);
    CoTaskMemFree(Some(name.0 as _));
    path
}

pub unsafe fn dropped(drop: HDROP) -> Vec<PathBuf> {
    let count = DragQueryFileW(drop, u32::MAX, None);
    let files = (0..count).map(|i| {
        let mut name = vec![0u16; DragQueryFileW(drop, i, None) as usize + 1];
        let length = DragQueryFileW(drop, i, Some(&mut name)) as usize;
        PathBuf::from(std::ffi::OsString::from_wide(&name[..length]))
    }).collect();
    DragFinish(drop);
    files
}

/// Teks di papan klip.
pub unsafe fn clipboard(owner: HWND) -> Option<String> {
    OpenClipboard(Some(owner)).ok()?;
    let read = || -> Option<String> {
        let data = GetClipboardData(CF_UNICODETEXT.0 as u32).ok()?;
        let memory = HGLOBAL(data.0);
        let text = GlobalLock(memory) as *const u16;
        if text.is_null() {
            return None;
        }
        let answer = PCWSTR(text).to_string().ok();
        let _ = GlobalUnlock(memory);
        answer
    };
    let text = read();
    let _ = CloseClipboard();
    text
}
