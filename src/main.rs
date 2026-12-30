//! Casa Pill: uma pílula do Home Assistant ao lado da barra do Smooth.
#![cfg_attr(not(test), windows_subsystem = "windows")]
mod app;
mod barra;
mod casa;
mod cofre;
mod confirma;
mod cores;
mod entrada;
mod escolha;
mod estados;
mod formato;
mod grupos;
mod icones;
mod instalar;
mod janela;
mod lugar;
mod nomes;
mod peca;
mod procura;
mod rede;
mod rolo;
mod tela;
mod textos;
mod web;

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let tem = |a: &str| args.iter().any(|x| x == a);
    if tem("--sair") {
        janela::encerrar_outra();
        return;
    }
    textos::definir(cofre::idioma());
    let calado = tem("--calado");
    if tem("--desinstalar") {
        return instalar::desinstalar(calado);
    }
    let demo = tem("--demo");
    // Um arquivo recém-baixado oferece a instalação; `--experimentar` e `--demo` só abrem.
    let quer = tem("--instalar")
        || !demo && !tem("--experimentar") && !instalar::no_lugar() && {
            match janela::escolher(textos::T::PerguntaInstalar.s()) {
                None => return,
                Some(sim) => sim,
            }
        };
    if quer {
        if let Err(e) = instalar::instalar(calado) {
            janela::erro(&textos::T::NaoInstalou.com(&[&e]));
        }
        return;
    }
    if !janela::unica() {
        return;
    }
    // Junto com o Windows, o Smooth pode abrir depois, e não há o que avisar.
    if !demo && !tem("--junto") {
        std::thread::spawn(|| {
            std::thread::sleep(std::time::Duration::from_secs(4));
            if !barra::aberta() {
                janela::avisar(textos::T::SemSmooth.s());
            }
        });
    }
    if let Err(e) = app::rodar(demo) {
        janela::erro(&textos::T::NaoComecou.com(&[&e.to_string()]));
    }
}
