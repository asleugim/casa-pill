//! O que fica no disco: a configuração, o token cifrado e, só para leitura, o tema do Smooth.
use crate::textos::Idioma;
use serde::{Deserialize, Serialize};
use smooth_compose::{Backdrop, GlassStyle};
use smooth_motion::{Motion, Speed, Style};
use smooth_shapes::color::{readable, rgb, Color, Palette};
use std::collections::BTreeMap;
use std::path::PathBuf;
use std::rc::Rc;
use windows::core::*;
use windows::Win32::Foundation::{LocalFree, ERROR_SUCCESS, HLOCAL};
use windows::Win32::Security::Cryptography::*;
use windows::Win32::System::Registry::*;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum Forma {
    #[default]
    Resumo,
    Icones,
    Discreta,
}
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Config {
    /// Vazio até se entrar em uma casa.
    pub url: String,
    pub forma: Forma,
    /// Entidades do painel, na ordem. Vazio: uma seleção inicial.
    pub favoritos: Vec<String>,
    /// O que só desliga com um segundo clique.
    pub confirmar: Vec<String>,
    /// Nomes para usar no lugar dos do Home Assistant, por item. Uma tabela fica no fim do arquivo.
    pub nomes: BTreeMap<String, String>,
}

/// Fora de `AppData`, onde programas instalados pela loja enxergam uma cópia própria.
pub fn pasta() -> PathBuf {
    PathBuf::from(std::env::var_os("USERPROFILE").unwrap_or_default()).join(".casa-pill")
}
/// Troca o arquivo inteiro de uma vez, para uma queda de energia não deixar metade.
fn gravar(nome: &str, dados: &[u8]) -> std::io::Result<()> {
    std::fs::create_dir_all(pasta())?;
    let (novo, certo) = (pasta().join(format!("{nome}.novo")), pasta().join(nome));
    std::fs::write(&novo, dados)?;
    std::fs::rename(novo, certo)
}
impl Config {
    /// O erro diz por que o arquivo que existe não pôde ser lido; ele não é sobrescrito nesse caso.
    pub fn ler() -> std::result::Result<Config, String> {
        match std::fs::read_to_string(pasta().join("config.toml")) {
            Ok(t) => toml::from_str(&t).map_err(|e| e.to_string()),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
                let c = Config::default();
                c.gravar();
                Ok(c)
            }
            Err(e) => Err(e.to_string()),
        }
    }
    /// O Home Assistant trocou o identificador de um item: ele continua favorito, com o mesmo nome e protegido. Diz se mudou algo.
    pub fn renomear(&mut self, antes: &str, depois: &str) -> bool {
        let mut mudou = false;
        for lista in [&mut self.favoritos, &mut self.confirmar] {
            let Some(i) = lista.iter().position(|x| x == antes) else { continue };
            mudou = true;
            if lista.iter().any(|x| x == depois) {
                lista.remove(i);
            } else {
                lista[i] = depois.into();
            }
        }
        if let Some(n) = self.nomes.remove(antes) {
            mudou = true;
            self.nomes.insert(depois.into(), n);
        }
        mudou
    }
    pub fn gravar(&self) -> bool {
        toml::to_string_pretty(self).is_ok_and(|t| gravar("config.toml", t.as_bytes()).is_ok())
    }
}

