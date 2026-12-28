//! Bagian Windows dari Lirik AI: mengunduh modelnya sekali, lalu mengolah suara di thread sendiri.
use super::{core::Message, http, update::sha256, Mailbox};
use crate::ai::{whisper::{Heard, Whisper}, Job, Notes, MODEL_FILE, MODEL_HOST, MODEL_PATH, MODEL_PRINT};
use std::{fs, path::{Path, PathBuf}, sync::mpsc::{channel, RecvTimeoutError, Sender}, thread, time::Duration};
use windows::Win32::System::Threading::{GetCurrentThread, SetThreadPriority, THREAD_PRIORITY_BELOW_NORMAL};

/// Modelnya memakai sekitar 100 MB memori, jadi dilepas kalau tidak dipakai selama ini.
const REST: Duration = Duration::from_secs(40);

pub enum Report {
    /// Modelnya sudah ada di komputer dan utuh, atau gagal diunduh.
    Model(bool),
    Heard(String, Job, Heard),
    /// Berkas modelnya rusak dan sudah dihapus.
    Broken,
}

pub fn has_model(folder: &Path) -> bool {
    folder.join(MODEL_FILE).is_file()
}

/// Mengunduh modelnya, sekitar 57 MB. Hanya diterima kalau sidik jarinya cocok.
pub fn download(folder: PathBuf, mailbox: Mailbox) {
    thread::spawn(move || {
        let work = || -> Option<()> {
            let (code, data) = http::file(MODEL_HOST, 443, true, MODEL_PATH).ok()?;
            let print: String = sha256(&data).ok()?.iter().map(|b| format!("{b:02x}")).collect();
            if code != 200 || print != MODEL_PRINT {
                return None;
            }
            fs::create_dir_all(&folder).ok()?;
            // Ditulis dengan nama lain dulu, supaya berkas yang setengah jadi tidak pernah dipakai
            let part = folder.join("model.part");
            fs::write(&part, data).ok()?;
            fs::rename(part, folder.join(MODEL_FILE)).ok()
        };
        mailbox.send(Message::Ai(Report::Model(work().is_some())));
    });
}

/// Thread yang mengolah suara satu per satu. Berhenti sendiri saat pengirimnya dilepas.
pub fn worker(folder: PathBuf, mailbox: Mailbox) -> Sender<(String, Job)> {
    let (sender, receiver) = channel::<(String, Job)>();
    thread::spawn(move || {
        unsafe { let _ = SetThreadPriority(GetCurrentThread(), THREAD_PRIORITY_BELOW_NORMAL); }
        let mut model: Option<Whisper> = None;
        loop {
            match receiver.recv_timeout(REST) {
                Ok((key, job)) => {
                    if model.is_none() {
                        let file = folder.join(MODEL_FILE);
                        model = fs::read(&file).ok().and_then(|data| Whisper::new(&data));
                        if model.is_none() {
                            let _ = fs::remove_file(file);
                            mailbox.send(Message::Ai(Report::Broken));
                            return;
                        }
                    }
                    let heard = model.as_ref().unwrap().hear(&job.sound, job.language, job.last);
                    mailbox.send(Message::Ai(Report::Heard(key, job, heard)));
                }
                Err(RecvTimeoutError::Timeout) => model = None,
                Err(RecvTimeoutError::Disconnected) => return,
            }
        }
    });
    sender
}

pub fn load(file: &Path) -> Option<Notes> {
    serde_json::from_slice(&fs::read(file).ok()?).ok()
}

pub fn save(file: &Path, notes: &Notes) {
    if let (Some(folder), Ok(data)) = (file.parent(), serde_json::to_vec(notes)) {
        let _ = fs::create_dir_all(folder);
        let _ = fs::write(file, data);
    }
}
