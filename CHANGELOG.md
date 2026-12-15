# Changelog

## 1.0.0 — 2026-12-15

- Primeira versão do ARA 683 Simulador de Webhooks: webhooks de
  mentira de pagamento/pedido/cadastro/assinatura para testar o
  receptor sem esperar o provedor real.
- Assinatura HMAC-SHA256 local (SHA-256 implementado no próprio
  código, só stdlib, sem crates), cabeçalho `t=...,v1=...` e
  conferência em tempo constante.
- Fila de envio simulado com retry/backoff (0s, 5s, 30s, 120s;
  408/429/5xx repetem, 4xx permanente não), replay com mesmo payload
  e chave de idempotência, e validação do receptor local (assinatura,
  carimbo anti-replay, esquema, idempotência).
- Interface web em 127.0.0.1:6830: caixa de correio vermelha com
  envelopes lançados por catapulta pequena. Nada é enviado de
  verdade; segredo sempre mascarado.
