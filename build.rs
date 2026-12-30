//! Põe no programa o ícone, o manifesto e os dados que o Windows mostra dele. O arquivo de recursos é montado aqui, sem outra ferramenta.
use std::{env, fs, path::Path};

const ICONE: u16 = 3;
const GRUPO_DE_ICONES: u16 = 14;
const VERSAO: u16 = 16;
const MANIFESTO: u16 = 24;

fn alinhar(v: &mut Vec<u8>) {
    v.resize(v.len().next_multiple_of(4), 0);
}
fn recurso(saida: &mut Vec<u8>, tipo: u16, nome: u16, dados: &[u8]) {
    let mut v = vec![];
    v.extend((dados.len() as u32).to_le_bytes());
    v.extend(32u32.to_le_bytes());
    [0xffff, tipo, 0xffff, nome].iter().for_each(|n: &u16| v.extend(n.to_le_bytes()));
    v.extend([0; 16]);
    v.extend(dados);
    alinhar(&mut v);
    saida.extend(v);
}
/// Um bloco dos dados de versão: tamanho, tamanho do valor, se é texto, nome, valor e os blocos de dentro.
fn bloco(nome: &str, texto: bool, tamanho: usize, valor: &[u8], dentro: &[Vec<u8>]) -> Vec<u8> {
    let mut v = vec![0, 0];
    v.extend((tamanho as u16).to_le_bytes());
    v.extend((texto as u16).to_le_bytes());
    v.extend(largo(nome));
    alinhar(&mut v);
    v.extend(valor);
    for d in dentro {
        alinhar(&mut v);
        v.extend(d);
    }
    let n = v.len() as u16;
    v[..2].copy_from_slice(&n.to_le_bytes());
    v
}
fn largo(s: &str) -> Vec<u8> {
    s.encode_utf16().chain([0]).flat_map(u16::to_le_bytes).collect()
}
fn versao() -> Vec<u8> {
    let v = env!("CARGO_PKG_VERSION");
    let n: Vec<u32> = v.split(['.', '-']).take(3).map(|x| x.parse().unwrap_or(0)).collect();
    let (alto, baixo) = (n[0] << 16 | n[1], n[2] << 16);
    let fixo: Vec<u8> = [0xfeef_04bd, 0x1_0000, alto, baixo, alto, baixo, 0x3f, 0, 0x4_0004, 1, 0, 0, 0u32].iter().flat_map(|x| x.to_le_bytes()).collect();
    let textos = [
        ("FileDescription", "Casa Pill"),
        ("ProductName", "Casa Pill"),
        ("FileVersion", v),
        ("ProductVersion", v),
        ("OriginalFilename", "casa-pill.exe"),
        ("LegalCopyright", "Casa Pill contributors. MIT OR Apache-2.0"),
    ];
    let textos: Vec<_> = textos.iter().map(|(k, t)| bloco(k, true, t.encode_utf16().count() + 1, &largo(t), &[])).collect();
    let tabela = bloco("StringFileInfo", true, 0, &[], &[bloco("040904b0", true, 0, &[], &textos)]);
    let idiomas = bloco("VarFileInfo", true, 0, &[], &[bloco("Translation", false, 4, &[0x09, 0x04, 0xb0, 0x04], &[])]);
    bloco("VS_VERSION_INFO", false, fixo.len(), &fixo, &[tabela, idiomas])
}
fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rerun-if-changed=recursos");
    let ico = fs::read("recursos/casa-pill.ico").expect("o ícone existe");
    let mut res = vec![];
    recurso(&mut res, 0, 0, &[]);
    // No programa, cada desenho é um recurso, e o grupo os cita pelo número em vez da posição.
    let quantos = u16::from_le_bytes([ico[4], ico[5]]);
    let mut grupo = ico[..6].to_vec();
    for i in 0..quantos {
        let e = &ico[6 + 16 * i as usize..][..16];
        let n = |de: usize| u32::from_le_bytes(e[de..de + 4].try_into().unwrap()) as usize;
        recurso(&mut res, ICONE, i + 1, &ico[n(12)..][..n(8)]);
        grupo.extend(&e[..12]);
        grupo.extend((i + 1).to_le_bytes());
    }
    recurso(&mut res, GRUPO_DE_ICONES, 1, &grupo);
    recurso(&mut res, VERSAO, 1, &versao());
    recurso(&mut res, MANIFESTO, 1, &fs::read("recursos/casa-pill.manifest").expect("o manifesto existe"));
    let onde = Path::new(&env::var("OUT_DIR").unwrap()).join("casa-pill.res");
    fs::write(&onde, res).unwrap();
    println!("cargo:rustc-link-arg-bins={}", onde.display());
}
