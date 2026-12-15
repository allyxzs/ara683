//! Núcleo do ARA 683 — Simulador de Webhooks.
//!
//! Gera webhooks simulados de eventos comuns (pagamento, pedido,
//! cadastro, assinatura), assina com HMAC-SHA256 local (implementado
//! aqui, só stdlib), roda uma fila de envio SIMULADO com retry/backoff,
//! faz replay e valida o receptor local (assinatura, carimbo de tempo,
//! esquema do payload, idempotência). Nenhum envio real acontece:
//! o destino é só conferido no papel, nunca contatado.

use crate::json::{self, Valor};
use std::collections::BTreeMap;

pub const VERSAO: &str = "1.0.0";
pub const PORTA: u16 = 6830;
/// Relógio de referência fixo da demo (determinístico, offline).
pub const AGORA_DEMO: i64 = 1_766_000_000; // 2025-12-15T16:13:20Z fictício fixo
pub const CRIADO_EM_DEMO: &str = "2026-12-15T13:00:00-03:00";
pub const MAX_TENTATIVAS: usize = 4;
/// Espera simulada antes de cada tentativa (segundos).
pub const BACKOFF_S: [i64; 4] = [0, 5, 30, 120];

// ---------------------------------------------------------------- SHA-256

const K: [u32; 64] = [
    0x428a2f98, 0x71374491, 0xb5c0fbcf, 0xe9b5dba5, 0x3956c25b, 0x59f111f1, 0x923f82a4, 0xab1c5ed5,
    0xd807aa98, 0x12835b01, 0x243185be, 0x550c7dc3, 0x72be5d74, 0x80deb1fe, 0x9bdc06a7, 0xc19bf174,
    0xe49b69c1, 0xefbe4786, 0x0fc19dc6, 0x240ca1cc, 0x2de92c6f, 0x4a7484aa, 0x5cb0a9dc, 0x76f988da,
    0x983e5152, 0xa831c66d, 0xb00327c8, 0xbf597fc7, 0xc6e00bf3, 0xd5a79147, 0x06ca6351, 0x14292967,
    0x27b70a85, 0x2e1b2138, 0x4d2c6dfc, 0x53380d13, 0x650a7354, 0x766a0abb, 0x81c2c92e, 0x92722c85,
    0xa2bfe8a1, 0xa81a664b, 0xc24b8b70, 0xc76c51a3, 0xd192e819, 0xd6990624, 0xf40e3585, 0x106aa070,
    0x19a4c116, 0x1e376c08, 0x2748774c, 0x34b0bcb5, 0x391c0cb3, 0x4ed8aa4a, 0x5b9cca4f, 0x682e6ff3,
    0x748f82ee, 0x78a5636f, 0x84c87814, 0x8cc70208, 0x90befffa, 0xa4506ceb, 0xbef9a3f7, 0xc67178f2,
];

