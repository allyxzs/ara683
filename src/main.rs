//! ARA 683 — Simulador de Webhooks (CLI + servidor local 127.0.0.1:6830).

use ara683::{grafico, json, nucleo, web};
use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::process::ExitCode;

const AJUDA: &str = "\
ARA 683 Simulador de Webhooks — webhooks de mentira para testar sem esperar o real.

Uso: ara683 <comando> [opções]

Comandos:
  demo                          fila simulada determinística (6 eventos + 1 replay)
  catalogo                      eventos disponíveis e campos de cada um (JSON)
  gerar EVENTO [--id ID] [--segredo S]
                                payload canônico + assinatura HMAC de um evento
  simular ARQUIVO.json          fila de envio simulado com retry/backoff e replay
  replay ARQUIVO.json EVENTO    reenvia (simulado) um evento da configuração
  validar ARQUIVO.json          confere como o receptor: HMAC, carimbo, esquema,
                                idempotência (arquivo: {segredo, assinatura, payload,
                                agora?, tolerancia_s?, chaves_vistas?})
  grafico [ARQUIVO]             gera assets/grafico.svg (ou o caminho dado)
  serve [--porta N]             interface web em 127.0.0.1:6830
  --version / --help

Nada é enviado de verdade: o destino é só conferido no papel e o segredo
sempre sai mascarado (••••). Demo, testes e CI são 100% offline.
";

fn ler_arquivo(caminho: &str) -> Result<String, String> {
    std::fs::read_to_string(caminho).map_err(|e| format!("não li {caminho}: {e}"))
}

fn opcao(args: &[String], nome: &str) -> Option<String> {
    args.windows(2)
        .find(|j| j[0] == nome)
        .map(|j| j[1].clone())
}

fn gerar(args: &[String]) -> Result<(), String> {
    let evento = args.first().ok_or("informe o evento (veja `catalogo`)")?;
    let id = opcao(args, "--id").unwrap_or_else(|| "evt_001".to_string());
    let segredo = opcao(args, "--segredo")
        .or_else(|| std::env::var("ARA683_SEGREDO").ok())
        .unwrap_or_else(|| "whsec_demo_683".to_string());
    let payload = nucleo::gerar_payload(evento, &id, nucleo::CRIADO_EM_DEMO, None)?;
    let mut raiz = std::collections::BTreeMap::new();
    raiz.insert("evento".into(), json::Valor::Texto(evento.clone()));
    raiz.insert(
        "payload".into(),
        json::parse(&payload).map_err(|e| e)?,
    );
    raiz.insert(
        "payload_canonico".into(),
        json::Valor::Texto(payload.clone()),
    );
    raiz.insert(
        "cabecalho_assinatura".into(),
        json::Valor::Texto(nucleo::assinar(&segredo, nucleo::AGORA_DEMO, &payload)),
    );
    raiz.insert(
        "segredo".into(),
        json::Valor::Texto(nucleo::mascarar_segredo(&segredo)),
    );
    raiz.insert(
        "aviso".into(),
        json::Valor::Texto("webhook de mentira: nada foi enviado".into()),
    );
    println!("{}", json::serializar_bonito(&json::Valor::Objeto(raiz)));
    Ok(())
}

fn simular_arquivo(caminho: &str) -> Result<(), String> {
    let config = json::parse(&ler_arquivo(caminho)?)?;
    let relatorio = nucleo::simular(&config)?;
    println!(
        "{}",
        json::serializar_bonito(&nucleo::relatorio_valor(&relatorio))
    );
    Ok(())
}

fn replay_arquivo(caminho: &str, evento: &str) -> Result<(), String> {
    let mut config = json::parse(&ler_arquivo(caminho)?)?;
    let eventos = config
        .get("eventos")
        .and_then(|v| v.lista())
        .cloned()
        .ok_or("configuração sem \"eventos\"")?;
    let item = eventos
        .iter()
        .find(|e| e.get("evento").and_then(|v| v.texto()) == Some(evento))
        .ok_or_else(|| format!("evento {evento:?} não está na configuração"))?
        .clone();
    // Replay isolado: mesmo item, com replay ligado e resposta 200.
    let mut item = match item {
        json::Valor::Objeto(m) => m,
        _ => return Err("item de evento inválido".into()),
    };
    item.insert("respostas".into(), json::Valor::Lista(vec![json::Valor::Numero(200.0)]));
    item.insert("replay".into(), json::Valor::Bool(true));
    item.insert(
        "replay_respostas".into(),
        json::Valor::Lista(vec![json::Valor::Numero(200.0)]),
    );
    if let json::Valor::Objeto(m) = &mut config {
        m.insert(
            "eventos".into(),
            json::Valor::Lista(vec![json::Valor::Objeto(item)]),
        );
    }
    let relatorio = nucleo::simular(&config)?;
    println!(
        "{}",
        json::serializar_bonito(&nucleo::relatorio_valor(&relatorio))
    );
    Ok(())
}

