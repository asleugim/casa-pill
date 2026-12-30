# Como a Casa Pill funciona

Um programa só, em Rust, sem administrador e sem mexer no Smooth.

```
Smooth  ──posição das ilhas──▶  barra.rs ─▶ lugar.rs ─┐
                                                       ▼
Home Assistant ◀──WebSocket──▶ rede.rs ─▶ casa.rs ─▶ app.rs ─▶ tela.rs ─▶ peca.rs
                    ▲                                  │
              entrada.rs, web.rs (login)         cofre.rs (disco)
```

## As partes

| Arquivo | O que faz |
|---|---|
| `barra.rs`, `lugar.rs` | Perguntam à acessibilidade do Windows onde estão as ilhas e calculam o lugar da pílula |
| `janela.rs`, `peca.rs` | As duas janelas (uma mostra, outra recebe cliques) e o vidro, as molas e a luz do ponteiro |
| `app.rs` | Junta tudo: recebe cliques e avisos e decide o que muda |
| `tela.rs`, `escolha.rs`, `rolo.rs`, `confirma.rs` | O que aparece, a escolha de favoritos, a rolagem e o segundo clique |
| `rede.rs`, `estados.rs` | A conversa com o Home Assistant e os estados compactos |
| `casa.rs`, `grupos.rs`, `nomes.rs`, `formato.rs`, `icones.rs`, `cores.rs` | O que cada item é, como se agrupa, se chama e se mostra |
| `entrada.rs`, `web.rs`, `procura.rs` | Login pelo navegador, HTTP pelo Windows e busca de casas na rede |
| `cofre.rs` | Configuração, acesso cifrado e aparência do Smooth |
| `instalar.rs` | Instalar e desinstalar |
| `textos.rs` | Todos os textos, em português e inglês |

`estados.rs`, `lugar.rs`, `grupos.rs`, `nomes.rs`, `formato.rs`, `cores.rs`, `rolo.rs` e `confirma.rs` são só contas: não abrem janelas nem usam a rede.

## Decisões

**Ao lado, e não dentro.** O Smooth não tem um jeito oficial de receber ilhas de fora. A Casa Pill lê a posição das ilhas pela acessibilidade do Windows e se põe à esquerda da primeira. Do arquivo de configuração dele, só lê o tamanho, a aparência e o idioma.

**Login pelo navegador.** É o OAuth 2 com PKCE descrito em [Authentication API](https://contributors.home-assistant.io/core/internals/auth-api/). O endereço de volta é uma porta sorteada em `127.0.0.1`, aberta por no máximo 5 minutos. O `client_id` é esse mesmo endereço: funciona sem internet e sem manter um site, e em troca o acesso aparece no perfil como `http://127.0.0.1:PORTA/`.

**O acesso tem dono.** O arquivo cifrado guarda também a casa a que ele pertence, e ele não é enviado a nenhuma outra. Só uma recusa clara do servidor o apaga; falta de rede e erros do servidor não.

**Estados.** `subscribe_entities` traz tudo e, depois, só as diferenças. Os cadastros (itens, aparelhos e cômodos) são relidos meio segundo depois do último aviso de mudança. As assinaturas vêm antes das leituras, para nenhuma mudança cair no meio.

**Cliques não ficam na fila.** Sem conexão, um clique é descartado. Nada se liga sozinho minutos depois.

**Estado incerto.** Quando o aparelho não informa o que faz, aparecem dois botões, como no painel oficial, em vez de um palpite.

**Segundo clique.** Um item com o cadeado fechado só desliga com dois cliques. Se ele sumir da casa, o painel avisa, porque a proteção deixou de valer.

**Nomes curtos.** O tipo sai do nome quando a seção já o diz: "Lâmpada da sala" e "Kitchen light" viram "Sala" e "Kitchen". Se dois itens ficassem iguais, os dois mantêm o nome inteiro.

**Sem bibliotecas novas à toa.** HTTP, cifra, sorteio, SHA-256 e a busca na rede são do próprio Windows.