pub fn sha256(dados: &[u8]) -> [u8; 32] {
    let mut h: [u32; 8] = [
        0x6a09e667, 0xbb67ae85, 0x3c6ef372, 0xa54ff53a, 0x510e527f, 0x9b05688c, 0x1f83d9ab,
        0x5be0cd19,
    ];
    let bits = (dados.len() as u64) * 8;
    let mut msg = dados.to_vec();
    msg.push(0x80);
    while msg.len() % 64 != 56 {
        msg.push(0);
    }
    msg.extend_from_slice(&bits.to_be_bytes());
    for bloco in msg.chunks_exact(64) {
        let mut w = [0u32; 64];
        for i in 0..16 {
            w[i] = u32::from_be_bytes([
                bloco[i * 4],
                bloco[i * 4 + 1],
                bloco[i * 4 + 2],
                bloco[i * 4 + 3],
            ]);
        }
        for i in 16..64 {
            let s0 = w[i - 15].rotate_right(7) ^ w[i - 15].rotate_right(18) ^ (w[i - 15] >> 3);
            let s1 = w[i - 2].rotate_right(17) ^ w[i - 2].rotate_right(19) ^ (w[i - 2] >> 10);
            w[i] = w[i - 16]
                .wrapping_add(s0)
                .wrapping_add(w[i - 7])
                .wrapping_add(s1);
        }
        let (mut a, mut b, mut c, mut d, mut e, mut f, mut g, mut hh) =
            (h[0], h[1], h[2], h[3], h[4], h[5], h[6], h[7]);
        for i in 0..64 {
            let s1 = e.rotate_right(6) ^ e.rotate_right(11) ^ e.rotate_right(25);
            let ch = (e & f) ^ ((!e) & g);
            let t1 = hh
                .wrapping_add(s1)
                .wrapping_add(ch)
                .wrapping_add(K[i])
                .wrapping_add(w[i]);
            let s0 = a.rotate_right(2) ^ a.rotate_right(13) ^ a.rotate_right(22);
            let maj = (a & b) ^ (a & c) ^ (b & c);
            let t2 = s0.wrapping_add(maj);
            hh = g;
            g = f;
            f = e;
            e = d.wrapping_add(t1);
            d = c;
            c = b;
            b = a;
            a = t1.wrapping_add(t2);
        }
        for (i, v) in [a, b, c, d, e, f, g, hh].iter().enumerate() {
            h[i] = h[i].wrapping_add(*v);
        }
    }
    let mut saida = [0u8; 32];
    for (i, v) in h.iter().enumerate() {
        saida[i * 4..i * 4 + 4].copy_from_slice(&v.to_be_bytes());
    }
    saida
}

pub fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

/// HMAC-SHA256 (RFC 2104) com o SHA-256 acima. Devolve hex.
pub fn hmac_sha256_hex(chave: &[u8], mensagem: &[u8]) -> String {
    let mut k = if chave.len() > 64 {
        sha256(chave).to_vec()
    } else {
        chave.to_vec()
    };
    k.resize(64, 0);
    let ipad: Vec<u8> = k.iter().map(|b| b ^ 0x36).collect();
    let opad: Vec<u8> = k.iter().map(|b| b ^ 0x5c).collect();
    let mut dentro = ipad;
    dentro.extend_from_slice(mensagem);
    let hash_dentro = sha256(&dentro);
    let mut fora = opad;
    fora.extend_from_slice(&hash_dentro);
    hex(&sha256(&fora))
}

/// Cabeçalho de assinatura no estilo dos provedores reais:
/// `t=<unix>,v1=<hmac de "t.payload">`.
pub fn assinar(segredo: &str, carimbo: i64, payload: &str) -> String {
    let assinado = format!("{carimbo}.{payload}");
    format!(
        "t={carimbo},v1={}",
        hmac_sha256_hex(segredo.as_bytes(), assinado.as_bytes())
    )
}

fn tempo_constante_igual(a: &str, b: &str) -> bool {
    if a.len() != b.len() {
        return false;
    }
    a.bytes()
        .zip(b.bytes())
        .fold(0u8, |acc, (x, y)| acc | (x ^ y))
        == 0
}

/// Confere o cabeçalho `t=...,v1=...` contra payload e segredo.
pub fn conferir_assinatura(segredo: &str, cabecalho: &str, payload: &str) -> Result<i64, String> {
    let mut carimbo: Option<i64> = None;
    let mut v1: Option<&str> = None;
    for parte in cabecalho.split(',') {
        let (k, v) = parte
            .trim()
            .split_once('=')
            .ok_or_else(|| format!("parte de assinatura inválida: {parte:?}"))?;
        match k {
            "t" => carimbo = Some(v.parse().map_err(|_| "carimbo t inválido".to_string())?),
            "v1" => v1 = Some(v),
            _ => {}
        }
    }
    let carimbo = carimbo.ok_or("assinatura sem t=")?;
    let v1 = v1.ok_or("assinatura sem v1=")?;
    let esperado = hmac_sha256_hex(
        segredo.as_bytes(),
        format!("{carimbo}.{payload}").as_bytes(),
    );
    if tempo_constante_igual(&esperado, v1) {
        Ok(carimbo)
    } else {
        Err("assinatura não confere (payload adulterado ou segredo errado)".to_string())
    }
}

// ---------------------------------------------------------------- catálogo

pub struct EventoDef {
    pub nome: &'static str,
    pub descricao: &'static str,
    pub campos: &'static [&'static str],
}

