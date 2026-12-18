#!/usr/bin/env python3
"""The example mailbox in Portuguese, for the README's screenshots only: promail-capturas.yml runs
this on its own copy of the source before it builds. People, companies and addresses are made up
(reserved "example" domains). Every text must be found, so a change to the sample shows here."""
import re
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]


def apply(rel, pairs):
    p = ROOT / rel
    s = p.read_text(encoding="utf-8")
    for old, new in pairs:
        if old not in s:
            sys.exit(f"exemplo: not found in {rel}: {old[:60]!r}")
        s = s.replace(old, new)
    p.write_text(s, encoding="utf-8")


PEOPLE = [
    ("Riley Moreno", "Marta Neto"), ("riley@studio.example", "marta@empresa.example"),
    ("Zoe Park", "Helena Duarte"), ("zoe@studio.example", "helena@empresa.example"),
    ("Sam Okafor", "Carlos Domingos"), ("sam@studio.example", "carlos@empresa.example"),
    ("Ana Lima", "Teresa Kiala"), ("ana@soundlab.example", "teresa@parceiros.example"),
    ("Jun Watanabe", "Paulo Sebastião"), ("jun@studio.example", "paulo@empresa.example"),
    ("Print Shop", "Gráfica Central"), ("orders@printshop.example", "encomendas@grafica.example"),
]

apply("crates/engine/src/sample.rs", [
    ("Community Gallery", "Câmara de Comércio"), ("hello@gallery.example", "geral@camara.example"),
    ("Studio Ops", "Suporte Informático"), ("ops@studio.example", "suporte@empresa.example"),
    ("Studio Lantern", "Direção Comercial"),
    ("Projects/Short film", "Projetos/Contratos"), ('"Projects"', '"Projetos"'),
    ("Re: Storyboard review on Thursday", "Re: Reunião de planeamento na quinta-feira"),
    ("Storyboard review on Thursday", "Reunião de planeamento na quinta-feira"),
    ("Hi Riley,\\n\\nThe animatic is in good shape. Could you bring the revised frames for scenes 4 to 7 on Thursday? I attached the colour key we agreed on so we stay consistent.\\n\\nThanks,\\nZoe",
     "Olá Marta,\\n\\nO plano para o próximo trimestre está quase fechado. Podes trazer na quinta-feira os valores atualizados das quatro filiais? Segue em anexo o relatório de novembro, para partirmos todos dos mesmos números.\\n\\nPontos da reunião:\\n\\n1. Resultados de novembro\\n2. Orçamento do primeiro trimestre\\n3. Novos clientes e contratos a renovar\\n\\nObrigada,\\nHelena"),
    ('("colour-key.png", Attach::Png)', '("relatorio-novembro.xlsx", Attach::Xlsx)'),
    ("Works for me. I'll book the small screening room from 2 pm and set up the projector.\\n\\nSam",
     "Por mim está ótimo. Reservo a sala pequena a partir das 14h e trato do projetor.\\n\\nCarlos"),
    ("Your proof for the festival poster is ready", "A prova do seu catálogo está pronta"),
    ("Hello,\\n\\nThe proof for order 4471 (festival poster, A2, matte) is ready for your approval. Reply to this message with any changes, or with 'approved' and we will start printing tomorrow morning.",
     "Bom dia,\\n\\nA prova da encomenda 4471 (catálogo, A4, mate) está pronta para aprovação. Responda com as alterações, ou com 'aprovado', e começamos a imprimir amanhã de manhã."),
    ("proof-notes.txt", "notas-da-prova.txt"), ("festival-poster-proof.pdf", "prova-catalogo.pdf"),
    ("order-4471.docx", "encomenda-4471.docx"), ("order-4471.xlsx", "encomenda-4471.xlsx"),
    ("Sound mix, version 3", "Proposta de parceria, versão 3"),
    ("Riley,\\n\\nVersion 3 of the mix is up on the shared drive. I lowered the music under the dialogue in the café scene and added the rain ambience you asked for.\\n\\nCan you come and hear it in the lab tomorrow? I sent an invitation.\\n\\nLet me know what you think!\\nAna",
     "Marta,\\n\\nA versão 3 da proposta já está na pasta partilhada. Revi os prazos de entrega e juntei as condições que pediu.\\n\\nPode passar cá amanhã para a vermos juntas? Enviei um convite.\\n\\nDiga-me o que acha!\\nTeresa"),
    ("Open call: winter group show", "Inscrições abertas: fórum empresarial"),
    ("Dear artists,\\n\\nOur winter group show is open for submissions until the end of the month. Paintings, prints, photography and short films are all welcome. Each artist may submit up to three works.\\n\\nSee you at the opening!",
     "Caros associados,\\n\\nEstão abertas até ao fim do mês as inscrições para o fórum empresarial. Cada empresa pode inscrever até três participantes.\\n\\nContamos consigo!"),
    ("Character turnarounds", "Fotografias dos produtos novos"),
    ("Here are the first turnarounds for the fox. Front, side and back are done; the three-quarter view needs another pass.\\n\\nJun",
     "Seguem as primeiras fotografias dos produtos novos. Faltam só duas referências, que envio amanhã.\\n\\nPaulo"),
    ("fox-turnaround.png", "produtos-01.png"),
    ("Render farm maintenance this weekend", "Manutenção dos servidores no fim de semana"),
    ("The render farm will be offline from Saturday 08:00 to Sunday 20:00 for upgrades. Please queue long renders before Friday evening.",
     "Os servidores estarão em manutenção de sábado às 08:00 até domingo às 20:00. Guarde o seu trabalho antes de sexta-feira ao fim do dia."),
    ("Festival poster order", "Encomenda do catálogo"),
    ("Hello,\\n\\nPlease find the print-ready file for the festival poster attached. We need 40 copies in A2.\\n\\nBest,\\nRiley",
     "Bom dia,\\n\\nSegue o ficheiro final do catálogo. Precisamos de 400 exemplares em A4.\\n\\nCumprimentos,\\nMarta"),
    ("Kick-off notes", "Notas da reunião de arranque"),
    ("Notes from the kick-off: running time 8 minutes, hand-painted backgrounds, festival deadline in March.",
     "Notas da reunião de arranque: equipa, calendário e entrega prevista para março."),
    ("Shot list v2", "Contratos a renovar"),
    ("You may have won a camera", "Ganhou um prémio"),
    ("Prize Desk", "Prémios"),
] + PEOPLE)

