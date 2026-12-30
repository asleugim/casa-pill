//! Pôr a Casa Pill na pasta de quem usa e tirá-la de lá. Nada aqui precisa de administrador.
use crate::cofre::{self, Config, Tipo};
use crate::janela;
use crate::textos::T;
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};
use windows::core::*;
use windows::Win32::System::Com::*;
use windows::Win32::System::Registry::*;
use windows::Win32::UI::Shell::*;

const REMOVER: PCWSTR = w!(r"Software\Microsoft\Windows\CurrentVersion\Uninstall\Casa Pill");

/// Onde o programa fica quando instalado.
pub fn lugar() -> PathBuf {
    cofre::pasta().join("casa-pill.exe")
}
/// Se é a cópia instalada que está rodando.
pub fn no_lugar() -> bool {
    let certo = |p: &Path| p.canonicalize().ok();
    std::env::current_exe().ok().and_then(|p| certo(&p)).is_some_and(|p| Some(p) == certo(&lugar()))
}
fn atalho() -> Result<PathBuf> {
    unsafe {
        let p = SHGetKnownFolderPath(&FOLDERID_Programs, KF_FLAG_CREATE, None)?;
        let s = p.to_string();
        CoTaskMemFree(Some(p.0 as _));
        Ok(PathBuf::from(s?).join("Casa Pill.lnk"))
    }
}
fn criar_atalho() -> Result<()> {
    unsafe {
        let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
        let l: IShellLinkW = CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER)?;
        l.SetPath(&HSTRING::from(lugar().as_path()))?;
        l.SetDescription(w!("Home Assistant pill for Smooth"))?;
        l.cast::<IPersistFile>()?.Save(&HSTRING::from(atalho()?.as_path()), true)
    }
}
/// A entrada em "Aplicativos instalados".
fn registrar() -> Result<()> {
    let exe = lugar().display().to_string();
    let texto = |nome: PCWSTR, v: &str| {
        let v: Vec<u16> = v.encode_utf16().chain([0]).collect();
        unsafe { RegSetKeyValueW(HKEY_CURRENT_USER, REMOVER, nome, REG_SZ.0, Some(v.as_ptr() as _), v.len() as u32 * 2).ok() }
    };
    let numero = |nome: PCWSTR, v: u32| unsafe { RegSetKeyValueW(HKEY_CURRENT_USER, REMOVER, nome, REG_DWORD.0, Some(&v as *const _ as _), 4).ok() };
    let kb = std::fs::metadata(lugar()).map_or(0, |m| (m.len() / 1024) as u32);
    [
        texto(w!("DisplayName"), "Casa Pill"),
        texto(w!("DisplayVersion"), env!("CARGO_PKG_VERSION")),
        texto(w!("Publisher"), "Casa Pill contributors"),
        texto(w!("DisplayIcon"), &exe),
        texto(w!("InstallLocation"), &cofre::pasta().display().to_string()),
        texto(w!("UninstallString"), &format!("\"{exe}\" --desinstalar")),
        texto(w!("QuietUninstallString"), &format!("\"{exe}\" --desinstalar --calado")),
        numero(w!("EstimatedSize"), kb),
        numero(w!("NoModify"), 1),
        numero(w!("NoRepair"), 1),
    ]
    .into_iter()
    .collect()
}
/// Repete enquanto o programa que estava aberto não larga o arquivo.
fn insistir<R>(mut f: impl FnMut() -> std::io::Result<R>) -> std::io::Result<R> {
    let fim = Instant::now() + Duration::from_secs(6);
    loop {
        match f() {
            Err(_) if Instant::now() < fim => std::thread::sleep(Duration::from_millis(200)),
            r => return r,
        }
    }
}
/// Copia, registra e abre. Uma versão que já esteja lá é trocada, e o que ela guardou fica.
pub fn instalar(calado: bool) -> std::result::Result<(), String> {
    janela::encerrar_outra();
    if !no_lugar() {
        let novo = cofre::pasta().join("casa-pill.exe.novo");
        let copiar = || {
            std::fs::create_dir_all(cofre::pasta())?;
            std::fs::copy(std::env::current_exe()?, &novo)?;
            insistir(|| std::fs::rename(&novo, lugar()))
        };
        if let Err(e) = copiar() {
            let _ = std::fs::remove_file(&novo);
            return Err(e.to_string());
        }
    }
    criar_atalho().and_then(|_| registrar()).map_err(|e| e.to_string())?;
    // Quem já iniciava com o Windows continua, agora desta pasta.
    if cofre::inicia_sozinho() || !calado && janela::perguntar(T::PerguntaIniciar.s()) {
        cofre::iniciar_sozinho(true);
    }
    insistir(|| std::process::Command::new(lugar()).arg("--junto").spawn()).map(drop).map_err(|e| e.to_string())
}
/// Tira tudo o que a instalação pôs. A configuração e o acesso só saem se a pessoa quiser.
pub fn desinstalar(calado: bool) {
    if !calado && !janela::perguntar(T::PerguntaDesinstalar.s()) {
        return;
    }
    let tudo = !calado && janela::perguntar(T::PerguntaApagarTudo.s());
    janela::encerrar_outra();
    let mut falta = None;
    if tudo {
        // Um acesso que não se cancelou continua valendo na casa, e só a pessoa pode tirá-lo.
        if let Some(a) = cofre::ler_acesso(&Config::ler().unwrap_or_default().url) {
            if !crate::entrada::revogar(&a) {
                falta = Some(if a.tipo == Tipo::Login { T::FaltaRemoverAcesso } else { T::FaltaRemoverToken });
            }
        }
        for nome in ["config.toml", "config.toml.novo", "token.bin", "token.bin.novo"] {
            let _ = std::fs::remove_file(cofre::pasta().join(nome));
        }
    }
    cofre::iniciar_sozinho(false);
    if let Ok(a) = atalho() {
        let _ = std::fs::remove_file(a);
    }
    unsafe {
        let _ = RegDeleteTreeW(HKEY_CURRENT_USER, REMOVER);
    }
    remover_programa();
    let _ = std::fs::remove_dir(cofre::pasta());
    if !calado {
        janela::avisar(&[Some(T::Removida), falta].into_iter().flatten().map(T::s).collect::<Vec<_>>().join("\n\n"));
    }
}
/// Um programa aberto não se apaga, mas pode mudar de pasta: ele sai da dela e é apagado quando fechar.
fn remover_programa() {
    if !no_lugar() {
        let _ = insistir(|| match std::fs::remove_file(lugar()) {
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
            r => r,
        });
        return;
    }
    let mut onde = std::env::temp_dir().join(format!("casa-pill-{}.old", std::process::id()));
    if std::fs::rename(lugar(), &onde).is_err() {
        onde = lugar();
    }
    const SEM_JANELA: u32 = 0x0800_0000;
    let sobra = format!("/d /c for /l %i in (1,1,60) do @if exist \"{0}\" (del /q \"{0}\" >nul 2>&1 & ping -n 2 127.0.0.1 >nul)", onde.display());
    let _ = std::process::Command::new("cmd.exe").raw_arg(sobra).current_dir(std::env::temp_dir()).creation_flags(SEM_JANELA).spawn();
}