pub const CATALOGO: &[EventoDef] = &[
    EventoDef {
        nome: "pagamento.aprovado",
        descricao: "pagamento confirmado pelo provedor",
        campos: &["pagamento_id", "valor_centavos", "moeda", "cliente"],
    },
    EventoDef {
        nome: "pagamento.recusado",
        descricao: "pagamento recusado (cartão, saldo, antifraude)",
        campos: &["pagamento_id", "valor_centavos", "moeda", "motivo"],
    },
    EventoDef {
        nome: "pedido.criado",
        descricao: "pedido novo entrou na loja",
        campos: &["pedido_id", "total_centavos", "itens", "cliente"],
    },
    EventoDef {
        nome: "pedido.enviado",
        descricao: "pedido saiu para entrega com rastreio",
        campos: &["pedido_id", "transportadora", "rastreio"],
    },
    EventoDef {
        nome: "cadastro.criado",
        descricao: "conta nova cadastrada",
        campos: &["usuario_id", "nome", "plano"],
    },
    EventoDef {
        nome: "assinatura.renovada",
        descricao: "assinatura renovou por mais um ciclo",
        campos: &["assinatura_id", "plano", "valor_centavos", "proxima_cobranca"],
    },
    EventoDef {
        nome: "assinatura.cancelada",
        descricao: "assinatura cancelada pelo cliente",
        campos: &["assinatura_id", "plano", "motivo"],
    },
];

pub fn definicao(evento: &str) -> Option<&'static EventoDef> {
    CATALOGO.iter().find(|d| d.nome == evento)
}

/// Dados fictícios padrão de cada evento (a demo e o `gerar` usam estes
/// quando o usuário não informa os próprios).
fn dados_padrao(evento: &str) -> BTreeMap<String, Valor> {
    let mut m = BTreeMap::new();
    let t = |s: &str| Valor::Texto(s.to_string());
    let n = |v: f64| Valor::Numero(v);
    match evento {
        "pagamento.aprovado" => {
            m.insert("pagamento_id".into(), t("pag_9f27"));
            m.insert("valor_centavos".into(), n(14990.0));
            m.insert("moeda".into(), t("BRL"));
            m.insert("cliente".into(), t("Marina Exemplo"));
        }
        "pagamento.recusado" => {
            m.insert("pagamento_id".into(), t("pag_9f31"));
            m.insert("valor_centavos".into(), n(8990.0));
            m.insert("moeda".into(), t("BRL"));
            m.insert("motivo".into(), t("saldo_insuficiente"));
        }
        "pedido.criado" => {
            m.insert("pedido_id".into(), t("ped_1042"));
            m.insert("total_centavos".into(), n(23780.0));
            m.insert("itens".into(), n(3.0));
            m.insert("cliente".into(), t("Marina Exemplo"));
        }
        "pedido.enviado" => {
            m.insert("pedido_id".into(), t("ped_1042"));
            m.insert("transportadora".into(), t("Correios Exemplo"));
            m.insert("rastreio".into(), t("BR123456789EX"));
        }
        "cadastro.criado" => {
            m.insert("usuario_id".into(), t("usr_771"));
            m.insert("nome".into(), t("Marina Exemplo"));
            m.insert("plano".into(), t("gratuito"));
        }
        "assinatura.renovada" => {
            m.insert("assinatura_id".into(), t("ass_552"));
            m.insert("plano".into(), t("pro"));
            m.insert("valor_centavos".into(), n(4990.0));
            m.insert("proxima_cobranca".into(), t("2027-01-15"));
        }
        "assinatura.cancelada" => {
            m.insert("assinatura_id".into(), t("ass_552"));
            m.insert("plano".into(), t("pro"));
            m.insert("motivo".into(), t("preco"));
        }
        _ => {}
    }
    m
}

