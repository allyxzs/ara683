use ara683::{grafico, json, nucleo};

#[test]
fn sha256_vetor_conhecido() {
    // Vetor clássico FIPS 180-4: SHA-256("abc").
    assert_eq!(
        nucleo::hex(&nucleo::sha256(b"abc")),
        "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
    );
    assert_eq!(
        nucleo::hex(&nucleo::sha256(b"")),
        "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855"
    );
}

#[test]
fn hmac_vetor_conhecido() {
    // Vetor conhecido: chave "key", mensagem da raposa.
    assert_eq!(
        nucleo::hmac_sha256_hex(b"key", b"The quick brown fox jumps over the lazy dog"),
        "f7bc83f430538424b13298e6aa6fb143ef4d59a14946175997479dbc2d1a3cd8"
    );
}

#[test]
fn assinatura_confere_e_adulteracao_falha() {
    let payload = nucleo::gerar_payload("pagamento.aprovado", "evt_1", nucleo::CRIADO_EM_DEMO, None)
        .unwrap();
    let cab = nucleo::assinar("whsec_teste", 123456, &payload);
    assert!(cab.starts_with("t=123456,v1="));
    assert_eq!(
        nucleo::conferir_assinatura("whsec_teste", &cab, &payload).unwrap(),
        123456
    );
    let adulterado = payload.replace("14990", "1");
    assert!(nucleo::conferir_assinatura("whsec_teste", &cab, &adulterado).is_err());
    assert!(nucleo::conferir_assinatura("segredo_errado", &cab, &payload).is_err());
}

#[test]
fn catalogo_e_payload_deterministico() {
    assert_eq!(nucleo::CATALOGO.len(), 7);
    let a = nucleo::gerar_payload("pedido.criado", "evt_9", nucleo::CRIADO_EM_DEMO, None).unwrap();
    let b = nucleo::gerar_payload("pedido.criado", "evt_9", nucleo::CRIADO_EM_DEMO, None).unwrap();
    assert_eq!(a, b);
    assert!(a.contains("\"chave_idempotencia\":\"idem-evt_9\""), "{a}");
    assert!(a.contains("\"total_centavos\":23780"), "{a}");
    assert!(nucleo::gerar_payload("evento.inventado", "x", "agora", None).is_err());
    assert!(nucleo::gerar_payload("pedido.criado", "  ", "agora", None).is_err());
}

#[test]
fn demo_placar_conferido() {
    let r = nucleo::demo_relatorio();
    assert_eq!(r.entregas.len(), 7); // 6 eventos + 1 replay
    assert_eq!(r.entregues(), 6);
    assert_eq!(r.falhadas(), 1);
    assert_eq!(r.total_tentativas(), 12);
    assert_eq!(r.replays(), 1);
    assert!(r.destino.local);
    let d = nucleo::demo();
    assert!(d.contains("\"simulacao_local\": true"), "{d}");
    assert!(!d.contains("whsec_demo_683_nao_usar"), "segredo vazou: {d}");
    assert!(d.contains("••••"), "{d}");
}

#[test]
fn retry_backoff_e_relogio_simulado() {
    let config = json::parse(
        r#"{"segredo":"s","eventos":[{"evento":"pedido.criado","id":"e1","respostas":[500,500,200]}]}"#,
    )
    .unwrap();
    let r = nucleo::simular(&config).unwrap();
    let e = &r.entregas[0];
    assert!(e.entregue);
    assert_eq!(e.tentativas.len(), 3);
    let esperas: Vec<i64> = e.tentativas.iter().map(|t| t.espera_antes_s).collect();
    assert_eq!(esperas, vec![0, 5, 30]);
    assert_eq!(e.tentativas[2].relogio_s, 35);
}

#[test]
fn erro_permanente_nao_repete_e_5xx_esgota() {
    let config = json::parse(
        r#"{"segredo":"s","eventos":[
          {"evento":"cadastro.criado","id":"e1","respostas":[400,200]},
          {"evento":"pedido.enviado","id":"e2","respostas":[503]}
        ]}"#,
    )
    .unwrap();
    let r = nucleo::simular(&config).unwrap();
    assert!(!r.entregas[0].entregue);
    assert_eq!(r.entregas[0].tentativas.len(), 1);
    assert!(r.entregas[0].motivo_fim.contains("permanente"));
    assert!(!r.entregas[1].entregue);
    assert_eq!(r.entregas[1].tentativas.len(), nucleo::MAX_TENTATIVAS);
}

