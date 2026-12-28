//! Jendela kamera. Berjalan di thread sendiri, supaya gambarnya tidak berhenti saat digeser.
use super::{core::Message, ui, unix_ms, Mailbox, Window};
use crate::{settings::Color, shutter::{self, Button}, stage::{develop, Stage}};
use std::{cell::Cell, sync::{atomic::{AtomicI32, AtomicU64, Ordering::Relaxed}, mpsc, Arc}};
use windows::{
    core::{w, PCWSTR},
    Win32::{
        Foundation::*,
        Graphics::{Dwm::*, Gdi::*},
        System::LibraryLoader::GetModuleHandleW,
        UI::{HiDpi::{GetDpiForSystem, GetDpiForWindow}, Input::KeyboardAndMouse::*, WindowsAndMessaging::*},
    },
};

const CLASS: PCWSTR = w!("UtakazeCameraScreen");

/// Yang diingat jendela: letaknya sebelum layar penuh, dan jendela utama aplikasi.
struct Memory {
    main: Window,
    before: Option<WINDOWPLACEMENT>,
    mailbox: Mailbox,
    pointer: Arc<Pointer>,
    /// Putaran roda mouse yang belum genap satu langkah.
    wheel: Cell<i32>,
}

/// Letak mouse di jendela kamera, dan kapan terakhir digerakkan (milidetik Unix).
#[derive(Default)]
pub struct Pointer {
    pub x: AtomicI32,
    pub y: AtomicI32,
    pub moved: AtomicU64,
}

/// Jarak dari pinggir layar supaya jendela kamera dan pengaturan bersebelahan di tengah.
/// Di layar kecil hasilnya 0, jadi keduanya sedikit bertumpuk.
pub unsafe fn margin(work: RECT, scale: f32, camera: i32) -> i32 {
    let settings = ((crate::control::WIDTH + 16.0) * scale) as i32;
    ((work.right - work.left - camera - settings - (16.0 * scale) as i32) / 2).max(0)
}

/// Lebar gambar di jendela kamera saat pertama dibuka.
pub fn first_width(work: RECT, scale: f32) -> i32 {
    let beside = work.right - work.left - ((crate::control::WIDTH + 48.0) * scale) as i32;
    beside.clamp((480.0 * scale) as i32, (960.0 * scale) as i32)
}

/// Membuat jendelanya dan menunggu sampai siap.
pub fn open(main: Window, mailbox: Mailbox) -> Option<(Window, Arc<Pointer>)> {
    let pointer = Arc::new(Pointer::default());
    let shared = pointer.clone();
    let (sender, receiver) = mpsc::channel();
    std::thread::spawn(move || unsafe {
        let instance: HINSTANCE = GetModuleHandleW(None).unwrap_or_default().into();
        RegisterClassW(&WNDCLASSW {
            style: CS_DBLCLKS,
            lpfnWndProc: Some(procedure),
            hInstance: instance,
            lpszClassName: CLASS,
            hCursor: LoadCursorW(None, IDC_ARROW).unwrap_or_default(),
            hIcon: LoadIconW(Some(instance), PCWSTR(1 as _)).unwrap_or_default(),
            ..Default::default()
        });
        let scale = GetDpiForSystem() as f32 / 96.0;
        let mut work = RECT::default();
        let _ = SystemParametersInfoW(SPI_GETWORKAREA, 0, Some(&mut work as *mut RECT as _), Default::default());
        let free_y = work.bottom - work.top;
        let width = first_width(work, scale);
        let mut area = RECT { left: 0, top: 0, right: width, bottom: width * 9 / 16 };
        let _ = AdjustWindowRect(&mut area, WS_OVERLAPPEDWINDOW, false);
        let (width, height) = (area.right - area.left, area.bottom - area.top);
        let memory = Box::into_raw(Box::new(Memory { main, before: None, mailbox, pointer: shared, wheel: Cell::new(0) }));
        let window = CreateWindowExW(Default::default(), CLASS, w!("Utakaze Camera"), WS_OVERLAPPEDWINDOW,
            work.left + margin(work, scale, width), work.top + (free_y - height).max(0) / 2, width, height, None, None, Some(instance), Some(memory as _));
        let Ok(window) = window else {
            let _ = sender.send(None);
            return;
        };
        let dark = 1u32;
        let _ = DwmSetWindowAttribute(window, DWMWA_USE_IMMERSIVE_DARK_MODE, &dark as *const u32 as _, 4);
        let _ = ShowWindow(window, SW_SHOWNOACTIVATE);
        let _ = sender.send(Some(Window(window.0 as isize)));
        let mut message = MSG::default();
        while GetMessageW(&mut message, None, 0, 0).as_bool() {
            let _ = TranslateMessage(&message);
            DispatchMessageW(&message);
        }
    });
    receiver.recv().ok().flatten().map(|window| (window, pointer))
}

