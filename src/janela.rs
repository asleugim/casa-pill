//! As duas janelas: uma que mostra e deixa os cliques passarem, outra invisível que os recebe só onde há algo.
use crate::lugar::Caixa;
use windows::core::*;
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Dwm::*;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::System::DataExchange::*;
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::Memory::*;
use windows::Win32::System::Ole::CF_UNICODETEXT;
use windows::Win32::System::Threading::{CreateMutexW, OpenMutexW, SYNCHRONIZATION_SYNCHRONIZE};
use windows::Win32::UI::Shell::ShellExecuteW;
use windows::Win32::UI::WindowsAndMessaging::*;

pub const CLASSE: PCWSTR = w!("CasaPill");

/// Diz se esta é a única cópia aberta. O nome fica reservado até o programa acabar.
pub fn unica() -> bool {
    unsafe { CreateMutexW(None, false, w!("Local\\CasaPill")).is_ok() && GetLastError() != ERROR_ALREADY_EXISTS }
}
/// Fecha a cópia aberta e espera, por pouco tempo, que ela acabe: só então outra pode abrir.
pub fn encerrar_outra() {
    unsafe {
        if let Ok(h) = FindWindowW(CLASSE, w!("Casa Pill")) {
            let _ = PostMessageW(Some(h), WM_CLOSE, WPARAM(0), LPARAM(0));
            for _ in 0..50 {
                match OpenMutexW(SYNCHRONIZATION_SYNCHRONIZE, false, w!("Local\\CasaPill")) {
                    Ok(m) => drop(CloseHandle(m)),
                    Err(_) => break,
                }
                std::thread::sleep(std::time::Duration::from_millis(100));
            }
        }
    }
}
pub fn erro(texto: &str) {
    unsafe { MessageBoxW(None, &HSTRING::from(texto), w!("Casa Pill"), MB_ICONERROR | MB_OK) };
}

pub fn avisar(texto: &str) {
    unsafe { MessageBoxW(None, &HSTRING::from(texto), w!("Casa Pill"), MB_ICONINFORMATION | MB_OK | MB_SETFOREGROUND) };
}
/// Sim, não ou, sem resposta, desistir.
pub fn escolher(texto: &str) -> Option<bool> {
    match unsafe { MessageBoxW(None, &HSTRING::from(texto), w!("Casa Pill"), MB_ICONQUESTION | MB_YESNOCANCEL | MB_SETFOREGROUND) } {
        IDYES => Some(true),
        IDNO => Some(false),
        _ => None,
    }
}
pub fn perguntar(texto: &str) -> bool {
    unsafe { MessageBoxW(None, &HSTRING::from(texto), w!("Casa Pill"), MB_ICONQUESTION | MB_YESNO | MB_DEFBUTTON2 | MB_SETFOREGROUND) == IDYES }
}

