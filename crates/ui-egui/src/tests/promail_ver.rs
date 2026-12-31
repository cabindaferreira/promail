use super::*;
use promail_desenho_cpu::{BufferMutRef, ColorFieldOrder, EguiSoftwareRender};

const DAY: i64 = 86_400;

fn mail(from: &str, subject: &str, extra: &str, body: &str) -> String {
    format!(
        "From: {from}\r\nTo: Marta Neto <riley@studio.example>\r\nSubject: {subject}\r\n{extra}MIME-Version: 1.0\r\nContent-Type: text/plain; charset=utf-8\r\n\r\n{body}\r\n"
    )
}

fn with_file(from: &str, subject: &str, body: &str, files: &[(&str, &str, usize)]) -> String {
    let mut s = format!(
        "From: {from}\r\nTo: Marta Neto <riley@studio.example>\r\nSubject: {subject}\r\nMIME-Version: 1.0\r\nContent-Type: multipart/mixed; boundary=b\r\n\r\n--b\r\nContent-Type: text/plain; charset=utf-8\r\n\r\n{body}\r\n"
    );
    for (n, m, size) in files {
        s.push_str(&format!(
            "--b\r\nContent-Type: {m}; name=\"{n}\"\r\nContent-Disposition: attachment; filename=\"{n}\"\r\n\r\n{}\r\n",
            "x".repeat(*size)
        ));
    }
    s + "--b--\r\n"
}

fn iban(rest: &str) -> String {
    // The check digits: worked out as the bank does.
    let digits: String =
        format!("{rest}AO00").chars().map(|c| if c.is_ascii_digit() { c.to_string() } else { (c as u32 - 55).to_string() }).collect();
    let m = digits.chars().fold(0u32, |a, c| (a * 10 + c.to_digit(10).unwrap()) % 97);
    format!("AO{:02}{rest}", 98 - m)
}

