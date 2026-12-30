//! Observa a barra do Smooth de fora: pergunta à acessibilidade do Windows onde estão as ilhas. Nunca mexe nela.
use crate::cofre::{arquivo_smooth, tamanho};
use crate::lugar::{achar, Caixa, Lugar};
use std::cell::Cell;
use std::time::{Duration, Instant};
use windows::core::*;
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::System::Com::*;
use windows::Win32::System::Variant::VARIANT;
use windows::Win32::UI::Accessibility::*;
use windows::Win32::UI::HiDpi::{GetDpiForMonitor, MDT_EFFECTIVE_DPI};
use windows::Win32::UI::WindowsAndMessaging::*;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Tela {
    pub area: Caixa,
    pub escala: f32,
}
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Visto {
    Lugar(Option<(Lugar, Tela)>),
    /// A configuração do Smooth foi salva de novo.
    Tema,
}

fn caixa(r: RECT) -> Caixa {
    Caixa { x: r.left, y: r.top, w: r.right - r.left, h: r.bottom - r.top }
}
fn tela_de(m: HMONITOR) -> Option<(Tela, bool)> {
    let mut i = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..Default::default() };
    let (mut x, mut y) = (96, 96);
    unsafe {
        GetMonitorInfoW(m, &mut i).ok().ok()?;
        let _ = GetDpiForMonitor(m, MDT_EFFECTIVE_DPI, &mut x, &mut y);
    }
    Some((Tela { area: caixa(i.rcMonitor), escala: x as f32 / 96.0 }, i.dwFlags & MONITORINFOF_PRIMARY != 0))
}
/// Se o Smooth está aberto, mesmo escondido ou em outra tela.
pub fn aberta() -> bool {
    unsafe { FindWindowW(w!("SmoothShell"), None) }.is_ok()
}
/// A janela do Smooth que recebe cliques na tela principal.
fn janela() -> Option<(HWND, Tela)> {
    let mut antes = None;
    while let Ok(h) = unsafe { FindWindowExW(None, antes, w!("SmoothShell"), w!("Smooth")) } {
        if unsafe { IsWindowVisible(h) }.as_bool() {
            if let Some((t, true)) = tela_de(unsafe { MonitorFromWindow(h, MONITOR_DEFAULTTONEAREST) }) {
                return Some((h, t));
            }
        }
        antes = Some(h);
    }
    None
}
fn em_tela_cheia(t: &Tela) -> bool {
    unsafe {
        let h = GetForegroundWindow();
        let (mut r, mut nome) = (RECT::default(), [0u16; 64]);
        if h.is_invalid() || GetWindowRect(h, &mut r).is_err() {
            return false;
        }
        let n = GetClassNameW(h, &mut nome).max(0) as usize;
        let c = String::from_utf16_lossy(&nome[..n]);
        let a = &t.area;
        !matches!(c.as_str(), "Progman" | "WorkerW" | "SmoothShell" | "Shell_TrayWnd" | "XamlExplorerHostIslandWindow" | "ForegroundStaging")
            && r.left <= a.x
            && r.top <= a.y
            && r.right >= a.direita()
            && r.bottom >= a.base()
    }
}

struct Olho {
    uia: IUIAutomation,
    grupos: IUIAutomationCondition,
    pede: IUIAutomationCacheRequest,
}
impl Olho {
    fn novo() -> Result<Olho> {
        unsafe {
            let uia: IUIAutomation = CoCreateInstance(&CUIAutomation8, None, CLSCTX_INPROC_SERVER)?;
            if let Ok(u) = uia.cast::<IUIAutomation2>() {
                let _ = u.SetConnectionTimeout(1500);
                let _ = u.SetTransactionTimeout(1500);
            }
            let pede = uia.CreateCacheRequest()?;
            pede.AddProperty(UIA_BoundingRectanglePropertyId)?;
            let grupos = uia.CreatePropertyCondition(UIA_ControlTypePropertyId, &VARIANT::from(UIA_GroupControlTypeId.0))?;
            Ok(Olho { uia, grupos, pede })
        }
    }
    fn ilhas(&self, h: HWND) -> Result<Vec<Caixa>> {
        unsafe {
            let todas = self.uia.ElementFromHandle(h)?.FindAllBuildCache(TreeScope_Children, &self.grupos, &self.pede)?;
            (0..todas.Length()?).map(|i| todas.GetElement(i)?.CachedBoundingRectangle().map(caixa)).collect()
        }
    }
    fn lugar(&self) -> Option<(Lugar, Tela)> {
        let (h, mut tela) = janela()?;
        if em_tela_cheia(&tela) {
            return None;
        }
        tela.escala *= tamanho();
        Some((achar(&self.ilhas(h).ok()?, tela.area, tela.escala)?, tela))
    }
}

thread_local!(static MEXEU: Cell<bool> = const { Cell::new(true) });
unsafe extern "system" fn ouvir(_: HWINEVENTHOOK, _: u32, _: HWND, objeto: i32, _: i32, _: u32, _: u32) {
    if objeto == OBJID_WINDOW.0 {
        MEXEU.set(true);
    }
}
fn mensagens() {
    let mut m = MSG::default();
    while unsafe { PeekMessageW(&mut m, None, 0, 0, PM_REMOVE) }.as_bool() {
        unsafe { DispatchMessageW(&m) };
    }
}

/// Fica nisto para sempre, em uma linha de execução própria. Uma mudança do Smooth ou da janela da frente faz olhar na hora;
/// sem nenhuma, uma conferência a cada 2 segundos.
pub fn vigiar(diz: impl Fn(Visto)) -> Result<()> {
    unsafe {
        CoInitializeEx(None, COINIT_MULTITHREADED).ok()?;
        let olho = Olho::novo()?;
        SetWinEventHook(EVENT_SYSTEM_FOREGROUND, EVENT_SYSTEM_FOREGROUND, None, Some(ouvir), 0, 0, WINEVENT_OUTOFCONTEXT | WINEVENT_SKIPOWNPROCESS);
        let (mut gancho, mut dono) = (HWINEVENTHOOK::default(), 0);
        let (mut ultimo, mut tema) = (None, None);
        let mut olhou = Instant::now() - Duration::from_secs(9);
        loop {
            mensagens();
            if !MEXEU.get() && olhou.elapsed() < Duration::from_secs(2) {
                MsgWaitForMultipleObjects(None, false, 2000, QS_ALLINPUT);
                continue;
            }
            // Várias mudanças seguidas valem por uma.
            std::thread::sleep(Duration::from_millis(90).saturating_sub(olhou.elapsed()).max(Duration::from_millis(15)));
            mensagens();
            MEXEU.set(false);
            olhou = Instant::now();
            let mut pid = 0;
            if let Some((h, _)) = janela() {
                GetWindowThreadProcessId(h, Some(&mut pid));
            }
            if pid != 0 && pid != dono {
                let _ = UnhookWinEvent(gancho);
                gancho = SetWinEventHook(EVENT_OBJECT_SHOW, EVENT_OBJECT_LOCATIONCHANGE, None, Some(ouvir), pid, 0, WINEVENT_OUTOFCONTEXT);
                dono = pid;
            }
            let agora = olho.lugar();
            if ultimo != Some(agora) {
                ultimo = Some(agora);
                diz(Visto::Lugar(agora));
            }
            let salvo = std::fs::metadata(arquivo_smooth()).and_then(|m| m.modified()).ok();
            if tema.replace(salvo).is_some_and(|t| t != salvo) {
                diz(Visto::Tema);
            }
        }
    }
}