/// Monta o payload canônico de um evento: id, tipo, criado_em, dados.
/// `dados_extra` sobrescreve os fictícios; campos obrigatórios do
/// catálogo precisam estar presentes no fim.
pub fn gerar_payload(
    evento: &str,
    id: &str,
    criado_em: &str,
    dados_extra: Option<&BTreeMap<String, Valor>>,
) -> Result<String, String> {
    let def = definicao(evento).ok_or_else(|| {
        let nomes: Vec<&str> = CATALOGO.iter().map(|d| d.nome).collect();
        format!("evento desconhecido {evento:?}; catálogo: {}", nomes.join(", "))
    })?;
    if id.trim().is_empty() {
        return Err("id do evento não pode ser vazio (é a chave de idempotência)".to_string());
    }
    let mut dados = dados_padrao(evento);
    if let Some(extra) = dados_extra {
        for (k, v) in extra {
            dados.insert(k.clone(), v.clone());
        }
    }
    for campo in def.campos {
        if !dados.contains_key(*campo) {
            return Err(format!("evento {evento} exige o campo {campo} em dados"));
        }
    }
    let mut raiz = BTreeMap::new();
    raiz.insert("id".into(), Valor::Texto(id.to_string()));
    raiz.insert("tipo".into(), Valor::Texto(evento.to_string()));
    raiz.insert("criado_em".into(), Valor::Texto(criado_em.to_string()));
    raiz.insert(
        "chave_idempotencia".into(),
        Valor::Texto(format!("idem-{id}")),
    );
    raiz.insert("dados".into(), Valor::Objeto(dados));
    Ok(json::serializar(&Valor::Objeto(raiz)))
}

// ---------------------------------------------------------------- segredos

/// `whsec_••••c3d4` — nunca devolve o segredo inteiro.
pub fn mascarar_segredo(segredo: &str) -> String {
    let fim: String = segredo.chars().rev().take(4).collect::<String>()
        .chars().rev().collect();
    if segredo.len() <= 4 {
        "••••".to_string()
    } else {
        format!("••••{fim}")
    }
}

// ---------------------------------------------------------------- destino

#[derive(Debug, Clone, PartialEq)]
pub struct Destino {
    pub url: String,
    pub local: bool,
    pub avisos: Vec<String>,
}

/// Valida o receptor no papel (nunca conecta): esquema, host, porta,
/// caminho; avisa se não for localhost — este simulador só ensaia
/// contra receptor local e mesmo assim sem enviar nada de verdade.
pub fn validar_destino(url: &str) -> Result<Destino, String> {
    let (esquema, resto) = url
        .split_once("://")
        .ok_or_else(|| format!("destino sem esquema (http://…): {url:?}"))?;
    if esquema != "http" && esquema != "https" {
        return Err(format!("esquema {esquema:?} não serve para webhook (http/https)"));
    }
    let (autoridade, caminho) = match resto.split_once('/') {
        Some((a, c)) => (a, format!("/{c}")),
        None => (resto, "/".to_string()),
    };
    if autoridade.is_empty() {
        return Err("destino sem host".to_string());
    }
    if autoridade.contains('@') {
        return Err("destino com usuário/senha na URL: tire as credenciais daí".to_string());
    }
    let (host, porta) = match autoridade.rsplit_once(':') {
        Some((h, p)) => {
            let porta: u16 = p.parse().map_err(|_| format!("porta inválida: {p:?}"))?;
            (h, Some(porta))
        }
        None => (autoridade, None),
    };
    let local = matches!(host, "127.0.0.1" | "localhost" | "::1" | "[::1]");
    let mut avisos = Vec::new();
    if !local {
        avisos.push(format!(
            "host {host:?} não é local: o ensaio continua só no papel, nada é enviado"
        ));
    }
    if esquema == "https" && local {
        avisos.push("https em localhost costuma exigir certificado próprio no receptor".into());
    }
    if caminho == "/" {
        avisos.push("caminho \"/\": confira se o receptor espera uma rota (ex.: /webhooks)".into());
    }
    let _ = porta;
    Ok(Destino {
        url: url.to_string(),
        local,
        avisos,
    })
}

// ---------------------------------------------------------------- fila

#[derive(Debug, Clone)]
pub struct Tentativa {
    pub numero: usize,
    pub status: u16,
    pub espera_antes_s: i64,
    pub relogio_s: i64, // segundos simulados desde o início da fila
    pub resultado: &'static str, // entregue | repetir | falhou
}

