//! Interface-objeto: caixa de correio vermelha de rua com envelopes
//! sendo lançados por uma catapulta pequena de madeira. Papel pautado
//! de caderno de encomendas, selos carimbados ENTREGUE/FALHOU.

pub const PAGINA: &str = r##"<!DOCTYPE html>
<html lang="pt-BR"><head><meta charset="utf-8">
<meta name="viewport" content="width=device-width,initial-scale=1">
<title>ARA 683 — Simulador de Webhooks</title>
<style>
*{box-sizing:border-box}body{margin:0;font-family:Georgia,'Times New Roman',serif;color:#33291d;
background:repeating-linear-gradient(0deg,#f3e9d2 0 30px,#e9dab8 30px 31px);min-height:100vh}
header{text-align:center;padding:18px 10px 0}h1{margin:0;font-size:32px;letter-spacing:1px}
.sub{color:#6d5c43;margin:4px 0 0;font-style:italic}
.cena{position:relative;max-width:1040px;height:330px;margin:6px auto 0;overflow:hidden}
.chao{position:absolute;left:0;right:0;bottom:0;height:64px;background:#d9c49a;border-top:4px solid #b99b63}
.catapulta{position:absolute;left:5%;bottom:44px;width:190px;height:170px}
.braco{position:absolute;left:82px;bottom:52px;width:14px;height:128px;background:#6e4a22;border-radius:7px;
transform-origin:50% 100%;transform:rotate(38deg);transition:transform .18s}
.braco.lancou{transform:rotate(-34deg)}
.concha{position:absolute;left:56px;top:-16px;width:64px;height:26px;border:5px solid #4a3319;border-top:0;
border-radius:0 0 34px 34px}
.base{position:absolute;left:8px;bottom:26px;width:174px;height:16px;background:#8a5a2b;border-radius:6px}
.perna{position:absolute;bottom:0;width:13px;height:64px;background:#6e4a22;border-radius:6px}
.roda{position:absolute;bottom:-6px;width:40px;height:40px;border-radius:50%;background:#4a3319;
border:6px solid #8a5a2b}
.caixa{position:absolute;right:6%;bottom:56px;width:150px;height:150px;background:#b3402e;
border:5px solid #7c2a1d;border-radius:16px 16px 8px 8px;color:#fff3e0;text-align:center;
box-shadow:6px 8px 0 #0002}
.caixa .boca{margin:26px auto 8px;width:96px;height:18px;background:#33291d;border-radius:9px}
.caixa b{letter-spacing:3px;font-size:19px}
.caixa .placar{font-size:14px;margin-top:6px}
.poste{position:absolute;right:calc(6% + 62px);bottom:0;width:26px;height:58px;background:#5d3b18}
.envelope{position:absolute;width:58px;height:38px;background:#fffaf0;border:3px solid #8a6d3b;border-radius:4px;
opacity:0;pointer-events:none}
.envelope:before{content:"";position:absolute;inset:0;background:
linear-gradient(to bottom right,transparent 49%,#c9ab72 50%,transparent 51%),
linear-gradient(to bottom left,transparent 49%,#c9ab72 50%,transparent 51%)}
.envelope.voando{animation:voa 1.15s ease-in-out}
@keyframes voa{0%{left:11%;bottom:218px;opacity:0;transform:rotate(-24deg)}
12%{opacity:1}52%{left:48%;bottom:300px;transform:rotate(6deg)}
100%{left:calc(94% - 150px);bottom:222px;opacity:0;transform:rotate(28deg)}}
main{max-width:1040px;margin:0 auto;padding:8px 14px 38px;display:grid;grid-template-columns:1.15fr .85fr;gap:16px}
@media(max-width:760px){main{grid-template-columns:1fr}}
.ficha{background:#fffaf0;border:2px solid #8a6d3b;border-radius:4px;padding:16px;box-shadow:5px 5px 0 #8a6d3b44}
.ficha h2{margin:0 0 10px;font-size:18px;text-transform:uppercase;letter-spacing:1px}
.carta{border:2px dashed #c9ab72;border-radius:4px;padding:10px 12px;margin:0 0 10px;background:#fffdf6;position:relative}
.carta .meta{color:#6d5c43;font-size:13px}
.selo{position:absolute;right:10px;top:8px;border:3px double currentColor;border-radius:4px;padding:1px 8px;
font-weight:bold;letter-spacing:1px;transform:rotate(4deg);font-size:13px}
.selo.ok{color:#2e6b34}.selo.falhou{color:#b3402e}
code{font-family:'Courier New',monospace;font-size:12px;word-break:break-all}
label{display:block;font-size:14px;margin:10px 0 3px}
select,input,textarea{width:100%;font:inherit;font-size:14px;border:2px solid #8a6d3b;border-radius:4px;
background:#fff;padding:8px}
textarea{min-height:150px;font-family:'Courier New',monospace;font-size:12px}
button{background:#b3402e;color:#fff3e0;border:3px solid #7c2a1d;border-radius:8px;padding:10px 16px;
font:inherit;font-weight:bold;cursor:pointer;box-shadow:0 4px 0 #7c2a1d}
button:active{transform:translateY(3px);box-shadow:0 1px 0 #7c2a1d}
button.secundario{background:#fffaf0;color:#7c2a1d}
.nota{font-size:13px;color:#6d5c43;font-style:italic}
.linha{display:flex;gap:10px;flex-wrap:wrap;margin-top:12px}
</style></head><body>
<header><h1>📮 Simulador de Webhooks</h1>
<p class="sub">ARA 683 · webhooks de mentira para testar sem esperar o real — 127.0.0.1:6830, nada sai da máquina</p></header>
<section class="cena" aria-label="Catapulta lançando envelopes na caixa de correio">
<div class="chao"></div>
<div class="catapulta" aria-hidden="true">
<div class="braco" id="braco"><div class="concha"></div></div>
<div class="base"></div>
<div class="perna" style="left:26px;transform:rotate(16deg)"></div>
<div class="perna" style="right:26px;transform:rotate(-16deg)"></div>
<div class="roda" style="left:2px"></div><div class="roda" style="right:2px"></div>
</div>
<div class="envelope" id="envelope" aria-hidden="true"></div>
<div class="poste"></div>
<div class="caixa"><div class="boca"></div><b>CORREIO</b>
<div class="placar" id="placar">carregando a demo…</div></div>
</section>
<main>
<section class="ficha"><h2>Envelopes lançados</h2>
<p class="nota">Cada envelope é uma entrega simulada, assinada com HMAC-SHA256.
Retry com backoff (0s, 5s, 30s, 120s) quando o receptor finge 408/429/5xx;
4xx permanente não repete.</p>
<div id="entregas"></div></section>
<section class="ficha"><h2>Carregar a catapulta</h2>
<label for="evento">Evento</label>
<select id="evento">
<option>pagamento.aprovado</option><option>pagamento.recusado</option>
<option>pedido.criado</option><option>pedido.enviado</option>
<option>cadastro.criado</option><option>assinatura.renovada</option>
<option>assinatura.cancelada</option></select>
<label for="respostas">Respostas fingidas do receptor (status, separados por vírgula)</label>
<input id="respostas" value="500, 200">
<label for="segredo">Segredo de assinatura (fica só aqui, sai mascarado)</label>
<input id="segredo" value="whsec_demo_683">
<label for="destino">Destino conferido no papel (nunca contatado)</label>
<input id="destino" value="http://127.0.0.1:9000/webhooks">
<div class="linha">
<button id="lancar">Lançar envelope</button>
<button id="replay" class="secundario">Replay do último</button>
<button id="demo" class="secundario">Demo completa</button>
</div>
<p class="nota" id="aviso"></p>
<h2 style="margin-top:18px">Configuração (JSON)</h2>
<textarea id="config" aria-label="Configuração JSON da simulação"></textarea>
<div class="linha"><button id="simular" class="secundario">Simular esta configuração</button></div>
</section>
</main>
<script>
const esc=s=>String(s).replace(/[&<>"']/g,c=>({'&':'&amp;','<':'&lt;','>':'&gt;','"':'&quot;',"'":'&#39;'}[c]));
let ultimo=null;
function mostrar(d){
  const p=d.placar;
  document.getElementById('placar').textContent=
    p.entregues+' entregues · '+p.falhadas+' falhada(s) · '+p.tentativas+' tentativas';
  document.getElementById('entregas').innerHTML=d.entregas.map(e=>
   '<article class="carta"><span class="selo '+(e.entregue?'ok':'falhou')+'">'+
   (e.entregue?'ENTREGUE':'FALHOU')+'</span><b>'+esc(e.evento)+'</b>'+
   (e.replay_de?' <span class="meta">(replay de '+esc(e.replay_de)+')</span>':'')+
   '<div class="meta">'+esc(e.entrega_id)+' · '+esc(e.motivo_fim)+'</div>'+
   '<div class="meta">tentativas: '+e.tentativas.map(t=>'#'+t.numero+' → '+t.status+
     ' (t+'+t.relogio_s+'s)').join(' · ')+'</div>'+
   '<div class="meta">assinatura <code>'+esc(e.assinatura)+'</code></div>'+
   '<div class="meta">payload <code>'+esc(JSON.stringify(e.payload))+'</code></div></article>'
  ).join('');
  document.getElementById('aviso').textContent=
    'Destino '+d.destino+(d.destino_local?' (local)':' (não local)')+
    ' · segredo '+d.segredo+' · '+d.aviso+
    (d.avisos_destino.length?' · '+d.avisos_destino.join(' · '):'');
}
function animar(){
  const braco=document.getElementById('braco'),env=document.getElementById('envelope');
  braco.classList.remove('lancou');env.classList.remove('voando');
  void braco.offsetWidth;
  braco.classList.add('lancou');env.classList.add('voando');
  setTimeout(()=>braco.classList.remove('lancou'),450);
}
async function simular(config){
  animar();
  const r=await fetch('/api/simular',{method:'POST',
    headers:{'Content-Type':'application/json'},body:JSON.stringify(config)});
  const d=await r.json();
  if(d.erro){document.getElementById('aviso').textContent='⚠️ '+d.erro;return;}
  ultimo=config;mostrar(d);
}
function configDoFormulario(comReplay){
  const respostas=document.getElementById('respostas').value.split(',')
    .map(s=>parseInt(s.trim(),10)).filter(n=>!isNaN(n));
  return {segredo:document.getElementById('segredo').value,
    destino:document.getElementById('destino').value,
    eventos:[{evento:document.getElementById('evento').value,id:'evt_ui_001',
      respostas:respostas.length?respostas:[200],replay:!!comReplay,
      replay_respostas:[200]}]};
}
document.getElementById('lancar').onclick=()=>simular(configDoFormulario(false));
document.getElementById('replay').onclick=()=>simular(configDoFormulario(true));
document.getElementById('simular').onclick=()=>{
  try{simular(JSON.parse(document.getElementById('config').value));}
  catch(e){document.getElementById('aviso').textContent='⚠️ JSON inválido: '+e.message;}
};
document.getElementById('demo').onclick=async()=>{
  animar();
  const d=await (await fetch('/api/demo')).json();mostrar(d);
};
fetch('/api/demo').then(r=>r.json()).then(d=>{
  mostrar(d);
  document.getElementById('config').value=JSON.stringify({
    segredo:'whsec_demo_683',destino:'http://127.0.0.1:9000/webhooks',
    eventos:[{evento:'pedido.criado',id:'evt_002',respostas:[500,200]},
             {evento:'pagamento.aprovado',id:'evt_001',respostas:[200],replay:true}]
  },null,2);
});
</script></body></html>
"##;