fn validar_arquivo(caminho: &str) -> Result<(), String> {
    let entrada = json::parse(&ler_arquivo(caminho)?)?;
    let segredo = entrada
        .get("segredo")
        .and_then(|v| v.texto())
        .ok_or("arquivo de validação sem \"segredo\"")?;
    let assinatura = entrada
        .get("assinatura")
        .and_then(|v| v.texto())
        .ok_or("arquivo de validação sem \"assinatura\" (t=...,v1=...)")?;
    // Payload pode vir como texto canônico ou como objeto (serializamos).
    let payload = match entrada.get("payload") {
        Some(json::Valor::Texto(s)) => s.clone(),
        Some(outro) => json::serializar(outro),
        None => return Err("arquivo de validação sem \"payload\"".into()),
    };
    let agora = entrada
        .get("agora")
        .and_then(|v| v.numero())
        .map(|n| n as i64)
        .unwrap_or(nucleo::AGORA_DEMO);
    let tolerancia = entrada
        .get("tolerancia_s")
        .and_then(|v| v.numero())
        .map(|n| n as i64)
        .unwrap_or(300);
    let vistas: Vec<String> = entrada
        .get("chaves_vistas")
        .and_then(|v| v.lista())
        .map(|l| {
            l.iter()
                .filter_map(|v| v.texto().map(|s| s.to_string()))
                .collect()
        })
        .unwrap_or_default();
    let resultado =
        nucleo::validar_receptor(segredo, assinatura, &payload, agora, tolerancia, &vistas);
    println!("{}", json::serializar_bonito(&resultado));
    Ok(())
}

fn responder(fluxo: &mut TcpStream, status: &str, tipo: &str, corpo: &str) {
    let resposta = format!(
        "HTTP/1.1 {status}\r\nContent-Type: {tipo}\r\nContent-Length: {}\r\n\
         Cache-Control: no-store\r\nX-Content-Type-Options: nosniff\r\nConnection: close\r\n\r\n{corpo}",
        corpo.len()
    );
    let _ = fluxo.write_all(resposta.as_bytes());
}

