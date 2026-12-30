//! Junta a casa, a rede, a barra e as janelas. Tudo aqui acontece em uma só linha de execução.
use crate::barra::{self, Tela, Visto};
use crate::casa::{cabem, Casa, Entidade, Painel, Pedido, Resumo, Tipo};
use crate::cofre::{self, Acesso, Config, Forma, Tema};
use crate::confirma::{Confirma, Resposta};
use crate::entrada::{self, Recusa};
use crate::escolha::{linhas, Aba, Escolha};
use crate::icones::Icones;
use crate::janela;
use crate::lugar::{Caixa, Lugar};
use crate::peca::{Luz, Meio, Peca, Troca};
use crate::procura::{self, Achada};
use crate::rede::{self, Aviso, Ordem, Situacao};
use crate::rolo::{self, Rolo};
use crate::tela::{self, Ato, Entrada, Item, Modo, Parte, Passo, Vista};
use crate::textos::{self, Idioma, T};
use crate::web;
use serde_json::json;
use smooth_compose::play::{Away, Carrier};
use smooth_compose::{Gfx, GlassStyle, Shape};
use smooth_motion::Spring;
use smooth_shapes::geom::{rect, Rect};
use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{channel, Receiver, Sender};
use std::sync::Arc;
use std::time::{Duration, Instant};
use windows::core::*;
use windows::Win32::Foundation::*;
use windows::Win32::System::Power::*;
use windows::Win32::System::SystemServices::GUID_CONSOLE_DISPLAY_STATE;
use windows::Win32::System::WinRT::Composition::ICompositorDesktopInterop;
use windows::Win32::System::WinRT::*;
use windows::Win32::UI::Controls::WM_MOUSELEAVE;
use windows::Win32::UI::HiDpi::*;
use windows::Win32::UI::Input::KeyboardAndMouse::*;
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::UI::Composition::Desktop::DesktopWindowTarget;

/// Há recados na fila.
const ACORDA: u32 = WM_APP + 1;
const RELOGIO: usize = 1;
/// Quanto uma mudança feita aqui espera pela confirmação da casa antes de voltar atrás.
const PACIENCIA: Duration = Duration::from_secs(6);
/// Uma TV demora a acordar.
const PACIENCIA_TV: Duration = Duration::from_secs(30);

/// Depois disto sem nenhuma resposta, diz-se que não há casa na rede. A procura continua.
const PROCURA: Duration = Duration::from_secs(5);

enum Recado {
    Casa(Aviso),
    Barra(Visto),
    Achei(Achada),
    /// Uma página que só o navegador pode mostrar.
    Abra(String),
    /// O fim do login que tem este aviso de parada.
    Entrou(Arc<AtomicBool>, std::result::Result<Acesso, Recusa>),
    /// Se o Home Assistant confirmou que o acesso acabou.
    Revogado(bool),
}
/// Leva recados de outras linhas de execução para esta.
#[derive(Clone)]
struct Correio(Sender<Recado>, isize);
impl Correio {
    fn mandar(&self, r: Recado) {
        let _ = self.0.send(r);
        let _ = unsafe { PostMessageW(Some(HWND(self.1 as _)), ACORDA, WPARAM(0), LPARAM(0)) };
    }
}

/// O que o painel é: a casa, a escolha ou um passo da entrada.
type Pagina = (Modo, Option<Passo>);
struct App {
    recados: Receiver<Recado>,
    ordens: Sender<Ordem>,
    correio: Correio,
    demo: bool,
    /// A configuração que existe não pôde ser lida, e não deve ser sobrescrita.
    presa: bool,
    cfg: Config,
    casa: Casa,
    painel: Painel,
    resumo: Resumo,
    situacao: Situacao,
    /// Como era cada coisa que mudamos na tela antes de a casa confirmar.
    esperando: HashMap<String, (Entidade, Instant)>,
    /// Um item que pede o segundo clique não existe mais na casa.
    sumiu: bool,
    entrada: Entrada,
    /// A procura por casas na rede: como pará-la e quando começou.
    procura: Option<(Arc<AtomicBool>, Instant)>,
    /// O login que espera pelo navegador.
    login: Option<Arc<AtomicBool>>,

    mostra: HWND,
    recebe: HWND,
    gfx: Rc<Gfx>,
    _alvo: DesktopWindowTarget,
    tema: Tema,
    estilo: GlassStyle,
    pilula: Peca,
    quadro: Peca,
    lugar: Option<(Lugar, Tela)>,
    /// Onde a janela que mostra está na tela.
    origem: (i32, i32),
    vista: bool,
    /// Leva a pílula para fora da tela e de volta.
    carro: Carrier,
    /// Quanto ela anda para isso, em pixels.
    fundo: f32,
    /// Quando ela acaba de sair.
    sumindo: Option<Instant>,

    aberto: bool,
    /// O painel está se recolhendo.
    fechando: bool,
    /// O que o painel mostrava: a página e, na escolha, a aba.
    pagina: Option<(Pagina, Option<Aba>)>,
    modo: Modo,
    rolagem: usize,
    roda: i32,
    escolha: Escolha,
    /// De quem era o teclado antes da busca.
    teclado_de: Option<HWND>,
    /// A barra de rolagem está sendo arrastada.
    rolando: bool,
    foco: Option<String>,
    recado: String,
    itens: Vec<Item>,
    /// A faixa do painel que rola, quanto dá para descer e quanto se desceu.
    janela: Option<Rect>,
    fim: f32,
    desce: f32,
    partes: Vec<Parte>,
    jeito: String,
    sobre: Option<Ato>,
    sobre_pilula: bool,
    apertou: Option<Alvo>,
    /// As cores da luz em foco estão à mostra.
    cores: bool,
    confirma: Confirma,
    /// O que está sendo arrastado, o último pedido e quando foi o último envio.
    arrasto: Option<(Ato, Pedido, Instant)>,
    botao_antes: bool,
    esc_antes: bool,
}
#[derive(Clone, Debug, PartialEq)]
enum Alvo {
    Pilula,
    Item(Ato),
    Vazio,
}
thread_local!(static APP: RefCell<Option<App>> = const { RefCell::new(None) });
/// Enquanto o aplicativo trabalha, o Windows pode chamar a janela de novo; essas chamadas não esperam por ele.
fn com<R>(f: impl FnOnce(&mut App) -> R) -> Option<R> {
    APP.with(|a| a.try_borrow_mut().ok()?.as_mut().map(f))
}

