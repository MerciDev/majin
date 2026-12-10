//! Cuentagotas de Windows: WebView2 no trae el de Chromium.
//! Congela la pantalla en una ventana que la cubre entera y lee el punto pulsado.
use crate::Ev;
use std::cell::RefCell;
use tao::event_loop::EventLoopProxy;
use windows::{
    Win32::{
        Foundation::{HWND, LPARAM, LRESULT, WPARAM},
        Graphics::Gdi::{
            BeginPaint, BitBlt, CAPTUREBLT, CreateCompatibleBitmap, CreateCompatibleDC, DeleteDC, DeleteObject, EndPaint, GetDC, GetPixel, HBITMAP,
            HDC, HGDIOBJ, PAINTSTRUCT, ReleaseDC, SRCCOPY, SelectObject,
        },
        System::LibraryLoader::GetModuleHandleW,
        UI::Input::KeyboardAndMouse::SetFocus,
        UI::WindowsAndMessaging::{
            CreateWindowExW, DefWindowProcW, DestroyWindow, GetSystemMetrics, IDC_CROSS, LoadCursorW, RegisterClassW, SM_CXVIRTUALSCREEN,
            SM_CYVIRTUALSCREEN, SM_XVIRTUALSCREEN, SM_YVIRTUALSCREEN, SetForegroundWindow, WM_ACTIVATE, WM_KEYDOWN, WM_LBUTTONDOWN, WM_PAINT, WM_RBUTTONDOWN,
            WNDCLASSW, WS_EX_TOOLWINDOW, WS_EX_TOPMOST, WS_POPUP, WS_VISIBLE,
        },
    },
    core::w,
};

struct Foto {
    dc: HDC,
    mapa: HBITMAP,
    antes: HGDIOBJ,
    ancho: i32,
    alto: i32,
    proxy: EventLoopProxy<Ev>,
}

thread_local! {
    static FOTO: RefCell<Option<Foto>> = const { RefCell::new(None) };
}

pub fn muestrear(proxy: &EventLoopProxy<Ev>) {
    if FOTO.with_borrow(|f| f.is_some()) {
        return;
    }
    unsafe {
        let (x, y) = (GetSystemMetrics(SM_XVIRTUALSCREEN), GetSystemMetrics(SM_YVIRTUALSCREEN));
        let (ancho, alto) = (GetSystemMetrics(SM_CXVIRTUALSCREEN), GetSystemMetrics(SM_CYVIRTUALSCREEN));
        let pantalla = GetDC(None);
        let dc = CreateCompatibleDC(Some(pantalla));
        let mapa = CreateCompatibleBitmap(pantalla, ancho, alto);
        let antes = SelectObject(dc, mapa.into());
        let _ = BitBlt(dc, 0, 0, ancho, alto, Some(pantalla), x, y, SRCCOPY | CAPTUREBLT);
        ReleaseDC(None, pantalla);
        FOTO.set(Some(Foto { dc, mapa, antes, ancho, alto, proxy: proxy.clone() }));

        let inst = GetModuleHandleW(None).unwrap_or_default().into();
        let clase = w!("MajinGotero");
        let _ = RegisterClassW(&WNDCLASSW {
            lpfnWndProc: Some(ventana),
            hInstance: inst,
            lpszClassName: clase,
            hCursor: LoadCursorW(None, IDC_CROSS).unwrap_or_default(),
            ..Default::default()
        });
        match CreateWindowExW(WS_EX_TOPMOST | WS_EX_TOOLWINDOW, clase, w!(""), WS_POPUP | WS_VISIBLE, x, y, ancho, alto, None, None, Some(inst), None) {
            Ok(h) => {
                let _ = SetForegroundWindow(h);
                let _ = SetFocus(Some(h));
            }
            Err(_) => acabar(None, None),
        }
    }
}

/// Devuelve el color, si lo hay, y suelta la foto.
fn acabar(h: Option<HWND>, punto: Option<(i32, i32)>) {
    let Some(f) = FOTO.take() else { return };
    let mut color = None;
    unsafe {
        if let Some((x, y)) = punto.filter(|&(x, y)| x >= 0 && y >= 0 && x < f.ancho && y < f.alto) {
            let c = GetPixel(f.dc, x, y).0;
            color = Some(format!("#{:02x}{:02x}{:02x}", c & 0xff, (c >> 8) & 0xff, (c >> 16) & 0xff));
        }
        if let Some(h) = h {
            let _ = DestroyWindow(h);
        }
        SelectObject(f.dc, f.antes);
        let _ = DeleteObject(f.mapa.into());
        let _ = DeleteDC(f.dc);
    }
    let _ = f.proxy.send_event(Ev::Color(color));
}

unsafe extern "system" fn ventana(h: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    match m {
        WM_PAINT => unsafe {
            let mut p = PAINTSTRUCT::default();
            let dc = BeginPaint(h, &mut p);
            FOTO.with_borrow(|f| {
                if let Some(f) = f {
                    let _ = BitBlt(dc, 0, 0, f.ancho, f.alto, Some(f.dc), 0, 0, SRCCOPY);
                }
            });
            let _ = EndPaint(h, &p);
            LRESULT(0)
        },
        WM_LBUTTONDOWN => {
            let (x, y) = ((l.0 & 0xffff) as i16 as i32, ((l.0 >> 16) & 0xffff) as i16 as i32);
            acabar(Some(h), Some((x, y)));
            LRESULT(0)
        }
        // Si se va a otra ventana, se suelta.
        WM_ACTIVATE if w.0 & 0xffff == 0 => {
            acabar(Some(h), None);
            LRESULT(0)
        }
        WM_RBUTTONDOWN => {
            acabar(Some(h), None);
            LRESULT(0)
        }
        WM_KEYDOWN if w.0 == 0x1B => {
            acabar(Some(h), None);
            LRESULT(0)
        }
        _ => unsafe { DefWindowProcW(h, m, w, l) },
    }
}
