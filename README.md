# ARA 683 — Simulador de Webhooks

![Demonstração do ARA 683](assets/demo.gif)

<img src="assets/logo.svg" width="96" alt="Logo: catapulta lançando um envelope na caixa de correio vermelha">

**Webhooks de mentira para testar sem esperar o real — a catapulta lança, a caixa de correio recebe, e nada sai da sua máquina.**

Testar um receptor de webhooks costuma significar esperar o provedor
de pagamento mandar um evento de verdade, ou montar um túnel público
para a sua máquina. O ARA 683 resolve pelo outro lado: ele **gera os
eventos comuns** (pagamento aprovado/recusado, pedido criado/enviado,
cadastro, assinatura), **assina com HMAC-SHA256** do jeito que os
provedores assinam, roda uma **fila de envio simulado** com retry e
backoff contra as respostas que *você* finge que o receptor deu, faz
**replay** e **valida o receptor** como ele deveria se validar.

É o agente **683** da família ARA **6xx de Automação & Integrações**:
Rust só com a biblioteca padrão (o SHA-256 e o HMAC são implementados
no próprio código, sem crates), local e privado, sem nuvem, sem conta,
sem telemetria. **Nenhum envio real acontece** — o destino é só
conferido no papel.

## O que ele faz

- **Catálogo de eventos** — `pagamento.aprovado`, `pagamento.recusado`,
  `pedido.criado`, `pedido.enviado`, `cadastro.criado`,
  `assinatura.renovada`, `assinatura.cancelada`, cada um com os campos
  obrigatórios do payload.
- **Payload canônico** — JSON com chaves ordenadas, `id`,
  `chave_idempotencia` (`idem-<id>`), `criado_em` e `dados`. Dois
  payloads iguais geram exatamente os mesmos bytes.
- **Assinatura HMAC-SHA256** — cabeçalho no estilo dos provedores:
  `t=<unix>,v1=<hmac de "t.payload">`, conferência em tempo constante.
- **Fila de envio simulado** — você declara as respostas fingidas do
  receptor (`respostas: [500, 200]`); 2xx entrega, 408/429/5xx repete
  com backoff de 0s/5s/30s/120s até 4 tentativas, outro 4xx é erro
  permanente e não repete. O relógio é simulado: o ensaio inteiro roda
  na hora, mas o relatório mostra os tempos como seriam.
- **Replay** — mesmo payload e mesma chave de idempotência, nova
  entrega e nova assinatura, igual ao botão "reenviar" do painel do
  provedor. É assim que você testa se o receptor aguenta duplicata.
- **Validação do receptor local** — assinatura, idade do carimbo
  (anti-replay velho, tolerância configurável), esquema do evento e
  idempotência (chave já vista → responder 200 e ignorar).
- **Destino conferido no papel** — esquema, host, porta e caminho;
  avisa se o host não for local, se houver credencial na URL ou rota
  faltando. O simulador **nunca conecta** no destino.
- **Segredo mascarado** — em toda saída o segredo aparece como
  `••••_seu` (só os últimos 4 caracteres).

## Demonstração (valores conferidos)

```console
$ ./bin/ara683 demo
```

A demo embutida lança 6 eventos contra `http://127.0.0.1:9000/webhooks`
(destino fictício, nunca contatado), com um replay no fim:

| Entrega | Evento | Respostas fingidas | Resultado |
|---|---|---|---|
| ent_001 | pagamento.aprovado | 200 | entregue (1 tentativa) |
| ent_002 | pedido.criado | 500 → 200 | entregue (2 tentativas) |
| ent_003 | cadastro.criado | 200 | entregue (1 tentativa) |
| ent_004 | pagamento.recusado | 429 → 200 | entregue (2 tentativas) |
| ent_005 | pedido.enviado | 500 ×4 | **falhou** (esgotou 4 tentativas) |
| ent_006 | assinatura.renovada | 200 | entregue (1 tentativa) |
| ent_007 | assinatura.renovada | 200 | entregue — **replay** de ent_006 |