#[derive(Debug, Clone)]
pub struct Entrega {
    pub entrega_id: String,
    pub evento: String,
    pub payload: String,
    pub assinatura: String,
    pub replay_de: Option<String>,
    pub tentativas: Vec<Tentativa>,
    pub entregue: bool,
    pub motivo_fim: String,
}

#[derive(Debug, Clone)]
pub struct Relatorio {
    pub destino: Destino,
    pub segredo_mascarado: String,
    pub entregas: Vec<Entrega>,
}

impl Relatorio {
    pub fn entregues(&self) -> usize {
        self.entregas.iter().filter(|e| e.entregue).count()
    }
    pub fn falhadas(&self) -> usize {
        self.entregas.len() - self.entregues()
    }
    pub fn total_tentativas(&self) -> usize {
        self.entregas.iter().map(|e| e.tentativas.len()).sum()
    }
    pub fn replays(&self) -> usize {
        self.entregas.iter().filter(|e| e.replay_de.is_some()).count()
    }
    pub fn tempo_simulado_s(&self) -> i64 {
        self.entregas
            .iter()
            .flat_map(|e| e.tentativas.iter().map(|t| t.relogio_s))
            .max()
            .unwrap_or(0)
    }
}

fn status_repetivel(status: u16) -> bool {
    status == 408 || status == 429 || (500..=599).contains(&status)
}

/// Roda as tentativas de uma entrega contra as respostas simuladas do
/// receptor. 2xx entrega; 408/429/5xx repete com backoff até o teto;
/// outro 4xx é erro permanente (não adianta repetir).
fn tentar(
    respostas: &[u16],
    relogio: &mut i64,
) -> (Vec<Tentativa>, bool, String) {
    let mut tentativas = Vec::new();
    for numero in 1..=MAX_TENTATIVAS {
        let espera = BACKOFF_S[numero - 1];
        *relogio += espera;
        let status = respostas
            .get(numero - 1)
            .copied()
            .unwrap_or_else(|| *respostas.last().unwrap_or(&200));
        if (200..=299).contains(&status) {
            tentativas.push(Tentativa {
                numero,
                status,
                espera_antes_s: espera,
                relogio_s: *relogio,
                resultado: "entregue",
            });
            return (tentativas, true, format!("receptor respondeu {status}"));
        }
        if !status_repetivel(status) {
            tentativas.push(Tentativa {
                numero,
                status,
                espera_antes_s: espera,
                relogio_s: *relogio,
                resultado: "falhou",
            });
            return (
                tentativas,
                false,
                format!("receptor respondeu {status} (erro permanente, sem retry)"),
            );
        }
        let ultima = numero == MAX_TENTATIVAS;
        tentativas.push(Tentativa {
            numero,
            status,
            espera_antes_s: espera,
            relogio_s: *relogio,
            resultado: if ultima { "falhou" } else { "repetir" },
        });
        if ultima {
            return (
                tentativas,
                false,
                format!("esgotou {MAX_TENTATIVAS} tentativas (último status {status})"),
            );
        }
    }
    unreachable!()
}

fn respostas_de(item: &Valor, chave: &str) -> Result<Vec<u16>, String> {
    match item.get(chave) {
        None => Ok(vec![200]),
        Some(v) => {
            let lista = v
                .lista()
                .ok_or_else(|| format!("{chave} deve ser uma lista de status, ex.: [500, 200]"))?;
            if lista.is_empty() {
                return Err(format!("{chave} vazia: informe ao menos um status"));
            }
            lista
                .iter()
                .map(|s| {
                    let n = s.numero().ok_or("status deve ser número")?;
                    if !(100.0..=599.0).contains(&n) {
                        return Err(format!("status HTTP fora da faixa: {n}"));
                    }
                    Ok(n as u16)
                })
                .collect()
        }
    }
}