pub fn rodar(demo: bool) -> Result<()> {
    unsafe {
        let _ = SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
        let _fila = CreateDispatcherQueueController(DispatcherQueueOptions { dwSize: size_of::<DispatcherQueueOptions>() as u32, threadType: DQTYPE_THREAD_CURRENT, apartmentType: DQTAT_COM_STA })?;
        let (mostra, recebe) = janela::criar(Some(proc))?;
        let (diz, recados) = channel();
        let (ordens, pedidos) = channel();
        let (cfg, presa) = match Config::ler() {
            Ok(c) => (c, false),
            Err(_) => (Config::default(), true),
        };
        let correio = Correio(diz, recebe.0 as isize);
        let nomes = cfg.nomes.clone();
        let mut situacao = Situacao::Conectado;
        if !demo {
            let acesso = cofre::ler_acesso(&cfg.url);
            situacao = if acesso.is_some() { Situacao::Conectando } else { Situacao::SemAcesso };
            let c = correio.clone();
            std::thread::spawn(move || rede::rodar(acesso, pedidos, move |a| c.mandar(Recado::Casa(a))));
        }
        let c = correio.clone();
        std::thread::spawn(move || drop(barra::vigiar(move |v| c.mandar(Recado::Barra(v)))));

        let gfx = Gfx::new()?;
        let alvo = gfx.compositor.cast::<ICompositorDesktopInterop>()?.CreateDesktopWindowTarget(mostra, false)?;
        let raiz = gfx.compositor.CreateContainerVisual()?;
        alvo.SetRoot(&raiz)?;
        let tema = cofre::tema();
        let estilo = tema.vidro(&gfx, 1.0)?;
        let pilula = Peca::nova(&gfx, &estilo, &tema.cores, (1.0, 0.5))?;
        let quadro = Peca::nova(&gfx, &estilo, &tema.cores, (0.5, 1.0))?;
        let carro = Carrier::new(&gfx, &pilula.vidro)?;
        carro.stow()?;
        raiz.Children()?.InsertAtTop(&carro.visual)?;
        raiz.Children()?.InsertAtTop(&quadro.vidro.root)?;
        // O Windows avisa quando a tela apaga e acende.
        let _aviso = RegisterPowerSettingNotification(HANDLE(recebe.0), &GUID_CONSOLE_DISPLAY_STATE, DEVICE_NOTIFY_WINDOW_HANDLE);
        let mut app = App {
            recados,
            ordens,
            correio,
            demo,
            presa,
            cfg,
            casa: Casa::default(),
            painel: Painel::default(),
            resumo: Resumo::default(),
            situacao,
            esperando: HashMap::new(),
            sumiu: false,
            entrada: Entrada::default(),
            procura: None,
            login: None,
            mostra,
            recebe,
            // A pílula cresce para a esquerda; o painel, para cima.
            pilula,
            quadro,
            carro,
            fundo: 0.0,
            sumindo: None,
            gfx,
            _alvo: alvo,
            tema,
            estilo,
            lugar: None,
            origem: (0, 0),
            vista: false,
            aberto: false,
            fechando: false,
            pagina: None,
            modo: Modo::Casa,
            rolagem: 0,
            roda: 0,
            escolha: Escolha::default(),
            teclado_de: None,
            rolando: false,
            foco: None,
            recado: if presa { T::ConfigComErro.s().into() } else { String::new() },
            itens: vec![],
            janela: None,
            fim: 0.0,
            desce: 0.0,
            partes: vec![],
            jeito: String::new(),
            sobre: None,
            sobre_pilula: false,
            apertou: None,
            cores: false,
            confirma: Confirma::default(),
            arrasto: None,
            botao_antes: false,
            esc_antes: false,
        };
        app.casa.nomes = nomes;
        if demo {
            app.casa.trocar(&exemplo());
            let icone = |i: &str| json!({ "default": format!("mdi:{i}") });
            let tipos = json!({ "resources": { "sensor": { "_": icone("eye"), "temperature": icone("thermometer"), "humidity": icone("water-percent"), "power": icone("flash") } } });
            app.casa.icones = Icones::ler(&[], &tipos);
            let [c, a, e] = cadastros();
            app.casa.fichar(&c, &a, &e);
        }
        app.contar();
        APP.with(|a| *a.borrow_mut() = Some(app));
        let _ = PostMessageW(Some(recebe), ACORDA, WPARAM(0), LPARAM(0));

        let mut m = MSG::default();
        while GetMessageW(&mut m, None, 0, 0).0 > 0 {
            let _ = TranslateMessage(&m);
            DispatchMessageW(&m);
        }
        APP.with(|a| a.borrow_mut().take());
        Ok(())
    }
}

/// O nome de algo da casa inventada, no idioma da tela.
fn d(pt: &'static str, en: &'static str) -> &'static str {
    if textos::idioma() == Idioma::Ingles {
        en
    } else {
        pt
    }
}
/// Uma casa inventada, para ver a pílula sem se conectar a nada.
fn exemplo() -> serde_json::Value {
    let luz = |id: &str, nome: &str, on: bool, b: Option<u8>| json!({ "entity_id": format!("light.{id}"), "state": if on { "on" } else { "off" }, "attributes": { "friendly_name": nome, "brightness": b, "supported_color_modes": if b.is_some() { json!(["color_temp", "hs"]) } else { json!(["onoff"]) }, "color_mode": if on && b.is_some() { "color_temp" } else { "onoff" }, "color_temp_kelvin": 2700, "min_color_temp_kelvin": 2700, "max_color_temp_kelvin": 6500 } });
    let tomada = |id: &str, nome: &str, on: bool| json!({ "entity_id": format!("switch.{id}"), "state": if on { "on" } else { "off" }, "attributes": { "friendly_name": nome } });
    let sensor = |id: &str, nome: &str, v: &str, c: &str, u: &str| json!({ "entity_id": format!("sensor.{id}"), "state": v, "attributes": { "friendly_name": nome, "device_class": c, "unit_of_measurement": u } });
    let mut v = json!([
        luz("a_sala", d("Sala", "Living room"), true, Some(179)),
        luz("b_quarto", d("Quarto", "Bedroom"), false, None),
        luz("c_cozinha", d("Cozinha", "Kitchen"), true, None),
        luz("d_escritorio", d("Escritório", "Office"), false, None),
        tomada("a", d("Ventilador", "Fan"), false),
        tomada("b", "TV", true),
        tomada("c", d("Cafeteira", "Coffee"), false),
        tomada("d", d("Bomba", "Pump"), false),
        sensor("t", d("Sala", "Living room"), "24.6", "temperature", "°C"),
        sensor("u", T::Umidade.s(), "58", "humidity", "%"),
        sensor("p", d("Consumo", "Usage"), "312", "power", "W")
    ]);
    let lista = v.as_array_mut().expect("é uma lista");
    // Dois aparelhos que não confirmam o que fazem.
    for e in lista.iter_mut().filter(|e| e["entity_id"] == "light.d_escritorio" || e["entity_id"] == "switch.d") {
        e["attributes"]["assumed_state"] = json!(true);
    }
    lista.push(json!({ "entity_id": "media_player.tv", "state": "off", "attributes": { "friendly_name": d("TV do quarto", "Bedroom TV"), "device_class": "tv", "supported_features": 384 } }));
    lista.extend((0..180).map(|i| tomada(&format!("conteiner_{i:03}"), &format!("service-{i:03} {}", d("Contêiner", "Container")), i % 3 > 0)));
    lista.extend((0..400).map(|i| sensor(&format!("memoria_{i:03}"), &format!("service-{i:03} {}", d("Memória", "Memory")), "41.2", "data_size", "MB")));
    lista.extend(
        [d("Visitas", "Guests"), d("Férias", "Vacation")].iter().enumerate().map(|(i, n)| json!({ "entity_id": format!("input_boolean.v{i}"), "state": "off", "attributes": { "friendly_name": n } })),
    );
    v
}
fn cadastros() -> [serde_json::Value; 3] {
    let em = |id: &str, onde: &str| json!({ "ei": id, "ai": onde, "pl": "zha" });
    let mut e = vec![
        em("light.a_sala", "s"),
        em("light.b_quarto", "q"),
        em("light.c_cozinha", "c"),
        em("media_player.tv", "q"),
        em("switch.a", "q"),
        em("switch.b", "s"),
        em("switch.c", "c"),
        em("switch.d", "c"),
        em("sensor.t", "s"),
        em("sensor.u", "s"),
        em("sensor.p", "c"),
    ];
    e.extend((0..180).map(|i| json!({ "ei": format!("switch.conteiner_{i:03}"), "pl": "portainer" })));
    e.extend((0..400).map(|i| json!({ "ei": format!("sensor.memoria_{i:03}"), "pl": "portainer" })));
    [
        json!([{ "area_id": "s", "name": d("Sala", "Living room") }, { "area_id": "q", "name": d("Quarto", "Bedroom") }, { "area_id": "c", "name": d("Cozinha", "Kitchen") }]),
        json!([]),
        json!({ "entities": e }),
    ]
}