Placar: **7 entregas · 6 entregues · 1 falhada · 12 tentativas ·
1 replay · 225s de relógio simulado**. A mesma configuração está em
[`exemplo/eventos.json`](exemplo/eventos.json) para você editar.

![Interface: catapulta lançando envelopes na caixa de correio](assets/print.png)

![Gráfico da demo: arcos das entregas até a caixa de correio](assets/grafico.svg)

## Formato da configuração

```json
{
  "segredo": "whsec_exemplo_683_troque_pelo_seu",
  "destino": "http://127.0.0.1:9000/webhooks",
  "eventos": [
    {"evento": "pedido.criado", "id": "evt_002", "respostas": [500, 200]},
    {"evento": "assinatura.renovada", "id": "evt_006", "respostas": [200],
     "replay": true, "replay_respostas": [200],
     "dados": {"plano": "pro", "valor_centavos": 4990}}
  ]
}
```

`dados` sobrescreve os valores fictícios padrão do evento; os campos
obrigatórios do catálogo precisam estar presentes no fim.

Para validar como receptor, [`exemplo/validar.json`](exemplo/validar.json)
traz um payload real da demo com a assinatura conferindo
(`aceitar: true`, resposta sugerida 200, 5 conferências ok).

## Como rodar

Pré-requisito: Rust (cargo). Sem dependências externas.

```bash
./bin/ara683 demo                                   # fila simulada offline
./bin/ara683 catalogo                               # eventos e campos
./bin/ara683 gerar pagamento.aprovado --id evt_001  # payload + assinatura
./bin/ara683 simular exemplo/eventos.json           # sua fila simulada
./bin/ara683 replay exemplo/eventos.json assinatura.renovada
./bin/ara683 validar exemplo/validar.json           # conferências do receptor
./bin/ara683 grafico                                # regenera assets/grafico.svg
./bin/ara683 serve                                  # http://127.0.0.1:6830
./bin/ara683 --version
```

O segredo do comando `gerar` pode vir de `--segredo` ou da variável
`ARA683_SEGREDO`; sem nenhum dos dois, usa um segredo de demonstração.

## Interface web

`./bin/ara683 serve` sobe a caixa de correio em
**http://127.0.0.1:6830** (somente localhost): a catapulta de madeira
lança o envelope em arco até a caixa vermelha, cada entrega vira uma
carta com selo carimbado **ENTREGUE/FALHOU**, tentativas, assinatura e
payload. Dá para escolher evento, respostas fingidas, segredo e
destino, lançar um envelope, pedir replay ou simular uma configuração
JSON inteira — tudo pela API local.

## API

| Rota | O que faz |
|---|---|
| `GET /api/health` | `{"ok":true,"agente":"ara683","porta":6830}` |
| `GET /api/demo` | relatório da demo determinística |
| `GET /api/catalogo` | eventos disponíveis e campos |
| `POST /api/simular` | corpo = configuração JSON; devolve o relatório da fila |
| `POST /api/validar` | corpo = `{segredo, assinatura, payload, agora?}`; devolve as conferências |

## Testes

```bash
make check   # cargo test + gráfico byte a byte + demo/simular/validar
```

14 testes de integração cobrem os vetores conhecidos de SHA-256 e
HMAC-SHA256, assinatura que confere e adulteração que falha, payload
determinístico, placar da demo, retry/backoff e relógio simulado,
erro permanente sem retry, esgotamento de tentativas, replay com
mesmo payload, validação do receptor (aceita, carimbo velho, chave
duplicada), validação de destino, JSON aninhado canônico e gráfico
determinístico.

## Privacidade

Tudo roda na sua máquina: servidor só em `127.0.0.1:6830`, sem CDN,
sem telemetria, sem rede externa. O destino do webhook é apenas
conferido no papel — **nenhum webhook de mentira (nem de verdade) é
enviado**. Segredos aparecem sempre mascarados. Demo, testes e CI são
100% offline e determinísticos (relógio de referência fixo).

## Licença

MIT — veja [LICENSE](LICENSE). Copyright (c) 2026 allyxzs.