/// Simula a fila inteira a partir da configuração JSON:
/// {segredo, destino, criado_em?, carimbo?, eventos:[{evento, id,
///  respostas:[500,200], dados:{...}, replay:true, replay_respostas:[200]}]}
pub fn simular(config: &Valor) -> Result<Relatorio, String> {
    let segredo = config
        .get("segredo")
        .and_then(|v| v.texto())
        .filter(|s| !s.is_empty())
        .ok_or("configuração sem \"segredo\" (o segredo de assinatura do ensaio)")?;
    let destino_url = config
        .get("destino")
        .and_then(|v| v.texto())
        .unwrap_or("http://127.0.0.1:9000/webhooks");
    let destino = validar_destino(destino_url)?;
    let criado_em = config
        .get("criado_em")
        .and_then(|v| v.texto())
        .unwrap_or(CRIADO_EM_DEMO);
    let carimbo_base = config
        .get("carimbo")
        .and_then(|v| v.numero())
        .map(|n| n as i64)
        .unwrap_or(AGORA_DEMO);
    let eventos = config
        .get("eventos")
        .and_then(|v| v.lista())
        .ok_or("configuração sem \"eventos\" (lista de eventos a simular)")?;
    if eventos.is_empty() {
        return Err("lista de eventos vazia: nada para lançar".to_string());
    }

    let mut entregas: Vec<Entrega> = Vec::new();
    let mut relogio: i64 = 0;
    let mut sequencia = 0usize;
    for (indice, item) in eventos.iter().enumerate() {
        let evento = item
            .get("evento")
            .and_then(|v| v.texto())
            .ok_or_else(|| format!("evento {} sem campo \"evento\"", indice + 1))?;
        let id = item
            .get("id")
            .and_then(|v| v.texto())
            .map(|s| s.to_string())
            .unwrap_or_else(|| format!("evt_{:03}", indice + 1));
        let dados_extra = item.get("dados").and_then(|v| v.objeto());
        let payload = gerar_payload(evento, &id, criado_em, dados_extra)?;
        sequencia += 1;
        let entrega_id = format!("ent_{sequencia:03}");
        let assinatura = assinar(segredo, carimbo_base + relogio, &payload);
        let respostas = respostas_de(item, "respostas")?;
        let (tentativas, entregue, motivo) = tentar(&respostas, &mut relogio);
        entregas.push(Entrega {
            entrega_id: entrega_id.clone(),
            evento: evento.to_string(),
            payload: payload.clone(),
            assinatura,
            replay_de: None,
            tentativas,
            entregue,
            motivo_fim: motivo,
        });
        // Replay: mesmo payload e mesma chave de idempotência, nova
        // entrega e nova assinatura (carimbo novo), como o provedor faz
        // quando você clica "reenviar" no painel dele.
        if item.get("replay").map(|v| v.verdade()).unwrap_or(false) {
            sequencia += 1;
            let replay_id = format!("ent_{sequencia:03}");
            relogio += 60;
            let assinatura = assinar(segredo, carimbo_base + relogio, &payload);
            let respostas = respostas_de(item, "replay_respostas")?;
            let (tentativas, entregue, motivo) = tentar(&respostas, &mut relogio);
            entregas.push(Entrega {
                entrega_id: replay_id,
                evento: evento.to_string(),
                payload,
                assinatura,
                replay_de: Some(entrega_id),
                tentativas,
                entregue,
                motivo_fim: format!("replay: {motivo}"),
            });
        }
    }
    Ok(Relatorio {
        destino,
        segredo_mascarado: mascarar_segredo(segredo),
        entregas,
    })
}