fn fill(a: &mut MailApp) {
    let store = a.session.store.clone().unwrap();
    let (one, two, three) = (iban("004000001234567810155"), iban("000600009876543210122"), iban("005500004455667788911"));
    let list = |id: &str, how: &str| format!("List-Id: <{id}>\r\nPrecedence: bulk\r\nList-Unsubscribe: {how}\r\n");
    let click = "<https://x.example/sair>\r\nList-Unsubscribe-Post: List-Unsubscribe=One-Click";
    let mut inbox: Vec<(i64, bool, String)> = vec![
        (
            0,
            false,
            mail(
                "Carlos Domingos <carlos@empresa.example>",
                "Re: Reunião de planeamento na quinta-feira",
                "",
                "Por mim está ótimo. Reservo a sala pequena a partir das 10h.",
            ),
        ),
        (
            0,
            true,
            with_file(
                "Helena Duarte <helena@empresa.example>",
                "Reunião de planeamento na quinta-feira",
                "Olá Marta,\r\n\r\nO plano para o próximo trimestre está quase fechado. Podes trazer na quinta-feira os valores atualizados das quatro filiais?\r\nSegue em anexo o relatório de novembro, para partirmos todos dos mesmos números.\r\n\r\nPontos da reunião:\r\n\r\n1. Resultados de novembro\r\n2. Orçamento do primeiro trimestre\r\n3. Novos clientes e contratos a renovar\r\n\r\nObrigada,\r\nHelena",
                &[("relatorio-novembro.xlsx", "application/vnd.ms-excel", 3100)],
            ),
        ),
        (
            0,
            true,
            mail(
                "Daniel Weber <daniel@fornecedor.example>",
                "Shipment of your order 2208",
                "",
                "Good morning Marta,\r\n\r\nThank you for your order. The parts leave our warehouse on Friday and reach Luanda in about twelve days.\r\n\r\nCould you confirm the delivery address and tell us who receives the goods?\r\n\r\nKind regards,\r\nDaniel Weber",
            ),
        ),
        (
            1,
            false,
            with_file(
                "Teresa Kiala <teresa@parceria.example>",
                "Proposta de parceria, versão 3",
                "Marta,\r\n\r\nA versão 3 da proposta já está na pasta partilhada. Pode confirmar os prazos?",
                &[("proposta-v3.docx", "application/msword", 88_000)],
            ),
        ),
        (
            2,
            true,
            with_file(
                "Gráfica Central <contas@grafica.example>",
                "Fatura 4471 · catálogos",
                &format!("Bom dia,\r\n\r\nSegue a fatura 4471.\r\nTotal a pagar: 385.000,00 Kz\r\nIBAN: {two}\r\nVencimento: 16/10/2026"),
                &[("fatura-4471.pdf", "application/pdf", 120_000)],
            ),
        ),
        (
            4,
            true,
            mail(
                "Suporte Informático <contas@suporte.example>",
                "Fatura 0912 · manutenção",
                "",
                &format!("Total a pagar: 120.000,00 Kz\r\nIBAN: {three}\r\nVencimento: 22/10/2026"),
            ),
        ),
        (
            5,
            true,
            with_file(
                "Paulo Sebastião <paulo@foto.example>",
                "Fotografias dos produtos novos",
                "Seguem as primeiras fotografias dos produtos novos. Qual delas usamos na capa?",
                &[("produto-01.jpg", "image/jpeg", 1_100_000), ("produto-02.jpg", "image/jpeg", 1_300_000)],
            ),
        ),
        (
            6,
            true,
            mail(
                "Câmara de Comércio <quotas@camara.example>",
                "Quota anual",
                "",
                &format!("Valor a pagar da quota: 75.000,00 Kz\r\nIBAN: {three}\r\nVencimento: 30/10/2026"),
            ),
        ),
        (
            8,
            true,
            mail(
                "Rui Manuel <rui@manutencao.example>",
                "Contrato de manutenção para assinar",
                "",
                "Boa tarde Marta, consegue devolver o contrato assinado esta semana?",
            ),
        ),
        (
            40,
            true,
            mail(
                "Gráfica Central <contas@grafica.example>",
                "Fatura 4310 · cartões",
                "",
                &format!("Total a pagar: 90.000,00 Kz\r\nIBAN: {one}\r\nVencimento: 12/09/2026"),
            ),
        ),
        (
            3,
            true,
            mail(
                "Hotel Baía <reservas@cliente.example>",
                "Comprovativo de transferência",
                "",
                "Segue o comprovativo do nosso pagamento.\r\nMontante: 640.000,00 Kz",
            ),
        ),
    ];
    for (name, dom, n, every, read) in [
        ("Viagens do Mês", "viagens", 26, 2, 0),
        ("Loja Online", "loja", 18, 3, 0),
        ("Notícias de Tecnologia", "tec", 12, 4, 3),
        ("Revista Empresarial", "revista", 3, 30, 3),
    ] {
        for i in 0..n {
            inbox.push((
                1 + i * every,
                i < read,
                mail(
                    &format!("{name} <news@{dom}.example>"),
                    &format!("{name}: edição {}", 90 - i),
                    &list(&format!("{dom}.example"), click),
                    "As novidades desta semana.",
                ),
            ));
        }
    }
    let sent: Vec<(i64, bool, String)> = vec![
        (
            3,
            true,
            mail("Marta Neto <riley@studio.example>", "Pedido de preço: 500 catálogos A4", "", "Bom dia, pode enviar o preço para 500 catálogos?")
                .replace("To: Marta Neto <riley@studio.example>", "To: Gráfica Central <geral@grafica.example>"),
        ),
        (
            7,
            true,
            mail("Marta Neto <riley@studio.example>", "Acesso à pasta partilhada", "", "Podem dar-me acesso à pasta?")
                .replace("To: Marta Neto <riley@studio.example>", "To: Suporte Informático <apoio@suporte.example>"),
        ),
    ];
    let role = |r| a.session.account("sample").unwrap().folder(r).unwrap().path.clone();
    let folders = [(role(promail_engine::model::FolderRole::Inbox), inbox), (role(promail_engine::model::FolderRole::Sent), sent)];
    for (f, (path, mails)) in folders.into_iter().enumerate() {
        let mut st = store.load_folder("sample", &path).unwrap();
        let validity = st.validity;
        st.messages.clear();
        for (i, (days, seen, raw)) in mails.into_iter().enumerate() {
            let uid = 5000 + i as u32;
            let raw = format!("Message-ID: <v{f}-{uid}@x>\r\n{raw}");
            let key = MessageKey { account: "sample".into(), folder: path.clone(), validity, uid };
            store.write_body(&key, raw.as_bytes()).unwrap();
            let mut m = promail_engine::mime::summary_from_full(raw.as_bytes(), key, Default::default(), raw.len() as u32, 0);
            m.flags.seen = seen;
            m.date = NOW - days * DAY - 700 * i as i64;
            m.received = 0;
            st.messages.push(m.into());
        }
        st.messages.sort_by_key(|m| std::cmp::Reverse(m.date));
        store.save_folder("sample", &path, &st).unwrap();
        a.session.apply(promail_engine::model::job::Event::FolderChanged { account: "sample".into(), folder: path });
    }
    a.session.refresh_list();
}

