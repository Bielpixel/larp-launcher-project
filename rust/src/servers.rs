//! Servidores: a lista pública do AmericasM (<https://americasm.tech>), um multiplayer à parte.
//! Ela só é consultada com a tela aberta. Entrar abre `americasm://connect/<id>` no AmericasM já
//! instalado, que inicia o jogo com o runtime e os ajustes dele. O launcher não o inclui nem baixa.
//!
//! Nome, tags e descrição são escritos por quem mantém cada servidor: são encurtados, limpos e
//! mostrados como texto simples. Só um id no formato exato entra no link.
use super::*;
use serde_json::Value;
use std::{cmp::Reverse, collections::HashSet, thread::JoinHandle};

const FEED: &str = "https://americasm.tech/v1/directory";
const SITE: &str = "https://americasm.tech";
const FEED_LIMIT: u64 = 4 << 20;
const MOST: usize = 500;
/// Ao voltar para a tela, uma lista mais nova que isto é mostrada como está.
const FRESH: Duration = Duration::from_secs(60);

#[derive(Debug, PartialEq)]
struct Server {
    id: String,
    name: String,
    description: String,
    tags: Vec<String>,
    players: u32,
    places: u32,
    whitelist: bool,
}
impl Server {
    fn full(&self) -> bool {
        self.places > 0 && self.players >= self.places
    }
    fn matches(&self, query: &str) -> bool {
        let text =
            format!("{} {} {}", self.name, self.tags.join(" "), self.description).to_lowercase();
        query.split_whitespace().all(|word| text.contains(word))
    }
    fn occupancy(&self) -> String {
        let mut line = format!("{} de {} jogadores", self.players, self.places);
        if self.whitelist {
            line += "   ·   Whitelist";
        }
        if self.full() {
            line += "   ·   Cheio";
        }
        line
    }
}

/// `cta:` e 32 dígitos hexadecimais minúsculos.
fn valid_id(id: &str) -> bool {
    id.strip_prefix("cta:").is_some_and(|hex| {
        hex.len() == 32 && hex.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'))
    })
}
fn link(id: &str) -> Option<String> {
    valid_id(id).then(|| format!("americasm://connect/{id}"))
}
/// Uma linha com até `most` letras, sem caracteres de controle nem os que mudam a direção do texto.
fn clean(text: &str, most: usize) -> String {
    let plain: String = text
        .chars()
        .map(|c| if c.is_control() || matches!(c, '\u{2028}' | '\u{2029}') { ' ' } else { c })
        .filter(|c| !matches!(c, '\u{61c}' | '\u{200b}' | '\u{200e}' | '\u{200f}' | '\u{202a}'..='\u{202e}' | '\u{2060}'..='\u{206f}' | '\u{feff}'))
        .collect();
    let line = plain.split_whitespace().collect::<Vec<_>>().join(" ");
    if line.chars().count() <= most {
        return line;
    }
    let cut: String = line.chars().take(most).collect();
    format!("{}…", cut.trim_end())
}
/// Os servidores com mais jogadores primeiro. Um registro malformado fica de fora; `None` quando a
/// resposta não é uma lista.
fn parse(bytes: &[u8]) -> Option<Vec<Server>> {
    let rows: Vec<Value> = serde_json::from_slice(bytes).ok()?;
    let mut seen = HashSet::new();
    let mut servers = Vec::new();
    for row in &rows {
        let text = |key: &str, most| clean(row[key].as_str().unwrap_or_default(), most);
        let count = |key: &str| {
            row[key]
                .as_u64()
                .filter(|n| *n <= 100_000)
                .unwrap_or_default() as u32
        };
        let Some(id) = row["server_id"].as_str().filter(|id| valid_id(id)) else {
            continue;
        };
        let name = text("name", 80);
        if name.is_empty() || !seen.insert(id) {
            continue;
        }
        servers.push(Server {
            id: id.to_owned(),
            name,
            description: text("description", 200),
            tags: row["tags"]
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(|tag| Some(clean(tag.as_str()?, 24)))
                .filter(|tag| !tag.is_empty())
                .take(6)
                .collect(),
            players: count("players"),
            places: count("max_players"),
            whitelist: row["whitelisted"] == true,
        });
        if servers.len() == MOST {
            break;
        }
    }
    servers.sort_by_key(|s| Reverse(s.players));
    Some(servers)
}
/// Nada sobre o jogador ou o PC é enviado.
fn fetch() -> Result<Vec<Server>, &'static str> {
    const OFFLINE: &str = "Sem resposta de americasm.tech. Confira a conexão e tente de novo.";
    const ANSWER: &str = "americasm.tech não enviou uma lista válida. Tente de novo mais tarde.";
    let response = ureq::AgentBuilder::new()
        .user_agent(concat!("Larp-Launcher-Project/", env!("CARGO_PKG_VERSION")))
        .https_only(true)
        .redirects(0)
        .timeout(Duration::from_secs(14))
        .build()
        .get(FEED)
        .call()
        .map_err(|e| match e {
            ureq::Error::Status(..) => ANSWER,
            ureq::Error::Transport(_) => OFFLINE,
        })?;
    let mut data = vec![];
    response
        .into_reader()
        .take(FEED_LIMIT + 1)
        .read_to_end(&mut data)
        .map_err(|_| OFFLINE)?;
    if data.len() as u64 > FEED_LIMIT {
        return Err(ANSWER);
    }
    parse(&data).ok_or(ANSWER)
}

