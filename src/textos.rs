//! Tudo o que se lê na tela, em cada idioma. Um terceiro idioma é mais uma coluna.
use std::sync::atomic::{AtomicU8, Ordering};
use windows::Win32::Globalization::GetUserDefaultUILanguage;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Idioma {
    Portugues,
    Ingles,
}
impl Idioma {
    /// O que se pede ao Home Assistant e ao Windows.
    pub fn codigo(self) -> &'static str {
        match self {
            Idioma::Portugues => "pt-BR",
            Idioma::Ingles => "en",
        }
    }
    /// `smooth` é o código escolhido na barra, ou `auto`. O que não se fala aqui segue o Windows; sem português, inglês.
    pub fn escolher(smooth: &str) -> Idioma {
        const PORTUGUES: u16 = 0x16;
        let raiz = |s: &str| s.split(['-', '_']).next().unwrap_or("").to_lowercase();
        match raiz(smooth).as_str() {
            "pt" => Idioma::Portugues,
            "en" => Idioma::Ingles,
            _ if unsafe { GetUserDefaultUILanguage() } & 0x3ff == PORTUGUES => Idioma::Portugues,
            _ => Idioma::Ingles,
        }
    }
}

static ATUAL: AtomicU8 = AtomicU8::new(0);
#[cfg(test)]
thread_local! {
    /// Um teste em outro idioma não pode mudar os que correm ao lado.
    static SO_AQUI: std::cell::Cell<Option<Idioma>> = const { std::cell::Cell::new(None) };
}
/// Troca o idioma. Diz se era outro.
pub fn definir(i: Idioma) -> bool {
    ATUAL.swap(i as u8, Ordering::Relaxed) != i as u8
}
pub fn idioma() -> Idioma {
    #[cfg(test)]
    if let Some(i) = SO_AQUI.get() {
        return i;
    }
    if ATUAL.load(Ordering::Relaxed) == Idioma::Ingles as u8 {
        Idioma::Ingles
    } else {
        Idioma::Portugues
    }
}
#[cfg(test)]
pub fn em<R>(i: Idioma, f: impl FnOnce() -> R) -> R {
    SO_AQUI.set(Some(i));
    let r = f();
    SO_AQUI.set(None);
    r
}

macro_rules! textos {
    ($($nome:ident: $pt:literal, $en:literal;)*) => {
        #[derive(Clone, Copy, Debug, PartialEq, Eq)]
        pub enum T { $($nome),* }
        #[cfg(test)]
        const TODOS: &[T] = &[$(T::$nome),*];
        impl T {
            pub fn no(self, i: Idioma) -> &'static str {
                match (self, i) { $((T::$nome, Idioma::Portugues) => $pt, (T::$nome, Idioma::Ingles) => $en,)* }
            }
        }
    };
}
impl T {
    pub fn s(self) -> &'static str {
        self.no(idioma())
    }
    /// Com cada `{}` trocado, na ordem.
    pub fn com(self, valores: &[&str]) -> String {
        let mut partes = self.s().split("{}");
        let comeco = partes.next().unwrap_or("").to_string();
        partes.zip(valores).fold(comeco, |s, (p, v)| s + v + p)
    }
}