pub fn relatorio_valor(r: &Relatorio) -> Valor {
    let mut raiz = BTreeMap::new();
    raiz.insert("agente".into(), Valor::Texto("ara683".into()));
    raiz.insert("simulacao_local".into(), Valor::Bool(true));
    raiz.insert(
        "aviso".into(),
        Valor::Texto("envio simulado: nenhum webhook saiu desta máquina".into()),
    );
    raiz.insert("destino".into(), Valor::Texto(r.destino.url.clone()));
    raiz.insert("destino_local".into(), Valor::Bool(r.destino.local));
    raiz.insert(
        "avisos_destino".into(),
        Valor::Lista(
            r.destino
                .avisos
                .iter()
                .map(|a| Valor::Texto(a.clone()))
                .collect(),
        ),
    );
    raiz.insert(
        "segredo".into(),
        Valor::Texto(r.segredo_mascarado.clone()),
    );
    let mut placar = BTreeMap::new();
    placar.insert("entregas".into(), Valor::Numero(r.entregas.len() as f64));
    placar.insert("entregues".into(), Valor::Numero(r.entregues() as f64));
    placar.insert("falhadas".into(), Valor::Numero(r.falhadas() as f64));
    placar.insert(
        "tentativas".into(),
        Valor::Numero(r.total_tentativas() as f64),
    );
    placar.insert("replays".into(), Valor::Numero(r.replays() as f64));
    placar.insert(
        "tempo_simulado_s".into(),
        Valor::Numero(r.tempo_simulado_s() as f64),
    );
    raiz.insert("placar".into(), Valor::Objeto(placar));
    let entregas: Vec<Valor> = r
        .entregas
        .iter()
        .map(|e| {
            let mut m = BTreeMap::new();
            m.insert("entrega_id".into(), Valor::Texto(e.entrega_id.clone()));
            m.insert("evento".into(), Valor::Texto(e.evento.clone()));
            m.insert(
                "replay_de".into(),
                e.replay_de
                    .clone()
                    .map(Valor::Texto)
                    .unwrap_or(Valor::Nulo),
            );
            m.insert("entregue".into(), Valor::Bool(e.entregue));
            m.insert("motivo_fim".into(), Valor::Texto(e.motivo_fim.clone()));
            m.insert("assinatura".into(), Valor::Texto(e.assinatura.clone()));
            m.insert(
                "payload".into(),
                json::parse(&e.payload).unwrap_or(Valor::Nulo),
            );
            m.insert(
                "tentativas".into(),
                Valor::Lista(
                    e.tentativas
                        .iter()
                        .map(|t| {
                            let mut tm = BTreeMap::new();
                            tm.insert("numero".into(), Valor::Numero(t.numero as f64));
                            tm.insert("status".into(), Valor::Numero(t.status as f64));
                            tm.insert(
                                "espera_antes_s".into(),
                                Valor::Numero(t.espera_antes_s as f64),
                            );
                            tm.insert("relogio_s".into(), Valor::Numero(t.relogio_s as f64));
                            tm.insert(
                                "resultado".into(),
                                Valor::Texto(t.resultado.to_string()),
                            );
                            Valor::Objeto(tm)
                        })
                        .collect(),
                ),
            );
            Valor::Objeto(m)
        })
        .collect();
    raiz.insert("entregas".into(), Valor::Lista(entregas));
    Valor::Objeto(raiz)
}

// ---------------------------------------------------------------- receptor