/// O programa no comando que o Windows guarda para um tipo de link:
/// `"C:\...\AmericasM.exe" --connect-uri "%1"`.
fn program(command: &str) -> Option<PathBuf> {
    let command = command.trim();
    let path = match command.strip_prefix('"') {
        Some(rest) => rest.split_once('"')?.0,
        None => command.split_whitespace().next()?,
    };
    (!path.is_empty()).then(|| path.into())
}
fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16().chain([0]).collect()
}
/// O AmericasM está instalado quando o Windows tem um programa para os links dele e o arquivo existe.
fn installed() -> bool {
    use windows_sys::Win32::System::Registry::*;
    let (key, value) = (wide(r"americasm\shell\open\command"), wide(""));
    let mut buffer = [0u16; 2048];
    let mut size = std::mem::size_of_val(&buffer) as u32;
    let found = unsafe {
        RegGetValueW(
            HKEY_CLASSES_ROOT,
            key.as_ptr(),
            value.as_ptr(),
            RRF_RT_REG_SZ,
            std::ptr::null_mut(),
            buffer.as_mut_ptr().cast(),
            &mut size,
        )
    } == 0;
    let end = buffer.iter().position(|c| *c == 0).unwrap_or(0);
    found && program(&String::from_utf16_lossy(&buffer[..end])).is_some_and(|p| p.is_file())
}
/// Entrega o link ao Windows, que abre o AmericasM.
fn open_link(link: &str) -> bool {
    use windows_sys::Win32::UI::{Shell::ShellExecuteW, WindowsAndMessaging::SW_SHOWNORMAL};
    let (verb, target) = (wide("open"), wide(link));
    let result = unsafe {
        ShellExecuteW(
            std::ptr::null_mut(),
            verb.as_ptr(),
            target.as_ptr(),
            std::ptr::null(),
            std::ptr::null(),
            SW_SHOWNORMAL,
        )
    };
    result as usize > 32
}