pub fn criar(proc: WNDPROC) -> Result<(HWND, HWND)> {
    unsafe {
        let hi = GetModuleHandleW(None)?;
        let wc = WNDCLASSW { lpfnWndProc: proc, hInstance: hi.into(), lpszClassName: CLASSE, hCursor: LoadCursorW(None, IDC_ARROW)?, ..Default::default() };
        if RegisterClassW(&wc) == 0 {
            return Err(Error::from_thread());
        }
        let comum = WS_EX_NOREDIRECTIONBITMAP | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE | WS_EX_TOPMOST;
        let mostra = CreateWindowExW(comum | WS_EX_TRANSPARENT | WS_EX_LAYERED, CLASSE, w!(""), WS_POPUP, 0, 0, 1, 1, None, None, Some(hi.into()), None)?;
        SetLayeredWindowAttributes(mostra, COLORREF(0), 255, LWA_ALPHA)?;
        let recebe = CreateWindowExW(comum, CLASSE, w!("Casa Pill"), WS_POPUP, 0, 0, 1, 1, None, None, Some(hi.into()), None)?;
        for h in [mostra, recebe] {
            let sim = BOOL(1);
            let _ = DwmSetWindowAttribute(h, DWMWA_USE_HOSTBACKDROPBRUSH, &sim as *const _ as _, 4);
            let _ = DwmSetWindowAttribute(h, DWMWA_EXCLUDED_FROM_PEEK, &sim as *const _ as _, 4);
        }
        Ok((mostra, recebe))
    }
}
pub fn por(h: HWND, c: Caixa) {
    unsafe {
        let _ = SetWindowPos(h, Some(HWND_TOPMOST), c.x, c.y, c.w, c.h, SWP_NOACTIVATE | SWP_NOREDRAW | SWP_NOOWNERZORDER);
    }
}
pub fn ver(h: HWND, sim: bool) {
    unsafe {
        let _ = ShowWindow(h, if sim { SW_SHOWNOACTIVATE } else { SW_HIDE });
    }
}
/// Cliques só dentro destas caixas de cantos redondos; em volta, eles vão para o que estiver embaixo.
pub fn recortar(h: HWND, caixas: &[(Caixa, i32)]) {
    let (Some(x), Some(y)) = (caixas.iter().map(|c| c.0.x).min(), caixas.iter().map(|c| c.0.y).min()) else { return };
    let (r, b) = (caixas.iter().map(|c| c.0.direita()).max().unwrap_or(x), caixas.iter().map(|c| c.0.base()).max().unwrap_or(y));
    por(h, Caixa { x, y, w: r - x, h: b - y });
    unsafe {
        let tudo = CreateRectRgn(0, 0, 0, 0);
        for (c, raio) in caixas {
            let um = CreateRoundRectRgn(c.x - x, c.y - y, c.direita() - x + 1, c.base() - y + 1, raio * 2, raio * 2);
            CombineRgn(Some(tudo), Some(tudo), Some(um), RGN_OR);
            let _ = DeleteObject(um.into());
        }
        // A janela passa a ser dona da região.
        SetWindowRgn(h, Some(tudo), false);
    }
}
pub fn abrir(url: &str) {
    // Só páginas: o endereço vem de um arquivo que se edita à mão.
    if url.starts_with("http://") || url.starts_with("https://") {
        unsafe { ShellExecuteW(None, w!("open"), &HSTRING::from(url), None, None, SW_SHOWNORMAL) };
    }
}

/// Traz o teclado para a janela e diz de quem ele era.
pub fn focar(h: HWND) -> HWND {
    unsafe {
        let antes = GetForegroundWindow();
        let _ = SetForegroundWindow(h);
        antes
    }
}
/// Devolve o teclado a quem o tinha, a não ser que outro programa já o tenha tomado.
pub fn devolver(h: HWND, antes: HWND) {
    unsafe {
        if com_teclado(h) && !antes.is_invalid() && antes != h {
            let _ = SetForegroundWindow(antes);
        }
    }
}
pub fn com_teclado(h: HWND) -> bool {
    unsafe { GetForegroundWindow() == h }
}

/// O texto copiado.
pub fn copiado(h: HWND) -> Option<String> {
    unsafe {
        OpenClipboard(Some(h)).ok()?;
        let texto = (|| {
            let m = HGLOBAL(GetClipboardData(CF_UNICODETEXT.0 as u32).ok()?.0);
            let p = GlobalLock(m) as *const u16;
            if p.is_null() {
                return None;
            }
            let v = std::slice::from_raw_parts(p, GlobalSize(m) / 2);
            let t = String::from_utf16_lossy(&v[..v.iter().position(|c| *c == 0).unwrap_or(v.len())]);
            let _ = GlobalUnlock(m);
            Some(t.trim().to_string())
        })();
        let _ = CloseClipboard();
        texto
    }
}
pub fn esquecer_copiado(h: HWND) {
    unsafe {
        if OpenClipboard(Some(h)).is_ok() {
            let _ = EmptyClipboard();
            let _ = CloseClipboard();
        }
    }
}

/// Um menu do Windows junto ao ponteiro. Devolve o número escolhido, ou 0.
pub fn menu(h: HWND, itens: &[(usize, &str, bool)]) -> usize {
    unsafe {
        let Ok(m) = CreatePopupMenu() else { return 0 };
        for (n, texto, marcado) in itens {
            let modo = if *n == 0 { MF_SEPARATOR } else { MF_STRING | if *marcado { MF_CHECKED } else { MF_UNCHECKED } };
            let _ = AppendMenuW(m, modo, *n, &HSTRING::from(*texto));
        }
        let mut p = POINT::default();
        let _ = GetCursorPos(&mut p);
        // Sem isto o menu não some com um clique fora dele.
        let antes = focar(h);
        let n = TrackPopupMenu(m, TPM_RETURNCMD | TPM_NONOTIFY | TPM_BOTTOMALIGN, p.x, p.y, None, h, None);
        let _ = DestroyMenu(m);
        devolver(h, antes);
        n.0 as usize
    }
}
