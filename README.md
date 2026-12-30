<p align="center"><img src="promail/icon/promail-256.png" width="96" alt="Promail"></p>

<h1 align="center">Promail</h1>

<p align="center"><b>Cliente de email para Windows, em português: email, calendário, contactos e tarefas num só programa.</b><br>
Gratuito e de código aberto. Funciona com o Gmail, o Yahoo, o iCloud e o email da sua empresa (IMAP/SMTP).</p>

<p align="center"><a href="https://github.com/cabindaferreira/promail/releases"><b>⬇ Descarregar o Promail</b></a></p>

<p align="center"><img src="docs/images/promail/leitura.png" alt="Promail: pastas, caixa de entrada e painel de leitura" width="100%"></p>

<table>
<tr>
<td width="50%"><img src="docs/images/promail/modo-escuro.png" alt="Promail em modo escuro" width="100%"><br><sub>Modo escuro</sub></td>
<td width="50%"><img src="docs/images/promail/calendario.png" alt="Calendário do Promail" width="100%"><br><sub>Calendário</sub></td>
</tr>
<tr>
<td width="50%"><img src="docs/images/promail/tarefas.png" alt="Tarefas do Promail" width="100%"><br><sub>Tarefas</sub></td>
<td width="50%"><img src="docs/images/promail/chat-escolha.png" alt="Escolher o serviço de mensagens" width="100%"><br><sub>Chat: o serviço que já usa, ou o da sua empresa</sub></td>
</tr>
<tr>
<td width="50%"><img src="docs/images/promail/ficheiro.png" alt="Definições do Promail" width="100%"><br><sub>Definições</sub></td>
<td width="50%"><img src="docs/images/promail/boas-vindas.png" alt="Ecrã de boas-vindas" width="100%"><br><sub>Começar: adicionar uma conta ou trazer o Outlook</sub></td>
</tr>
</table>

<sub>Fotos do Promail com emails de exemplo.</sub>

## O que tem
- **Interface em português** (Portugal/Angola), clara e rápida, com modo escuro.
- **Qualquer conta de email:** basta o endereço e a palavra-passe; os servidores são descobertos sozinhos.
  Várias contas na mesma janela.
- **Importa o Outlook:** encontra os ficheiros `.pst` do computador e traz todo o histórico com um clique.
- **Calendário, contactos e tarefas** (CalDAV/CardDAV), pesquisa instantânea em todas as caixas,
  leitura sem internet, rascunhos guardados sozinhos e modelos de mensagem.
- **Mais do que ler e-mails:** o que está por responder, todos os anexos num só sítio, faturas e prazos de
  pagamento, pessoas importantes, newsletters para cancelar, e o e-mail lido em voz alta. Com a IA ligada
  (opcional), resume conversas e traduz.
- **Regras no servidor** (filtros, resposta automática de férias) quando o servidor as suporta.
- **Chat à sua escolha:** WhatsApp, Telegram, Microsoft Teams, Slack, Discord, Messenger ou o chat
  interno da sua empresa, dentro da janela e com a sua conta.
- **Atualização automática** a partir das versões publicadas aqui.
- **Para empresas (opcional):** um perfil (`policies.json`) pode pré-configurar servidores, assinatura
  com o nome e cargo de cada pessoa, aviso legal e modelos, e bloquear o que não deve mudar.

## Instalar
1. Descarregue **[`Promail-Setup.exe`](https://github.com/cabindaferreira/promail/releases)** da última versão.
2. Dê duplo clique e siga o instalador. Se o Windows mostrar "O Windows protegeu o computador",
   clique em **Mais informações › Executar mesmo assim** (o instalador ainda não é assinado).
3. Abra o Promail e adicione a sua conta.

O Promail atualiza-se sozinho. Também há o `Promail.msi` (só o programa) e o
`Promail-instalacao.zip` (instalação por script, para administradores de rede).
Nos PCs sem placa gráfica compatível (ou por Ambiente de Trabalho Remoto), o Promail desenha a janela
com o processador, sem configurar nada; o modo pode ser mudado em **Definições › Desenho da janela**.

### Perfil de empresa
Uma empresa pode distribuir o Promail já configurado: junte ao kit um `policies.json`, um logótipo e
um `pacote.txt` com o nome do seu zip; a acção de compilação gera também o seu `Setup.exe`. Exemplo completo: [`promail/procenter/`](promail/procenter)
(o `Promail-Procenter-Setup.exe` de cada versão, usado nos PCs do grupo Procenter).

#### O chat interno da sua empresa
O Promail não obriga a nenhum serviço: cada empresa liga o chat que já tem (Mattermost, Rocket.Chat,
Zulip, Nextcloud Talk, Campfire ou outro que se use no navegador). Cada pessoa pode escrever o endereço
em **Definições › Chat**, ou a empresa põe-no no `policies.json` e toda a equipa já o encontra ligado:

```json
{ "organisation": "A Minha Empresa", "settings": { "chatUrl": "https://chat.minhaempresa.com" } }
```

Com `{"value": "https://…", "locked": true}` ninguém o muda; com um dos serviços públicos, use
`"chatService": "teams"` (ou `whatsapp`, `telegram`, `slack`, `discord`, `messenger`).

## Compilar
O programa é compilado no GitHub Actions (Windows): **Actions › Promail Windows › Run workflow**,
com o número da versão (ex.: `promail-1.0.1`) para publicar. Ver [`promail/LEIA-ME.md`](promail/LEIA-ME.md).

## Licença
Promail é distribuído sob **MIT OR Apache-2.0** (ver `LICENSE-MIT` e `LICENSE-APACHE`).
