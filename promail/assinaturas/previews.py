#!/usr/bin/env python3
"""Gera as imagens da galeria de modelos de assinatura (crates/ui-egui/src/look/signature/preview-*.png).

Os modelos são desenhados na cor-chave (magenta, PREVIEW_KEY) e a janela troca-a pela cor escolhida
ao mostrá-los. Passos: o teste `dump_signature_templates` escreve o HTML de cada modelo; o Chrome
sem janela tira uma captura; recorta-se o espaço em branco à volta.

Uso (na raiz do repositório):  python3 promail/assinaturas/previews.py
Precisa de: cargo (com CARGO_HOME/RUSTUP_HOME no ambiente), google-chrome ou chromium, Pillow.
"""
import os
import shutil
import subprocess
import sys
import tempfile

from PIL import Image, ImageChops

RAIZ = os.path.abspath(os.path.join(os.path.dirname(__file__), "..", ".."))
DESTINO = os.path.join(RAIZ, "crates", "ui-egui", "src", "look", "signature")
MARGEM = 6


def chrome():
    for nome in ("google-chrome", "chromium", "chromium-browser"):
        caminho = shutil.which(nome)
        if caminho:
            return caminho
    sys.exit("Falta o Chrome ou o Chromium")


def recortar(caminho, destino):
    img = Image.open(caminho).convert("RGB")
    fundo = Image.new("RGB", img.size, (255, 255, 255))
    caixa = ImageChops.difference(img, fundo).point(lambda v: 255 if v > 6 else 0).getbbox()
    if not caixa:
        sys.exit(f"{caminho}: em branco")
    l, t, r, b = caixa
    img = img.crop((max(l - MARGEM, 0), max(t - MARGEM, 0), min(r + MARGEM, img.width), min(b + MARGEM, img.height)))
    img.save(destino, optimize=True)
    return img.size


def main():
    tmp = tempfile.mkdtemp(prefix="promail-assinaturas-", dir=os.environ.get("TMPDIR"))
    env = dict(os.environ, PROMAIL_TEMPLATES_OUT=tmp)
    subprocess.run(
        ["cargo", "test", "-p", "mailcraft-ui-egui", "--lib", "dump_signature_templates", "--", "--ignored", "--exact",
         "tests::writing::signatures::dump_signature_templates"],
        cwd=RAIZ, env=env, check=True)
    for html in sorted(f for f in os.listdir(tmp) if f.endswith(".html")):
        chave = html.split("-", 1)[1][:-5]
        captura = os.path.join(tmp, chave + ".png")
        subprocess.run(
            [chrome(), "--headless=new", "--no-sandbox", "--disable-gpu", "--hide-scrollbars", "--force-device-scale-factor=1",
             "--window-size=760,520", f"--screenshot={captura}", "file://" + os.path.join(tmp, html)],
            check=True, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
        tamanho = recortar(captura, os.path.join(DESTINO, f"preview-{chave}.png"))
        print(f"preview-{chave}.png {tamanho[0]}x{tamanho[1]}")
    shutil.rmtree(tmp, ignore_errors=True)


if __name__ == "__main__":
    main()