apply("crates/engine/src/sample/pim.rs", [
    ("Team stand-up", "Ponto da equipa"), ("Studio floor", "Sala 1"), ("Screening room", "Sala pequena"),
    ("Revised frames for scenes 4 to 7, and the colour key.", "Valores das filiais e relatório de novembro."),
    ("Storyboard review", "Reunião de planeamento"),
    ("Café on the corner", "Restaurante da Baía"), ("Lunch with Jun", "Almoço com o Paulo"),
    ("Sound mix playback", "Proposta de parceria"),
    ("Poster to the print shop", "Catálogo para a gráfica"),
    ("Winter group show opening", "Fórum empresarial"), ("Community Gallery", "Câmara de Comércio"),
    ("Edit suite", "Sala 2"), ("Edit session: act two", "Formação da equipa comercial"),
    ("Machine room", "Centro de dados"), ("Render farm maintenance", "Manutenção dos servidores"),
    ('name: "Studio".into()', 'name: "Empresa".into()'),
    ("Send the grading notes to the client", "Enviar a proposta ao cliente"),
    ("Reels 2 and 3; the café scene is warmer now.", "Juntar a tabela de preços atualizada."),
    ("Book the sound stage", "Reservar a sala para a formação"),
    ("Order the festival posters", "Encomendar os catálogos"),
    ("Renew the font licences", "Renovar as licenças de software"),
    ("Back up the edit drives", "Fazer a cópia de segurança"),
    ("Return the camera kit", "Devolver o projetor"),
    ("Festival poster\\nApprove the proof by Thursday; ask about 170 gsm paper.", "Catálogo\\nAprovar a prova até quinta-feira."),
    ("Sound mix v3\\nRain under the café scene: a little quieter.", "Parceria\\nConfirmar os prazos de entrega."),
    ("Fox turnarounds\\nSide view: longer tail.", "Produtos novos\\nFaltam duas fotografias."),
    ("Studio Lantern", "Empresa"), ("Sound Lab", "Parceiros"),
    ('"Director"', '"Diretora-geral"'), ('"Editor"', '"Financeiro"'), ('"Sound designer"', '"Parcerias"'), ('"Animator"', '"Marketing"'),
] + [p for p in PEOPLE if p[0] != "riley@studio.example"])
print("exemplo: Portuguese example mailbox")
