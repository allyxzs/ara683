//! Gráfico SVG determinístico gerado pelo próprio agente: a trajetória
//! dos envelopes da catapulta até a caixa de correio, com o número de
//! tentativas de cada entrega da demo.

use crate::nucleo;

fn escapar(s: &str) -> String {
    s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;")
}

pub fn grafico_svg() -> String {
    let r = nucleo::demo_relatorio();
    let mut trajetorias = String::new();
    let mut rotulos = String::new();
    // Caixa de correio à direita, catapulta à esquerda; cada entrega é
    // um arco cuja altura cresce com as tentativas (retry = arco maior).
    for (i, e) in r.entregas.iter().enumerate() {
        let y_base = 330.0;
        let altura = 60.0 + (e.tentativas.len() as f64) * 42.0 + (i as f64) * 6.0;
        let cor = if e.entregue { "#b3402e" } else { "#5a5148" };
        let tracejado = if e.entregue { "" } else { " stroke-dasharray=\"7 6\"" };
        trajetorias.push_str(&format!(
            "<path d=\"M150 {y_base:.0} Q 400 {:.0} 640 300\" fill=\"none\" stroke=\"{cor}\" \
             stroke-width=\"3\"{tracejado}/>\n",
            y_base - altura
        ));
        let y_rotulo = 118 + i * 30;
        let selo = if e.entregue { "ENTREGUE" } else { "FALHOU" };
        let replay = if e.replay_de.is_some() { " (replay)" } else { "" };
        rotulos.push_str(&format!(
            "<text x=\"40\" y=\"{y_rotulo}\" font-size=\"14\" fill=\"#33291d\">{} · {} tentativa(s) · {selo}{replay}</text>\n",
            escapar(&e.evento),
            e.tentativas.len()
        ));
    }
    format!(
        "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"760\" height=\"470\" \
         viewBox=\"0 0 760 470\" font-family=\"Georgia, serif\">\n\
         <rect width=\"760\" height=\"470\" fill=\"#f3e9d2\"/>\n\
         <text x=\"40\" y=\"44\" font-size=\"24\" fill=\"#33291d\">ARA 683 — Simulador de Webhooks</text>\n\
         <text x=\"40\" y=\"70\" font-size=\"15\" fill=\"#6d5c43\">demo local: {} entregas · {} entregues · \
         {} falhada · {} tentativas · {} replay · {}s de relógio simulado</text>\n\
         {rotulos}\
         <rect x=\"0\" y=\"368\" width=\"760\" height=\"102\" fill=\"#d9c49a\"/>\n\
         {trajetorias}\
         <g stroke=\"#6e4a22\" stroke-width=\"9\" stroke-linecap=\"round\">\n\
         <line x1=\"96\" y1=\"368\" x2=\"150\" y2=\"330\"/><line x1=\"204\" y1=\"368\" x2=\"150\" y2=\"330\"/>\n\
         <line x1=\"150\" y1=\"330\" x2=\"118\" y2=\"282\"/></g>\n\
         <circle cx=\"96\" cy=\"376\" r=\"17\" fill=\"#4a3319\"/><circle cx=\"204\" cy=\"376\" r=\"17\" fill=\"#4a3319\"/>\n\
         <rect x=\"92\" y=\"258\" width=\"54\" height=\"34\" rx=\"4\" fill=\"#fffaf0\" stroke=\"#8a6d3b\" stroke-width=\"3\" transform=\"rotate(-18 119 275)\"/>\n\
         <rect x=\"622\" y=\"252\" width=\"92\" height=\"92\" rx=\"10\" fill=\"#b3402e\" stroke=\"#7c2a1d\" stroke-width=\"4\"/>\n\
         <rect x=\"638\" y=\"276\" width=\"60\" height=\"12\" rx=\"6\" fill=\"#33291d\"/>\n\
         <text x=\"668\" y=\"322\" font-size=\"15\" fill=\"#fff3e0\" text-anchor=\"middle\">CORREIO</text>\n\
         <rect x=\"658\" y=\"344\" width=\"20\" height=\"34\" fill=\"#5d3b18\"/>\n\
         <text x=\"40\" y=\"440\" font-size=\"14\" fill=\"#6d5c43\">arco maior = mais tentativas (retry com backoff) · tracejado = falhou · nada saiu da máquina</text>\n\
         </svg>\n",
        r.entregas.len(),
        r.entregues(),
        r.falhadas(),
        r.total_tentativas(),
        r.replays(),
        r.tempo_simulado_s()
    )
}