impl App {
    fn contar(&mut self) {
        self.painel = self.casa.painel(&self.cfg.favoritos);
        self.resumo = self.casa.resumo(&self.painel);
        // Só o que se liga daqui precisa da proteção.
        let liga = |id: &str| matches!(id.split('.').next(), Some("light" | "switch" | "input_boolean" | "fan" | "media_player"));
        self.sumiu = !self.demo && self.situacao == Situacao::Conectado && self.cfg.confirmar.iter().any(|id| liga(id) && !self.casa.todas.contains_key(id));
    }
    fn sem_acesso(&self) -> bool {
        matches!(self.situacao, Situacao::SemAcesso | Situacao::Vencido)
    }
    fn vista(&self) -> Vista<'_> {
        Vista {
            casa: &self.casa,
            painel: &self.painel,
            resumo: &self.resumo,
            situacao: self.situacao,
            forma: self.cfg.forma,
            sobre_pilula: self.sobre_pilula,
            modo: self.modo,
            foco: self.foco.as_deref(),
            cores: self.cores,
            confirmando: self.confirma.de(),
            favoritos: &self.cfg.favoritos,
            rolagem: self.rolagem,
            escolha: &self.escolha,
            teclado: self.teclado_de.is_some() && janela::com_teclado(self.recebe),
            recado: &self.recado,
            entrada: &self.entrada,
            sumiu: self.sumiu,
            confirmar: &self.cfg.confirmar,
        }
    }
    fn escala(&self) -> f32 {
        self.lugar.map_or(1.0, |l| l.1.escala)
    }

    fn receber(&mut self) {
        let mut novo = false;
        while let Ok(r) = self.recados.try_recv() {
            novo = true;
            match r {
                Recado::Casa(a) => self.da_casa(a),
                Recado::Barra(Visto::Lugar(l)) => {
                    if l.map(|l| l.1) != self.lugar.map(|l| l.1) && l.is_some() {
                        self.lugar = l;
                        self.nova_tela();
                    }
                    self.lugar = l;
                }
                Recado::Barra(Visto::Tema) => self.vestir(),
                Recado::Achei(a) => {
                    // Quem já está digitando continua digitando.
                    if self.entrada.passo == Passo::Casas && self.entrada.digita() && !self.entrada.endereco.is_empty() {
                        self.entrada.passo = Passo::Endereco;
                    }
                    procura::juntar(&mut self.entrada.casas, a);
                }
                Recado::Abra(u) => janela::abrir(&u),
                Recado::Entrou(qual, r) => {
                    if self.login.as_ref().is_some_and(|l| Arc::ptr_eq(l, &qual)) {
                        self.login = None;
                        self.entrou(r);
                    }
                }
                Recado::Revogado(certo) => {
                    if self.sem_acesso() {
                        self.recado = if certo { T::Desconectado.s() } else { T::FaltaRemoverAcesso.s() }.into();
                    }
                }
            }
        }
        if novo {
            self.contar();
        }
        self.mostrar(true);
    }
    fn da_casa(&mut self, a: Aviso) {
        // Depois de sair, o que ainda estava a caminho não vale mais.
        if self.sem_acesso() && a != Aviso::Situacao(Situacao::Conectando) {
            return;
        }
        match a {
            Aviso::Situacao(s) => {
                self.situacao = s;
                self.recado.clear();
                if s == Situacao::Vencido {
                    // Um token criado à mão não se recupera, e a recusa pode ser passageira: esse fica guardado.
                    if cofre::ler_acesso(&self.cfg.url).is_some_and(|a| a.tipo == cofre::Tipo::Login) {
                        cofre::apagar_acesso();
                    }
                    self.esquecer_casa();
                }
                if s != Situacao::Conectado {
                    self.sair_escolha();
                    self.arrasto = None;
                    self.confirma.largar();
                }
            }
            Aviso::Tudo(v) => {
                self.esperando.clear();
                self.casa.trocar(&v);
            }
            Aviso::Icones(i) => self.casa.icones = Icones::ler(&i.0, &i.1),
            Aviso::Fichas(f) => self.casa.fichar(&f[0], &f[1], &f[2]),
            Aviso::Mudou(v) => {
                if let Some(id) = v["entity_id"].as_str() {
                    // Quem arrasta sabe melhor que a casa, que ainda responde aos envios de antes. Só se guarda para onde voltar.
                    if self.arrasto.as_ref().is_some_and(|a| a.1.id() == id) {
                        if let (Some(e), Some(antes)) = (self.casa.ler(&v["new_state"]), self.esperando.get_mut(id)) {
                            antes.0 = e;
                        }
                        return;
                    }
                    self.esperando.remove(id);
                }
                self.casa.mudar(&v);
            }
            Aviso::Formato(f) => self.casa.formato = f,
            Aviso::Textos(t) => self.casa.textos = t,
            Aviso::Renomeado(antes, depois) => {
                // O nome vale já, e não só na próxima lista.
                if self.cfg.renomear(&antes, &depois) {
                    self.casa.renomear(self.cfg.nomes.clone());
                    self.escolha.vistos = self.cfg.favoritos.clone();
                    self.gravar();
                }
            }
            Aviso::Recusado(id, motivo) => {
                self.voltar_atras(|e, _| e.id == id);
                self.recado = motivo;
            }
        }
    }
    fn esquecer_casa(&mut self) {
        self.casa = Casa::default();
        self.casa.nomes = self.cfg.nomes.clone();
        self.esperando.clear();
        self.entrada = Entrada::default();
    }
    /// Procura casas só enquanto a lista delas está à vista.
    fn ajustar_procura(&mut self) {
        let deve = self.aberto && !self.demo && self.sem_acesso() && self.entrada.passo != Passo::Navegador;
        match (&self.procura, deve) {
            (None, true) => {
                let parar = Arc::new(AtomicBool::new(false));
                self.procura = Some((parar.clone(), Instant::now()));
                self.entrada.procurou = false;
                // A casa em que já se esteve não precisa se anunciar.
                if web::partes(&self.cfg.url).is_some() && !self.entrada.casas.iter().any(|a| web::mesma(&a.url, &self.cfg.url)) {
                    self.entrada.casas.insert(0, Achada { nome: T::SuaCasa.s().into(), url: self.cfg.url.clone(), uuid: String::new() });
                }
                let c = self.correio.clone();
                std::thread::spawn(move || procura::procurar(parar, move |a| c.mandar(Recado::Achei(a))));
            }
            (Some((parar, _)), false) => {
                parar.store(true, Ordering::Relaxed);
                self.procura = None;
            }
            _ => {}
        }
    }
    fn entrar(&mut self, url: String) {
        self.entrada.endereco = url.clone();
        self.entrada.passo = Passo::Navegador;
        self.sair_escolha();
        let parar = Arc::new(AtomicBool::new(false));
        self.login = Some(parar.clone());
        let c = self.correio.clone();
        std::thread::spawn(move || {
            let r = entrada::entrar(&url, &parar, |u| c.mandar(Recado::Abra(u.into())));
            c.mandar(Recado::Entrou(parar, r));
        });
    }
    fn largar_login(&mut self) {
        if let Some(l) = self.login.take() {
            l.store(true, Ordering::Relaxed);
        }
    }
    fn entrou(&mut self, r: std::result::Result<Acesso, Recusa>) {
        let texto = match r {
            Ok(a) => return self.usar(a),
            Err(Recusa::SemPkce) => {
                self.entrada.passo = Passo::Token;
                self.recado = T::SoComPkce.s().into();
                return;
            }
            Err(Recusa::SemRede) => T::SemResposta.s(),
            Err(Recusa::Demorou) => T::Demorou.s(),
            Err(Recusa::Negado) => T::NaoAutorizou.s(),
            Err(Recusa::Cancelado) => "",
        };
        self.recado = texto.into();
        let da_lista = self.entrada.casas.iter().any(|a| a.url == self.entrada.endereco);
        self.entrada.passo = if da_lista { Passo::Casas } else { Passo::Endereco };
    }
    /// Guarda um acesso novo e entra com ele.
    fn usar(&mut self, a: Acesso) {
        if !cofre::guardar_acesso(&a) {
            self.entrada.passo = Passo::Casas;
            self.recado = T::NaoGuardou.s().into();
            return;
        }
        self.cfg.url = a.url.clone();
        self.gravar();
        self.sair_escolha();
        self.esquecer_casa();
        self.situacao = Situacao::Conectando;
        let _ = self.ordens.send(Ordem::Acesso(Some(a)));
    }
    /// Sai da casa e cancela o acesso nela. Os favoritos ficam.
    fn desconectar(&mut self) {
        let acesso = cofre::ler_acesso(&self.cfg.url);
        let _ = self.ordens.send(Ordem::Acesso(None));
        self.situacao = Situacao::SemAcesso;
        self.confirma.largar();
        self.arrasto = None;
        self.esquecer_casa();
        self.contar();
        if self.aberto {
            self.sair_escolha();
        } else {
            self.abrir();
        }
        self.recado = match acesso {
            _ if !cofre::apagar_acesso() => T::NaoApagou.s(),
            Some(a) if a.tipo == cofre::Tipo::Login => {
                let c = self.correio.clone();
                std::thread::spawn(move || c.mandar(Recado::Revogado(entrada::revogar(&a))));
                T::Desconectando.s()
            }
            _ => T::FaltaRemoverToken.s(),
        }
        .into();
        self.mostrar(true);
    }
    fn voltar_atras(&mut self, quais: impl Fn(&Entidade, Instant) -> bool) -> bool {
        let ids: Vec<String> = self.esperando.iter().filter(|(_, (e, t))| quais(e, *t)).map(|(id, _)| id.clone()).collect();
        for id in &ids {
            if let Some((antes, _)) = self.esperando.remove(id) {
                self.casa.todas.insert(id.clone(), antes);
            }
        }
        !ids.is_empty()
    }

    /// Outra tela, outro tamanho ou outra escala.
    fn nova_tela(&mut self) {
        let Some((_, t)) = self.lugar else { return };
        // Só a parte de baixo: uma janela do tamanho da tela pareceria um programa em tela cheia.
        let h = ((900.0 * t.escala) as i32).min(t.area.h * 9 / 10);
        let c = Caixa { x: t.area.x, y: t.area.base() - h, w: t.area.w, h };
        self.origem = (c.x, c.y);
        janela::por(self.mostra, c);
        for p in [&self.pilula, &self.quadro] {
            let _ = p.vidro.resize_overlay(c.w as f32, c.h as f32);
        }
        // O próximo lugar é um salto, não uma viagem de uma tela para outra.
        self.vista = false;
        self.vestir();
    }
    fn vestir(&mut self) {
        if textos::definir(cofre::idioma()) && !self.demo && !self.sem_acesso() {
            // As traduções do Home Assistant vêm no idioma em que se entra.
            let _ = self.ordens.send(Ordem::Acesso(cofre::ler_acesso(&self.cfg.url)));
        }
        self.tema = cofre::tema();
        if let Ok(e) = self.tema.vidro(&self.gfx, self.escala()) {
            self.estilo = e;
        }
        self.gfx.shared.set_family(&self.tema.fonte);
        for p in [&mut self.pilula, &mut self.quadro] {
            let _ = p.vestir(&self.estilo, &self.tema.cores);
        }
        self.partes.clear();
    }

    /// Onde ficam a pílula e o painel agora, em pixels da janela que mostra.
    fn formas(&mut self) -> Option<(Shape, Shape)> {
        let (l, t) = self.lugar?;
        let k = t.escala;
        let medir = |s: &str, tam: f32, peso: u16| self.gfx.shared.measure(s, tam, peso, None).0;
        let w = (tela::largura(&self.partes, &medir) * k).round();
        if (l.livre as f32) < w {
            return None;
        }
        let h = (tela::ALTURA * k).round();
        let (dir, meio) = ((l.direita - self.origem.0) as f32, (l.meio - self.origem.1) as f32);
        let p = rect(dir - w, (meio - h / 2.0).round(), w, h);
        let (qw, qh) = ((tela::LARGURA * k).round(), (self.altura() * k).round());
        let folga = (8.0 * k).round();
        let x = (p.cx() - qw / 2.0).clamp(folga, (t.area.w as f32 - qw - folga).max(folga)).round();
        // Como o Smooth põe um painel solto acima de uma ilha.
        let base = p.y - (10.0 * k).round();
        // Até a beira da tela, mais a altura dela e a sombra.
        self.fundo = (t.area.base() - l.meio) as f32 + (tela::ALTURA / 2.0 + 25.0) * k;
        Some((Shape { rect: p, radius: h / 2.0 * self.tema.cantos }, Shape { rect: rect(x, base - qh, qw, qh), radius: 24.0 * k * self.tema.cantos }))
    }
    fn altura(&self) -> f32 {
        self.rolo().altura
    }
    /// O painel como cabe na tela.
    fn rolo(&self) -> Rolo {
        let (itens, altura) = tela::montar(&self.vista());
        let Some((l, t)) = self.lugar.filter(|_| self.modo == Modo::Casa) else { return Rolo { itens, altura, janela: None, fim: 0.0, meio: vec![] } };
        let max = (l.meio - self.origem.1) as f32 / t.escala - tela::ALTURA / 2.0 - 18.0;
        rolo::enquadrar(itens, altura, max, self.desce)
    }

    /// Põe tudo em dia. `pintar` quando o conteúdo pode ter mudado.
    fn mostrar(&mut self, pintar: bool) {
        self.ajustar_procura();
        if self.gfx.recover() {
            self.vestir();
        }
        let partes = tela::partes(&self.vista());
        let mudou = partes != self.partes;
        self.partes = partes;
        let Some((p, q)) = self.formas() else { return self.sumir() };
        let (k, m) = (self.escala(), self.tema.motion);
        if mudou || !self.vista || self.pilula.vencida() {
            let jeito = tela::jeito(&self.partes);
            let como = if self.vista && jeito != self.jeito { Troca::Pagina } else { Troca::NoLugar };
            self.jeito = jeito;
            let _ = self.pilula.pintar(como, (p.rect.w / k, p.rect.h / k), k, &m, &self.tema.cores, |d| tela::pintar_pilula(d, &self.partes, &self.tema.cores));
        }
        // Empurrada ou crescendo, ela balança um pouco; voltando, não.
        let antes = self.pilula.vidro.target().rect;
        let mola = if p.rect.w <= antes.w && p.rect.right() >= antes.right() { m.retreat() } else { m.panel() };
        let _ = self.pilula.vidro.move_to(p, mola.filter(|_| self.vista));
        if !self.vista {
            self.vista = true;
            self.sumindo = None;
            let _ = self.pilula.vidro.show();
            janela::ver(self.mostra, true);
            janela::ver(self.recebe, true);
            let _ = self.carro.enter(Away { x: 0.0, y: self.fundo, scale: 0.5 }, m.emerge(0.4), m.content_out(), m.content_out());
        }
        if self.aberto {
            if pintar || self.quadro.vencida() {
                self.pintar_quadro(q);
            }
            let _ = self.quadro.vidro.move_to(q, m.follow());
        }
        self.luzes();
        self.recortar(p, q);
        self.relogio();
    }
    fn pintar_quadro(&mut self, q: Shape) {
        let (k, m) = (self.escala(), self.tema.motion);
        let r = self.rolo();
        (self.itens, self.janela, self.fim) = (r.itens, r.janela, r.fim);
        self.desce = self.desce.min(self.fim);
        let pagina = (self.modo, self.sem_acesso().then_some(self.entrada.passo));
        let aba = (self.modo == Modo::Escolher).then_some(self.escolha.aba);
        let como = match &self.pagina {
            Some((p, _)) if *p != pagina => Troca::Pagina,
            Some((_, a)) if *a != aba => Troca::Suave,
            _ => Troca::NoLugar,
        };
        self.pagina = Some((pagina, aba));
        let (w, h) = (q.rect.w / k, q.rect.h / k);
        let c = &self.tema.cores;
        // O que rola tem pintura própria.
        let fixos: Vec<Item> = self.itens.iter().filter(|i| self.janela.is_none_or(|j| !rolo::cruza(i.r, j))).cloned().collect();
        let _ = self.quadro.pintar(como, (w, h), k, &m, c, |d| tela::pintar_painel(d, &fixos, self.sobre.as_ref(), c));
        let meio = self.janela.map(|janela| Meio { janela, fim: self.fim, itens: &r.meio });
        let _ = self.quadro.listar(meio, w, self.desce, k, &m, c);
    }
    /// A luz fica sob o ponteiro mesmo quando o que está embaixo dele muda de lugar.
    fn luzes(&self) {
        let (k, m) = (self.escala(), &self.tema.motion);
        let _ = self.pilula.iluminar(self.sobre_pilula.then(|| self.luz_da_pilula()), k, m);
        let _ = self.quadro.iluminar(self.sobre.as_ref().and_then(|a| self.luz_de(a)), k, m);
    }
    fn luz_da_pilula(&self) -> Luz {
        let (s, k) = (self.pilula.vidro.target(), self.escala());
        Luz { r: rect(0.0, 0.0, s.rect.w / k, s.rect.h / k), raio: s.radius / k, na_lista: false }
    }
    fn luz_de(&self, a: &Ato) -> Option<Luz> {
        let i = self.itens.iter().find(|i| i.ato.as_ref() == Some(a))?;
        let raio = tela::raio(i)?;
        let j = self.janela.filter(|j| rolo::cruza(i.r, *j));
        Some(Luz { r: j.map_or(i.r, |j| i.r.offset(0.0, self.desce - j.y)), raio, na_lista: j.is_some() })
    }
    /// A barra se foi, ou não há mais lugar: a pílula desce para fora da tela como as ilhas.
    fn sumir(&mut self) {
        if !self.vista {
            return;
        }
        let m = self.tema.motion;
        self.vista = false;
        self.sobre_pilula = false;
        self.soltar_tudo();
        if self.aberto {
            self.largar_painel();
            let _ = self.quadro.vidro.fade_out(m.content_out());
        }
        janela::ver(self.recebe, false);
        self.luzes();
        let _ = self.carro.leave(Away { x: 0.0, y: self.fundo, scale: 0.72 }, m.sink(), Duration::ZERO, m.sinking(), None);
        self.sumindo = Some(Instant::now() + m.sinking());
        self.relogio();
    }
    fn recortar(&self, p: Shape, q: Shape) {
        let caixa = |s: Shape| {
            let r = s.rect;
            (Caixa { x: r.x as i32 + self.origem.0, y: r.y as i32 + self.origem.1, w: r.w as i32, h: r.h as i32 }, s.radius as i32)
        };
        let mut v = vec![caixa(p)];
        // Da metade dela até a beira da tela também é dela, como nas ilhas: a beira é fácil de acertar.
        if let Some((l, t)) = self.lugar {
            let c = v[0].0;
            v.push((Caixa { y: l.meio, h: t.area.base() - l.meio, ..c }, 0));
        }
        if self.aberto {
            v.push(caixa(q));
        }
        janela::recortar(self.recebe, &v);
    }

    fn abrir(&mut self) {
        self.sair_escolha();
        self.desce = 0.0;
        let Some((p, _)) = self.formas() else { return };
        self.aberto = true;
        self.fechando = false;
        self.botao_antes = true;
        self.pagina = None;
        // A altura depende do que se vai mostrar agora.
        let Some((_, q)) = self.formas() else { return };
        self.pintar_quadro(q);
        // Nasce da pílula.
        let _ = self.quadro.desdobrar(p, q, &self.tema.motion);
        self.mostrar(false);
    }
    /// O painel deixa de valer; quem chama o tira da tela.
    fn largar_painel(&mut self) {
        self.aberto = false;
        self.fechando = true;
        self.sair_escolha();
        self.arrasto = None;
        self.confirma.largar();
        self.rolando = false;
        self.sobre = None;
        self.recado.clear();
        self.ajustar_procura();
    }
    fn fechar(&mut self) {
        if !self.aberto {
            return;
        }
        self.largar_painel();
        if let Some((p, _)) = self.formas() {
            let _ = self.quadro.recolher(p, &self.tema.motion);
        }
        self.mostrar(false);
    }
    fn entrar_escolha(&mut self) {
        self.modo = Modo::Escolher;
        if self.cfg.favoritos.is_empty() {
            // Começa do que já se vê, para desmarcar em vez de refazer.
            let p = &self.painel;
            self.cfg.favoritos = p.luzes.iter().chain(&p.tvs).chain(&p.tomadas).chain(&p.sensores).map(|e| e.id.clone()).collect();
        }
        self.escolha = Escolha { vistos: self.cfg.favoritos.clone(), ..Escolha::default() };
        self.rolagem = 0;
        self.digitar_aqui();
    }
    fn sair_escolha(&mut self) {
        self.modo = Modo::Casa;
        if let Some(h) = self.teclado_de.take() {
            janela::devolver(self.recebe, h);
        }
    }
    fn digitar_aqui(&mut self) {
        if !janela::com_teclado(self.recebe) {
            let antes = janela::focar(self.recebe);
            // O Windows pode negar; então um clique na busca tenta de novo.
            if janela::com_teclado(self.recebe) {
                self.teclado_de = Some(antes);
            }
        }
    }
    fn buscar(&mut self, texto: String) {
        self.escolha.busca = texto;
        self.rolagem = 0;
        self.recado.clear();
        self.mostrar(true);
    }
    /// O endereço da casa, letra por letra.
    fn digitar_endereco(&mut self, c: char) {
        let e = &mut self.entrada.endereco;
        match c {
            '\u{8}' => drop(e.pop()),
            '\u{7f}' => e.clear(),
            // Ctrl+V. Um token colado aqui ficaria à mostra.
            '\u{16}' => match janela::copiado(self.recebe).filter(|t| t.len() <= 200 && !cofre::parece_token(t)) {
                Some(t) => *e = t.chars().filter(|c| !c.is_control()).collect(),
                None => self.recado = T::NaoEEndereco.s().into(),
            },
            c if !c.is_control() && !c.is_whitespace() && e.chars().count() < 200 => e.push(c),
            _ => return,
        }
        self.mostrar(true);
    }
    fn letra(&mut self, c: char) {
        if self.sem_acesso() && self.entrada.digita() {
            self.recado.clear();
            return self.digitar_endereco(c);
        }
        if self.modo != Modo::Escolher {
            return;
        }
        let mut b = self.escolha.busca.clone();
        match c {
            '\u{8}' => drop(b.pop()),
            // Ctrl+Backspace.
            '\u{7f}' => b.clear(),
            c if !c.is_control() && b.chars().count() < 60 => b.push(c),
            _ => return,
        }
        self.buscar(b);
    }
    fn tecla(&mut self, v: VIRTUAL_KEY) {
        if self.sem_acesso() {
            return match (v, self.entrada.passo) {
                (VK_ESCAPE, Passo::Endereco | Passo::Token) => self.fazer(Ato::Passo(Passo::Casas)),
                (VK_ESCAPE, _) => self.fechar(),
                (VK_RETURN, Passo::Casas | Passo::Endereco) if self.entrada.digita() => self.fazer(Ato::Entrar(String::new())),
                _ => {}
            };
        }
        if self.modo != Modo::Escolher {
            return;
        }
        let pagina = tela::LINHAS as i32 - 1;
        match v {
            VK_ESCAPE if !self.escolha.busca.is_empty() => self.buscar(String::new()),
            VK_ESCAPE | VK_RETURN => self.fazer(Ato::Pronto),
            VK_DOWN => self.rolar(self.rolagem as i32 + 1),
            VK_UP => self.rolar(self.rolagem as i32 - 1),
            VK_NEXT => self.rolar(self.rolagem as i32 + pagina),
            VK_PRIOR => self.rolar(self.rolagem as i32 - pagina),
            _ => {}
        }
    }
    fn rolar(&mut self, para: i32) {
        let fim = linhas(&self.casa, &self.escolha).len().saturating_sub(tela::LINHAS) as i32;
        let nova = para.clamp(0, fim) as usize;
        if nova != self.rolagem {
            self.rolagem = nova;
            self.mostrar(true);
        }
    }
    /// A barra de rolagem levada até uma altura do painel.
    fn rolar_ate(&mut self, py: f32) {
        if self.modo == Modo::Casa {
            if let Some(j) = self.janela {
                self.descer(rolo::arrastar(j, self.fim, py), None);
            }
            return;
        }
        let Some(r) = self.itens.iter().find(|i| i.ato == Some(Ato::Rolar)).map(|i| i.r) else { return };
        let fim = linhas(&self.casa, &self.escolha).len().saturating_sub(tela::LINHAS) as f32;
        self.rolar(((py - r.y - 14.0) / (r.h - 28.0) * fim).round() as i32);
    }
    fn descer(&mut self, ate: f32, mola: Option<Spring>) {
        let ate = ate.round().clamp(0.0, self.fim);
        if ate != self.desce {
            self.desce = ate;
            // A pintura é a mesma; mudam o lugar dela e o que se acerta com o ponteiro.
            self.itens = self.rolo().itens;
            let _ = self.quadro.rolar(ate, self.rolando, mola, &self.tema.motion);
            self.luzes();
        }
    }
    /// Só corre enquanto há o que esperar.
    fn relogio(&self) {
        unsafe {
            if self.aberto || self.fechando || self.sumindo.is_some() || self.pilula.ocupada() || self.quadro.ocupada() || !self.esperando.is_empty() {
                SetTimer(Some(self.recebe), RELOGIO, 60, None);
            } else {
                let _ = KillTimer(Some(self.recebe), RELOGIO);
            }
        }
    }
    fn tique(&mut self) {
        self.pilula.arrumar();
        self.quadro.arrumar();
        if self.fechando && !self.quadro.vidro.leaving() {
            self.fechando = false;
            // O borrão da pílula ainda é o de quando havia um painel por cima.
            let _ = self.pilula.vidro.freshen();
            self.gfx.trim();
        }
        if self.sumindo.is_some_and(|t| Instant::now() >= t) {
            self.sumindo = None;
            let _ = self.pilula.vidro.hide();
            janela::ver(self.mostra, false);
        }
        if self.voltar_atras(|e, t| t.elapsed() > if e.midia() { PACIENCIA_TV } else { PACIENCIA }) {
            self.recado = T::AparelhoMudo.s().into();
            self.contar();
            self.mostrar(true);
        }
        if !self.entrada.procurou && self.procura.as_ref().is_some_and(|p| p.1.elapsed() > PROCURA) {
            self.entrada.procurou = true;
            self.mostrar(true);
        }
        if self.confirma.vencer(Instant::now()) {
            self.recado.clear();
            self.mostrar(true);
        }
        if self.aberto {
            // A janela nunca fica com o teclado, então um clique fora e o Esc são percebidos olhando.
            let tecla = |v: VIRTUAL_KEY| unsafe { GetAsyncKeyState(v.0 as i32) } < 0;
            let botao = tecla(VK_LBUTTON) || tecla(VK_RBUTTON);
            let novo = botao && !self.botao_antes;
            self.botao_antes = botao;
            // Com o teclado aqui, o Esc chega como tecla e primeiro limpa a busca; segurá-lo não fecha o resto.
            let esc = tecla(VK_ESCAPE);
            let novo_esc = esc && !std::mem::replace(&mut self.esc_antes, esc);
            if (novo_esc && !janela::com_teclado(self.recebe)) || (novo && !self.dentro()) {
                self.fechar();
            }
        }
        self.relogio();
    }
    fn dentro(&self) -> bool {
        let mut p = POINT::default();
        unsafe { GetCursorPos(&mut p).is_ok() && WindowFromPoint(p) == self.recebe }
    }

    /// O que está em um ponto da tela, e o ponto em medidas do painel.
    fn alvo(&mut self, x: i32, y: i32) -> (Alvo, f32, f32) {
        let Some((p, q)) = self.formas() else { return (Alvo::Vazio, 0.0, 0.0) };
        let (x, y, k) = ((x - self.origem.0) as f32, (y - self.origem.1) as f32, self.escala());
        let ate_a_beira = (p.rect.x..p.rect.right()).contains(&x) && y >= p.rect.cy();
        if p.rect.contains(x, y) || ate_a_beira {
            return (Alvo::Pilula, 0.0, 0.0);
        }
        if !self.aberto {
            return (Alvo::Vazio, 0.0, 0.0);
        }
        let (px, py) = ((x - q.rect.x) / k, (y - q.rect.y) / k);
        let item = self.itens.iter().find(|i| i.ato.is_some() && rolo::acerta(i, self.janela, px, py));
        (item.and_then(|i| i.ato.clone()).map_or(Alvo::Vazio, Alvo::Item), px, py)
    }
    fn mover(&mut self, x: i32, y: i32) {
        let (alvo, px, py) = self.alvo(x, y);
        if self.rolando {
            self.rolar_ate(py);
            return;
        }
        if let Some((ato, _, ultimo)) = self.arrasto.clone() {
            if let Some(p) = self.pedido_em(&ato, px, py) {
                self.regular(ato, p, ultimo.elapsed() > Duration::from_millis(180));
            }
            return;
        }
        let pilula = alvo == Alvo::Pilula;
        let sobre = if let Alvo::Item(a) = alvo { Some(a) } else { None };
        self.apontar(pilula, sobre);
    }
    fn sair_ponteiro(&mut self) {
        if self.arrasto.is_none() {
            self.apontar(false, None);
        }
    }
    /// O ponteiro está sobre outra coisa.
    fn apontar(&mut self, pilula: bool, sobre: Option<Ato>) {
        let (de_pilula, de_item) = (pilula != self.sobre_pilula, sobre != self.sobre);
        if !de_pilula && !de_item {
            return;
        }
        let trilho = de_item && [&sobre, &self.sobre].contains(&&Some(Ato::Rolar));
        self.sobre_pilula = pilula;
        self.sobre = sobre;
        let m = self.tema.motion;
        if de_pilula {
            // Ela sobe ao encontro do ponteiro.
            let sobe = if pilula && !m.reduced { (3.0 * self.escala()).round() } else { 0.0 };
            let _ = self.pilula.vidro.lift((0.0, -sobe), m.follow());
        }
        if trilho && self.modo == Modo::Casa {
            let _ = self.quadro.rolar(self.desce, self.sobre == Some(Ato::Rolar), m.feedback(), &m);
        }
        if de_pilula || (trilho && self.modo == Modo::Escolher) {
            self.mostrar(trilho);
        } else {
            self.luzes();
        }
    }
    fn apertar(&mut self, x: i32, y: i32) {
        let (alvo, px, py) = self.alvo(x, y);
        // Clicar em qualquer outra coisa é desistir.
        let mesmo = matches!(&alvo, Alvo::Item(Ato::Ligar(id) | Ato::Por(id, false)) if Some(id.as_str()) == self.confirma.de());
        if !mesmo && self.confirma.largar() {
            self.recado.clear();
            self.mostrar(true);
        }
        if alvo == Alvo::Item(Ato::Rolar) {
            self.rolando = true;
            self.rolar_ate(py);
        }
        self.ceder(&alvo, x, y, px, py);
        if let Alvo::Item(ato) = &alvo {
            if let Some(p) = self.pedido_em(ato, px, py) {
                self.recado.clear();
                self.foco = Some(p.id().to_string());
                self.regular(ato.clone(), p, true);
            }
        }
        self.apertou = Some(alvo);
    }
    /// O que foi apertado cede e se ilumina a partir daquele ponto. `px` e `py` são o ponto no painel.
    fn ceder(&mut self, alvo: &Alvo, x: i32, y: i32, px: f32, py: f32) {
        let (k, m, c) = (self.escala(), self.tema.motion, &self.tema.cores);
        let _ = match alvo {
            Alvo::Pilula => {
                let r = self.pilula.vidro.target().rect;
                let em = (((x - self.origem.0) as f32 - r.x) / k, (((y - self.origem.1) as f32 - r.y) / k).min(tela::ALTURA));
                if !m.reduced {
                    let _ = self.pilula.vidro.press(true, m.feedback());
                }
                let luz = self.luz_da_pilula();
                self.pilula.apertar(luz, em, k, &m, c)
            }
            Alvo::Item(a) if a.regula().is_none() => {
                let Some(luz) = self.luz_de(a) else { return };
                let desce = self.janela.filter(|_| luz.na_lista).map_or(0.0, |j| self.desce - j.y);
                self.quadro.apertar(luz, (px, py + desce), k, &m, c)
            }
            _ => return,
        };
        self.relogio();
    }
    fn soltar_tudo(&mut self) {
        let m = &self.tema.motion;
        let _ = self.pilula.vidro.press(false, m.bounce());
        let _ = self.pilula.soltar(m);
        let _ = self.quadro.soltar(m);
    }
    fn soltar(&mut self, x: i32, y: i32) {
        self.soltar_tudo();
        let apertou = self.apertou.take();
        if let Some((ato, p, _)) = self.arrasto.clone() {
            self.regular(ato, p, true);
            self.arrasto = None;
            return;
        }
        if std::mem::take(&mut self.rolando) {
            return;
        }
        let (alvo, ..) = self.alvo(x, y);
        if apertou.as_ref() != Some(&alvo) {
            return;
        }
        match alvo {
            Alvo::Pilula if self.aberto => self.fechar(),
            Alvo::Pilula => self.abrir(),
            Alvo::Item(a) => self.fazer(a),
            Alvo::Vazio => {}
        }
    }
    fn rodar_lista(&mut self, delta: i32) {
        if !self.aberto {
            return;
        }
        if self.modo == Modo::Casa {
            // Com mola, mas sem passar do ponto.
            let mola = self.tema.motion.follow().map(|s| Spring::new(s.omega, 1.0));
            return self.descer(self.desce - delta as f32 * 0.5, mola);
        }
        self.roda += delta;
        let passos = self.roda / 40;
        self.roda -= passos * 40;
        self.rolar(self.rolagem as i32 - passos);
    }

    /// O que arrastar até um ponto do painel pede à luz.
    fn pedido_em(&self, ato: &Ato, px: f32, py: f32) -> Option<Pedido> {
        let id = ato.regula()?.to_string();
        let r = self.itens.iter().find(|i| i.ato.as_ref() == Some(ato))?.r;
        let (x, y) = (((px - r.x) / r.w).clamp(0.0, 1.0), ((py - r.y) / r.h).clamp(0.0, 1.0));
        Some(match ato {
            Ato::Cor(_) => Pedido::Cor(id, ((x * 360.0).round() as u16).min(359), 100 - (y * 100.0).round() as u8),
            Ato::Branco(_) => {
                let (de, ate) = self.casa.todas.get(&id)?.brancos?;
                Pedido::Branco(id, de + ((ate - de) as f32 * x).round() as u16)
            }
            _ => Pedido::Brilho(id, (x * 100.0).round().max(1.0) as u8),
        })
    }
    fn regular(&mut self, ato: Ato, p: Pedido, mandar: bool) {
        self.supor(&p);
        let antes = self.arrasto.as_ref().map_or(Instant::now(), |a| a.2);
        self.arrasto = Some((ato, p.clone(), if mandar { Instant::now() } else { antes }));
        if mandar {
            self.pedir(p);
        }
        self.contar();
        self.mostrar(true);
        self.relogio();
    }
    /// Mostra já o que se pediu, lembrando como era.
    fn supor(&mut self, p: &Pedido) {
        let Some(e) = self.casa.todas.get_mut(p.id()) else { return };
        if !self.demo {
            self.esperando.entry(p.id().to_string()).or_insert_with(|| (e.clone(), Instant::now())).1 = Instant::now();
        }
        p.aplicar(e);
    }
    fn pedir(&self, p: Pedido) {
        if !self.demo {
            let _ = self.ordens.send(Ordem::Fazer(p));
        }
    }

    /// Diz se foi feito; um item protegido só desliga no segundo clique.
    fn ligar(&mut self, id: String, sim: bool) -> bool {
        if self.casa.todas.get(&id).is_some_and(|e| e.regulavel) {
            self.foco = Some(id.clone());
        }
        if !sim && self.cfg.confirmar.contains(&id) && self.confirma.clique(&id, Instant::now()) != Resposta::Fazer {
            self.recado = T::CliqueDeNovo.s().into();
            self.mostrar(true);
            return false;
        }
        let p = Pedido::Ligar(id, sim);
        self.supor(&p);
        self.pedir(p);
        true
    }
    fn fazer(&mut self, a: Ato) {
        self.recado.clear();
        match a {
            Ato::Ligar(id) => {
                let Some(e) = self.casa.todas.get(&id) else { return };
                let sim = !e.ligada();
                if !self.ligar(id, sim) {
                    return;
                }
            }
            Ato::Por(id, sim) => {
                if !self.ligar(id, sim) {
                    return;
                }
            }
            Ato::Cores => self.cores = !self.cores,
            Ato::Brilho(_) | Ato::Cor(_) | Ato::Branco(_) | Ato::Rolar => {}
            Ato::Escolher => self.entrar_escolha(),
            Ato::Buscar | Ato::Digitar => self.digitar_aqui(),
            Ato::LimparBusca => {
                self.escolha.busca.clear();
                self.rolagem = 0;
                self.digitar_aqui();
            }
            Ato::Aba(aba) => {
                self.escolha.aba = aba;
                self.escolha.busca.clear();
                self.escolha.vistos = self.cfg.favoritos.clone();
                self.rolagem = 0;
            }
            Ato::Grupo(chave) => {
                let v = &mut self.escolha.virados;
                if !v.remove(&chave) {
                    v.insert(chave);
                }
                let fim = linhas(&self.casa, &self.escolha).len().saturating_sub(tela::LINHAS);
                self.rolagem = self.rolagem.min(fim);
            }
            Ato::Marcar(id) => {
                let Some(tipo) = self.casa.todas.get(&id).map(|e| self.casa.tipo(e)) else { return };
                let f = &mut self.cfg.favoritos;
                let do_tipo = f.iter().filter(|x| self.casa.todas.get(*x).is_some_and(|e| self.casa.tipo(e) == tipo)).count();
                match f.iter().position(|x| *x == id) {
                    Some(i) => drop(f.remove(i)),
                    // Marcar o que não vai aparecer só confundiria.
                    None if do_tipo >= cabem(tipo) => {
                        let nome = match tipo {
                            Tipo::Luz => T::UsoLuzes,
                            Tipo::Tv => T::UsoTvs,
                            Tipo::Tomada => T::UsoTomadas,
                            _ => T::UsoSensores,
                        };
                        self.recado = T::SoCabem.com(&[&cabem(tipo).to_string(), nome.s()]);
                    }
                    None => f.push(id),
                }
                if self.recado.is_empty() {
                    self.gravar();
                }
            }
            Ato::Proteger(id) => {
                let lista = &mut self.cfg.confirmar;
                let nova = match lista.iter().position(|x| *x == id) {
                    Some(i) => {
                        lista.remove(i);
                        false
                    }
                    None => {
                        lista.push(id);
                        true
                    }
                };
                self.recado = if nova { T::VaiPerguntar } else { T::NaoPergunta }.s().into();
                self.gravar();
            }
            Ato::Pronto => self.sair_escolha(),
            Ato::AbrirCasa => {
                janela::abrir(&self.cfg.url);
                self.fechar();
                return;
            }
            Ato::Passo(p) => {
                self.entrada.passo = p;
                if self.entrada.endereco.is_empty() {
                    self.entrada.endereco = self.entrada.casas.first().map(|a| a.url.clone()).unwrap_or_default();
                }
                if p == Passo::Endereco {
                    self.digitar_aqui();
                }
            }
            Ato::Entrar(url) => match web::arrumar(if url.is_empty() { &self.entrada.endereco } else { &url }) {
                Some(u) => self.entrar(u),
                None => self.recado = T::EnderecoErrado.s().into(),
            },
            Ato::Cancelar => {
                self.largar_login();
                self.entrou(Err(Recusa::Cancelado));
            }
            Ato::CriarToken => match web::arrumar(&self.entrada.endereco) {
                Some(u) => janela::abrir(&format!("{u}/profile/security")),
                None => self.recado = T::EnderecoAntes.s().into(),
            },
            Ato::ColarToken => match (web::arrumar(&self.entrada.endereco), janela::copiado(self.recebe).filter(|t| cofre::parece_token(t))) {
                (None, _) => self.recado = T::EnderecoAntes.s().into(),
                (_, None) => self.recado = T::NaoEToken.s().into(),
                (Some(url), Some(segredo)) => {
                    janela::esquecer_copiado(self.recebe);
                    self.usar(Acesso { tipo: cofre::Tipo::Token, url, client_id: String::new(), segredo });
                }
            },
        }
        self.contar();
        self.mostrar(true);
        self.relogio();
    }
    fn gravar(&mut self) {
        if !self.demo && (self.presa || !self.cfg.gravar()) {
            self.recado = T::NaoSalvou.s().into();
        }
    }
    fn escolher_menu(&mut self, n: usize) {
        match n {
            1..=3 => {
                self.cfg.forma = [Forma::Resumo, Forma::Icones, Forma::Discreta][n - 1];
                self.gravar();
                self.mostrar(true);
            }
            4 => cofre::iniciar_sozinho(!cofre::inicia_sozinho()),
            5 => unsafe { PostQuitMessage(0) },
            6 => self.desconectar(),
            _ => {}
        }
    }
}

