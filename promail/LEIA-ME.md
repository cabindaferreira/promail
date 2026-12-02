# Promail — versão Procenter do MailCraft

Promail é o MailCraft (https://github.com/ZIDAN44/mailcraft, licença MIT OR Apache-2.0) com:
- interface em português europeu (pt-PT);
- nome "Promail" e o P vermelho da Procenter (só o que o utilizador vê; os nomes internos ficam);
- perfil da organização: servidores das 4 empresas, assinatura por empresa (bloqueada),
  aviso legal acrescentado ao enviar, actualizações automáticas desligadas (senão o MailCraft
  oficial substituiria o Promail).

Os créditos ao MailCraft ficam em Ficheiro > Acerca de, como a licença exige.

## Pastas
- `rebrand.py` — aplica o nome Promail e o ícone a uma cópia do código do MailCraft (pode correr-se várias vezes).
- `icon/` — ícone (P vermelho) em .ico e PNG.
- `github/promail-windows.yml` — compilação no GitHub (máquina Windows gratuita) que gera `Promail.msi`.
- `instalar/` — o que vai para cada PC: `Promail.msi` (do GitHub), `policies.json`, `promail-logo.png`, `instalar-promail.ps1`.

## Actualizar para uma versão nova do MailCraft
No fork: sincronizar com o original (Sync fork), voltar a correr a acção "Promail Windows",
testar num PC e instalar o novo `Promail.msi` com o mesmo script.

## PCs com problemas de imagem
Se a janela não abrir, ficar preta ou com riscos (placa gráfica antiga, Ambiente de Trabalho
Remoto), ligue o modo gráfico de segurança nesse PC (como Administrador):

    powershell -ExecutionPolicy Bypass -File .\instalar-promail.ps1 -ModoGrafico seguro

Desenha pelo processador (gasta mais CPU); `-ModoGrafico normal` desfaz. Só para os PCs com problema.
