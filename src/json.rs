//! JSON mínimo (só stdlib): parser completo (objetos, listas, textos,
//! números, booleanos, null) e serialização canônica determinística
//! (chaves ordenadas), que é a base da assinatura HMAC.

use std::collections::BTreeMap;

#[derive(Debug, Clone, PartialEq)]
pub enum Valor {
    Texto(String),
    Numero(f64),
    Bool(bool),
    Nulo,
    Lista(Vec<Valor>),
    Objeto(BTreeMap<String, Valor>),
}

impl Valor {
    pub fn get(&self, chave: &str) -> Option<&Valor> {
        match self {
            Valor::Objeto(m) => m.get(chave),
            _ => None,
        }
    }
    pub fn texto(&self) -> Option<&str> {
        match self {
            Valor::Texto(s) => Some(s),
            _ => None,
        }
    }
    pub fn numero(&self) -> Option<f64> {
        match self {
            Valor::Numero(n) => Some(*n),
            _ => None,
        }
    }
    pub fn lista(&self) -> Option<&Vec<Valor>> {
        match self {
            Valor::Lista(l) => Some(l),
            _ => None,
        }
    }
    pub fn objeto(&self) -> Option<&BTreeMap<String, Valor>> {
        match self {
            Valor::Objeto(m) => Some(m),
            _ => None,
        }
    }
    pub fn verdade(&self) -> bool {
        matches!(self, Valor::Bool(true))
    }
}

pub fn escapar(s: &str) -> String {
    let mut out = String::with_capacity(s.len() + 2);
    for c in s.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if (c as u32) < 0x20 => out.push_str(&format!("\\u{:04x}", c as u32)),
            c => out.push(c),
        }
    }
    out
}

pub fn texto(s: &str) -> String {
    format!("\"{}\"", escapar(s))
}

fn numero_str(n: f64) -> String {
    if n.fract() == 0.0 && n.abs() < 9.0e15 {
        format!("{}", n as i64)
    } else {
        format!("{n}")
    }
}

/// Serialização canônica: sem espaços, chaves em ordem alfabética.
/// Dois payloads iguais geram exatamente os mesmos bytes — é isso que
/// a assinatura HMAC assina.
pub fn serializar(v: &Valor) -> String {
    match v {
        Valor::Texto(s) => texto(s),
        Valor::Numero(n) => numero_str(*n),
        Valor::Bool(b) => b.to_string(),
        Valor::Nulo => "null".to_string(),
        Valor::Lista(l) => {
            let itens: Vec<String> = l.iter().map(serializar).collect();
            format!("[{}]", itens.join(","))
        }
        Valor::Objeto(m) => {
            let itens: Vec<String> = m
                .iter()
                .map(|(k, val)| format!("{}:{}", texto(k), serializar(val)))
                .collect();
            format!("{{{}}}", itens.join(","))
        }
    }
}

/// Serialização legível (2 espaços), para a saída da CLI/API.
pub fn serializar_bonito(v: &Valor) -> String {
    fn rec(v: &Valor, nivel: usize, out: &mut String) {
        let recuo = "  ".repeat(nivel);
        let recuo2 = "  ".repeat(nivel + 1);
        match v {
            Valor::Lista(l) if !l.is_empty() => {
                out.push_str("[\n");
                for (i, item) in l.iter().enumerate() {
                    out.push_str(&recuo2);
                    rec(item, nivel + 1, out);
                    if i + 1 < l.len() {
                        out.push(',');
                    }
                    out.push('\n');
                }
                out.push_str(&recuo);
                out.push(']');
            }
            Valor::Objeto(m) if !m.is_empty() => {
                out.push_str("{\n");
                let total = m.len();
                for (i, (k, val)) in m.iter().enumerate() {
                    out.push_str(&recuo2);
                    out.push_str(&texto(k));
                    out.push_str(": ");
                    rec(val, nivel + 1, out);
                    if i + 1 < total {
                        out.push(',');
                    }
                    out.push('\n');
                }
                out.push_str(&recuo);
                out.push('}');
            }
            outro => out.push_str(&serializar(outro)),
        }
    }
    let mut out = String::new();
    rec(v, 0, &mut out);
    out
}

struct Parser {
    chars: Vec<char>,
    i: usize,
}