/// Valida como o SEU receptor deveria: assinatura HMAC, idade do
/// carimbo (anti-replay velho), esquema do payload e idempotência
/// (chaves já vistas). Devolve o relatório de conferências em JSON.
pub fn validar_receptor(
    segredo: &str,
    cabecalho_assinatura: &str,
    payload: &str,
    agora: i64,
    tolerancia_s: i64,
    chaves_vistas: &[String],
) -> Valor {
    let mut conferencias: Vec<Valor> = Vec::new();
    let mut ok_geral = true;
    let mut registrar = |nome: &str, ok: bool, detalhe: String, lista: &mut Vec<Valor>| {
        if !ok {
            ok_geral = false;
        }
        let mut m = BTreeMap::new();
        m.insert("conferencia".into(), Valor::Texto(nome.to_string()));
        m.insert("ok".into(), Valor::Bool(ok));
        m.insert("detalhe".into(), Valor::Texto(detalhe));
        lista.push(Valor::Objeto(m));
    };

    let payload_valor = json::parse(payload);
    match &payload_valor {
        Ok(v) => registrar(
            "payload_json",
            true,
            format!(
                "JSON válido, tipo {}",
                v.get("tipo").and_then(|t| t.texto()).unwrap_or("?")
            ),
            &mut conferencias,
        ),
        Err(e) => registrar("payload_json", false, e.clone(), &mut conferencias),
    }

    match conferir_assinatura(segredo, cabecalho_assinatura, payload) {
        Ok(carimbo) => {
            registrar(
                "assinatura_hmac",
                true,
                "HMAC-SHA256 confere".into(),
                &mut conferencias,
            );
            let idade = agora - carimbo;
            registrar(
                "carimbo_recente",
                idade.abs() <= tolerancia_s,
                format!("idade {idade}s (tolerância ±{tolerancia_s}s)"),
                &mut conferencias,
            );
        }
        Err(e) => registrar("assinatura_hmac", false, e, &mut conferencias),
    }

    if let Ok(v) = &payload_valor {
        let tipo = v.get("tipo").and_then(|t| t.texto()).unwrap_or("");
        match definicao(tipo) {
            Some(def) => {
                let dados = v.get("dados").and_then(|d| d.objeto());
                let faltando: Vec<&str> = def
                    .campos
                    .iter()
                    .filter(|c| dados.map(|d| !d.contains_key(**c)).unwrap_or(true))
                    .copied()
                    .collect();
                registrar(
                    "esquema_do_evento",
                    faltando.is_empty(),
                    if faltando.is_empty() {
                        format!("campos de {tipo} presentes: {}", def.campos.join(", "))
                    } else {
                        format!("faltando em dados: {}", faltando.join(", "))
                    },
                    &mut conferencias,
                );
            }
            None => registrar(
                "esquema_do_evento",
                false,
                format!("tipo desconhecido: {tipo:?}"),
                &mut conferencias,
            ),
        }
        let chave = v
            .get("chave_idempotencia")
            .and_then(|c| c.texto())
            .unwrap_or("");
        let duplicada = chaves_vistas.iter().any(|c| c == chave);
        registrar(
            "idempotencia",
            !chave.is_empty() && !duplicada,
            if chave.is_empty() {
                "sem chave_idempotencia".into()
            } else if duplicada {
                format!("chave {chave} já processada: responder 200 e ignorar")
            } else {
                format!("chave {chave} nova")
            },
            &mut conferencias,
        );
    }

    let mut raiz = BTreeMap::new();
    raiz.insert("aceitar".into(), Valor::Bool(ok_geral));
    raiz.insert(
        "resposta_sugerida".into(),
        Valor::Numero(if ok_geral { 200.0 } else { 400.0 }),
    );
    raiz.insert("conferencias".into(), Valor::Lista(conferencias));
    Valor::Objeto(raiz)
}

// ---------------------------------------------------------------- demo

pub const DEMO_JSON: &str = r#"{
  "segredo": "whsec_demo_683_nao_usar_em_producao",
  "destino": "http://127.0.0.1:9000/webhooks",
  "criado_em": "2026-12-15T13:00:00-03:00",
  "eventos": [
    {"evento": "pagamento.aprovado", "id": "evt_001", "respostas": [200]},
    {"evento": "pedido.criado", "id": "evt_002", "respostas": [500, 200]},
    {"evento": "cadastro.criado", "id": "evt_003", "respostas": [200]},
    {"evento": "pagamento.recusado", "id": "evt_004", "respostas": [429, 200]},
    {"evento": "pedido.enviado", "id": "evt_005", "respostas": [500, 500, 500, 500]},
    {"evento": "assinatura.renovada", "id": "evt_006", "respostas": [200], "replay": true, "replay_respostas": [200]}
  ]
}"#;

pub fn demo_relatorio() -> Relatorio {
    let config = json::parse(DEMO_JSON).expect("demo válida");
    simular(&config).expect("demo simula")
}

pub fn demo() -> String {
    json::serializar_bonito(&relatorio_valor(&demo_relatorio()))
}

pub fn catalogo_valor() -> Valor {
    let mut raiz = BTreeMap::new();
    raiz.insert("agente".into(), Valor::Texto("ara683".into()));
    raiz.insert(
        "eventos".into(),
        Valor::Lista(
            CATALOGO
                .iter()
                .map(|d| {
                    let mut m = BTreeMap::new();
                    m.insert("evento".into(), Valor::Texto(d.nome.to_string()));
                    m.insert("descricao".into(), Valor::Texto(d.descricao.to_string()));
                    m.insert(
                        "campos".into(),
                        Valor::Lista(
                            d.campos
                                .iter()
                                .map(|c| Valor::Texto(c.to_string()))
                                .collect(),
                        ),
                    );
                    Valor::Objeto(m)
                })
                .collect(),
        ),
    );
    Valor::Objeto(raiz)
}