textos! {
    ConectarCasa: "Conectar casa", "Connect home";
    EntrarDeNovo: "Entrar de novo", "Sign in again";
    Conectando: "Conectando…", "Connecting…";
    SemConexao: "Sem conexão", "Offline";
    TentandoDeNovo: "Sem conexão. Tentando…", "Offline. Trying again…";
    Conectado: "Conectado", "Connected";
    Aberto: "{} aberto", "{} open";
    TudoApagado: "Tudo apagado", "Lights off";
    UmaLuz: "1 luz", "1 light";
    MuitasLuzes: "{} luzes", "{} lights";
    Desconhecido: "Desconhecido", "Unknown";
    Indisponivel: "Indisponível", "Unavailable";
    Ligada: "Ligada", "On";
    Desligada: "Desligada", "Off";
    Casa: "Casa", "Home";
    TvESom: "TV e som", "TV and audio";
    Tvs: "TVs", "TVs";
    Tomadas: "Tomadas", "Switches";
    Sensores: "Sensores", "Sensors";
    Luzes: "Luzes", "Lights";
    Escolhidos: "Escolhidos", "Selected";
    NadaParaMostrar: "Nada para mostrar. Escolha favoritos na engrenagem.", "Nothing to show. Pick favorites with the gear.";
    Esperando: "Esperando o Home Assistant.", "Waiting for Home Assistant.";
    ProtegidoSumiu: "Um item protegido sumiu", "A protected item is gone";
    AbrirCasa: "Abrir Home Assistant", "Open Home Assistant";
    EscolherFavoritos: "Escolher favoritos", "Pick favorites";
    Pronto: "Pronto", "Done";
    DigiteUmNome: "Digite um nome ou cômodo", "Type a name or room";
    NadaEncontrado: "Nada encontrado para “{}”.", "Nothing found for “{}”.";
    NadaEscolhido: "Nada escolhido. Veja as outras abas ou digite um nome.", "Nothing selected. Try the other tabs or type a name.";
    NadaDesteTipo: "Nada deste tipo na sua casa.", "Nothing of this kind in your home.";
    UsoLuzes: "luzes", "lights";
    UsoTvs: "TVs", "TVs";
    UsoTomadas: "tomadas", "switches";
    UsoSensores: "sensores", "sensors";
    SoCabem: "Só cabem {} {}. Desmarque uma opção antes.", "Only {} {} fit. Clear one first.";
    Virtuais: "Interruptores virtuais", "Virtual switches";
    Outros: "Outros", "Others";
    ConectarAoHa: "Conectar ao Home Assistant", "Connect to Home Assistant";
    TermineNoNavegador: "Termine de entrar no navegador.", "Finish signing in in your browser.";
    NenhumaCasa: "Não encontrei nenhuma casa. Digite o endereço:", "No home found. Type the address:";
    Procurando: "Procurando na sua rede…", "Searching your network…";
    EscolhaACasa: "Escolha a sua casa:", "Choose your home:";
    OEndereco: "O endereço da sua casa:", "Your home’s address:";
    PorExemplo: "Por exemplo, casa.local:8123", "For example, homeassistant.local:8123";
    Cancelar: "Cancelar", "Cancel";
    PassoPerfil: "1. Abra seu perfil e crie um token de longa duração.", "1. Open your profile and create a long-lived token.";
    PassoCopiar: "2. Copie o token e volte aqui para colar.", "2. Copy the token and come back here to paste it.";
    AbrirPerfil: "Abrir perfil", "Open profile";
    ColarToken: "Colar token", "Paste token";
    UsarToken: "Usar um token", "Use a token";
    Entrar: "Entrar", "Sign in";
    DigitarEndereco: "Digitar o endereço", "Type the address";
    NadaMudaAinda: "Nada muda aqui até você entrar.", "Nothing changes here until you sign in.";
    AcessoVenceu: "Seu acesso venceu. Entre de novo.", "Your access has expired. Sign in again.";
    TokenCifrado: "O token fica cifrado neste computador.", "The token is stored encrypted on this PC.";
    SenhaNoNavegador: "A senha se digita no navegador, nunca aqui.", "You type your password in the browser, never here.";
    SuaCasa: "Sua casa", "Your home";
    Desconectando: "Desconectando…", "Disconnecting…";
    Desconectado: "Desconectado.", "Disconnected.";
    FaltaRemoverAcesso: "Falta remover o acesso no seu perfil da casa.", "Remove the access in your Home Assistant profile.";
    FaltaRemoverToken: "Falta remover o token no seu perfil da casa.", "Remove the token in your Home Assistant profile.";
    NaoApagou: "Não foi possível apagar o acesso daqui.", "Could not delete the access from this PC.";
    NaoGuardou: "Não foi possível guardar o acesso.", "Could not store the access.";
    NaoSalvou: "Não consegui salvar.", "Could not save.";
    ConfigComErro: "O config.toml tem um erro.", "config.toml has an error.";
    SoComPkce: "Só com o Home Assistant 2026.10 ou mais novo.", "Needs Home Assistant 2026.10 or newer.";
    SemResposta: "Este endereço não respondeu.", "This address did not answer.";
    Demorou: "O tempo para entrar acabou. Tente de novo.", "Signing in took too long. Try again.";
    NaoAutorizou: "O Home Assistant não autorizou. Tente de novo.", "Home Assistant did not allow it. Try again.";
    NaoEEndereco: "O texto copiado não parece um endereço.", "The copied text does not look like an address.";
    NaoEToken: "O texto copiado não parece um token.", "The copied text does not look like a token.";
    EnderecoErrado: "Esse endereço não parece certo.", "That address does not look right.";
    EnderecoAntes: "Digite antes o endereço da casa.", "Type your home’s address first.";
    Desligar: "Desligar?", "Turn off?";
    VaiPerguntar: "Desligar vai pedir um segundo clique.", "Turning it off will take a second click.";
    NaoPergunta: "Desligar volta a ser um clique só.", "Turning it off is a single click again.";
    AparelhoMudo: "O aparelho não respondeu.", "The device did not respond.";
    CliqueDeNovo: "Clique de novo para desligar", "Click again to turn it off";
    NaoAceitou: "A casa não aceitou o pedido.", "The request was refused.";
    SemConexaoComACasa: "Sem conexão com a casa.", "Not connected to your home.";
    MenuResumo: "Resumo", "Summary";
    MenuIcones: "Ícones", "Icons";
    MenuDiscreta: "Discreta", "Discreet";
    MenuIniciar: "Iniciar com o Windows", "Start with Windows";
    MenuDesconectar: "Desconectar do Home Assistant…", "Disconnect from Home Assistant…";
    MenuSair: "Sair da Casa Pill", "Quit Casa Pill";
    PerguntaDesconectar: "Desconectar do Home Assistant?\n\nOs favoritos ficam, mas para voltar será preciso entrar de novo.", "Disconnect from Home Assistant?\n\nYour favorites stay, but you will have to sign in again.";
    NaoComecou: "A Casa Pill não pôde começar.\n\n{}", "Casa Pill could not start.\n\n{}";
    PerguntaInstalar: "Instalar a Casa Pill?\n\nSim: copia o programa para a sua pasta de usuário e cria o atalho. Não pede administrador.\nNão: só abre agora, para experimentar.", "Install Casa Pill?\n\nYes: copies the program to your user folder and creates the shortcut. No administrator needed.\nNo: just opens it now, to try it out.";
    PerguntaIniciar: "Abrir a Casa Pill junto com o Windows?", "Open Casa Pill when Windows starts?";
    NaoInstalou: "Não foi possível instalar.\n\n{}", "Could not install.\n\n{}";
    PerguntaDesinstalar: "Desinstalar a Casa Pill?", "Uninstall Casa Pill?";
    PerguntaApagarTudo: "Apagar também os favoritos, a configuração e o acesso à casa?\n\nNão: ficam guardados para uma próxima instalação.", "Also delete your favorites, settings and access to your home?\n\nNo: they are kept for the next time you install.";
    Removida: "A Casa Pill foi removida.", "Casa Pill was removed.";
    SemSmooth: "A Casa Pill fica ao lado da barra do Smooth, que não está aberto.\n\nEla continua aberta e aparece assim que o Smooth abrir.", "Casa Pill sits next to the Smooth bar, which is not running.\n\nIt stays open and shows up as soon as Smooth starts.";
    PaginaNegada: "Acesso não autorizado", "Access not allowed";
    PaginaVolte: "Volte à Casa Pill para tentar de novo.", "Go back to Casa Pill to try again.";
    PaginaPronto: "Pronto", "All set";
    PaginaConectada: "A Casa Pill está conectada. Pode fechar esta aba.", "Casa Pill is connected. You can close this tab.";
    PaginaErro: "Não deu certo", "It did not work";
    PaginaNada: "Nada aqui", "Nothing here";
    PaginaOutra: "Este login não é o que a Casa Pill começou", "This is not the sign-in that Casa Pill started";
    PaginaRetome: "Volte a ela e tente de novo.", "Go back to it and try again.";
    Temperatura: "Temperatura", "Temperature";
    Umidade: "Umidade", "Humidity";
    UmidadeDoSolo: "Umidade do solo", "Soil moisture";
    Potencia: "Potência", "Power";
    PotenciaAparente: "Potência aparente", "Apparent power";
    Energia: "Energia", "Energy";
    Corrente: "Corrente", "Current";
    Tensao: "Tensão", "Voltage";
    Bateria: "Bateria", "Battery";
    Luminosidade: "Luminosidade", "Illuminance";
    Pressao: "Pressão", "Pressure";
    Gas: "Gás", "Gas";
    Agua: "Água", "Water";
    Vento: "Vento", "Wind";
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn nenhum_texto_falta_em_um_idioma() {
        for t in TODOS {
            let (p, i) = (t.no(Idioma::Portugues), t.no(Idioma::Ingles));
            assert!(!p.trim().is_empty() && !i.trim().is_empty(), "{t:?}");
            assert_eq!(p.matches("{}").count(), i.matches("{}").count(), "{t:?}");
            // O ponto e as reticências dizem que tipo de texto é.
            let fim = |s: &str| s.chars().last().filter(|c| matches!(c, '.' | '…' | ':'));
            assert_eq!(fim(p), fim(i), "{t:?}");
        }
    }
    #[test]
    fn troca_os_valores_na_ordem() {
        assert_eq!(T::SoCabem.com(&["6", "luzes {}"]), "Só cabem 6 luzes {}. Desmarque uma opção antes.");
        assert_eq!(em(Idioma::Ingles, || T::Aberto.com(&["Gate"])), "Gate open");
    }
    #[test]
    fn o_idioma_do_smooth_vale_mais() {
        assert_eq!(["pt", "pt-BR", "pt_PT", "en", "en-GB"].map(Idioma::escolher), [Idioma::Portugues, Idioma::Portugues, Idioma::Portugues, Idioma::Ingles, Idioma::Ingles]);
        assert_eq!(Idioma::escolher("ja"), Idioma::escolher("auto"), "o que não se fala aqui segue o Windows");
    }
}