impl Parser {
    fn pular(&mut self) {
        while self.i < self.chars.len() && self.chars[self.i].is_whitespace() {
            self.i += 1;
        }
    }
    fn espiar(&self) -> Option<char> {
        self.chars.get(self.i).copied()
    }
    fn esperar(&mut self, c: char) -> Result<(), String> {
        self.pular();
        if self.espiar() == Some(c) {
            self.i += 1;
            Ok(())
        } else {
            Err(format!("esperado '{c}' na posição {}", self.i))
        }
    }
    fn ler_texto(&mut self) -> Result<String, String> {
        self.esperar('"')?;
        let mut s = String::new();
        while self.i < self.chars.len() {
            match self.chars[self.i] {
                '"' => {
                    self.i += 1;
                    return Ok(s);
                }
                '\\' => {
                    self.i += 1;
                    let e = self.espiar().ok_or("escape incompleto")?;
                    match e {
                        'n' => s.push('\n'),
                        't' => s.push('\t'),
                        'r' => s.push('\r'),
                        'b' => s.push('\u{0008}'),
                        'f' => s.push('\u{000c}'),
                        'u' => {
                            let hex: String =
                                self.chars.iter().skip(self.i + 1).take(4).collect();
                            let n = u32::from_str_radix(&hex, 16)
                                .map_err(|_| "escape \\u inválido".to_string())?;
                            s.push(char::from_u32(n).unwrap_or('�'));
                            self.i += 4;
                        }
                        outro => s.push(outro),
                    }
                    self.i += 1;
                }
                c => {
                    s.push(c);
                    self.i += 1;
                }
            }
        }
        Err("texto não fechado".to_string())
    }
    fn valor(&mut self) -> Result<Valor, String> {
        self.pular();
        match self.espiar().ok_or("fim inesperado do JSON")? {
            '{' => {
                self.i += 1;
                let mut mapa = BTreeMap::new();
                self.pular();
                if self.espiar() == Some('}') {
                    self.i += 1;
                    return Ok(Valor::Objeto(mapa));
                }
                loop {
                    let chave = self.ler_texto()?;
                    self.esperar(':')?;
                    let v = self.valor()?;
                    mapa.insert(chave, v);
                    self.pular();
                    match self.espiar() {
                        Some(',') => self.i += 1,
                        Some('}') => {
                            self.i += 1;
                            return Ok(Valor::Objeto(mapa));
                        }
                        _ => return Err(format!("esperado ',' ou '}}' na posição {}", self.i)),
                    }
                }
            }
            '[' => {
                self.i += 1;
                let mut lista = Vec::new();
                self.pular();
                if self.espiar() == Some(']') {
                    self.i += 1;
                    return Ok(Valor::Lista(lista));
                }
                loop {
                    lista.push(self.valor()?);
                    self.pular();
                    match self.espiar() {
                        Some(',') => self.i += 1,
                        Some(']') => {
                            self.i += 1;
                            return Ok(Valor::Lista(lista));
                        }
                        _ => return Err(format!("esperado ',' ou ']' na posição {}", self.i)),
                    }
                }
            }
            '"' => Ok(Valor::Texto(self.ler_texto()?)),
            c => {
                let inicio = self.i;
                while self.i < self.chars.len()
                    && !matches!(self.chars[self.i], ',' | '}' | ']')
                    && !self.chars[self.i].is_whitespace()
                {
                    self.i += 1;
                }
                let bruto: String = self.chars[inicio..self.i].iter().collect();
                match bruto.as_str() {
                    "true" => Ok(Valor::Bool(true)),
                    "false" => Ok(Valor::Bool(false)),
                    "null" => Ok(Valor::Nulo),
                    _ => bruto
                        .parse::<f64>()
                        .map(Valor::Numero)
                        .map_err(|_| format!("valor inválido: {bruto} (começa com {c:?})")),
                }
            }
        }
    }
}

pub fn parse(entrada: &str) -> Result<Valor, String> {
    let mut p = Parser {
        chars: entrada.chars().collect(),
        i: 0,
    };
    let v = p.valor()?;
    p.pular();
    if p.i < p.chars.len() {
        return Err(format!("sobrou conteúdo depois do JSON na posição {}", p.i));
    }
    Ok(v)
}