fn dpapi(dados: &[u8], fechar: bool) -> Option<Vec<u8>> {
    let entra = CRYPT_INTEGER_BLOB { cbData: dados.len() as u32, pbData: dados.as_ptr() as _ };
    let mut sai = CRYPT_INTEGER_BLOB::default();
    unsafe {
        if fechar {
            CryptProtectData(&entra, w!("Casa Pill"), None, None, None, CRYPTPROTECT_UI_FORBIDDEN, &mut sai).ok()?;
        } else {
            CryptUnprotectData(&entra, None, None, None, None, CRYPTPROTECT_UI_FORBIDDEN, &mut sai).ok()?;
        }
        let v = std::slice::from_raw_parts(sai.pbData, sai.cbData as usize).to_vec();
        std::ptr::write_bytes(sai.pbData, 0, sai.cbData as usize);
        LocalFree(Some(HLOCAL(sai.pbData as _)));
        Some(v)
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Tipo {
    /// Entrou pelo navegador; o segredo é o token de renovação.
    Login,
    /// Um token de longa duração, criado à mão no perfil.
    Token,
}
/// O que deixa a Casa Pill entrar em uma casa. Só vale para o endereço que está nele.
#[derive(Clone, PartialEq, Serialize, Deserialize)]
pub struct Acesso {
    pub tipo: Tipo,
    pub url: String,
    /// A renovação exige exatamente o do login.
    #[serde(default)]
    pub client_id: String,
    pub segredo: String,
}
/// Sem o segredo, para ele não aparecer em lugar nenhum por descuido.
impl std::fmt::Debug for Acesso {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Acesso({:?})", self.tipo)
    }
}
/// O arquivo de antes guardava só o texto do token, que era da casa da configuração.
fn entender_acesso(dados: Vec<u8>, url: &str) -> Option<Acesso> {
    let texto = String::from_utf8(dados).ok()?;
    let a = if parece_token(&texto) { Acesso { tipo: Tipo::Token, url: url.into(), client_id: String::new(), segredo: texto } } else { serde_json::from_str(&texto).ok()? };
    // Quem muda o endereço na configuração muda de casa, e o acesso não vai junto.
    crate::web::mesma(&a.url, url).then_some(a)
}
pub fn ler_acesso(url: &str) -> Option<Acesso> {
    entender_acesso(dpapi(&std::fs::read(pasta().join("token.bin")).ok()?, false)?, url)
}
pub fn guardar_acesso(a: &Acesso) -> bool {
    serde_json::to_vec(a).ok().and_then(|t| dpapi(&t, true)).is_some_and(|d| gravar("token.bin", &d).is_ok())
}
/// Diz se não sobrou nenhum.
pub fn apagar_acesso() -> bool {
    std::fs::remove_file(pasta().join("token.bin")).map_or_else(|e| e.kind() == std::io::ErrorKind::NotFound, |_| true)
}
/// Um texto que pode ser um token: uma palavra só, comprida e simples.
pub fn parece_token(t: &str) -> bool {
    (40..=4096).contains(&t.len()) && t.bytes().all(|b| b.is_ascii_alphanumeric() || b"-_.".contains(&b))
}

fn numero(raiz: HKEY, chave: PCWSTR, nome: PCWSTR) -> Option<u32> {
    let (mut v, mut n) = (0u32, 4u32);
    let r = unsafe { RegGetValueW(raiz, chave, nome, RRF_RT_REG_DWORD, None, Some(&mut v as *mut _ as _), Some(&mut n)) };
    (r == ERROR_SUCCESS).then_some(v)
}

#[derive(Deserialize)]
#[serde(default)]
struct Aparencia {
    theme: String,
    tint: f32,
    shadows: f32,
    corners: f32,
    accent: String,
    animations: String,
    style: String,
    speed: String,
    /// "live", "wallpaper" ou "solid".
    glass: String,
    /// "normal", "clear" ou "off".
    border: String,
    font: String,
}
impl Default for Aparencia {
    fn default() -> Self {
        Aparencia {
            theme: "auto".into(),
            tint: 0.62,
            shadows: 100.0,
            corners: 100.0,
            accent: "windows".into(),
            animations: "windows".into(),
            style: "springy".into(),
            speed: "normal".into(),
            glass: "live".into(),
            border: "normal".into(),
            font: String::new(),
        }
    }
}
#[derive(Deserialize, Default)]
#[serde(default)]
struct DoSmooth {
    look: Aparencia,
    general: Geral,
}
#[derive(Deserialize)]
#[serde(default)]
struct Geral {
    size: f32,
    /// `auto` ou o código de um idioma.
    language: String,
}
impl Default for Geral {
    fn default() -> Self {
        Geral { size: 100.0, language: "auto".into() }
    }
}
fn do_smooth() -> DoSmooth {
    std::fs::read_to_string(arquivo_smooth()).ok().and_then(|t| toml::from_str(&t).ok()).unwrap_or_default()
}
/// O tamanho da barra que se escolheu no Smooth; 1 é o de fábrica.
pub fn tamanho() -> f32 {
    Some(do_smooth().general.size / 100.0).filter(|t| (0.5..=2.0).contains(t)).unwrap_or(1.0)
}
/// O idioma que se escolheu no Smooth.
pub fn idioma() -> Idioma {
    Idioma::escolher(&do_smooth().general.language)
}
/// A linha em volta do vidro, em cima e embaixo, quando não é a de fábrica.
fn contorno(qual: &str, escuro: bool) -> Option<(Color, Color)> {
    let c = match (qual, escuro) {
        ("clear", true) => Color::WHITE.alpha(0.45),
        ("clear", false) => Color::BLACK.alpha(0.30),
        ("off", _) => Color::WHITE.alpha(0.0),
        _ => return None,
    };
    Some((c, c.alpha(c.a * 0.6)))
}
#[derive(Clone, Debug, PartialEq)]
pub struct Tema {
    pub cores: Palette,
    pub motion: Motion,
    pub sombra: f32,
    pub cantos: f32,
    /// Sem nada atrás do vidro.
    pub liso: bool,
    pub fonte: String,
}
pub fn arquivo_smooth() -> PathBuf {
    PathBuf::from(std::env::var_os("LOCALAPPDATA").unwrap_or_default()).join(r"Smooth\config.toml")
}
/// O mesmo tema do Smooth. O que faltar ou não der para entender fica como ele viria de fábrica.
pub fn tema() -> Tema {
    let look = do_smooth().look;
    let pessoal = |nome| numero(HKEY_CURRENT_USER, w!(r"Software\Microsoft\Windows\CurrentVersion\Themes\Personalize"), nome);
    let claro = pessoal(w!("SystemUsesLightTheme")) == Some(1);
    let escuro = match look.theme.as_str() {
        "dark" => true,
        "light" => false,
        _ => !claro,
    };
    // O registro guarda a cor ao contrário: azul, verde, vermelho.
    let janela = numero(HKEY_CURRENT_USER, w!(r"Software\Microsoft\Windows\DWM"), w!("AccentColor")).map_or(0x2f7cf6, |v| (v & 255) << 16 | v & 0xff00 | v >> 16 & 255);
    let cor = Color::parse(&look.accent).unwrap_or(rgb(janela));
    let cor = if escuro { readable(cor) } else { cor };
    let mut cores = Palette::new(escuro, cor, look.tint);
    cores.rim = contorno(&look.border, escuro).unwrap_or(cores.rim);
    Tema {
        cores,
        motion: Motion {
            style: if look.style == "calm" { Style::Calm } else { Style::Springy },
            speed: match look.speed.as_str() {
                "relaxed" => Speed::Relaxed,
                "snappy" => Speed::Snappy,
                _ => Speed::Normal,
            },
            reduced: look.animations == "off" || (look.animations == "windows" && !animacoes()),
        },
        sombra: look.shadows.clamp(0.0, 100.0) / 100.0 * if escuro { 1.0 } else { 0.55 },
        cantos: look.corners.clamp(0.0, 100.0) / 100.0,
        liso: look.glass == "solid" || pessoal(w!("EnableTransparency")) == Some(0),
        fonte: look.font,
    }
}
fn animacoes() -> bool {
    use windows::Win32::UI::WindowsAndMessaging::*;
    let mut on = BOOL(1);
    let _ = unsafe { SystemParametersInfoW(SPI_GETCLIENTAREAANIMATION, 0, Some(&mut on as *mut _ as _), SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0)) };
    on.as_bool()
}
impl Tema {
    pub fn vidro(&self, gfx: &Rc<smooth_compose::Gfx>, escala: f32) -> Result<GlassStyle> {
        GlassStyle::new(gfx, if self.liso { Backdrop::Solid } else { Backdrop::Live }, escala, (self.sombra, self.cantos), (0.0, 1.0))
    }
}