/// Layar penuh menutupi seluruh monitor, lalu kembali ke letak semula.
unsafe fn toggle_full(window: HWND, memory: &mut Memory) {
    let style = GetWindowLongPtrW(window, GWL_STYLE);
    let frame = WS_OVERLAPPEDWINDOW.0 as isize;
    match memory.before.take() {
        Some(before) => {
            SetWindowLongPtrW(window, GWL_STYLE, style | frame);
            let _ = SetWindowPlacement(window, &before);
            let _ = SetWindowPos(window, None, 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOZORDER | SWP_FRAMECHANGED);
        }
        None => {
            let mut before = WINDOWPLACEMENT { length: size_of::<WINDOWPLACEMENT>() as u32, ..Default::default() };
            let mut monitor = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..Default::default() };
            if GetWindowPlacement(window, &mut before).is_err() || !GetMonitorInfoW(MonitorFromWindow(window, MONITOR_DEFAULTTONEAREST), &mut monitor).as_bool() {
                return;
            }
            memory.before = Some(before);
            let r = monitor.rcMonitor;
            SetWindowLongPtrW(window, GWL_STYLE, style & !frame);
            let _ = SetWindowPos(window, Some(HWND_TOP), r.left, r.top, r.right - r.left, r.bottom - r.top, SWP_FRAMECHANGED);
        }
    }
}

unsafe extern "system" fn procedure(window: HWND, message: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    if message == WM_NCCREATE {
        let create = &*(l.0 as *const CREATESTRUCTW);
        SetWindowLongPtrW(window, GWLP_USERDATA, create.lpCreateParams as isize);
        return DefWindowProcW(window, message, w, l);
    }
    let memory = GetWindowLongPtrW(window, GWLP_USERDATA) as *mut Memory;
    if memory.is_null() {
        return DefWindowProcW(window, message, w, l);
    }
    // Aman: hanya thread jendela ini yang memakainya, dan tidak pernah dilepas
    let send = |message| { let _ = PostMessageW(Some((*memory).main.handle()), message, WPARAM(0), LPARAM(0)); };
    let press = |button| (*memory).mailbox.send(Message::Press(button));
    let point = ((l.0 & 0xffff) as i16 as i32, (l.0 >> 16 & 0xffff) as i16 as i32);
    let button = || {
        let mut area = RECT::default();
        let _ = GetClientRect(window, &mut area);
        shutter::hit((area.right as usize, area.bottom as usize), GetDpiForWindow(window) as f32 / 96.0, point.0 as f32, point.1 as f32)
    };
    // Tombol yang ditahan mengirim pesan berulang kali, cukup yang pertama
    let first = l.0 & (1 << 30) == 0;
    match message {
        WM_MOUSEMOVE => {
            let pointer = &(*memory).pointer;
            // Windows juga mengirim pesan ini tanpa gerakan
            let old = (pointer.x.swap(point.0, Relaxed), pointer.y.swap(point.1, Relaxed));
            if old != point {
                // Gambarnya sedang ditarik
                if GetCapture() == window {
                    (*memory).mailbox.send(Message::Pan(point.0 - old.0, point.1 - old.1));
                }
                pointer.moved.store(unix_ms() as u64, Relaxed);
            }
        }
        WM_LBUTTONDOWN | WM_LBUTTONDBLCLK if button().is_some() => button().into_iter().for_each(press),
        WM_LBUTTONDOWN => { SetCapture(window); }
        WM_LBUTTONUP => { let _ = ReleaseCapture(); }
        WM_KEYDOWN if w.0 == VK_SPACE.0 as usize => if first { press(Button::Photo) },
        WM_KEYDOWN if w.0 == VK_R.0 as usize => if first { press(Button::Record) },
        WM_KEYDOWN if w.0 == VK_LEFT.0 as usize => press(Button::Previous),
        WM_KEYDOWN if w.0 == VK_RIGHT.0 as usize => press(Button::Next),
        WM_KEYDOWN if [VK_OEM_PLUS.0, VK_ADD.0].contains(&(w.0 as u16)) => press(Button::Closer),
        WM_KEYDOWN if [VK_OEM_MINUS.0, VK_SUBTRACT.0].contains(&(w.0 as u16)) => press(Button::Farther),
        WM_MOUSEWHEEL => {
            // Touchpad mengirim langkah kecil-kecil, jadi dikumpulkan dulu
            let wheel = &(*memory).wheel;
            let turned = wheel.get() + (w.0 >> 16 & 0xffff) as i16 as i32;
            let steps = turned / 60;
            wheel.set(turned - steps * 60);
            (0..steps.abs()).for_each(|_| press(if steps > 0 { Button::Closer } else { Button::Farther }));
        }
        WM_LBUTTONDBLCLK => toggle_full(window, &mut *memory),
        WM_KEYDOWN if w.0 == VK_F11.0 as usize => toggle_full(window, &mut *memory),
        WM_KEYDOWN if w.0 == VK_ESCAPE.0 as usize && (*memory).before.is_some() => toggle_full(window, &mut *memory),
        WM_RBUTTONUP => send(ui::OPEN),
        // Menutup jendela kamera berarti selesai: aplikasinya berhenti dan kameranya mati
        WM_CLOSE => send(WM_CLOSE),
        WM_ERASEBKGND => return LRESULT(1),
        WM_PAINT => { let _ = ValidateRect(Some(window), None); }
        _ => return DefWindowProcW(window, message, w, l),
    }
    LRESULT(0)
}

