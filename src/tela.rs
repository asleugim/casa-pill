//! O que aparece na pílula e no painel, e onde se clica. Medidas em pontos.
use crate::casa::{cabem, Casa, Entidade, Luz, Painel, Resumo, Tipo};
use crate::cofre::Forma;
use crate::cores;
use crate::escolha::{linhas, quantos, Aba, Escolha, Linha, ABAS};
use crate::grupos::{agrupar, fileiras, COLUNAS};
use crate::icones;
use crate::nomes::{curtos, encurtar, quebrar};
use crate::procura::Achada;
use crate::rede::Situacao;
use crate::textos::T;
use smooth_compose::{Align, Painter, TextStyle};
use smooth_shapes::color::{rgb, Color, Palette};
use smooth_shapes::geom::{rect, Rect};

pub const ALTURA: f32 = 40.0;
pub const LARGURA: f32 = 384.0;
const PAD: f32 = 16.0;
const VAO: f32 = 8.0;
/// Quantas linhas da escolha de favoritos cabem de uma vez.
pub const LINHAS: usize = 9;
const PASSO: f32 = 38.0;

mod g {
    pub const AJUSTES: char = '\u{e713}';
    pub const FORA: char = '\u{e8a7}';
    pub const SOL: char = '\u{e706}';
    pub const CERTO: char = '\u{e73e}';
    pub const LUPA: char = '\u{e721}';
    pub const FECHAR: char = '\u{e711}';
    pub const ABAIXO: char = '\u{e70d}';
    pub const AO_LADO: char = '\u{e76c}';
    pub const CASA: char = '\u{e80f}';
    pub const VOLTAR: char = '\u{e72b}';
}
#[derive(Clone, Debug, PartialEq)]
pub enum Ato {
    Ligar(String),
    /// Ligar ou desligar o que não se sabe como está.
    Por(String, bool),
    Brilho(String),
    /// Mostra ou guarda as cores.
    Cores,
    Cor(String),
    Branco(String),
    Escolher,
    Marcar(String),
    /// Pedir ou não o segundo clique para desligar.
    Proteger(String),
    Buscar,
    /// Digitar o endereço da casa.
    Digitar,
    LimparBusca,
    Aba(Aba),
    /// Abre ou fecha um grupo.
    Grupo(String),
    Rolar,
    Pronto,
    AbrirCasa,
    Passo(Passo),
    /// Entrar neste endereço ou, vazio, no que foi digitado.
    Entrar(String),
    Cancelar,
    CriarToken,
    ColarToken,
}
/// Em que parte da entrada se está.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum Passo {
    /// As casas que se anunciam na rede.
    #[default]
    Casas,
    Endereco,
    Token,
    /// O resto acontece no navegador.
    Navegador,
}
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Entrada {
    pub passo: Passo,
    pub casas: Vec<Achada>,
    pub endereco: String,
    /// Já se procurou por tempo bastante para dizer que não há nenhuma.
    pub procurou: bool,
}
impl Entrada {
    /// Se há um campo para digitar o endereço.
    pub fn digita(&self) -> bool {
        match self.passo {
            Passo::Casas => self.procurou && self.casas.is_empty(),
            p => matches!(p, Passo::Endereco | Passo::Token),
        }
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum Modo {
    #[default]
    Casa,
    Escolher,
}
impl Ato {
    /// A luz que se regula arrastando.
    pub fn regula(&self) -> Option<&str> {
        match self {
            Ato::Brilho(id) | Ato::Cor(id) | Ato::Branco(id) => Some(id),
            _ => None,
        }
    }
}
/// Tudo de que o desenho precisa.
pub struct Vista<'a> {
    pub casa: &'a Casa,
    pub painel: &'a Painel,
    pub resumo: &'a Resumo,
    pub situacao: Situacao,
    pub forma: Forma,
    pub sobre_pilula: bool,
    pub modo: Modo,
    pub foco: Option<&'a str>,
    /// As cores da luz em foco estão à mostra.
    pub cores: bool,
    /// O que espera um segundo clique para desligar.
    pub confirmando: Option<&'a str>,
    pub favoritos: &'a [String],
    pub rolagem: usize,
    pub escolha: &'a Escolha,
    /// O que se digita vem para cá.
    pub teclado: bool,
    pub recado: &'a str,
    pub entrada: &'a Entrada,
    /// Um item que pede o segundo clique não existe mais na casa.
    pub sumiu: bool,
    /// O que só desliga com um segundo clique.
    pub confirmar: &'a [String],
}

/// Luz acesa tem cor de luz: o destaque do Windows pode ser um cinza que não diria nada.
fn ambar(c: &Palette) -> Color {
    if c.dark {
        rgb(0xf2b45c)
    } else {
        rgb(0xa85f0c)
    }
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Tom {
    Texto,
    Leve,
    Apagado,
    Luz,
    Alerta,
}
#[derive(Clone, PartialEq, Debug)]
pub enum Parte {
    Icone(String, Tom),
    Texto(String, f32, u16, Tom),
}
fn cor(t: Tom, c: &Palette) -> Color {
    match t {
        Tom::Texto => c.text,
        Tom::Leve => c.dim,
        Tom::Apagado => c.faint,
        Tom::Luz => ambar(c),
        Tom::Alerta => c.warn,
    }
}
/// O que a pílula diz agora.
pub fn partes(v: &Vista) -> Vec<Parte> {
    use Parte::*;
    let forte = |s: &str, t| Texto(s.to_string(), 13.0, 600, t);
    let leve = |s: &str, t| Texto(s.to_string(), 12.5, 400, t);
    let desenho = |s: &str, t| Icone(s.to_string(), t);
    let so_icone = v.forma == Forma::Discreta && !v.sobre_pilula;
    let parada = match v.situacao {
        Situacao::SemAcesso => Some(T::ConectarCasa.s()),
        Situacao::Vencido => Some(T::EntrarDeNovo.s()),
        Situacao::Conectando => Some(T::Conectando.s()),
        Situacao::SemConexao => Some(T::SemConexao.s()),
        Situacao::Conectado => None,
    };
    if let Some(texto) = parada {
        let mut p = vec![desenho("mdi:home", Tom::Apagado)];
        if !so_icone || matches!(v.situacao, Situacao::SemAcesso | Situacao::Vencido) {
            p.push(leve(texto, Tom::Apagado));
        }
        return p;
    }
    if let Some(nome) = &v.resumo.aberto {
        return vec![desenho("mdi:alert-outline", Tom::Alerta), forte(&T::Aberto.com(&[nome]), Tom::Alerta)];
    }
    let luz = if v.resumo.acesas > 0 { Tom::Luz } else { Tom::Texto };
    let mut p = vec![];
    match v.forma {
        Forma::Icones => {
            p.extend([desenho("mdi:lightbulb", luz), forte(&v.resumo.acesas.to_string(), Tom::Texto)]);
            for (i, t) in [("temperature", &v.resumo.temperatura), ("power", &v.resumo.potencia)] {
                if let Some(t) = t {
                    let icone = v.painel.sensores.iter().find(|e| e.classe == i && e.conhecida()).map_or(String::new(), |e| v.casa.icones.de(e));
                    p.extend([Icone(icone, Tom::Texto), forte(t, Tom::Texto)]);
                }
            }
        }
        Forma::Discreta if so_icone => p.push(desenho("mdi:home", luz)),
        f => {
            p.extend([desenho("mdi:home", if f == Forma::Discreta { luz } else { Tom::Leve }), forte(&v.resumo.luzes(), Tom::Texto)]);
            p.extend(v.resumo.temperatura.iter().map(|t| leve(t, Tom::Leve)));
        }
    }
    p
}
/// O que se vê, sem os valores: enquanto não muda, a pílula é a mesma com outros números.
pub fn jeito(p: &[Parte]) -> String {
    p.iter()
        .map(|x| match x {
            Parte::Icone(i, _) => i.as_str(),
            Parte::Texto(..) => " ",
        })
        .collect()
}

/// As medidas dos medidores compactos do Smooth: a margem até um ícone sem anel, o lugar do ícone e as distâncias.
const BEIRA: f32 = 12.0;
const SINAL: f32 = 17.0;
/// Onde cada parte começa e o quanto ocupa, e a largura de tudo.
fn dispor(p: &[Parte], medir: &dyn Fn(&str, f32, u16) -> f32) -> (Vec<(f32, f32)>, f32) {
    let mut x = BEIRA;
    let mut v: Vec<(f32, f32)> = vec![];
    for (i, parte) in p.iter().enumerate() {
        x += match (i.checked_sub(1).map(|a| &p[a]), parte) {
            (None, _) => 0.0,
            (Some(Parte::Icone(..)), _) => 7.0,
            (_, Parte::Texto(..)) => 6.0,
            // Entre um grupo e outro.
            (_, Parte::Icone(..)) => 14.0,
        };
        let w = match parte {
            Parte::Icone(..) => SINAL,
            Parte::Texto(s, t, peso, _) => medir(s, *t, *peso).ceil().min(180.0) + 1.0,
        };
        v.push((x, w));
        x += w;
    }
    let total = x + BEIRA;
    // Um ícone sozinho fica em um círculo.
    let sobra = (ALTURA - total).max(0.0);
    v.iter_mut().for_each(|a| a.0 += sobra / 2.0);
    (v, total + sobra)
}
pub fn largura(p: &[Parte], medir: &dyn Fn(&str, f32, u16) -> f32) -> f32 {
    dispor(p, medir).1
}
pub fn pintar_pilula(d: &Painter, p: &[Parte], c: &Palette) {
    // Letras de tamanhos diferentes pisam na mesma linha.
    let base = |s: &str, t: f32, w: u16| d.shared().baseline(s, t, w);
    let chao = base("0", 13.0, 400);
    for (parte, (x, w)) in p.iter().zip(dispor(p, &|s, t, w| d.measure(s, t, w)).0) {
        let r = rect(x, 0.0, w, d.size.1);
        match parte {
            Parte::Icone(i, t) => icones::pintar(d, i, r, 18.0, cor(*t, c)),
            Parte::Texto(s, tam, peso, t) => d.text(s, r.offset(0.0, chao - base(s, *tam, *peso)), estilo(*tam, *peso, cor(*t, c), Align::Left)),
        }
    }
}

fn de_rgb([r, g, b]: [u8; 3]) -> Color {
    Color { r: r as f32 / 255.0, g: g as f32 / 255.0, b: b as f32 / 255.0, a: 1.0 }
}
/// A cor da lâmpada ou, sem uma, a de luz acesa.
fn da_luz(cor: Option<[u8; 3]>, c: &Palette) -> Color {
    cor.map_or(ambar(c), de_rgb)
}
/// O que se lê em cima de uma cor.
fn legivel(fundo: Color) -> Color {
    let escuro = rgb(0x101014);
    if fundo.contrast(escuro) >= fundo.contrast(Color::WHITE) {
        escuro
    } else {
        Color::WHITE
    }
}
/// A bolinha que diz onde se está; nunca sai de `r`.
fn marca(p: &Painter, r: Rect, tx: f32, ty: f32, cor: Color) {
    let (x, y) = ((r.x + r.w * tx).clamp(r.x + 11.0, r.right() - 11.0), (r.y + r.h * ty).clamp(r.y + 11.0, r.bottom() - 11.0));
    p.circle(x, y, 10.0, Color::BLACK.alpha(0.35));
    p.circle(x, y, 9.0, Color::WHITE);
    p.circle(x, y, 6.5, cor);
}
fn estilo(size: f32, weight: u16, color: Color, align: Align) -> TextStyle {
    TextStyle { size, weight, align, color, wrap: false }
}

#[derive(Clone, Debug, PartialEq)]
pub enum Desenho {
    Titulo(&'static str),
    Secao(&'static str),
    Icone(char),
    Luz {
        nome: String,
        sub: String,
        icone: String,
        cor: Option<[u8; 3]>,
        ligada: bool,
        ha: bool,
    },
    Brilho {
        nome: String,
        valor: Option<u8>,
        cor: Option<[u8; 3]>,
    },
    /// O botão que mostra as cores, com a cor de agora.
    Cores {
        cor: Option<[u8; 3]>,
        aberta: bool,
    },
    /// Todas as cores, e onde a luz está.
    Cor(Option<(u16, u8)>),
    /// Os brancos da lâmpada, e onde ela está, de 0 a 1.
    Branco {
        de: u16,
        ate: u16,
        em: Option<f32>,
    },
    Tomada {
        nome: String,
        icone: String,
        ligada: bool,
        ha: bool,
    },
    /// O fundo do que não se sabe como está; os dois comandos ficam por cima.
    Incerta {
        nome: String,
        sub: String,
        icone: String,
        ha: bool,
    },
    /// Ligar ou desligar; `pergunta` é a espera pelo segundo clique.
    Comando {
        ligar: bool,
        pergunta: bool,
    },
    /// Uma casa em que se pode entrar.
    Casa {
        nome: String,
        url: String,
    },
    /// No lugar da tomada, enquanto se espera a resposta.
    Desligar,
    /// Os sensores de um cômodo ou de um aparelho.
    Sensores {
        titulo: String,
        celulas: Vec<Celula>,
    },
    Busca {
        texto: String,
        dica: &'static str,
        teclado: bool,
    },
    Aba {
        nome: &'static str,
        quantos: usize,
        ativa: bool,
    },
    Grupo {
        nome: String,
        quantos: usize,
        aberto: Option<bool>,
    },
    Linha {
        nome: String,
        sub: String,
        valor: String,
        marcada: bool,
    },
    /// Fechado, o item da linha pede o segundo clique.
    Cadeado(bool),
    Botao {
        texto: &'static str,
        forte: bool,
    },
    Texto(String),
    Rodape(String, bool),
    Link(&'static str),
    /// Onde se está na lista: começo e tamanho, de 0 a 1.
    Trilho(f32, f32),
}
/// Um sensor dentro do cartão.
#[derive(Clone, Debug, PartialEq)]
pub struct Celula {
    pub r: Rect,
    pub icone: String,
    /// O valor e, para quando ele não couber, com menos decimais.
    pub valores: Vec<String>,
    pub nome: String,
}
#[derive(Clone, Debug, PartialEq)]
pub struct Item {
    pub r: Rect,
    pub ato: Option<Ato>,
    pub d: Desenho,
}

fn estado(v: &Vista, e: &Entidade) -> String {
    match (e.tipo, e.conhecida(), e.ligada(), e.brilho) {
        (_, false, ..) => if e.disponivel() { T::Desconhecido.s() } else { T::Indisponivel.s() }.into(),
        (Tipo::Sensor, ..) => v.casa.valor(e),
        (_, _, true, Some(b)) if e.regulavel => format!("{b}%"),
        (_, _, true, _) => T::Ligada.s().into(),
        _ => T::Desligada.s().into(),
    }
}

/// Do alto do cartão até a primeira célula, com e sem cabeçalho; o cabeçalho ocupa a diferença.
const COM_TITULO: f32 = 26.0;
const BORDA: f32 = 8.0;
/// Uma célula: o valor e uma linha de rótulo. A segunda linha só existe na fileira que precisa dela.
const CELULA: f32 = 38.0;
const SEGUNDA: f32 = 14.0;
/// O que sobra dos lados do texto de uma célula.
const MARGENS: f32 = 20.0;

/// O valor mais completo que cabe. Um texto se encurta; um número perde os decimais e nunca a parte inteira.
fn que_cabe(valores: &[String], w: f32, medir: impl Fn(&str) -> f32) -> String {
    let numero = |s: &str| s.starts_with(|c: char| c.is_ascii_digit() || c == '-');
    match (valores.iter().find(|s| medir(s) <= w), valores.last()) {
        (Some(s), _) => s.clone(),
        // Sem a unidade, que o nome costuma deixar clara.
        (_, Some(s)) if numero(s) => s.split(' ').next().unwrap_or(s).into(),
        (_, Some(s)) => encurtar(s, w, medir),
        _ => String::new(),
    }
}

/// Os cartões de sensores a partir de `y`, e onde eles acabam.
fn cartoes(v: &Vista, y: f32) -> (Vec<Item>, f32) {
    let sensores = &v.painel.sensores;
    let grupos = agrupar(sensores, |id| v.casa.comodo(id), |id| v.casa.aparelho(id));
    let coluna = (LARGURA - PAD * 2.0 + VAO) / COLUNAS as f32;
    let (mut itens, mut y, mut resto) = (vec![], y, grupos.as_slice());
    for fileira in fileiras(&grupos.iter().map(|g| g.itens.len()).collect::<Vec<_>>()) {
        let (desta, depois) = resto.split_at(fileira.len());
        resto = depois;
        // A distância entre os começos de duas células vizinhas.
        let passo = |g: usize| fileira[g] as f32 * coluna / desta[g].itens.len().min(COLUNAS) as f32;
        // Aqui não há como medir o texto: a conta é por letra e um pouco folgada.
        let duas = desta.iter().enumerate().any(|(g, x)| x.itens.iter().any(|(_, n)| n.contains(' ') && n.chars().count() as f32 * 6.2 > passo(g) - VAO - MARGENS));
        let ch = CELULA + if duas { SEGUNDA } else { 0.0 };
        let miolo = |n: usize| n.div_ceil(COLUNAS) as f32 * (ch + VAO) - VAO;
        let topo = |titulo: &str| if titulo.is_empty() { BORDA } else { COM_TITULO };
        let h = desta.iter().map(|g| topo(&g.titulo) + miolo(g.itens.len()) + BORDA).fold(0.0, f32::max);
        let mut x = PAD;
        for (g, grupo) in desta.iter().enumerate() {
            let r = rect(x, y, fileira[g] as f32 * coluna - VAO, h);
            let n = grupo.itens.len();
            // Sem cabeçalho, o miolo fica no meio do cartão.
            let cy = if grupo.titulo.is_empty() { r.cy() - miolo(n) / 2.0 } else { y + COM_TITULO };
            let celula = |(k, (i, nome)): (usize, &(usize, String))| {
                let cx = x + (k % COLUNAS) as f32 * passo(g);
                // A última vai até a borda.
                let cw = if k + 1 == n { r.right() - cx } else { passo(g) - VAO };
                let e = &sensores[*i];
                Celula { r: rect(cx, cy + (k / COLUNAS) as f32 * (ch + VAO), cw, ch), icone: v.casa.icones.de(e), valores: v.casa.valores(e), nome: nome.clone() }
            };
            let celulas = grupo.itens.iter().enumerate().map(celula).collect();
            itens.push(Item { r, ato: None, d: Desenho::Sensores { titulo: grupo.titulo.clone(), celulas } });
            x = r.right() + VAO;
        }
        y += h + VAO;
    }
    (itens, y - VAO)
}

/// Quantas casas cabem na lista de entrada.
const CASAS: usize = 4;
/// Encontrar a casa e entrar nela.
fn montar_entrada(v: &Vista) -> (Vec<Item>, f32) {
    let (w, e, mut y) = (LARGURA - PAD * 2.0, v.entrada, PAD);
    let mut itens = vec![];
    let mut por = |r: Rect, ato: Option<Ato>, d: Desenho| itens.push(Item { r, ato, d });
    let linha = |y: f32| rect(PAD + 4.0, y, w - 8.0, 20.0);
    let metade = |y: f32, i: usize| rect(PAD + i as f32 * (w + VAO) / 2.0, y, (w - VAO) / 2.0, 40.0);
    let botao = |texto, forte| Desenho::Botao { texto, forte };

    let volta = matches!(e.passo, Passo::Endereco | Passo::Token);
    por(rect(PAD + 4.0, y, w - 44.0, 28.0), None, Desenho::Titulo(T::ConectarAoHa.s()));
    if volta {
        por(rect(PAD + w - 30.0, y - 1.0, 30.0, 30.0), Some(Ato::Passo(Passo::Casas)), Desenho::Icone(g::VOLTAR));
    }
    y += 36.0;
    let dito = match e.passo {
        Passo::Navegador => T::TermineNoNavegador.s(),
        Passo::Casas if e.digita() => T::NenhumaCasa.s(),
        Passo::Casas if e.casas.is_empty() => T::Procurando.s(),
        Passo::Casas => T::EscolhaACasa.s(),
        Passo::Endereco | Passo::Token => T::OEndereco.s(),
    };
    por(linha(y), None, Desenho::Texto(dito.into()));
    y += 28.0;
    if e.digita() {
        por(rect(PAD, y, w, 36.0), Some(Ato::Digitar), Desenho::Busca { texto: e.endereco.clone(), dica: T::PorExemplo.s(), teclado: v.teclado });
        y += 46.0;
    }
    match e.passo {
        Passo::Navegador => {
            por(linha(y - 4.0), None, Desenho::Texto(e.endereco.clone()));
            y += 28.0;
            por(metade(y, 1), Some(Ato::Cancelar), botao(T::Cancelar.s(), false));
        }
        Passo::Token => {
            for t in [T::PassoPerfil.s(), T::PassoCopiar.s()] {
                por(linha(y), None, Desenho::Texto(t.into()));
                y += 22.0;
            }
            y += 10.0;
            por(metade(y, 0), Some(Ato::CriarToken), botao(T::AbrirPerfil.s(), false));
            por(metade(y, 1), Some(Ato::ColarToken), botao(T::ColarToken.s(), true));
        }
        _ if e.digita() => {
            por(metade(y, 0), Some(Ato::Passo(Passo::Token)), botao(T::UsarToken.s(), false));
            por(metade(y, 1), Some(Ato::Entrar(String::new())), botao(T::Entrar.s(), true));
        }
        _ => {
            for a in e.casas.iter().take(CASAS) {
                por(rect(PAD, y, w, 54.0), Some(Ato::Entrar(a.url.clone())), Desenho::Casa { nome: a.nome.clone(), url: a.url.clone() });
                y += 54.0 + VAO;
            }
            y += 2.0;
            por(metade(y, 0), Some(Ato::Passo(Passo::Endereco)), botao(T::DigitarEndereco.s(), false));
            por(metade(y, 1), Some(Ato::Passo(Passo::Token)), botao(T::UsarToken.s(), false));
        }
    }
    y += 48.0;
    let vencido = v.situacao == Situacao::Vencido;
    let recado = match (v.recado, e.passo) {
        ("", Passo::Navegador) => T::NadaMudaAinda.s(),
        ("", _) if vencido => T::AcessoVenceu.s(),
        ("", Passo::Token) => T::TokenCifrado.s(),
        ("", _) => T::SenhaNoNavegador.s(),
        (r, _) => r,
    };
    por(linha(y), None, Desenho::Rodape(recado.into(), !v.recado.is_empty() || vencido && e.passo != Passo::Navegador));
    (itens, y + 20.0 + PAD)
}

/// Os dois comandos de um item incerto. Um item protegido só desliga no segundo clique.
fn comandos(v: &Vista, e: &Entidade, ligar: Rect, desligar: Rect, pode: bool) -> [Item; 2] {
    let um =
        |r, sim: bool, aceita: bool| Item { r, ato: (pode && aceita).then(|| Ato::Por(e.id.clone(), sim)), d: Desenho::Comando { ligar: sim, pergunta: !sim && v.confirmando == Some(e.id.as_str()) } };
    [um(desligar, false, e.comandos.1), um(ligar, true, e.comandos.0)]
}

/// Os itens do painel e a altura dele.
pub fn montar(v: &Vista) -> (Vec<Item>, f32) {
    if matches!(v.situacao, Situacao::SemAcesso | Situacao::Vencido) {
        return montar_entrada(v);
    }
    let w = LARGURA - PAD * 2.0;
    let mut itens = vec![];
    let mut y = PAD;
    let mut por = |r: Rect, ato: Option<Ato>, d: Desenho| itens.push(Item { r, ato, d });
    let grade = |y: f32, i: usize, n: usize, h: f32| {
        let cw = (w - VAO * (n - 1) as f32) / n as f32;
        rect(PAD + (i % n) as f32 * (cw + VAO), y + (i / n) as f32 * (h + VAO), cw, h)
    };
    let altura = |total: usize, n: usize, h: f32| total.div_ceil(n) as f32 * (h + VAO) - VAO;

    if v.modo == Modo::Escolher {
        por(rect(PAD + 4.0, y, w - 120.0, 30.0), None, Desenho::Titulo(T::EscolherFavoritos.s()));
        por(rect(PAD + w - 84.0, y, 84.0, 30.0), Some(Ato::Pronto), Desenho::Botao { texto: T::Pronto.s(), forte: true });
        y += 40.0;
        let x = v.escolha;
        let buscando = !x.busca.trim().is_empty();
        let sobra = if x.busca.is_empty() { 0.0 } else { 36.0 };
        por(rect(PAD, y, w - sobra, 36.0), Some(Ato::Buscar), Desenho::Busca { texto: x.busca.clone(), dica: T::DigiteUmNome.s(), teclado: v.teclado });
        if sobra > 0.0 {
            por(rect(PAD + w - 32.0, y + 2.0, 32.0, 32.0), Some(Ato::LimparBusca), Desenho::Icone(g::FECHAR));
        }
        y += 44.0;
        let mut ax = PAD;
        // Os números de cada aba têm tamanhos previsíveis: poucos escolhidos, muitos sensores.
        for (aba, aw) in ABAS.into_iter().zip([85.0, 57.0, 42.0, 81.0, 87.0]) {
            por(rect(ax, y, aw, 30.0), Some(Ato::Aba(aba)), Desenho::Aba { nome: aba.nome(), quantos: quantos(v.casa, v.favoritos, aba), ativa: !buscando && aba == x.aba });
            ax += aw;
        }
        y += 38.0;
        let todas = linhas(v.casa, x);
        let de = v.rolagem.min(todas.len().saturating_sub(LINHAS));
        for (i, l) in todas.iter().skip(de).take(LINHAS).enumerate() {
            let r = rect(PAD, y + i as f32 * PASSO, w - 14.0, PASSO - 2.0);
            match l {
                Linha::Grupo { chave, nome, quantos, aberto } => por(r, aberto.map(|_| Ato::Grupo(chave.clone())), Desenho::Grupo { nome: nome.clone(), quantos: *quantos, aberto: *aberto }),
                Linha::Ente { e, sub } if v.casa.tipo(e) != Tipo::Sensor => {
                    let (r, trava) = (Rect { w: r.w - 32.0, ..r }, rect(r.right() - 30.0, r.cy() - 15.0, 30.0, 30.0));
                    por(r, Some(Ato::Marcar(e.id.clone())), Desenho::Linha { nome: e.nome.clone(), sub: sub.clone(), valor: estado(v, e), marcada: v.favoritos.contains(&e.id) });
                    por(trava, Some(Ato::Proteger(e.id.clone())), Desenho::Cadeado(v.confirmar.contains(&e.id)));
                }
                Linha::Ente { e, sub } => por(r, Some(Ato::Marcar(e.id.clone())), Desenho::Linha { nome: e.nome.clone(), sub: sub.clone(), valor: estado(v, e), marcada: v.favoritos.contains(&e.id) }),
            }
        }
        if todas.len() > LINHAS {
            let n = todas.len() as f32;
            por(rect(PAD + w - 12.0, y, 12.0, PASSO * LINHAS as f32 - 2.0), Some(Ato::Rolar), Desenho::Trilho(de as f32 / n, LINHAS as f32 / n));
        }
        if todas.is_empty() {
            let texto = match (buscando, x.aba) {
                (true, _) => T::NadaEncontrado.com(&[x.busca.trim()]),
                (_, Aba::Escolhidos) => T::NadaEscolhido.s().into(),
                _ => T::NadaDesteTipo.s().into(),
            };
            por(rect(PAD + 4.0, y + 8.0, w - 8.0, 20.0), None, Desenho::Texto(texto));
        }
        // A altura não depende do que se encontra, para nada pular enquanto se digita.
        y += PASSO * LINHAS as f32 + 4.0;
        let conta = |t: Tipo| v.favoritos.iter().filter(|id| v.casa.todas.get(*id).is_some_and(|e| v.casa.tipo(e) == t)).count();
        let cheio = |t: Tipo, nome: &str| if cabem(t) == usize::MAX { format!("{} {nome}", conta(t)) } else { format!("{}/{} {nome}", conta(t), cabem(t)) };
        let uso = [cheio(Tipo::Luz, T::UsoLuzes.s()), cheio(Tipo::Tv, T::UsoTvs.s()), cheio(Tipo::Tomada, T::UsoTomadas.s()), cheio(Tipo::Sensor, T::UsoSensores.s())].join("  ·  ");
        por(rect(PAD + 4.0, y, w - 8.0, 20.0), None, Desenho::Rodape(if v.recado.is_empty() { uso } else { v.recado.into() }, !v.recado.is_empty()));
        return (itens, y + 20.0 + PAD - 2.0);
    }

    let vivo = v.situacao == Situacao::Conectado;
    por(rect(PAD + 4.0, y, w - 40.0, 28.0), None, Desenho::Titulo(T::Casa.s()));
    por(rect(PAD + w - 30.0, y - 1.0, 30.0, 30.0), vivo.then_some(Ato::Escolher), Desenho::Icone(g::AJUSTES));
    y += 38.0;
    let (luzes, tvs, tomadas, sensores) = (&v.painel.luzes, &v.painel.tvs, &v.painel.tomadas, &v.painel.sensores);
    let pode = |e: &Entidade| vivo && e.acionavel();
    let cor = |e: &Entidade| e.luz.rgb().filter(|_| e.ligada());
    if !luzes.is_empty() {
        let nomes = curtos(luzes);
        for (i, (e, nome)) in luzes.iter().zip(&nomes).enumerate() {
            if e.incerta() {
                let r = grade(y, i, 2, 62.0);
                por(r, None, Desenho::Incerta { nome: nome.clone(), sub: estado(v, e), icone: v.casa.icones.de(e), ha: pode(e) });
                let botao = |n: f32| rect(r.right() - 8.0 - n * 36.0, r.bottom() - 33.0, 32.0, 26.0);
                comandos(v, e, botao(1.0), botao(2.0), pode(e)).into_iter().for_each(|c| por(c.r, c.ato, c.d));
                continue;
            }
            if e.ligada() && v.confirmando == Some(e.id.as_str()) {
                por(grade(y, i, 2, 62.0), pode(e).then(|| Ato::Ligar(e.id.clone())), Desenho::Desligar);
                continue;
            }
            por(
                grade(y, i, 2, 62.0),
                pode(e).then(|| Ato::Ligar(e.id.clone())),
                Desenho::Luz { nome: nome.clone(), sub: estado(v, e), icone: v.casa.icones.de(e), cor: cor(e), ligada: e.ligada(), ha: pode(e) },
            );
        }
        y += altura(luzes.len(), 2, 62.0);
        let regulaveis = || luzes.iter().filter(|e| e.regulavel && e.disponivel());
        if let Some(e) = regulaveis().find(|e| Some(e.id.as_str()) == v.foco).or_else(|| regulaveis().find(|e| e.ligada())).or_else(|| regulaveis().next()) {
            y += VAO;
            let tem_cor = e.colorida || e.brancos.is_some();
            por(
                rect(PAD, y, if tem_cor { w - 34.0 - VAO } else { w }, 34.0),
                pode(e).then(|| Ato::Brilho(e.id.clone())),
                Desenho::Brilho { nome: luzes.iter().position(|l| l.id == e.id).map_or(e.nome.clone(), |i| nomes[i].clone()), valor: e.brilho.filter(|_| e.ligada()), cor: cor(e) },
            );
            if tem_cor {
                por(rect(PAD + w - 34.0, y, 34.0, 34.0), pode(e).then_some(Ato::Cores), Desenho::Cores { cor: cor(e), aberta: v.cores });
            }
            y += 34.0;
            if v.cores && e.colorida {
                y += VAO;
                let em = if let Luz::Cor(m, s) = e.luz { Some((m, s)) } else { None };
                por(rect(PAD, y, w, 76.0), pode(e).then(|| Ato::Cor(e.id.clone())), Desenho::Cor(em.filter(|_| e.ligada())));
                y += 76.0;
            }
            if let Some((de, ate)) = e.brancos.filter(|_| v.cores) {
                y += VAO;
                let em = if let Luz::Branco(k) = e.luz { Some(((k as f32 - de as f32) / (ate - de) as f32).clamp(0.0, 1.0)) } else { None };
                por(rect(PAD, y, w, 28.0), pode(e).then(|| Ato::Branco(e.id.clone())), Desenho::Branco { de, ate, em: em.filter(|_| e.ligada()) });
                y += 28.0;
            }
        }
        y += 10.0;
    }
    // Uma caixa de som também entra com as TVs.
    let som = tvs.iter().any(|e| e.midia() && e.classe != "tv");
    for (titulo, tomadas) in [(if som { T::TvESom.s() } else { T::Tvs.s() }, tvs), (T::Tomadas.s(), tomadas)] {
        if tomadas.is_empty() {
            continue;
        }
        por(rect(PAD + 4.0, y, w - 8.0, 26.0), None, Desenho::Secao(titulo));
        y += 28.0;
        for (i, (e, nome)) in tomadas.iter().zip(curtos(tomadas)).enumerate() {
            if e.incerta() {
                let r = grade(y, i, 4, 66.0);
                por(r, None, Desenho::Incerta { nome, sub: String::new(), icone: String::new(), ha: pode(e) });
                let botao = |n: f32| rect(r.x + 7.0 + n * (r.w - 10.0) / 2.0, r.bottom() - 35.0, (r.w - 18.0) / 2.0, 28.0);
                comandos(v, e, botao(1.0), botao(0.0), pode(e)).into_iter().for_each(|c| por(c.r, c.ato, c.d));
                continue;
            }
            por(
                grade(y, i, 4, 66.0),
                pode(e).then(|| Ato::Ligar(e.id.clone())),
                if e.ligada() && v.confirmando == Some(e.id.as_str()) { Desenho::Desligar } else { Desenho::Tomada { nome, icone: v.casa.icones.de(e), ligada: e.ligada(), ha: pode(e) } },
            );
        }
        y += altura(tomadas.len(), 4, 66.0) + 10.0;
    }
    if !sensores.is_empty() {
        por(rect(PAD + 4.0, y, w - 8.0, 26.0), None, Desenho::Secao(T::Sensores.s()));
        y += 28.0;
        let (cartoes, fim) = cartoes(v, y);
        cartoes.into_iter().for_each(|i| por(i.r, i.ato, i.d));
        y = fim + 10.0;
    }
    if luzes.is_empty() && tvs.is_empty() && tomadas.is_empty() && sensores.is_empty() {
        por(rect(PAD + 4.0, y, w - 8.0, 20.0), None, Desenho::Texto(if vivo { T::NadaParaMostrar.s() } else { T::Esperando.s() }.into()));
        y += 30.0;
    }
    let estado = match (v.recado, v.situacao, &v.resumo.aberto) {
        (r, ..) if !r.is_empty() => (r.to_string(), true),
        (_, Situacao::Conectando, _) => (T::Conectando.s().into(), false),
        (_, Situacao::SemConexao, _) => (T::TentandoDeNovo.s().into(), true),
        (_, _, Some(n)) => (T::Aberto.com(&[n]), true),
        _ if v.sumiu => (T::ProtegidoSumiu.s().into(), true),
        _ => (T::Conectado.s().into(), false),
    };
    por(rect(PAD + 4.0, y, w - 176.0, 28.0), None, Desenho::Rodape(estado.0, estado.1));
    por(rect(PAD + w - 168.0, y, 168.0, 28.0), Some(Ato::AbrirCasa), Desenho::Link(T::AbrirCasa.s()));
    (itens, y + 28.0 + PAD - 4.0)
}

/// Os cantos da luz que o ponteiro acende em um item; o que não se clica ou se arrasta por inteiro não acende.
pub fn raio(i: &Item) -> Option<f32> {
    i.ato.as_ref()?;
    Some(match &i.d {
        Desenho::Icone(_) | Desenho::Link(_) | Desenho::Cadeado(_) => 9.0,
        Desenho::Luz { .. } | Desenho::Tomada { .. } | Desenho::Desligar => 15.0,
        Desenho::Brilho { .. } | Desenho::Cores { .. } => 17.0,
        Desenho::Busca { .. } => 12.0,
        Desenho::Comando { .. } => 10.0,
        Desenho::Casa { .. } => 15.0,
        Desenho::Aba { .. } => 10.0,
        Desenho::Grupo { .. } | Desenho::Linha { .. } => 11.0,
        Desenho::Botao { .. } => (i.r.h / 2.0).min(13.0),
        _ => return None,
    })
}
/// `sobre` é o que está sob o ponteiro; só o trilho da escolha muda com ele.
pub fn pintar_painel(p: &Painter, itens: &[Item], sobre: Option<&Ato>, c: &Palette) {
    for i in itens {
        pintar_item(p, i, sobre, c);
    }
}
fn pintar_item(p: &Painter, i: &Item, sobre: Option<&Ato>, c: &Palette) {
    let r = i.r;
    let aqui = i.ato.is_some() && i.ato.as_ref() == sobre;
    let texto = |s: &str, a: Rect, t: f32, w: u16, col: Color| p.text(s, a, estilo(t, w, col, Align::Left));
    let no_meio = |s: &str, a: Rect, t: f32, w: u16, col: Color| p.text(s, a, estilo(t, w, col, Align::Center));
    match &i.d {
        Desenho::Titulo(s) => texto(s, r, 15.0, 600, c.text),
        Desenho::Secao(s) => texto(s, r, 12.5, 600, c.dim),
        Desenho::Texto(s) => texto(s, r, 13.0, 400, c.dim),
        Desenho::Rodape(s, alerta) => texto(s, r, 12.5, 400, if *alerta { c.warn } else { c.dim }),
        Desenho::Icone(g) => {
            p.icon(*g, r, 16.0, if i.ato.is_some() { c.text } else { c.faint });
        }
        Desenho::Luz { nome, sub, icone, cor, ligada, ha } => {
            let luz = da_luz(*cor, c);
            p.fill(r, 15.0, if *ligada { luz.alpha(0.2) } else { c.card });
            let bola = rect(r.x + 12.0, r.cy() - 17.0, 34.0, 34.0);
            p.fill(bola, 17.0, if *ligada { luz } else { c.track });
            let sinal = if !*ha {
                c.faint
            } else if !*ligada {
                c.text
            } else {
                legivel(luz)
            };
            icones::pintar(p, icone, bola, 20.0, sinal);
            let a = rect(bola.right() + 10.0, r.y, r.right() - bola.right() - 18.0, r.h);
            let (um, dois) = quebrar(nome, a.w, |s| p.measure(s, 13.0, 600));
            let cor = if *ha { c.text } else { c.faint };
            let mut y = a.cy() - if dois.is_some() { 25.0 } else { 18.0 };
            for s in [Some(um), dois].into_iter().flatten() {
                texto(&s, rect(a.x, y, a.w, 18.0), 13.0, 600, cor);
                y += 17.0;
            }
            texto(sub, rect(a.x, y + 1.0, a.w, 16.0), 11.5, 400, c.dim);
        }
        Desenho::Brilho { nome, valor, cor } => {
            let luz = da_luz(*cor, c);
            p.fill(r, 17.0, c.track);
            let v = valor.unwrap_or(0) as f32 / 100.0;
            // Mais estreito que redondo não existe: o começo já ocupa uma ponta inteira.
            let cheio = rect(r.x, r.y, if v > 0.0 { (r.w * v).max(34.0) } else { 0.0 }, r.h);
            if v > 0.0 {
                p.fill(cheio, 17.0, luz);
            }
            let sobre_luz = legivel(luz);
            p.icon(g::SOL, rect(r.x + 9.0, r.y, 18.0, r.h), 15.0, if v > 0.0 { sobre_luz } else { c.dim });
            let a = rect(r.x + 36.0, r.y, r.w - 52.0, r.h);
            let larga = p.measure(nome, 12.5, 600);
            if cheio.w > 44.0 + larga {
                texto(nome, a, 12.5, 600, sobre_luz);
            } else {
                texto(nome, rect(cheio.right().max(r.x + 26.0) + 10.0, r.y, r.right() - cheio.right().max(r.x + 26.0) - 20.0, r.h), 12.5, 600, c.dim);
            }
        }
        Desenho::Cores { cor, aberta } => {
            let fundo = if cor.is_some() { da_luz(*cor, c) } else { c.track };
            p.fill(r, 17.0, fundo);
            if *aberta {
                p.stroke(r, 17.0, 2.0, c.text);
            }
            icones::pintar(
                p,
                "mdi:palette",
                r,
                18.0,
                if i.ato.is_none() {
                    c.faint
                } else if cor.is_some() {
                    legivel(fundo)
                } else {
                    c.text
                },
            );
        }
        Desenho::Cor(em) => {
            let arco: Vec<_> = (0..=12).map(|k| (k as f32 / 12.0, de_rgb(cores::viva(k * 30 % 360, 100)))).collect();
            p.fill_gradient(r, 14.0, &arco, true);
            p.fill_gradient(r, 14.0, &[(0.0, Color::WHITE.alpha(0.0)), (1.0, Color::WHITE)], false);
            if let Some((m, s)) = em {
                marca(p, r, *m as f32 / 360.0, 1.0 - *s as f32 / 100.0, de_rgb(cores::viva(*m, *s)));
            }
        }
        Desenho::Branco { de, ate, em } => {
            let k = |t: f32| de + ((ate - de) as f32 * t) as u16;
            p.fill_gradient(r, 14.0, &[0.0, 0.25, 0.5, 0.75, 1.0].map(|t| (t, de_rgb(cores::branco(k(t))))), true);
            if let Some(t) = em {
                marca(p, r, *t, 0.5, de_rgb(cores::branco(k(*t))));
            }
        }
        Desenho::Incerta { nome, sub, icone, ha } => {
            p.fill(r, 15.0, c.card);
            let (cor, medir) = (if *ha { c.text } else { c.faint }, |s: &str| p.measure(s, 11.5, 400));
            if icone.is_empty() {
                no_meio(&encurtar(nome, r.w - 12.0, medir), rect(r.x + 6.0, r.y + 8.0, r.w - 12.0, 18.0), 11.5, 400, cor);
                return;
            }
            icones::pintar(p, icone, rect(r.x + 10.0, r.y + 7.0, 20.0, 20.0), 18.0, cor);
            let a = rect(r.x + 36.0, r.y + 8.0, r.w - 46.0, 18.0);
            texto(&encurtar(nome, a.w, |s| p.measure(s, 13.0, 600)), a, 13.0, 600, cor);
            texto(&encurtar(sub, r.w - 96.0, medir), rect(r.x + 12.0, r.bottom() - 28.0, r.w - 96.0, 16.0), 11.5, 400, c.dim);
        }
        Desenho::Comando { ligar, pergunta } => {
            p.fill(r, 10.0, if *pergunta { c.warn } else { c.track });
            let cor = if *pergunta {
                legivel(c.warn)
            } else if i.ato.is_some() {
                c.text
            } else {
                c.faint
            };
            icones::pintar(
                p,
                if *ligar {
                    "mdi:flash"
                } else if *pergunta {
                    "mdi:alert-outline"
                } else {
                    "mdi:flash-off"
                },
                r,
                17.0,
                cor,
            );
        }
        Desenho::Casa { nome, url } => {
            p.fill(r, 15.0, c.card);
            icones::pintar(p, "mdi:home", rect(r.x + 12.0, r.y, 24.0, r.h), 22.0, c.text);
            let botao = rect(r.right() - 76.0, r.cy() - 15.0, 64.0, 30.0);
            p.fill(botao, 12.0, c.accent);
            no_meio(T::Entrar.s(), botao, 12.5, 600, c.on_accent);
            let a = rect(r.x + 46.0, r.y + 8.0, botao.x - r.x - 56.0, 19.0);
            texto(&encurtar(nome, a.w, |s| p.measure(s, 13.0, 600)), a, 13.0, 600, c.text);
            texto(&encurtar(url, a.w, |s| p.measure(s, 11.5, 400)), a.offset(0.0, 19.0), 11.5, 400, c.dim);
        }
        Desenho::Desligar => {
            p.fill(r, 15.0, c.warn);
            icones::pintar(p, "mdi:alert-outline", rect(r.x, r.y + 9.0, r.w, 24.0), 21.0, legivel(c.warn));
            no_meio(T::Desligar.s(), rect(r.x + 4.0, r.y + 39.0, r.w - 8.0, 18.0), 12.0, 600, legivel(c.warn));
        }
        Desenho::Tomada { nome, icone, ligada, ha } => {
            p.fill(r, 15.0, if *ligada { c.accent } else { c.card });
            let col = if !*ha {
                c.faint
            } else if *ligada {
                c.on_accent
            } else {
                c.text
            };
            let (um, dois) = quebrar(nome, r.w - 12.0, |s| p.measure(s, 11.5, 400));
            let sobe = if dois.is_some() { 5.0 } else { 0.0 };
            icones::pintar(p, icone, rect(r.x, r.y + 9.0 - sobe, r.w, 24.0), 21.0, col);
            let mut y = r.y + 39.0 - sobe * 2.0;
            for s in [Some(um), dois].into_iter().flatten() {
                no_meio(&s, rect(r.x + 6.0, y, r.w - 12.0, 18.0), 11.5, 400, col);
                y += 15.0;
            }
        }
        Desenho::Sensores { titulo, celulas } => {
            p.fill(r, 13.0, c.card);
            let a = rect(r.x + 12.0, r.y + BORDA, r.w - MARGENS, 16.0);
            texto(&encurtar(titulo, a.w, |s| p.measure(s, 11.5, 400)), a, 11.5, 400, c.dim);
            for Celula { r, icone, valores, nome } in celulas {
                let a = rect(r.x + 12.0, r.y, r.w - MARGENS, 22.0);
                let valor = &que_cabe(valores, a.w, |s| p.measure(s, 16.0, 600));
                // O número vale mais que o desenho: sem lugar para os dois, fica o número.
                let recuo = if p.measure(valor, 16.0, 600) <= a.w - 21.0 { 21.0 } else { 0.0 };
                if recuo > 0.0 {
                    icones::pintar(p, icone, rect(a.x - 1.0, a.y, 17.0, a.h), 17.0, c.dim);
                }
                texto(valor, rect(a.x + recuo, a.y, a.w - recuo, a.h), 16.0, 600, c.text);
                let medir = |s: &str| p.measure(s, 11.5, 400);
                let (um, dois) = if r.h > CELULA { quebrar(nome, a.w, medir) } else { (nome.clone(), None) };
                let mut y = a.bottom();
                for s in [Some(um), dois].into_iter().flatten() {
                    texto(&encurtar(&s, a.w, medir), rect(a.x, y, a.w, 16.0), 11.5, 400, c.dim);
                    y += SEGUNDA;
                }
            }
        }
        Desenho::Busca { texto: s, dica, teclado } => {
            p.fill(r, 12.0, c.track);
            if *teclado {
                p.stroke(r, 12.0, 1.0, c.dim);
            }
            p.icon(if i.ato == Some(Ato::Buscar) { g::LUPA } else { g::CASA }, rect(r.x + 8.0, r.y, 20.0, r.h), 14.0, c.dim);
            let a = rect(r.x + 36.0, r.y, r.w - 48.0, r.h);
            // Um texto comprido mostra o fim, que é onde se está digitando.
            let mut fim = s.as_str();
            while p.measure(fim, 13.0, 400) > a.w - 4.0 {
                fim = &fim[fim.chars().next().map_or(0, char::len_utf8)..];
            }
            if s.is_empty() {
                texto(dica, rect(a.x + 4.0, a.y, a.w - 4.0, a.h), 13.0, 400, c.dim);
            } else {
                texto(fim, a, 13.0, 400, c.text);
            }
            if *teclado {
                p.fill(rect(a.x + p.measure(fim, 13.0, 400) + 1.0, r.cy() - 9.0, 1.5, 18.0), 0.0, c.text);
            }
        }
        Desenho::Aba { nome, quantos, ativa } => {
            if *ativa {
                p.fill(r, 10.0, c.card);
            }
            no_meio(&format!("{nome} {quantos}"), r, 12.0, if *ativa { 600 } else { 400 }, if *ativa { c.text } else { c.dim });
        }
        Desenho::Grupo { nome, quantos, aberto } => {
            let mut x = r.x + 6.0;
            if let Some(a) = aberto {
                p.icon(if *a { g::ABAIXO } else { g::AO_LADO }, rect(x + 2.0, r.y, 20.0, r.h), 11.0, c.dim);
                x += 34.0;
            }
            texto(nome, rect(x, r.y, r.right() - x - 60.0, r.h), 12.5, 600, c.dim);
            p.text(&quantos.to_string(), rect(r.right() - 58.0, r.y, 50.0, r.h), estilo(12.0, 400, c.dim, Align::Right));
        }
        Desenho::Linha { nome, sub, valor, marcada } => {
            let q = rect(r.x + 8.0, r.cy() - 10.0, 20.0, 20.0);
            p.fill(q, 7.0, if *marcada { c.accent } else { c.track });
            if *marcada {
                p.icon(g::CERTO, q, 12.0, c.on_accent);
            }
            let vw = p.measure(valor, 12.0, 400).ceil().min(90.0) + 1.0;
            p.text(valor, rect(r.right() - 8.0 - vw, r.y, vw, r.h), estilo(12.0, 400, c.dim, Align::Right));
            let (x, w) = (q.right() + 12.0, r.w - 40.0 - vw - 20.0);
            if sub.is_empty() {
                texto(nome, rect(x, r.y, w, r.h), 13.0, 400, c.text);
            } else {
                texto(nome, rect(x, r.y + 1.0, w, 18.0), 13.0, 400, c.text);
                texto(sub, rect(x, r.y + 18.0, w, 16.0), 11.0, 400, c.dim);
            }
        }
        Desenho::Cadeado(fechado) => icones::pintar(p, if *fechado { "mdi:lock" } else { "mdi:lock-open-variant-outline" }, r, 16.0, if *fechado { c.text } else { c.faint }),
        Desenho::Botao { texto, forte } => {
            p.fill(r, (r.h / 2.0).min(13.0), if *forte { c.accent } else { c.track });
            no_meio(texto, r, 13.0, 600, if *forte { c.on_accent } else { c.text });
        }
        Desenho::Link(s) => {
            p.text(s, rect(r.x, r.y, r.w - 26.0, r.h), estilo(12.5, 400, c.dim, Align::Right));
            p.icon(g::FORA, rect(r.right() - 22.0, r.y, 16.0, r.h), 12.0, c.dim);
        }
        Desenho::Trilho(de, n) => {
            let larga = if aqui { 6.0 } else { 4.0 };
            let r = rect(r.right() - larga, r.y, larga, r.h);
            let h = (r.h * n).max(28.0);
            p.fill(r, larga / 2.0, c.track);
            p.fill(rect(r.x, r.y + (r.h - h) * (de / (1.0 - n).max(0.001)).min(1.0), r.w, h), larga / 2.0, c.dim);
        }
    }
}

#[cfg(test)]
mod testes {
    use super::*;
    use crate::textos::{em, Idioma};
    use serde_json::json;

    fn casa(n: usize) -> Casa {
        let mut c = Casa::default();
        let mut l = vec![];
        for i in 0..n {
            l.push(json!({ "entity_id": format!("light.l{i:03}"), "state": "on", "attributes": { "friendly_name": format!("Luz {i}"), "brightness": 128, "color_mode": "hs", "hs_color": [200, 50], "supported_color_modes": ["hs", "color_temp"] } }));
            l.push(json!({ "entity_id": format!("switch.s{i:03}"), "state": "off", "attributes": { "device_class": "outlet" } }));
            l.push(json!({ "entity_id": format!("sensor.t{i:03}"), "state": "21", "attributes": { "device_class": "temperature", "unit_of_measurement": "°C" } }));
            if i % 3 == 2 {
                l.push(json!({ "entity_id": format!("light.i{i:03}"), "state": "unknown", "attributes": {} }));
                l.push(json!({ "entity_id": format!("switch.i{i:03}"), "state": "on", "attributes": { "device_class": "outlet", "assumed_state": true } }));
            }
        }
        c.trocar(&json!(l));
        c
    }
    fn com(casa: &Casa, situacao: Situacao, modo: Modo, forma: Forma, sobre: bool, conta: impl FnOnce(&Vista)) {
        com_painel(casa, casa.painel(&[]), situacao, modo, forma, sobre, conta)
    }
    fn com_painel(casa: &Casa, painel: Painel, situacao: Situacao, modo: Modo, forma: Forma, sobre: bool, conta: impl FnOnce(&Vista)) {
        let resumo = casa.resumo(&painel);
        conta(&Vista {
            casa,
            painel: &painel,
            resumo: &resumo,
            situacao,
            forma,
            sobre_pilula: sobre,
            modo,
            foco: None,
            cores: true,
            confirmando: None,
            favoritos: &[],
            rolagem: 0,
            recado: "",
            entrada: &Entrada::default(),
            sumiu: false,
            confirmar: &[],
            escolha: &Escolha { aba: Aba::Luzes, ..Escolha::default() },
            teclado: false,
        });
    }
    const S: [Situacao; 5] = [Situacao::SemAcesso, Situacao::Conectando, Situacao::Conectado, Situacao::SemConexao, Situacao::Vencido];

    #[test]
    fn nada_sai_do_painel_nem_se_sobrepoe() {
        for n in [0, 1, 3, 40] {
            let c = casa(n);
            for s in S {
                for m in [Modo::Casa, Modo::Escolher] {
                    com(&c, s, m, Forma::Resumo, false, |v| {
                        let (itens, h) = montar(v);
                        for (i, a) in itens.iter().enumerate() {
                            assert!(a.r.x >= PAD - 0.1 && a.r.right() <= LARGURA - PAD + 0.1 && a.r.bottom() <= h - 8.0, "{a:?} em {h}");
                            for b in &itens[i + 1..] {
                                let dentro = matches!((&a.d, &b.d), (Desenho::Incerta { .. }, Desenho::Comando { .. }))
                                    && a.r.x < b.r.x
                                    && a.r.right() > b.r.right()
                                    && a.r.y < b.r.y
                                    && a.r.bottom() > b.r.bottom();
                                assert!(dentro || longe(a.r, b.r), "{a:?} sobre {b:?}");
                            }
                        }
                    });
                }
            }
        }
    }
    fn longe(a: Rect, b: Rect) -> bool {
        a.right() <= b.x + 0.1 || b.right() <= a.x + 0.1 || a.bottom() <= b.y + 0.1 || b.bottom() <= a.y + 0.1
    }
    /// Os cartões de sensores de uma casa em que cada um é (nome, classe, cômodo), e a altura que ocupam.
    fn sensores(v: &[(&str, &str, &str)]) -> (Vec<Item>, f32) {
        let mut c = Casa::default();
        let id = |i: usize| format!("sensor.s{i}");
        c.trocar(&json!(v.iter().enumerate().map(|(i, s)| json!({ "entity_id": id(i), "state": "21", "attributes": { "friendly_name": s.0, "device_class": s.1 } })).collect::<Vec<_>>()));
        let comodos: Vec<_> = v.iter().filter(|s| !s.2.is_empty()).map(|s| json!({ "area_id": s.2, "name": s.2 })).collect();
        c.fichar(&json!(comodos), &json!([]), &json!({ "entities": v.iter().enumerate().map(|(i, s)| json!({ "ei": id(i), "ai": s.2 })).collect::<Vec<_>>() }));
        let painel = c.painel(&(0..v.len()).map(id).collect::<Vec<_>>());
        let mut saida = (vec![], 0.0);
        com_painel(&c, painel, Situacao::Conectado, Modo::Casa, Forma::Resumo, false, |v| saida = cartoes(v, 100.0));
        (saida.0, saida.1 - 100.0)
    }
    #[test]
    fn os_cartoes_de_sensores_enchem_as_fileiras() {
        let (t, u) = ("temperature", "humidity");
        let longo = "Um nome bem comprido que não cabe em uma linha";
        for (v, cartoes, altura) in [
            (vec![("a", t, "Varanda"), ("b", u, "Varanda"), ("c", "power", "Sala"), ("Aparelhos no 2,4 GHz", "", "R"), ("Aparelhos no 5 GHz", "", "R"), ("Aparelhos no cabo", "", "R")], 3, 152.0),
            (vec![("a", t, "Varanda")], 1, 72.0),
            (vec![("a", t, "")], 1, 54.0),
            (vec![("a", t, ""), (longo, "", "Sala")], 2, 86.0),
            (vec![("a", "", "S"), ("b", "", "S"), ("c", "", "S"), ("d", "", "S")], 1, 118.0),
            (vec![("a", "", "S"), ("b", "", "S"), ("c", "", "S"), ("d", "", "S"), ("e", "", "S"), (longo, "", "S")], 1, 146.0),
            (vec![("a", t, "1"), ("b", t, "2"), ("c", t, "3"), ("d", t, "4"), ("e", t, "5"), ("f", t, "6")], 6, 152.0),
        ] {
            let (itens, h) = sensores(&v);
            assert_eq!((itens.len(), h), (cartoes, altura), "{v:?}");
            let mut celulas = 0;
            for (i, a) in itens.iter().enumerate() {
                assert!(itens[i + 1..].iter().all(|b| longe(a.r, b.r)), "{itens:?}");
                // Quem não encosta na borda direita tem um vizinho a um vão de distância.
                let encosta = (a.r.right() - (LARGURA - PAD)).abs() < 0.1;
                assert!(encosta || itens.iter().any(|b| b.r.y == a.r.y && (b.r.x - a.r.right() - VAO).abs() < 0.1), "buraco depois de {a:?}");
                let Desenho::Sensores { titulo, celulas: c } = &a.d else { panic!("{a:?}") };
                let topo = a.r.y + if titulo.is_empty() { BORDA } else { COM_TITULO };
                for (k, x) in c.iter().enumerate() {
                    assert!(x.r.x >= a.r.x - 0.1 && x.r.right() <= a.r.right() + 0.1 && x.r.y >= topo - 0.1 && x.r.bottom() <= a.r.bottom() - BORDA + 0.1, "{x:?} fora de {a:?}");
                    assert!(c[k + 1..].iter().all(|y| longe(x.r, y.r)), "{c:?}");
                }
                celulas += c.len();
            }
            assert_eq!(celulas, v.len());
        }
    }
    #[test]
    fn a_pergunta_fica_no_lugar_da_tomada_ligada() {
        let mut c = Casa::default();
        let tomada = |id: &str, estado: &str| json!({ "entity_id": id, "state": estado, "attributes": { "device_class": "outlet" } });
        c.trocar(&json!([tomada("switch.a", "on"), tomada("switch.b", "on"), tomada("switch.c", "off")]));
        let perguntas = |c: &Casa, quem: &str| {
            let mut n = vec![];
            com(c, Situacao::Conectado, Modo::Casa, Forma::Resumo, false, |v| {
                let v = Vista {
                    casa: v.casa,
                    painel: v.painel,
                    resumo: v.resumo,
                    situacao: v.situacao,
                    forma: v.forma,
                    sobre_pilula: false,
                    modo: v.modo,
                    foco: None,
                    cores: false,
                    confirmando: Some(quem),
                    favoritos: &[],
                    rolagem: 0,
                    recado: "",
                    entrada: &Entrada::default(),
                    sumiu: false,
                    confirmar: &[],
                    escolha: v.escolha,
                    teclado: false,
                };
                n = montar(&v).0.into_iter().filter(|i| i.d == Desenho::Desligar).map(|i| i.ato).collect();
            });
            n
        };
        assert_eq!(perguntas(&c, "switch.b"), [Some(Ato::Ligar("switch.b".into()))]);
        assert!(perguntas(&c, "switch.c").is_empty(), "ligar não pergunta");
    }
    #[test]
    fn o_cadeado_e_de_quem_se_desliga() {
        let mut c = Casa::default();
        c.trocar(&json!([{ "entity_id": "switch.a", "state": "on", "attributes": {} }, { "entity_id": "light.b", "state": "on", "attributes": {} }, { "entity_id": "sensor.c", "state": "1", "attributes": {} }]));
        let ids: Vec<String> = ["switch.a", "light.b", "sensor.c"].map(String::from).into();
        let escolha = Escolha { vistos: ids.clone(), ..Escolha::default() };
        com_painel(&c, c.painel(&ids), Situacao::Conectado, Modo::Escolher, Forma::Resumo, false, |v| {
            let itens = montar(&Vista { escolha: &escolha, confirmar: &ids[1..2], ..*v }).0;
            let travas: Vec<_> = itens.iter().filter_map(|i| if let Desenho::Cadeado(f) = i.d { Some((i.ato.clone().unwrap(), f)) } else { None }).collect();
            assert_eq!(travas, [(Ato::Proteger("light.b".into()), true), (Ato::Proteger("switch.a".into()), false)]);
        });
        com_painel(&c, c.painel(&ids), Situacao::Conectado, Modo::Casa, Forma::Resumo, false, |v| {
            let itens = montar(&Vista { confirmando: Some("light.b"), ..*v }).0;
            assert_eq!(itens.iter().filter(|i| i.d == Desenho::Desligar).map(|i| i.ato.clone()).collect::<Vec<_>>(), [Some(Ato::Ligar("light.b".into()))], "a luz também pergunta");
        });
    }
    #[test]
    fn o_incerto_tem_dois_botoes() {
        let mut c = Casa::default();
        c.trocar(&json!([{ "entity_id": "switch.a", "state": "on", "attributes": { "device_class": "outlet", "assumed_state": true } }, { "entity_id": "media_player.b", "state": "unknown", "attributes": { "supported_features": 256 } }, { "entity_id": "light.c", "state": "unavailable", "attributes": { "assumed_state": true } }]));
        let painel = c.painel(&["switch.a".into(), "media_player.b".into(), "light.c".into()]);
        com_painel(&c, painel, Situacao::Conectado, Modo::Casa, Forma::Resumo, false, |v| {
            let v = Vista { confirmando: Some("switch.a"), ..*v };
            let itens = montar(&v).0;
            let atos: Vec<_> = itens.iter().filter(|i| matches!(i.d, Desenho::Comando { .. })).map(|i| i.ato.clone()).collect();
            let por = |id: &str, sim| Some(Ato::Por(id.into(), sim));
            assert_eq!(atos, [por("media_player.b", false), None, por("switch.a", false), por("switch.a", true)], "a TV só desliga");
            let perguntas: Vec<_> = itens.iter().filter(|i| matches!(i.d, Desenho::Comando { pergunta: true, .. })).map(|i| i.ato.clone()).collect();
            assert_eq!(perguntas, [por("switch.a", false)]);
            assert!(itens.iter().any(|i| matches!(&i.d, Desenho::Luz { ha: false, .. })), "fora do ar não é incerto");
        });
    }
    /// Mede com a letra de verdade: nenhum texto fixo pode ficar cortado, em nenhum idioma.
    #[test]
    fn os_textos_cabem_nos_dois_idiomas() {
        use windows::Win32::System::WinRT::*;
        let _fila =
            unsafe { CreateDispatcherQueueController(DispatcherQueueOptions { dwSize: size_of::<DispatcherQueueOptions>() as u32, threadType: DQTYPE_THREAD_CURRENT, apartmentType: DQTAT_COM_STA }) }
                .expect("há uma fila de desenho");
        let gfx = smooth_compose::Gfx::new().expect("o Windows desenha");
        let largo = |s: &str, t: f32, p: u16| gfx.shared.measure(s, t, p, None).0;
        let mut cortados = std::collections::BTreeSet::new();
        let mut ver = |itens: &[Item]| {
            for i in itens {
                let (s, tem, quer) = match &i.d {
                    Desenho::Titulo(s) => (s.to_string(), i.r.w, largo(s, 15.0, 600)),
                    Desenho::Secao(s) => (s.to_string(), i.r.w, largo(s, 12.5, 600)),
                    Desenho::Texto(s) => (s.to_string(), i.r.w, largo(s, 13.0, 400)),
                    Desenho::Rodape(s, _) => (s.clone(), i.r.w, largo(s, 12.5, 400)),
                    Desenho::Link(s) => (s.to_string(), i.r.w - 26.0, largo(s, 12.5, 400)),
                    Desenho::Botao { texto, .. } => (texto.to_string(), i.r.w - 12.0, largo(texto, 13.0, 600)),
                    Desenho::Aba { nome, .. } => (nome.to_string(), i.r.w - 4.0, largo(&format!("{nome} {}", if [T::Luzes.s(), T::Tvs.s()].contains(nome) { 99 } else { 999 }), 12.0, 600)),
                    Desenho::Busca { dica, .. } => (dica.to_string(), i.r.w - 52.0, largo(dica, 13.0, 400)),
                    Desenho::Desligar => (T::Desligar.s().into(), i.r.w - 8.0, largo(T::Desligar.s(), 12.0, 600)),
                    _ => continue,
                };
                if quer > tem {
                    cortados.insert(format!("{s:?}: {quer:.0} em {tem:.0}"));
                }
            }
        };
        let na_casa = [T::AparelhoMudo, T::CliqueDeNovo, T::NaoAceitou, T::SemConexaoComACasa, T::NaoSalvou, T::ConfigComErro];
        let na_escolha = [T::VaiPerguntar, T::NaoPergunta, T::NaoSalvou];
        let na_entrada = [
            T::Desconectado,
            T::FaltaRemoverAcesso,
            T::FaltaRemoverToken,
            T::NaoApagou,
            T::NaoGuardou,
            T::ConfigComErro,
            T::SoComPkce,
            T::SemResposta,
            T::Demorou,
            T::NaoAutorizou,
            T::NaoEEndereco,
            T::NaoEToken,
            T::EnderecoErrado,
            T::EnderecoAntes,
            T::NaoSalvou,
        ];
        let casa = casa(3);
        for idioma in [Idioma::Portugues, Idioma::Ingles] {
            em(idioma, || {
                for s in S {
                    for sumiu in [false, true] {
                        com(&casa, s, Modo::Casa, Forma::Resumo, false, |v| ver(&montar(&Vista { sumiu, confirmando: Some("switch.t0"), ..*v }).0));
                    }
                }
                com(&Casa::default(), Situacao::Conectado, Modo::Casa, Forma::Resumo, false, |v| ver(&montar(v).0));
                for t in na_casa {
                    com(&casa, Situacao::Conectado, Modo::Casa, Forma::Resumo, false, |v| ver(&montar(&Vista { recado: t.s(), ..*v }).0));
                }
                let mut so_cabem: Vec<String> = [T::UsoLuzes, T::UsoTvs, T::UsoTomadas, T::UsoSensores].map(|n| T::SoCabem.com(&["12", n.s()])).into();
                so_cabem.extend(na_escolha.map(|t| t.s().to_string()));
                so_cabem.push(String::new());
                for aba in [Aba::Escolhidos, Aba::Luzes, Aba::Tvs, Aba::Tomadas, Aba::Sensores] {
                    let escolha = Escolha { aba, ..Escolha::default() };
                    for (c, recado) in so_cabem.iter().flat_map(|r| [(&casa, r), (&Casa::default(), r)].map(|(c, r)| (c.clone(), r))) {
                        com(&c, Situacao::Conectado, Modo::Escolher, Forma::Resumo, false, |v| ver(&montar(&Vista { recado, escolha: &escolha, ..*v }).0));
                    }
                }
                for s in [Situacao::SemAcesso, Situacao::Vencido] {
                    for passo in [Passo::Casas, Passo::Endereco, Passo::Token, Passo::Navegador] {
                        for procurou in [false, true] {
                            let e = Entrada { passo, procurou, ..Entrada::default() };
                            for recado in na_entrada.iter().map(|t| t.s()).chain([""]) {
                                com(&casa, s, Modo::Casa, Forma::Resumo, false, |v| ver(&montar(&Vista { entrada: &e, recado, ..*v }).0));
                            }
                        }
                    }
                }
            });
        }
        assert!(cortados.is_empty(), "{cortados:#?}");
    }
    #[test]
    fn a_entrada_em_cada_passo() {
        let casa = Casa::default();
        let achada = |i: usize| Achada { nome: format!("Casa {i}"), url: format!("http://casa{i}:8123"), uuid: String::new() };
        let com_entrada = |e: &Entrada, s: Situacao| {
            let mut atos = vec![];
            com(&casa, s, Modo::Casa, Forma::Resumo, false, |v| {
                let (itens, h) = montar(&Vista { entrada: e, ..*v });
                for (i, a) in itens.iter().enumerate() {
                    assert!(a.r.x >= PAD - 0.1 && a.r.right() <= LARGURA - PAD + 0.1 && a.r.bottom() <= h - 8.0, "{a:?} em {h}");
                    assert!(itens[i + 1..].iter().all(|b| longe(a.r, b.r)), "{itens:?}");
                }
                atos = itens.into_iter().filter_map(|i| i.ato).collect();
            });
            atos
        };
        let s = Situacao::SemAcesso;
        let outros = [Ato::Passo(Passo::Endereco), Ato::Passo(Passo::Token)];
        assert_eq!(com_entrada(&Entrada::default(), s), outros, "ainda procurando");
        let vazia = Entrada { procurou: true, ..Entrada::default() };
        assert_eq!(com_entrada(&vazia, s), [Ato::Digitar, Ato::Passo(Passo::Token), Ato::Entrar(String::new())]);
        let duas = Entrada { casas: vec![achada(1), achada(2)], procurou: true, ..Entrada::default() };
        assert_eq!(com_entrada(&duas, Situacao::Vencido), [&[Ato::Entrar("http://casa1:8123".into()), Ato::Entrar("http://casa2:8123".into())][..], &outros].concat());
        assert_eq!(com_entrada(&Entrada { casas: (0..9).map(achada).collect(), ..Entrada::default() }, s).len(), CASAS + 2);
        assert_eq!(com_entrada(&Entrada { passo: Passo::Token, ..duas.clone() }, s), [Ato::Passo(Passo::Casas), Ato::Digitar, Ato::CriarToken, Ato::ColarToken]);
        assert_eq!(com_entrada(&Entrada { passo: Passo::Navegador, ..duas }, s), [Ato::Cancelar]);
    }
    #[test]
    fn o_valor_perde_decimais_e_nunca_a_parte_inteira() {
        let v = |v: &[&str]| v.iter().map(|s| s.to_string()).collect::<Vec<_>>();
        let cabe = |x: &[&str], n: usize| que_cabe(&v(x), n as f32, |s| s.chars().count() as f32);
        let w = ["1.234,56 W", "1.234,6 W", "1.235 W"];
        assert_eq!([10, 9, 7, 5].map(|n| cabe(&w, n)), ["1.234,56 W", "1.234,6 W", "1.235 W", "1.235"]);
        assert!(cabe(&["Carregando devagar"], 9).starts_with("Carreg"));
    }
    #[test]
    fn sem_conexao_nada_liga() {
        com(&casa(3), Situacao::SemConexao, Modo::Casa, Forma::Resumo, false, |v| {
            assert!(montar(v).0.iter().all(|i| matches!(i.ato, None | Some(Ato::AbrirCasa))));
        });
    }
    #[test]
    fn a_discreta_so_cresce_sob_o_ponteiro_ou_com_aviso() {
        let mut c = casa(2);
        com(&c, Situacao::Conectado, Modo::Casa, Forma::Discreta, false, |v| assert_eq!(partes(v).len(), 1));
        com(&c, Situacao::Conectado, Modo::Casa, Forma::Discreta, true, |v| assert_eq!(partes(v).len(), 3));
        c.mudar(&json!({ "entity_id": "cover.p", "new_state": { "entity_id": "cover.p", "state": "open", "attributes": { "friendly_name": "Portão", "device_class": "gate" } } }));
        com(&c, Situacao::Conectado, Modo::Casa, Forma::Discreta, false, |v| assert!(partes(v).iter().any(|p| matches!(p, Parte::Texto(t, ..) if t == "Portão aberto"))));
    }
    #[test]
    fn a_altura_da_escolha_nao_muda_com_a_busca() {
        let c = casa(40);
        com(&c, Situacao::Conectado, Modo::Escolher, Forma::Resumo, false, |v| {
            let alturas = ["", "luz 1", "nada"].map(|b| {
                let e = Escolha { busca: b.into(), ..v.escolha.clone() };
                montar(&Vista {
                    casa: v.casa,
                    painel: v.painel,
                    resumo: v.resumo,
                    situacao: v.situacao,
                    forma: v.forma,
                    sobre_pilula: false,
                    modo: v.modo,
                    foco: None,
                    cores: true,
                    confirmando: None,
                    favoritos: &[],
                    rolagem: 0,
                    recado: "",
                    entrada: &Entrada::default(),
                    sumiu: false,
                    confirmar: &[],
                    escolha: &e,
                    teclado: true,
                })
                .1
            });
            assert!(alturas.iter().all(|h| *h == alturas[0]), "{alturas:?}");
        });
    }
    #[test]
    fn a_rolagem_para_no_fim() {
        let c = casa(10);
        com(&c, Situacao::Conectado, Modo::Escolher, Forma::Resumo, false, |v| {
            let v = Vista { rolagem: 999, ..*v };
            assert_eq!(montar(&v).0.iter().filter(|i| matches!(i.d, Desenho::Linha { .. } | Desenho::Grupo { .. })).count(), LINHAS);
        });
    }
}
