# Casa Pill

[![CI](https://img.shields.io/github/actions/workflow/status/asleugim/casa-pill/conferir.yml?branch=main&label=CI&logo=github)](https://github.com/asleugim/casa-pill/actions/workflows/conferir.yml)
[![CodeQL](https://img.shields.io/github/actions/workflow/status/asleugim/casa-pill/codeql.yml?branch=main&label=CodeQL&logo=github)](https://github.com/asleugim/casa-pill/actions/workflows/codeql.yml)
[![Versão](https://img.shields.io/github/v/release/asleugim/casa-pill?label=release)](https://github.com/asleugim/casa-pill/releases/latest)
[![Downloads](https://img.shields.io/github/downloads/asleugim/casa-pill/casa-pill.exe?label=downloads)](https://github.com/asleugim/casa-pill/releases)
[![Licença: MIT OR Apache-2.0](https://img.shields.io/badge/License-MIT%20OR%20Apache--2.0-blue)](LICENSE-MIT)
![Windows 11](https://img.shields.io/badge/Windows-11-0078D4)
[![Smooth 0.7.1](https://img.shields.io/badge/Smooth-0.7.1-5b5bd6)](https://github.com/fursonek/smooth)
[![GitHub Sponsors](https://img.shields.io/badge/Sponsor-%E2%9D%A4-ea4aaa?logo=githubsponsors&logoColor=white)](https://github.com/sponsors/asleugim)

**Uma pílula do Home Assistant para a barra [Smooth](https://github.com/fursonek/smooth), no Windows 11.** Suas luzes, tomadas, TVs e sensores a um clique da barra.

[English](README.md)

<p align="center"><img src="docs/img/painel-pt.png" width="404" alt="A Casa Pill aberta ao lado da barra do Smooth, com luzes, tomadas e sensores de uma casa de exemplo"></p>

> A Casa Pill é um projeto independente. Não tem ligação com o Smooth, o Home Assistant ou a Open Home Foundation, nem é apoiada por eles.

## O que ela faz

- Fica à esquerda das ilhas do Smooth e acompanha o tamanho, as cores, o vidro e as bordas dele. O Smooth nunca é modificado.
- Liga e desliga luzes, tomadas, ventiladores e TVs, com brilho e cor nas luzes que têm.
- Mostra seus sensores com os nomes, cômodos, ícones, casas decimais e formato de número que você usa no Home Assistant.
- Acompanha as mudanças na hora: troque o nome de algo, o cômodo ou o identificador, e a pílula muda junto.
- Pode pedir um segundo clique antes de desligar algo. O cadeado na tela de favoritos faz isso pela tomada em que está o seu servidor.
- Fala português e inglês, conforme o idioma escolhido no Smooth.

<p align="center"><img src="docs/img/favoritos-pt.png" width="404" alt="A tela de favoritos, com busca, uma aba para cada tipo de item e um cadeado em cada linha"></p>

## Do que você precisa

- Windows 11 de 64 bits (x64).
- O [Smooth](https://github.com/fursonek/smooth) aberto. A Casa Pill foi feita com a versão **0.7.1**. Ela acha as ilhas pelo lado de fora, então uma versão nova do Smooth pode exigir um ajuste aqui.
- O Home Assistant na sua rede. Entrar pelo navegador exige a versão **2026.10 ou mais nova**. Com uma anterior, use um token de longa duração. Até agora ela só foi testada com a 2026.12.

## Instalar

1. Baixe `casa-pill.exe` na página de [versões](../../releases).
2. Abra e escolha **Sim** para instalar ou **Não** para só experimentar. Não pede administrador.
3. Clique na pílula. As casas encontradas na sua rede aparecem na lista; também dá para digitar o endereço.
4. Entre na página do Home Assistant que abre no seu navegador.

O arquivo não tem assinatura digital, então o Windows pode avisar na primeira vez. Para conferir que é o arquivo compilado por este repositório, compare a soma dele com a de `SHA256SUMS.txt`:

```powershell
Get-FileHash .\casa-pill.exe -Algorithm SHA256
```

Com o [GitHub CLI](https://cli.github.com) dá para conferir também onde ele foi compilado:

```powershell
gh attestation verify .\casa-pill.exe --repo asleugim/casa-pill
```

Para ver com uma casa de exemplo, sem se conectar a nada:

```powershell
.\casa-pill.exe --demo
```

**Desinstale** em Configurações → Aplicativos → Aplicativos instalados. Ela pergunta se você quer guardar os favoritos e o acesso para a próxima vez.

## Usar

- **Clique** na pílula para abrir o painel, e na engrenagem para escolher os favoritos.
- **Clique com o botão direito** para mudar a forma (Resumo, Ícones ou Discreta), iniciar com o Windows, desconectar ou sair.
- Um aparelho que não informa o estado ganha dois botões, ligar e desligar, como no Home Assistant.

Suas escolhas ficam em `%USERPROFILE%\.casa-pill\config.toml`. O painel muda quase tudo. Só uma coisa se faz à mão: dar a um item outro nome, que vale só aqui:

```toml
[nomes]
"light.luzes_do_gabinete" = "Luzes do PC"
```

## Privacidade

- A Casa Pill fala com o seu Home Assistant e com mais nada. Sem telemetria, sem contas, sem busca por atualizações.
- **A senha se digita no navegador, na página do seu próprio Home Assistant. A Casa Pill nunca a vê.**
- O acesso fica cifrado pelo Windows para a sua conta de usuário e só é enviado à casa a que pertence.
- **Desconectar do Home Assistant** cancela esse acesso no servidor. No seu perfil do Home Assistant, ele aparece como `http://127.0.0.1:…`.
- Se o endereço da sua casa começa com `http://`, a conexão na sua rede não é cifrada. O Home Assistant vem assim; use um endereço `https://` se tiver.

## Limites conhecidos

- Uma tela: a pílula fica na principal.
- Vista em um só computador até agora, com o tema escuro. Outras escalas de tela e o tema claro podem ter defeitos. [Conte para nós](../../issues/new/choose).
- Cortinas, ar-condicionado, cenas e câmeras não são controlados daqui.

## Contribuir

Veja o [CONTRIBUTING.md](CONTRIBUTING.md) e, para falhas de segurança, o [SECURITY.md](SECURITY.md). O código e os comentários estão em português; avisos e contribuições podem vir em português ou inglês.

## Licença

[MIT](LICENSE-MIT) ou [Apache 2.0](LICENSE-APACHE), à sua escolha. As bibliotecas e os ícones que ela contém estão em [THIRD-PARTY.md](THIRD-PARTY.md).

Home Assistant é marca da Open Home Foundation.