#[test]
fn replay_mesmo_payload_nova_assinatura() {
    let r = nucleo::demo_relatorio();
    let original = r.entregas.iter().find(|e| e.evento == "assinatura.renovada" && e.replay_de.is_none()).unwrap();
    let replay = r.entregas.iter().find(|e| e.replay_de.is_some()).unwrap();
    assert_eq!(replay.payload, original.payload);
    assert_ne!(replay.assinatura, original.assinatura);
    assert_eq!(replay.replay_de.as_deref(), Some(original.entrega_id.as_str()));
}

#[test]
fn validar_receptor_aceita_e_recusa() {
    let payload = nucleo::gerar_payload("pagamento.aprovado", "evt_7", nucleo::CRIADO_EM_DEMO, None)
        .unwrap();
    let cab = nucleo::assinar("whsec_x", nucleo::AGORA_DEMO, &payload);
    let ok = nucleo::validar_receptor("whsec_x", &cab, &payload, nucleo::AGORA_DEMO + 60, 300, &[]);
    assert!(ok.get("aceitar").unwrap().verdade(), "{}", json::serializar(&ok));
    // Carimbo velho demais: anti-replay recusa.
    let velho = nucleo::validar_receptor(
        "whsec_x",
        &cab,
        &payload,
        nucleo::AGORA_DEMO + 3600,
        300,
        &[],
    );
    assert!(!velho.get("aceitar").unwrap().verdade());
    // Chave já vista: idempotência recusa (responder 200 e ignorar).
    let dup = nucleo::validar_receptor(
        "whsec_x",
        &cab,
        &payload,
        nucleo::AGORA_DEMO,
        300,
        &["idem-evt_7".to_string()],
    );
    assert!(!dup.get("aceitar").unwrap().verdade());
    assert!(json::serializar(&dup).contains("já processada"));
}

#[test]
fn destino_validacao() {
    assert!(nucleo::validar_destino("http://127.0.0.1:9000/webhooks").unwrap().local);
    let externo = nucleo::validar_destino("https://exemplo.com/hook").unwrap();
    assert!(!externo.local);
    assert!(!externo.avisos.is_empty());
    assert!(nucleo::validar_destino("ftp://127.0.0.1/x").is_err());
    assert!(nucleo::validar_destino("http://user:senha@127.0.0.1/x").is_err());
    assert!(nucleo::validar_destino("127.0.0.1:9000").is_err());
}

#[test]
fn json_aninhado_e_canonico() {
    let v = json::parse(r#"{"b":[1,{"z":true,"a":null}],"a":"oi \"mundo\""}"#).unwrap();
    assert_eq!(json::serializar(&v), r#"{"a":"oi \"mundo\"","b":[1,{"a":null,"z":true}]}"#);
    assert!(json::parse("{quebrado").is_err());
    assert!(json::parse("{} sobra").is_err());
}

#[test]
fn grafico_deterministico_com_placar() {
    let g = grafico::grafico_svg();
    assert_eq!(g, grafico::grafico_svg());
    assert!(g.contains("7 entregas"), "{g}");
    assert!(g.contains("12 tentativas"), "{g}");
    assert!(g.contains("CORREIO"), "{g}");
}

#[test]
fn config_invalida_erro_claro() {
    assert!(nucleo::simular(&json::parse(r#"{"eventos":[]}"#).unwrap()).is_err());
    assert!(nucleo::simular(&json::parse(r#"{"segredo":"s","eventos":[]}"#).unwrap()).is_err());
    let status_ruim = json::parse(
        r#"{"segredo":"s","eventos":[{"evento":"pedido.criado","respostas":[999]}]}"#,
    )
    .unwrap();
    assert!(nucleo::simular(&status_ruim).is_err());
}

#[test]
fn mascarar_segredo() {
    assert_eq!(nucleo::mascarar_segredo("whsec_abcdef1234"), "••••1234");
    assert_eq!(nucleo::mascarar_segredo("abc"), "••••");
}