fn atender(mut fluxo: TcpStream) {
    let mut buf = vec![0u8; 1 << 20];
    let lidos = fluxo.read(&mut buf).unwrap_or(0);
    let pedido = String::from_utf8_lossy(&buf[..lidos]).to_string();
    let mut partes = pedido.splitn(2, "\r\n\r\n");
    let cabecalho = partes.next().unwrap_or("");
    let corpo = partes.next().unwrap_or("").to_string();
    let mut linha = cabecalho.split_whitespace();
    let (metodo, caminho) = (linha.next().unwrap_or(""), linha.next().unwrap_or(""));
    let json_tipo = "application/json; charset=utf-8";
    match (metodo, caminho) {
        ("GET", "/") => responder(&mut fluxo, "200 OK", "text/html; charset=utf-8", web::PAGINA),
        ("GET", "/api/health") => responder(
            &mut fluxo,
            "200 OK",
            json_tipo,
            "{\"ok\":true,\"agente\":\"ara683\",\"porta\":6830}",
        ),
        ("GET", "/api/demo") => responder(&mut fluxo, "200 OK", json_tipo, &nucleo::demo()),
        ("GET", "/api/catalogo") => responder(
            &mut fluxo,
            "200 OK",
            json_tipo,
            &json::serializar_bonito(&nucleo::catalogo_valor()),
        ),
        ("POST", "/api/simular") => {
            let resultado = json::parse(&corpo).and_then(|config| nucleo::simular(&config));
            match resultado {
                Ok(relatorio) => responder(
                    &mut fluxo,
                    "200 OK",
                    json_tipo,
                    &json::serializar_bonito(&nucleo::relatorio_valor(&relatorio)),
                ),
                Err(e) => responder(
                    &mut fluxo,
                    "400 Bad Request",
                    json_tipo,
                    &format!("{{\"erro\":{}}}", json::texto(&e)),
                ),
            }
        }
        ("POST", "/api/validar") => {
            let resultado = json::parse(&corpo).and_then(|entrada| {
                let segredo = entrada
                    .get("segredo")
                    .and_then(|v| v.texto())
                    .ok_or("sem \"segredo\"")?
                    .to_string();
                let assinatura = entrada
                    .get("assinatura")
                    .and_then(|v| v.texto())
                    .ok_or("sem \"assinatura\"")?
                    .to_string();
                let payload = match entrada.get("payload") {
                    Some(json::Valor::Texto(s)) => s.clone(),
                    Some(outro) => json::serializar(outro),
                    None => return Err("sem \"payload\"".to_string()),
                };
                let agora = entrada
                    .get("agora")
                    .and_then(|v| v.numero())
                    .map(|n| n as i64)
                    .unwrap_or(nucleo::AGORA_DEMO);
                Ok(nucleo::validar_receptor(
                    &segredo,
                    &assinatura,
                    &payload,
                    agora,
                    300,
                    &[],
                ))
            });
            match resultado {
                Ok(v) => responder(
                    &mut fluxo,
                    "200 OK",
                    json_tipo,
                    &json::serializar_bonito(&v),
                ),
                Err(e) => responder(
                    &mut fluxo,
                    "400 Bad Request",
                    json_tipo,
                    &format!("{{\"erro\":{}}}", json::texto(&e)),
                ),
            }
        }
        _ => responder(
            &mut fluxo,
            "404 Not Found",
            json_tipo,
            "{\"erro\":\"rota não encontrada\"}",
        ),
    }
}

fn servir(porta: u16) -> Result<(), String> {
    let ouvinte = TcpListener::bind(("127.0.0.1", porta))
        .map_err(|e| format!("não abri 127.0.0.1:{porta}: {e}"))?;
    println!("ARA 683 Simulador de Webhooks em http://127.0.0.1:{porta} (Ctrl+C para parar)");
    for fluxo in ouvinte.incoming() {
        if let Ok(fluxo) = fluxo {
            std::thread::spawn(move || atender(fluxo));
        }
    }
    Ok(())
}

fn executar(args: &[String]) -> Result<(), String> {
    let comando = args.first().map(|s| s.as_str()).unwrap_or("--help");
    let resto = &args[1.min(args.len())..];
    match comando {
        "--help" | "-h" | "help" => {
            print!("{AJUDA}");
            Ok(())
        }
        "--version" | "version" | "versao" => {
            println!("ara683 {}", nucleo::VERSAO);
            Ok(())
        }
        "demo" => {
            println!("{}", nucleo::demo());
            Ok(())
        }
        "catalogo" => {
            println!("{}", json::serializar_bonito(&nucleo::catalogo_valor()));
            Ok(())
        }
        "gerar" => gerar(resto),
        "simular" => simular_arquivo(resto.first().ok_or("informe o arquivo .json")?),
        "replay" => replay_arquivo(
            resto.first().ok_or("informe o arquivo .json")?,
            resto.get(1).ok_or("informe o evento para replay")?,
        ),
        "validar" => validar_arquivo(resto.first().ok_or("informe o arquivo .json")?),
        "grafico" => {
            let destino = resto.first().map(|s| s.as_str()).unwrap_or("assets/grafico.svg");
            if let Some(pai) = std::path::Path::new(destino).parent() {
                if !pai.as_os_str().is_empty() {
                    std::fs::create_dir_all(pai).map_err(|e| e.to_string())?;
                }
            }
            std::fs::write(destino, grafico::grafico_svg()).map_err(|e| e.to_string())?;
            println!("gráfico em {destino}");
            Ok(())
        }
        "serve" | "servir" => {
            let porta: u16 = opcao(resto, "--porta")
                .and_then(|p| p.parse().ok())
                .unwrap_or(nucleo::PORTA);
            servir(porta)
        }
        outro => Err(format!("comando desconhecido: {outro}\n\n{AJUDA}")),
    }
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match executar(&args) {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("erro: {e}");
            ExitCode::from(1)
        }
    }
}