#[derive(Default)]
pub struct Servers {
    /// Se a tela estava aberta no quadro anterior.
    pub open: bool,
    list: Vec<Server>,
    read: Option<Instant>,
    error: &'static str,
    pending: Option<JoinHandle<Result<Vec<Server>, &'static str>>>,
    query: String,
    selected: String,
    americasm: bool,
    looked: Option<Instant>,
}
impl Servers {
    fn refresh(&mut self) {
        if self.pending.is_none() {
            self.pending = Some(std::thread::spawn(fetch));
        }
    }
    fn update(&mut self, ctx: &egui::Context) {
        if !self.open {
            self.open = true;
            self.looked = None;
            if self.read.is_none_or(|t| t.elapsed() > FRESH) {
                self.refresh();
            }
        }
        // O AmericasM pode ser instalado com esta tela aberta.
        if self.looked.is_none_or(|t| t.elapsed() > Duration::from_secs(2)) {
            self.looked = Some(Instant::now());
            self.americasm = installed();
        }
        if self.pending.as_ref().is_some_and(|t| t.is_finished()) {
            let answer = self.pending.take().unwrap().join();
            match answer.unwrap_or(Err("Falha ao consultar os servidores.")) {
                Ok(list) => {
                    self.list = list;
                    self.read = Some(Instant::now());
                    self.error = "";
                }
                Err(error) => {
                    self.list.clear();
                    self.read = None;
                    self.error = error;
                }
            }
        }
        if self.pending.is_some() {
            ctx.request_repaint_after(Duration::from_millis(100));
        }
    }
    /// Desenha a tela; devolve o link do servidor em que o jogador quis entrar.
    fn view(&mut self, u: &mut egui::Ui, ready: bool) -> Option<String> {
        u.horizontal(|u| {
            u.add(
                egui::TextEdit::singleline(&mut self.query)
                    .hint_text("Buscar por nome, tag ou descrição")
                    .desired_width(290.),
            );
            if self.pending.is_some() {
                u.spinner();
                u.label("Consultando os servidores…");
            } else if u.button("Atualizar lista").clicked() {
                self.refresh();
            }
            if !self.americasm {
                u.separator();
                u.colored_label(ACCENT, "AmericasM não encontrado neste PC");
                if u.button("Baixar no site ↗").on_hover_text(SITE).clicked() {
                    u.ctx().open_url(egui::OpenUrl::new_tab(SITE));
                }
            }
        });
        let query = self.query.trim().to_lowercase();
        let visible: Vec<&Server> = self.list.iter().filter(|s| s.matches(&query)).collect();
        u.add_space(6.);
        u.colored_label(
            MUTED,
            "O AmericasM é um multiplayer à parte. Ele abre o jogo e entra no servidor sozinho, com o runtime e os ajustes dele, não os deste launcher.",
        );
        u.add_space(8.);
        let Some(first) = visible.first() else {
            if !self.error.is_empty() {
                u.label(self.error);
            } else if self.read.is_some() {
                u.label(if self.list.is_empty() {
                    "Nenhum servidor aberto agora."
                } else {
                    "Nenhum servidor para esta busca."
                });
            }
            return None;
        };
        if !visible.iter().any(|s| s.id == self.selected) {
            self.selected = first.id.clone();
        }
        let mut join = None;
        let h = u.available_height() - 6.;
        u.columns(2, |cols| {
            egui::ScrollArea::vertical()
                .id_salt(("servers-list", &query))
                .max_height(h)
                .show(&mut cols[0], |u| {
                    for server in &visible {
                        let selected = server.id == self.selected;
                        let size = Vec2::new(u.available_width() - 8., 61.);
                        let (r, hit) = u.allocate_exact_size(size, Sense::click());
                        let fill = if selected {
                            C::from_rgb(74, 49, 61)
                        } else if hit.hovered() {
                            C::from_rgb(54, 44, 60)
                        } else {
                            PANEL
                        };
                        u.painter().rect_filled(r, 11, fill);
                        let p = u.painter().with_clip_rect(r.shrink(10.).intersect(u.clip_rect()));
                        p.text(
                            r.left_top() + Vec2::new(16., 10.),
                            Align2::LEFT_TOP,
                            &server.name,
                            FontId::proportional(16.),
                            if selected { ACCENT } else { PAPER },
                        );
                        p.text(
                            r.left_top() + Vec2::new(16., 34.),
                            Align2::LEFT_TOP,
                            server.occupancy(),
                            FontId::proportional(13.),
                            MUTED,
                        );
                        if hit.clicked() {
                            self.selected = server.id.clone();
                        }
                    }
                });
            let Some(server) = visible.iter().find(|s| s.id == self.selected) else {
                return;
            };
            egui::ScrollArea::vertical()
                .id_salt(("server-detail", &server.id))
                .max_height(h)
                .show(&mut cols[1], |u| {
                    egui::Frame::new().fill(PANEL).corner_radius(14).inner_margin(16).show(u, |u| {
                        u.set_width(u.available_width());
                        u.heading(&server.name);
                        u.colored_label(ACCENT, server.occupancy());
                        u.add_space(5.);
                        u.label(if server.description.is_empty() {
                            "O servidor não incluiu uma descrição."
                        } else {
                            &server.description
                        });
                        if !server.tags.is_empty() {
                            u.colored_label(MUTED, server.tags.join("   ·   "));
                        }
                        u.add_space(8.);
                        let button = egui::Button::new(RichText::new("Entrar no servidor").strong().color(BASE)).fill(ACCENT);
                        if u.add_enabled(ready && self.americasm, button).clicked() {
                            join = link(&server.id);
                        }
                        if !self.americasm {
                            u.label("Instale o AmericasM para entrar.");
                        } else if !ready {
                            u.label("Aguarde o fim da tarefa ou feche o jogo.");
                        }
                    });
                });
        });
        join
    }
}
impl Library {
    pub fn servers_view(&mut self, u: &mut egui::Ui) {
        self.section_head(u, "Servidores online", "LARP   /   CINEMA");
        self.servers.update(u.ctx());
        let ready = self.studio.job.is_none();
        let Some(link) = self.servers.view(u, ready) else {
            return;
        };
        self.notice = if jobs::external_runtime() {
            "Feche o jogo antes de entrar em um servidor."
        } else if open_link(&link) {
            "Abrindo o AmericasM…"
        } else {
            "O Windows não abriu o AmericasM."
        }
        .into();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    fn id(n: u32) -> String {
        format!("cta:{n:032x}")
    }
    fn read(list: Value) -> Vec<Server> {
        parse(list.to_string().as_bytes()).unwrap()
    }
    #[test]
    fn fullest_first_and_bad_rows_left_out() {
        let list = read(json!([
            null, "text", {}, { "server_id": "cta:../../x", "name": "Path" }, { "server_id": id(1) },
            { "server_id": id(2), "name": " \u{202e}\n" },
            { "server_id": id(3), "name": "Vazio", "players": -4, "max_players": "64", "tags": "rp", "description": 7, "whitelisted": "yes" },
            { "server_id": id(3), "name": "De novo" },
            { "server_id": id(4), "name": "Cheio", "description": "RP sério", "players": 64, "max_players": 64, "tags": ["rp", 7, "", "br"], "whitelisted": true },
        ]));
        assert_eq!(list.iter().map(|s| s.name.as_str()).collect::<Vec<_>>(), ["Cheio", "Vazio"]);
        assert_eq!(list[0].tags, ["rp", "br"]);
        assert_eq!(list[0].occupancy(), "64 de 64 jogadores   ·   Whitelist   ·   Cheio");
        assert_eq!(list[1].occupancy(), "0 de 0 jogadores");
        assert!(list[1].tags.is_empty() && list[1].description.is_empty());
        assert!(list[0].matches("") && list[0].matches("br sério") && !list[0].matches("br us"));
        assert!(read(json!([])).is_empty());
        for bad in ["", "{\"error\":1}", "<html>"] {
            assert!(parse(bad.as_bytes()).is_none(), "{bad}");
        }
    }
    #[test]
    fn texts_are_one_short_plain_line() {
        assert_eq!(clean("a\u{0}b\r\n\t c\u{202e}d\u{200b}", 80), "a b cd");
        assert_eq!(clean("🌴🌴🌴🌴", 3), "🌴🌴🌴…");
        assert_eq!(clean("ab cd", 3), "ab…");
    }
    #[test]
    fn only_a_whole_id_goes_into_the_link() {
        assert_eq!(link(&id(10)), Some(format!("americasm://connect/{}", id(10))));
        for bad in ["", "cta:1", &id(10).to_uppercase(), &format!("{} ", id(1)), &format!("{}&x=1", id(1)), &format!("{}\" --x", id(1))] {
            assert_eq!(link(bad), None, "{bad}");
        }
    }
    #[test]
    fn program_comes_from_the_windows_command() {
        assert_eq!(program(r#""C:\A b\AmericasM.exe" --connect-uri "%1""#), Some(r"C:\A b\AmericasM.exe".into()));
        assert_eq!(program(r"C:\AmericasM.exe %1"), Some(r"C:\AmericasM.exe".into()));
        for bad in ["", "  ", "\"", "\"\" %1"] {
            assert_eq!(program(bad), None, "{bad}");
        }
    }
    #[test]
    fn view_follows_the_search() {
        let ctx = egui::Context::default();
        let mut servers = Servers {
            open: true,
            looked: Some(Instant::now()),
            read: Some(Instant::now()),
            list: read(json!([
                { "server_id": id(1), "name": "Leonida RP", "players": 3, "max_players": 64 },
                { "server_id": id(2), "name": "Keys Drift", "players": 9, "max_players": 64, "tags": ["br"] },
            ])),
            ..Default::default()
        };
        for (query, expected) in [("", id(2)), ("leonida", id(1)), ("nada", id(1)), ("BR", id(2))] {
            servers.query = query.into();
            let _ = ctx.run(Default::default(), |ctx| {
                egui::CentralPanel::default().show(ctx, |u| assert!(servers.view(u, true).is_none()));
            });
            assert_eq!(servers.selected, expected, "{query}");
        }
        assert!(servers.pending.is_none());
    }
    #[test]
    #[ignore = "requires americasm.tech"]
    fn live_list() {
        let list = fetch().unwrap();
        println!("{} servidores, AmericasM instalado: {}", list.len(), installed());
        assert!(list.iter().all(|s| link(&s.id).is_some()));
    }
}