#[test]
#[ignore = "draws pictures to look at"]
fn see_the_functions() {
    let Ok(dir) = std::env::var("PROMAIL_VER") else { return };
    let face = |n: &str| std::fs::read(format!("{}/{n}", std::env::var("SELAWIK").unwrap())).ok();
    // `LINGUA=en`: in English, what's clicked named in it.
    let tongue = std::env::var("LINGUA").unwrap_or_else(|_| "pt-pt".into());
    crate::i18n::set_current(crate::i18n::Lang::from_code(&tongue).unwrap());
    promail_engine::model::words::set_portuguese_here(Some(tongue.starts_with("pt")));
    let only = std::env::var("SO").unwrap_or_default();
    // (name, wide, dark, what's clicked)
    let shots: [(&str, usize, bool, &str); 20] = [
        ("cartao-mensagens", 1340, false, "Mostrar o painel do contacto"),
        ("tira-mensagens", 1340, false, "Mensagens recentes ("),
        ("cartao", 1340, false, "Mostrar o painel do contacto"),
        ("cartao-escuro", 1340, true, "Mostrar o painel do contacto"),
        ("inicio", 1920, false, ""),
        ("inicio-portatil", 1340, false, ""),
        ("inicio-escuro", 1340, true, ""),
        ("inicio-estreito", 900, false, ""),
        ("resumir", 1340, false, "Resumir"),
        ("traduzir", 1340, false, "Traduzir"),
        ("ouvir", 1340, false, "Ouvir"),
        ("por-responder", 1340, false, "Por responder"),
        ("anexos", 1340, false, "Anexos"),
        ("pagamentos", 1340, false, "Pagamentos"),
        ("newsletters", 1340, false, "Newsletters"),
        ("importantes", 1340, false, "Importantes"),
        ("menu", 1340, false, "Menu"),
        ("pagamentos-escuro", 1340, true, "Pagamentos"),
        ("ajuda", 1340, false, "Ajuda e atalhos de teclado"),
        ("traduzir-resposta", 1340, false, "Traduzir"),
    ];
    for (name, wide, dark, click) in shots {
        let click = crate::say(click);
        if !only.is_empty() && !only.split(',').any(|o| o == name) {
            continue;
        }
        let (w, h) = (wide * 3 / 2, 1230usize);
        let (mut a, _) = app(&format!("ver-{name}"));
        fill(&mut a);
        a.session.prefs.classic_layout = false;
        a.session.prefs.animations = false;
        if let Ok(c) = std::env::var("COR") {
            a.session.prefs.accent = c;
        }
        a.ui.dark = Some(dark);
        a.ui.language.clone_from(&tongue);
        a.session.prefs.ai.enabled = true;
        a.session.prefs.ai_key = true;
        if name == "ouvir" {
            a.services = Box::new(super::promail_funcoes::Voice::default());
        }
        for (n, e) in [("Helena Duarte", "helena@empresa.example"), ("Teresa Kiala", "teresa@parceria.example")] {
            a.run("people.important", json!({"email": e, "name": n, "on": true}));
        }
        let ctx = egui::Context::default();
        ctx.enable_accesskit();
        a.install_fonts(
            &ctx,
            crate::theme::UiFont { regular: face("selawk.ttf"), semibold: face("selawksb.ttf"), bold: face("selawkb.ttf"), ..Default::default() },
        );
        let want = if name.ends_with("-mensagens") {
            "Loja Online"
        } else if name.starts_with("traduzir") {
            "Shipment"
        } else {
            "Reunião de planeamento"
        };
        let key = a.session.list.iter().find(|m| m.subject.starts_with(want)).map(|m| m.key.to_id()).unwrap();
        a.run("list.open", json!({"key": key}));
        let size = egui::vec2(w as f32 / 1.5, h as f32 / 1.5);
        let mut sw = EguiSoftwareRender::new(ColorFieldOrder::Bgra);
        let mut buf = vec![[0u8; 4]; w * h];
        let mut target: Option<egui::Rect> = None;
        let mut time = 1.0;
        for i in 0..60 {
            time += 0.3;
            let mut input = egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, size)),
                time: Some(time),
                focused: true,
                ..Default::default()
            };
            let mut again = click;
            if name == "traduzir-resposta" && i > 25 {
                again = "Responder em português, enviar em inglês";
            }
            if (i == 8 || i == 9 || (name == "traduzir-resposta" && (i == 32 || i == 33)))
                && let Some(r) = target
            {
                input.events.push(egui::Event::PointerMoved(r.center()));
                input.events.push(egui::Event::PointerButton {
                    pos: r.center(),
                    button: egui::PointerButton::Primary,
                    pressed: i % 2 == 0,
                    modifiers: egui::Modifiers::NONE,
                });
            } else if i > 9 && name != "importantes" && name != "tira-mensagens" {
                input.events.push(egui::Event::PointerMoved(egui::pos2(700.0, 795.0)));
            }
            input.viewports.entry(egui::ViewportId::ROOT).or_default().native_pixels_per_point = Some(1.5);
            let mut out = ctx.run_ui(input, |ui| a.ui(ui));
            if let Some(u) = &out.platform_output.accesskit_update {
                for (_, n) in &u.nodes {
                    if n.label().is_some_and(|l| l == again || again.ends_with('(') && l.starts_with(again))
                        && let Some(b) = n.bounds()
                    {
                        let k = 1.0;
                        target = Some(egui::Rect::from_min_max(
                            egui::pos2(b.x0 as f32 * k, b.y0 as f32 * k),
                            egui::pos2(b.x1 as f32 * k, b.y1 as f32 * k),
                        ));
                    }
                }
            }
            if i == 16 {
                let ids: Vec<u64> = crate::promail_ia::lock(&crate::promail_ia::bus(&ctx)).others.iter().copied().collect();
                for id in ids {
                    let said = if name == "resumir" {
                        "Reunião de planeamento na quinta-feira. O Carlos já confirmou e reservou a sala pequena.\nPEDEM-LHE: levar os valores atualizados das quatro filiais"
                    } else {
                        "LINGUA: inglês\n\nBom dia, Marta,\n\nObrigado pela encomenda. As peças saem do nosso armazém na sexta-feira e chegam a Luanda em cerca de doze dias.\n\nPode confirmar a morada de entrega e indicar quem recebe a carga?\n\nCom os melhores cumprimentos,\nDaniel Weber"
                    };
                    a.session.apply(promail_engine::model::job::Event::AiAnswer { id, answer: Ok(said.into()) });
                }
            }
            let jobs = ctx.tessellate(out.shapes, out.pixels_per_point);
            let mut t = BufferMutRef::new(&mut buf, w, h);
            sw.render(&mut t, &jobs, &out.textures_delta, out.pixels_per_point);
            out.textures_delta.clear();
        }
        let img = image::RgbaImage::from_fn(w as u32, h as u32, |x, y| {
            let [b, g, r, _] = buf[y as usize * w + x as usize];
            image::Rgba([r, g, b, 255])
        });
        img.save(std::path::Path::new(&dir).join(format!("{name}.png"))).unwrap();
    }
}
