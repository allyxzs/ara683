#!/usr/bin/env python3
"""Gera assets/print.png e assets/demo.gif (820x460) com PIL.

Cena: catapulta pequena de madeira lançando envelopes em arco até a
caixa de correio vermelha. Dados reais da demo (7 entregas, 6
entregues, 1 falhada, 12 tentativas, 1 replay).
"""
import math
import os

from PIL import Image, ImageDraw, ImageFont

RAIZ = os.path.join(os.path.dirname(__file__), "..")
L, A = 820, 460

PAPEL = (243, 233, 210)
LINHA = (233, 218, 184)
TINTA = (51, 41, 29)
MARROM = (109, 92, 67)
MADEIRA = (110, 74, 34)
MADEIRA_CLARA = (138, 90, 43)
ESCURO = (74, 51, 25)
VERMELHO = (179, 64, 46)
VERMELHO_ESCURO = (124, 42, 29)
CREME = (255, 243, 224)
ENVELOPE = (255, 250, 240)
BORDA_ENV = (138, 109, 59)
CHAO = (217, 196, 154)

# (evento, tentativas, entregue) — placar real da demo
ENTREGAS = [
    ("pagamento.aprovado", 1, True),
    ("pedido.criado", 2, True),
    ("cadastro.criado", 1, True),
    ("pagamento.recusado", 2, True),
    ("pedido.enviado", 4, False),
    ("assinatura.renovada", 1, True),
    ("assinatura.renovada (replay)", 1, True),
]


def fonte(tamanho, negrito=False):
    nomes = ["DejaVuSerif-Bold.ttf" if negrito else "DejaVuSerif.ttf",
             "DejaVuSans-Bold.ttf" if negrito else "DejaVuSans.ttf"]
    for nome in nomes:
        caminho = "/usr/share/fonts/truetype/dejavu/" + nome
        if os.path.exists(caminho):
            return ImageFont.truetype(caminho, tamanho)
    return ImageFont.load_default()


def envelope(dr, cx, cy, angulo=0, escala=1.0):
    w, h = int(58 * escala), int(38 * escala)
    img = Image.new("RGBA", (w + 8, h + 8), (0, 0, 0, 0))
    d = ImageDraw.Draw(img)
    d.rounded_rectangle([4, 4, w + 3, h + 3], 4, fill=ENVELOPE, outline=BORDA_ENV, width=3)
    d.line([(4, 4), (w // 2 + 4, h // 2 + 6), (w + 3, 4)], fill=(201, 171, 114), width=3)
    img = img.rotate(angulo, expand=True, resample=Image.BICUBIC)
    return img, (int(cx - img.width / 2), int(cy - img.height / 2))


def cena(t):
    """t em 0..1: envelope voando da catapulta até a caixa."""
    img = Image.new("RGB", (L, A), PAPEL)
    dr = ImageDraw.Draw(img)
    for y in range(0, A, 31):
        dr.line([(0, y), (L, y)], fill=LINHA, width=2)
    dr.text((28, 18), "ARA 683 — Simulador de Webhooks", font=fonte(27, True), fill=TINTA)
    dr.text((28, 54), "webhooks de mentira para testar sem esperar o real",
            font=fonte(15), fill=MARROM)
    # lista de entregas (caderno de encomendas)
    y = 90
    for evento, tentativas, entregue in ENTREGAS:
        dr.text((28, y), evento, font=fonte(14), fill=TINTA)
        dr.text((300, y), f"{tentativas} tentativa(s)", font=fonte(13), fill=MARROM)
        selo = "ENTREGUE" if entregue else "FALHOU"
        cor = (46, 107, 52) if entregue else VERMELHO
        dr.rounded_rectangle([428, y - 2, 428 + 96, y + 20], 4, outline=cor, width=2)
        dr.text((476, y), selo, font=fonte(12, True), fill=cor, anchor="ma")
        y += 25
    # chão
    dr.rectangle([0, 392, L, A], fill=CHAO)
    dr.line([(0, 392), (L, 392)], fill=(185, 155, 99), width=4)
    # trajetória tracejada
    p0, p1, p2 = (150, 316), (430, 150), (660, 268)
    for i in range(0, 41, 2):
        tt = i / 40
        x = (1 - tt) ** 2 * p0[0] + 2 * (1 - tt) * tt * p1[0] + tt ** 2 * p2[0]
        yy = (1 - tt) ** 2 * p0[1] + 2 * (1 - tt) * tt * p1[1] + tt ** 2 * p2[1]
        dr.ellipse([x - 3, yy - 3, x + 3, yy + 3], fill=VERMELHO)
    # catapulta
    dr.line([(92, 392), (150, 344)], fill=MADEIRA, width=11)
    dr.line([(208, 392), (150, 344)], fill=MADEIRA, width=11)
    angulo_braco = -38 + 72 * min(1.0, t * 3)  # braço dispara no começo
    rad = math.radians(angulo_braco)
    topo = (150 + 72 * math.sin(rad), 344 - 72 * math.cos(rad))
    dr.line([(150, 344), topo], fill=MADEIRA, width=11)
    dr.arc([topo[0] - 24, topo[1] - 6, topo[0] + 24, topo[1] + 24], 0, 180,
           fill=ESCURO, width=5)
    dr.rounded_rectangle([66, 364, 234, 378], 6, fill=MADEIRA_CLARA)
    for cx in (84, 216):
        dr.ellipse([cx - 17, 378, cx + 17, 412], fill=ESCURO, outline=MADEIRA_CLARA, width=5)
    # caixa de correio
    dr.rectangle([688, 348, 712, 392], fill=(93, 59, 24))
    dr.rounded_rectangle([622, 216, 778, 356], 16, fill=VERMELHO, outline=VERMELHO_ESCURO, width=5)
    dr.rounded_rectangle([652, 248, 748, 266], 9, fill=TINTA)
    dr.text((700, 282), "CORREIO", font=fonte(21, True), fill=CREME, anchor="ma")
    dr.text((700, 312), "6 entregues · 1 falhou", font=fonte(12), fill=CREME, anchor="ma")
    # envelope voando
    if 0 < t < 1:
        x = (1 - t) ** 2 * p0[0] + 2 * (1 - t) * t * p1[0] + t ** 2 * p2[0]
        yy = (1 - t) ** 2 * p0[1] + 2 * (1 - t) * t * p1[1] + t ** 2 * p2[1]
        env, pos = envelope(dr, x, yy, angulo=24 - 48 * t)
        img.paste(env, pos, env)
    dr.text((28, 424), "127.0.0.1:6830 · HMAC-SHA256 local · nada sai da máquina",
            font=fonte(14), fill=MARROM)
    return img


def main():
    os.makedirs(os.path.join(RAIZ, "assets"), exist_ok=True)
    cena(0.78).save(os.path.join(RAIZ, "assets", "print.png"))
    quadros = [cena(i / 11) for i in range(12)]
    quadros[0].save(os.path.join(RAIZ, "assets", "demo.gif"), save_all=True,
                    append_images=quadros[1:], duration=150, loop=0)
    print("print.png e demo.gif gerados (820x460, 12 quadros)")


if __name__ == "__main__":
    main()