const RUN: PCWSTR = w!(r"Software\Microsoft\Windows\CurrentVersion\Run");
pub fn inicia_sozinho() -> bool {
    unsafe { RegGetValueW(HKEY_CURRENT_USER, RUN, w!("Casa Pill"), RRF_RT_REG_SZ, None, None, None) == ERROR_SUCCESS }
}
pub fn iniciar_sozinho(sim: bool) {
    unsafe {
        if !sim {
            let _ = RegDeleteKeyValueW(HKEY_CURRENT_USER, RUN, w!("Casa Pill"));
        } else if let Some(p) = Some(crate::instalar::lugar()).filter(|p| p.exists()).or_else(|| std::env::current_exe().ok()) {
            let v: Vec<u16> = format!("\"{}\" --junto", p.display()).encode_utf16().chain([0]).collect();
            let _ = RegSetKeyValueW(HKEY_CURRENT_USER, RUN, w!("Casa Pill"), REG_SZ.0, Some(v.as_ptr() as _), v.len() as u32 * 2);
        }
    }
}

#[cfg(test)]
mod testes {
    use super::*;
    #[test]
    fn os_nomes_vao_e_voltam() {
        let c = Config { nomes: [("light.pc".to_string(), "LED do computador".to_string())].into(), ..Config::default() };
        assert_eq!(toml::from_str::<Config>(&toml::to_string_pretty(&c).unwrap()).unwrap(), c);
    }
    #[test]
    fn a_borda_segue_a_escolha() {
        assert_eq!(contorno("normal", true), None);
        assert_eq!(contorno("off", false).unwrap().0.a, 0.0);
        let (cima, baixo) = contorno("clear", true).unwrap();
        assert!(cima.a > baixo.a && baixo.a > 0.2);
        let c: DoSmooth = toml::from_str("[general]\nsize = 115.0\n[look]\nborder = \"off\"").unwrap();
        assert_eq!((c.general.size, c.look.border.as_str(), c.look.glass.as_str()), (115.0, "off", "live"));
    }
    #[test]
    fn token_vai_e_volta_cifrado() {
        let t = "abc.DEF-123_".repeat(12);
        let fechado = dpapi(t.as_bytes(), true).unwrap();
        assert!(!fechado.windows(12).any(|w| w == b"abc.DEF-123_"));
        assert_eq!(dpapi(&fechado, false).unwrap(), t.as_bytes());
        assert!(dpapi(b"lixo", false).is_none());
    }
    #[test]
    fn o_acesso_e_de_uma_casa_so() {
        let velho = "eyJhbGci.OiJI_Uz-".repeat(10);
        let a = entender_acesso(velho.clone().into_bytes(), "http://casa:8123").unwrap();
        assert_eq!(a, Acesso { tipo: Tipo::Token, url: "http://casa:8123".into(), client_id: String::new(), segredo: velho.clone() });
        assert!(entender_acesso(velho.clone().into_bytes(), "").is_none(), "sem endereço não há para onde ir");
        let a = Acesso { tipo: Tipo::Login, client_id: "http://127.0.0.1:5/".into(), ..a };
        let novo = serde_json::to_vec(&a).unwrap();
        assert_eq!(entender_acesso(novo.clone(), "http://CASA:8123/"), Some(a.clone()));
        assert!(entender_acesso(novo, "http://outra:8123").is_none());
        assert!(entender_acesso(b"lixo".to_vec(), "http://casa:8123").is_none());
        assert!(!format!("{a:?}").contains(&velho[..8]), "o segredo não aparece");
    }
    #[test]
    fn a_troca_de_identificador_acompanha() {
        let s = |v: &[&str]| v.iter().map(|x| x.to_string()).collect::<Vec<_>>();
        let mut c = Config { favoritos: s(&["light.a", "switch.b", "light.c"]), confirmar: s(&["switch.b"]), nomes: [("switch.b".to_string(), "Servidor".to_string())].into(), ..Config::default() };
        assert!(c.renomear("switch.b", "switch.novo"));
        assert_eq!((c.favoritos.clone(), c.confirmar.clone(), c.nomes["switch.novo"].as_str()), (s(&["light.a", "switch.novo", "light.c"]), s(&["switch.novo"]), "Servidor"));
        assert!(!c.renomear("switch.b", "switch.x") && c.nomes.len() == 1);
        assert!(c.renomear("light.a", "light.c"));
        assert_eq!(c.favoritos, s(&["switch.novo", "light.c"]), "sem repetir");
    }
    #[test]
    fn so_aceita_o_que_parece_token() {
        assert!(parece_token(&"eyJhbGci.OiJI_Uz-".repeat(10)));
        for ruim in ["", "curto", &"tem espaço ".repeat(10), &"x".repeat(5000)] {
            assert!(!parece_token(ruim));
        }
    }
    #[test]
    fn configuracao() {
        let c: Config = toml::from_str("forma = \"icones\"").unwrap();
        assert_eq!((c.forma, c.url), (Forma::Icones, Config::default().url));
        assert!(c.confirmar.is_empty(), "cada casa protege o que quiser");
        assert_eq!(toml::from_str::<Config>(&toml::to_string_pretty(&c_com_favoritos()).unwrap()).unwrap(), c_com_favoritos());
    }
    fn c_com_favoritos() -> Config {
        Config { favoritos: vec!["light.a".into()], ..Default::default() }
    }
}
