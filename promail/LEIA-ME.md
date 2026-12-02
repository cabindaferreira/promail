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

## Atualização automática
O `instalar-promail.ps1` cria a tarefa agendada **Promail - atualizar** (corre como SYSTEM ao ligar
o PC e às 07:30, 13:00 e 19:30). Ela vê a última versão final em
https://github.com/cabindaferreira/promail/releases e, se for mais recente e o Promail estiver
fechado, instala-a (programa + `policies.json`). Registo: `C:\ProgramData\Promail\atualizacao.log`.

Publicar uma versão: Actions › **Promail Windows** › Run workflow, com `versao` (ex.:
`promail-0.44.0-2`). Sai como pré-versão (os PCs ignoram-na): teste num PC e, quando estiver bem,
edite a versão no GitHub e tire "Set as a pre-release" / marque "Set as the latest release".
Mudar só o `policies.json` (modelos, servidores, assinaturas) também se distribui assim.

Segurança: quem controlar a conta GitHub cabindaferreira pode instalar programas em todos os PCs.
Mantenha a verificação em dois passos (2FA) ligada nessa conta.

## Assinatura digital
Quando houver certificado de assinatura de código, ponha-o nos *Secrets* do repositório
(Settings › Secrets and variables › Actions): `WINDOWS_CERTIFICATE` (o .pfx em base64) e
`WINDOWS_CERTIFICATE_PASSWORD`, ou os `AZURE_*` do Azure Trusted Signing. A compilação seguinte
sai assinada, sem mais mudanças.

## Modelos de resposta e contactos/calendário
`policies.json` › `templates` (todas as empresas) e `profiles[].templates` (por empresa) aparecem em
**Os meus modelos** ao escrever. Calendário e contactos de cada conta: `https://mail.<domínio>:2080/`
(cPanel). Os rascunhos guardam-se sozinhos de 3 em 3 minutos.