/// Menampilkan panggung di jendela kamera. Memakai cara Windows yang paling sederhana,
/// jadi mesin grafis 3D dan memorinya tidak diperlukan.
pub struct Display {
    window: Window,
    /// Gambar yang sudah disesuaikan dengan ukuran jendela.
    view: Stage,
}

impl Display {
    pub fn new(window: Window) -> Display {
        Display { window, view: Stage::default() }
    }

    pub fn is_hidden(&self) -> bool {
        unsafe { IsIconic(self.window.handle()).as_bool() }
    }

    pub fn set_topmost(&self, topmost: bool) {
        unsafe { let _ = SetWindowPos(self.window.handle(), Some(if topmost { HWND_TOPMOST } else { HWND_NOTOPMOST }), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_ASYNCWINDOWPOS); }
    }

    /// Ukuran bagian dalam jendela dalam piksel.
    pub fn area(&self) -> (usize, usize) {
        let mut area = RECT::default();
        unsafe { let _ = GetClientRect(self.window.handle(), &mut area); }
        (area.right.max(0) as usize, area.bottom.max(0) as usize)
    }

    pub fn scale(&self) -> f32 {
        unsafe { GetDpiForWindow(self.window.handle()) as f32 / 96.0 }
    }

    /// `finish` menambahkan tombol di atas gambarnya. Panggungnya sendiri tidak berubah.
    pub fn show(&mut self, stage: &Stage, color: Color, finish: impl FnOnce(&mut Stage)) {
        let (width, height) = self.area();
        if width == 0 || height == 0 || stage.pixels.is_empty() {
            return;
        }
        // Seluruh jendela diisi: gambarnya utuh di tengah, sisanya warna tema
        let zoom = (width as f32 / stage.width as f32).min(height as f32 / stage.height as f32);
        let size = |length: usize, room: usize| {
            let size = (length as f32 * zoom).round() as usize;
            if room.abs_diff(size) < 3 { room } else { size.clamp(1, room) }
        };
        let (w, h) = (size(stage.width, width), size(stage.height, height));
        let view = &mut self.view;
        let row = |y: usize| &stage.pixels[y * stage.width..][..stage.width];
        develop(row, (stage.width, stage.height), (w, h), false, &mut view.pixels);
        if (w, h) != (width, height) {
            let (left, top) = ((width - w) / 2, (height - h) / 2);
            let plain = 0xff000000 | (color.0 as u32) << 16 | (color.1 as u32) << 8 | color.2 as u32;
            view.pixels.resize(width * height, plain);
            // Dari baris terbawah, supaya yang belum dipindah tidak tertimpa
            for y in (0..h).rev() {
                let to = (top + y) * width + left;
                view.pixels.copy_within(y * w..(y + 1) * w, to);
                view.pixels[to - left..to].fill(plain);
                view.pixels[to + w..to - left + width].fill(plain);
            }
            view.pixels[..top * width].fill(plain);
        }
        view.pixels.shrink_to(width * height);
        (view.width, view.height) = (width, height);
        finish(view);
        let info = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER { biSize: size_of::<BITMAPINFOHEADER>() as u32, biWidth: width as i32, biHeight: -(height as i32), biPlanes: 1, biBitCount: 32, ..Default::default() },
            ..Default::default()
        };
        unsafe {
            let screen = GetDC(Some(self.window.handle()));
            SetDIBitsToDevice(screen, 0, 0, width as u32, height as u32, 0, 0, 0, height as u32, view.pixels.as_ptr() as *const _, &info, DIB_RGB_COLORS);
            ReleaseDC(Some(self.window.handle()), screen);
        }
    }
}