fn ponto(h: HWND, l: LPARAM) -> (i32, i32) {
    let mut r = RECT::default();
    let _ = unsafe { GetWindowRect(h, &mut r) };
    (r.left + (l.0 & 0xffff) as i16 as i32, r.top + (l.0 >> 16 & 0xffff) as i16 as i32)
}

unsafe extern "system" fn proc(h: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    unsafe {
        match m {
            ACORDA => drop(com(App::receber)),
            WM_TIMER if w.0 == RELOGIO => drop(com(App::tique)),
            WM_MOUSEACTIVATE => return LRESULT(MA_NOACTIVATE as isize),
            WM_MOUSEMOVE => {
                let mut t = TRACKMOUSEEVENT { cbSize: size_of::<TRACKMOUSEEVENT>() as u32, dwFlags: TME_LEAVE, hwndTrack: h, dwHoverTime: 0 };
                let _ = TrackMouseEvent(&mut t);
                let (x, y) = ponto(h, l);
                com(|a| a.mover(x, y));
            }
            WM_MOUSELEAVE => drop(com(App::sair_ponteiro)),
            WM_LBUTTONDOWN => {
                SetCapture(h);
                let (x, y) = ponto(h, l);
                com(|a| a.apertar(x, y));
            }
            WM_LBUTTONUP => {
                let (x, y) = ponto(h, l);
                com(|a| a.soltar(x, y));
                let _ = ReleaseCapture();
            }
            // Outra janela tomou o ponteiro no meio de um clique.
            WM_CAPTURECHANGED => drop(com(|a| {
                a.arrasto = None;
                a.rolando = false;
                if a.apertou.take().is_some() {
                    a.soltar_tudo();
                }
            })),
            WM_CHAR => drop(com(|a| char::from_u32(w.0 as u32).map(|c| a.letra(c)))),
            WM_KEYDOWN => drop(com(|a| a.tecla(VIRTUAL_KEY(w.0 as u16)))),
            WM_KILLFOCUS | WM_SETFOCUS => drop(com(|a| {
                if a.aberto {
                    a.mostrar(true);
                }
            })),
            WM_MOUSEWHEEL => drop(com(|a| a.rodar_lista((w.0 >> 16) as i16 as i32))),
            WM_RBUTTONUP => {
                let (x, y) = ponto(h, l);
                if let Some(Some((f, dentro))) = com(|a| (a.alvo(x, y).0 == Alvo::Pilula).then_some((a.cfg.forma, !a.demo && !a.sem_acesso()))) {
                    // Fora de `com`: o menu roda a fila de mensagens enquanto está aberto.
                    let mut itens = vec![
                        (1, T::MenuResumo.s(), f == Forma::Resumo),
                        (2, T::MenuIcones.s(), f == Forma::Icones),
                        (3, T::MenuDiscreta.s(), f == Forma::Discreta),
                        (0, "", false),
                        (4, T::MenuIniciar.s(), cofre::inicia_sozinho()),
                    ];
                    if dentro {
                        itens.push((6, T::MenuDesconectar.s(), false));
                    }
                    itens.extend([(0, "", false), (5, T::MenuSair.s(), false)]);
                    let mut n = janela::menu(h, &itens);
                    if n == 6 && !janela::perguntar(T::PerguntaDesconectar.s()) {
                        n = 0;
                    }
                    com(|a| a.escolher_menu(n));
                }
            }
            WM_SETTINGCHANGE | WM_DWMCOLORIZATIONCOLORCHANGED | WM_DISPLAYCHANGE => {
                com(|a| {
                    a.vestir();
                    a.mostrar(true);
                });
            }
            // Uma mola que corre com a tela apagada pode ficar presa no caminho.
            WM_POWERBROADCAST => {
                com(|a| {
                    if w.0 as u32 == PBT_APMRESUMEAUTOMATIC {
                        let _ = a.ordens.send(Ordem::Acordou);
                    }
                    let _ = a.pilula.vidro.settle();
                    let _ = a.quadro.vidro.settle();
                });
                return LRESULT(1);
            }
            WM_CLOSE => PostQuitMessage(0),
            _ => return DefWindowProcW(h, m, w, l),
        }
        LRESULT(0)
    }
}
