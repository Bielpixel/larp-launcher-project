use super::*;
use serde_json::Value;
use std::thread::JoinHandle;
const PORTS: [&str; 3] = ["LarpCity", "larp-amd", "Smoothlarp"];
const FEED: &str = "https://portwatch-vi.xyz/data/mods.json";
const MENYOO: &str = "menyoo-dx12";
use crate::mods::packages::Package;
const CATEGORIES: [(&str, &str); 7] = [
    ("", "Todos"),
    ("menus", "Menus"),
    ("multiplayer", "Multijogador"),
    ("graphics", "Gráficos"),
    ("fixes", "Correções"),
    ("fun", "Diversão"),
    ("other", "Outros"),
];
fn category_label(key: &str) -> &'static str {
    CATEGORIES
        .iter()
        .find(|c| c.0 == key)
        .map_or("Outros", |c| c.1)
}
struct Item {
    also: Vec<String>,
    id: String,
    name: String,
    description: String,
    category: String,
    picture: String,
    votes: [(u64, u64); 3],
}
fn parse(bytes: &[u8]) -> Result<Vec<Item>, String> {
    let doc: Value = serde_json::from_slice(bytes).map_err(|e| e.to_string())?;
    let mut items = vec![];
    for row in doc["mods"].as_array().ok_or("Catálogo inválido")? {
        let text = |v: &Value| v.as_str().unwrap_or("").trim().to_owned();
        let id = text(&row["id"]);
        if id.is_empty()
            || !id
                .bytes()
                .all(|c| c.is_ascii_alphanumeric() || b"-_.".contains(&c))
            || matches!(row["category"].as_str(), Some("launchers" | "hooks"))
            || row["gh"]["archived"] == true
        {
            continue;
        }
        let mut votes = [(0, 0); 3];
        for report in row["works"].as_array().into_iter().flatten() {
            if let Some(i) = PORTS.iter().position(|p| report["name"] == *p) {
                if let (Some(y), Some(n)) = (report["yes"].as_u64(), report["n"].as_u64()) {
                    if n > 0 && y <= n && n <= 10000000 {
                        votes[i] = (y, n)
                    }
                }
            }
        }
        if votes.iter().all(|(_, n)| *n == 0) {
            continue;
        }
        let gh = &row["gh"];
        let mut description = [&row["summary"], &gh["description"], &gh["lead"]]
            .into_iter()
            .map(text)
            .find(|v| !v.is_empty())
            .unwrap_or_else(|| {
                "O autor não incluiu uma descrição. Veja os detalhes no Port Watch.".into()
            });
        let mut name = text(&row["name"]);
        if id == MENYOO {
            name = "Menyoo DX12".into();
            description="Menu de veículos, objetos e personalização com opção de jogo cooperativo. A instalação local permite escolher Trainer, Co-op ou os dois modos.".into();
        }
        let picture = text(&gh["image"]);
        items.push(Item {
            id,
            name,
            description,
            category: text(&row["category"]),
            also: row["also"]
                .as_array()
                .into_iter()
                .flatten()
                .map(text)
                .collect(),
            picture,
            votes,
        });
    }
    if items.is_empty() {
        return Err("Nenhum relato reconhecido no catálogo.".into());
    }
    Ok(items)
}
fn fetch(url: &str, limit: u64) -> Result<Vec<u8>, String> {
    let agent = ureq::AgentBuilder::new()
        .timeout(Duration::from_secs(14))
        .redirects(0)
        .build();
    let mut data = vec![];
    agent
        .get(url)
        .call()
        .map_err(|e| e.to_string())?
        .into_reader()
        .take(limit + 1)
        .read_to_end(&mut data)
        .map_err(|e| e.to_string())?;
    if data.len() as u64 > limit {
        return Err("Arquivo muito grande".into());
    }
    Ok(data)
}
fn picture(url: &str) -> Option<egui::ColorImage> {
    if ![
        "https://raw.githubusercontent.com/",
        "https://i.imgur.com/",
        "https://user-images.githubusercontent.com/",
    ]
    .iter()
    .any(|s| url.starts_with(s))
    {
        return None;
    }
    let mut r = image::ImageReader::new(io::Cursor::new(fetch(url, 8_000_000).ok()?))
        .with_guessed_format()
        .ok()?;
    let mut limits = image::Limits::default();
    limits.max_image_width = Some(5000);
    limits.max_image_height = Some(5000);
    limits.max_alloc = Some(96_000_000);
    r.limits(limits);
    let img = r.decode().ok()?.thumbnail(1100, 620).to_rgba8();
    Some(egui::ColorImage::from_rgba_unmultiplied(
        [img.width() as usize, img.height() as usize],
        img.as_raw(),
    ))
}
#[derive(Default)]
pub struct Catalog {
    detail: Option<Detail>,
    pub(crate) site_rect: Option<(String, Rect)>,
    pub(crate) site_error: bool,
    pub explore: bool,
    started: bool,
    items: Vec<Item>,
    port: usize,
    query: String,
    category: usize,
    direct: bool,
    pub request: Option<Package>,
    selected: String,
    pending: Option<JoinHandle<Result<Vec<Item>, String>>>,
    error: String,
    photo: Option<JoinHandle<(String, Option<egui::ColorImage>)>>,
    current: String,
    texture: Option<egui::TextureHandle>,
}
impl Catalog {
    pub fn tabs(&mut self, u: &mut egui::Ui) {
        if self.detail.is_some() {
            return;
        }
        if self.explore && !self.started {
            self.refresh()
        }
        if self.pending.as_ref().is_some_and(|t| t.is_finished()) {
            match self
                .pending
                .take()
                .unwrap()
                .join()
                .unwrap_or_else(|_| Err("Falha ao consultar o catálogo".into()))
            {
                Ok(items) => {
                    self.items = items;
                    self.current.clear();
                    self.error.clear()
                }
                Err(e) => self.error = e,
            }
        }
        if self.pending.is_some() {
            u.ctx().request_repaint_after(Duration::from_millis(100))
        }
        u.horizontal(|u| {
            u.selectable_value(&mut self.explore, false, "Meus mods");
            u.selectable_value(&mut self.explore, true, "Explorar mods");
            if !self.explore {
                return;
            }
            if self.pending.is_some() {
                u.spinner();
                u.label("Consultando Port Watch…");
            } else if u.button("Atualizar catálogo").clicked() {
                self.refresh()
            }
            if !self.error.is_empty() {
                u.colored_label(ACCENT, "Consulta indisponível")
                    .on_hover_text(&self.error);
            }
        });
        u.add_space(8.);
    }
    fn refresh(&mut self) {
        self.started = true;
        self.pending = Some(std::thread::spawn(|| parse(&fetch(FEED, 6_000_000)?)))
    }
    fn preview(&mut self, u: &mut egui::Ui, url: &str, height: f32) {
        if self.photo.as_ref().is_some_and(|t| t.is_finished()) {
            if let Ok((id, pic)) = self.photo.take().unwrap().join() {
                self.current = id;
                self.texture =
                    pic.map(|p| u.ctx().load_texture("mod-preview", p, Default::default()));
            }
        }
        if self.current != url && self.photo.is_none() {
            let id = url.to_string();
            self.photo = Some(std::thread::spawn(move || {
                let img = picture(&id);
                (id, img)
            }))
        }
        let (r, _) = u.allocate_exact_size(Vec2::new(u.available_width(), height), Sense::hover());
        u.painter().rect_filled(r, 12, BASE);
        if self.photo.is_some() {
            u.ctx().request_repaint_after(Duration::from_millis(100));
        }
        if self.current == url {
            if let Some(t) = &self.texture {
                let size = t.size_vec2();
                let ratio = (r.width() / size.x).min(r.height() / size.y);
                u.put(
                    Rect::from_center_size(r.center(), size * ratio),
                    egui::Image::new(t)
                        .fit_to_exact_size(size * ratio)
                        .corner_radius(10),
                );
                return;
            }
        }
        let loading = self.photo.is_some() || self.pending.is_some();
        if loading {
            u.ctx().request_repaint_after(Duration::from_millis(90))
        }
        u.painter().text(
            r.center(),
            Align2::CENTER_CENTER,
            if loading {
                "Carregando prévia…"
            } else {
                "Prévia indisponível"
            },
            FontId::proportional(16.),
            MUTED,
        );
    }
    pub fn view(
        &mut self,
        u: &mut egui::Ui,
        installed: &[(Package, bool)],
        ready: bool,
        mode: &mut usize,
    ) {
        if let Some(detail) = self.detail.take() {
            self.details(u, detail);
            return;
        }
        u.horizontal(|u| {
            for (i, label) in ["LarpCity", "Larp AMD", "Smoothlarp"].iter().enumerate() {
                u.selectable_value(&mut self.port, i, *label);
            }
            u.add_space(12.);
            u.add(
                egui::TextEdit::singleline(&mut self.query)
                    .hint_text("Buscar por nome ou categoria")
                    .desired_width(290.),
            );
        });
        u.horizontal(|u| {
            for (i, (_, label)) in CATEGORIES.iter().enumerate() {
                u.selectable_value(&mut self.category, i, *label);
            }
            u.separator();
            u.checkbox(&mut self.direct, "Só instalação direta");
        });
        let q = self.query.trim().to_lowercase();
        let key = CATEGORIES[self.category].0;
        let port = self.port;
        let mut visible: Vec<_> = self
            .items
            .iter()
            .enumerate()
            .filter_map(|(i, m)| {
                let (y, n) = m.votes[port];
                (n > 0
                    && 4 * y >= 3 * n
                    && (key.is_empty() || m.category == key || m.also.iter().any(|x| x == key))
                    && (!self.direct || Package::from_id(&m.id).is_some())
                    && format!("{} {} {}", m.name, m.category, category_label(&m.category))
                        .to_lowercase()
                        .contains(&q))
                .then_some(i)
            })
            .collect();
        visible.sort_by_key(|&i| {
            let m = &self.items[i];
            (m.id != MENYOO, std::cmp::Reverse(m.votes[port].0))
        });
        u.add_space(6.);
        u.colored_label(MUTED,format!("{} mods   ·   Pelo menos 75% de relatos positivos no Port Watch. A compatibilidade pode variar entre versões.",visible.len()));
        u.add_space(8.);
        if visible.is_empty() {
            if self.pending.is_none() {
                u.label("Nenhum resultado para este filtro.");
            }
            return;
        }
        if !visible.iter().any(|&i| self.items[i].id == self.selected) {
            self.selected = self.items[visible[0]].id.clone()
        }
        let h = u.available_height() - 6.;
        u.columns(2, |cols| {
            egui::ScrollArea::vertical()
                .id_salt(("mods-list", port, &q,self.category,self.direct))
                .max_height(h)
                .show(&mut cols[0], |u| {
                    for &i in &visible {
                        let m = &self.items[i];
                        let (y, n) = m.votes[port];
                        let selected = m.id == self.selected;
                        let label = if Package::from_id(&m.id).is_some_and(|p|installed.iter().any(|(pkg,_)|*pkg==p)) {
                            "Instalado"
                        } else if n < 3 {
                            "Poucos relatos"
                        } else {
                            "Compatível"
                        };
                        let width = u.available_width() - 8.;
                        let (r, hit) = u.allocate_exact_size(Vec2::new(width, 61.), Sense::click());
                        u.painter().rect_filled(
                            r,
                            11,
                            if selected {
                                C::from_rgb(74, 49, 61)
                            } else if hit.hovered() {
                                C::from_rgb(54, 44, 60)
                            } else {
                                PANEL
                            },
                        );
                        u.painter().text(
                            r.left_top() + Vec2::new(16., 10.),
                            Align2::LEFT_TOP,
                            m.name.chars().take(44).collect::<String>(),
                            FontId::proportional(16.),
                            if selected { ACCENT } else { PAPER },
                        );
                        u.painter().text(
                            r.left_top() + Vec2::new(16., 34.),
                            Align2::LEFT_TOP,
                            format!("{label}   ·   {y} de {n} positivos   ·   {}", category_label(&m.category)),
                            FontId::proportional(13.),
                            MUTED,
                        );
                        if hit.clicked() {
                            self.selected = m.id.clone()
                        }
                    }
                });
            let m = self.items.iter().find(|m| m.id == self.selected).unwrap();
            let (name, url, desc, id) = (
                m.name.clone(),
                m.picture.clone(),
                m.description.clone(),
                m.id.clone(),
            );
            let (y, n) = m.votes[port];
            egui::ScrollArea::vertical()
                .id_salt(("mod-detail", &id))
                .max_height(h)
                .show(&mut cols[1], |u| {
                    egui::Frame::new()
                        .fill(PANEL)
                        .corner_radius(14)
                        .inner_margin(16)
                        .show(u, |u| {
                            self.preview(u, &url, 146.);
                            u.add_space(8.);
                            u.heading(name);
                            u.colored_label(
                                ACCENT,
                                format!(
                                    "{y} de {n} relatos positivos   ·   {}",
                                    if n < 3 {
                                        "Amostra pequena"
                                    } else {
                                        "Port Watch"
                                    }
                                ),
                            );
                            u.add_space(5.);
if let Some(pkg)=Package::from_id(&id){
let present=installed.iter().any(|(p,_)|*p==pkg);
if present{
u.colored_label(ACCENT,format!("{}   ·   Instalado",pkg.title()));
if u.button("Gerenciar").clicked(){self.explore=false}
}else if pkg.needs_vise() && !installed.contains(&(Package::Vise,true)){
u.label("Requer VISE 0.4.0 ativo.");
if installed.contains(&(Package::Vise,false)) {
if u.button("Gerenciar VISE").clicked(){self.explore=false}
}
}else{
if pkg==Package::Menyoo{
u.horizontal(|u|{for (i,name) in ["Trainer","Co-op","Ambos"].iter().enumerate(){u.selectable_value(mode,i,*name);}});
}
let text=format!("Baixar e instalar {}   ·   {:.1} MB",pkg.title(),pkg.size() as f32/1e6);
if u.add_enabled(ready,egui::Button::new(RichText::new(text).strong().color(BASE)).fill(ACCENT)).on_hover_text("Baixa o pacote do GitHub do autor e verifica o SHA-256. O jogo carregará código do mod.").clicked(){
self.request=Some(pkg)
}
if !ready{u.label("Instale o port e aguarde o fim das tarefas.");}
}
}else{u.colored_label(MUTED,"Instalação manual   ·   Consulte as instruções do autor.");}
u.add_space(5.);
u.label(desc);
u.horizontal(|u|{
                                if u.button("Ver no Port Watch").clicked() { self.site_error = false; self.detail = Some(Detail::open(id.clone())); u.ctx().request_repaint(); }
                            });
                        });
                });
        });
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn local_tab_does_not_fetch_catalog() {
        let mut catalog = Catalog::default();
        let ctx = egui::Context::default();
        let _ = ctx.run(Default::default(), |ctx| {
            egui::CentralPanel::default().show(ctx, |u| catalog.tabs(u));
        });
        assert!(
            !catalog.started
                && catalog.pending.is_none()
                && catalog.photo.is_none()
                && catalog.request.is_none()
        );
    }
    #[test]
    fn filter_smoke() {
        let ctx = egui::Context::default();
        let mut c = Catalog::default();
        c.items = parse(br#"{"mods":[{"name":"Menyoo","id":"menyoo-dx12","category":"menus","also":["multiplayer"],"works":[{"name":"LarpCity","yes":3,"n":4}]},{"id":"manual","category":"graphics","works":[{"name":"LarpCity","yes":1,"n":1}]}]}"#).unwrap();
        for (category, direct, expected) in [
            (1, false, MENYOO),
            (2, true, MENYOO),
            (3, false, "manual"),
            (3, true, ""),
        ] {
            c.category = category;
            c.direct = direct;
            c.selected.clear();
            let _ = ctx.run(Default::default(), |ctx| {
                egui::CentralPanel::default().show(ctx, |ui| c.view(ui, &[], true, &mut 0));
            });
            assert_eq!(c.selected, expected);
        }
    }
    #[test]
    fn separate_ports() {
        let data=br#"{"mods":[{"id":"m","works":[{"name":"LarpCity","yes":3,"n":4},{"name":"larp-amd","yes":0,"n":1}]},{"id":"l","category":"launchers","works":[{"name":"LarpCity","yes":2,"n":2}]},{"id":"vise","category":"hooks","works":[{"name":"LarpCity","yes":9,"n":9}]}]}"#;
        let items = parse(data).unwrap();
        assert_eq!(items.len(), 1);
        assert_eq!(items[0].votes, [(3, 4), (0, 1), (0, 0)]);
        assert!(picture("http://localhost/foo").is_none());
    }
    #[test]
    #[ignore = "requires Port Watch and GitHub"]
    fn live_catalog() {
        let items = parse(&fetch(FEED, 6_000_000).unwrap()).unwrap();
        let m = items.iter().find(|m| m.id == MENYOO).unwrap();
        println!("{} entries, Menyoo {:?}", items.len(), m.votes);
        for (index, name) in PORTS.iter().enumerate() {
            let count = items
                .iter()
                .filter(|it| {
                    let (y, n) = it.votes[index];
                    n > 0 && 4 * y >= 3 * n
                })
                .count();
            println!("{name}: {count}");
        }
        assert!(picture(&m.picture).is_some());
        let data = Detail::open(MENYOO.into())
            .task
            .unwrap()
            .join()
            .unwrap()
            .unwrap();
        assert_eq!(data["id"], MENYOO);
        assert!(data["releases"].as_array().is_some_and(|v| !v.is_empty()));
        assert!(data["gallery"].as_array().is_some_and(|v| !v.is_empty()));
    }
}
#[derive(Default)]
struct Detail {
    id: String,
    show_site: bool,
    tab: usize,
    image: usize,
    data: Option<Result<Value, String>>,
    task: Option<JoinHandle<Result<Value, String>>>,
}

impl Detail {
    fn open(id: String) -> Self {
        let lookup = id.clone();
        let task = std::thread::spawn(move || {
            let bytes = fetch("https://portwatch-vi.xyz/api/lab/mods", 8_000_000)?;
            let mut feed: Value = serde_json::from_slice(&bytes).map_err(|e| e.to_string())?;
            feed["mods"]
                .as_array_mut()
                .and_then(|mods| mods.iter_mut().find(|m| m["id"] == lookup))
                .map(Value::take)
                .ok_or_else(|| "A ficha completa está indisponível.".to_owned())
        });
        Self {
            id,
            show_site: true,
            task: Some(task),
            ..Self::default()
        }
    }
}

impl Catalog {
    pub fn back_from_detail(&mut self) -> bool {
        self.detail.take().is_some()
    }

    fn details(&mut self, u: &mut egui::Ui, mut detail: Detail) {
        if detail.task.as_ref().is_some_and(|task| task.is_finished()) {
            detail.data = detail.task.take().and_then(|task| task.join().ok());
        }
        let Some(item) = self.items.iter().find(|item| item.id == detail.id) else {
            return;
        };
        let name = item.name.clone();
        let description = item.description.clone();
        let picture = item.picture.clone();
        let votes = item.votes;
        let mut back = false;
        let site_url = format!("https://portwatch-vi.xyz/mods/#{}", detail.id);
        u.horizontal(|u| {
            back = u.button("← Voltar ao catálogo").clicked();
            u.heading(name);
            if !self.site_error {
                u.selectable_value(&mut detail.show_site, true, "Página do Port Watch");
                u.selectable_value(&mut detail.show_site, false, "Ficha rápida");
            }
            u.with_layout(egui::Layout::right_to_left(egui::Align::Center), |u| {
                if u.button("Abrir no navegador ↗").clicked() {
                    u.ctx().open_url(egui::OpenUrl::new_tab(format!(
                        "https://portwatch-vi.xyz/mods/#{}",
                        detail.id
                    )));
                }
            });
        });
        if back {
            u.ctx().request_repaint();
            return;
        }
        u.add_space(10.);
        if detail.show_site && !self.site_error {
            let rect = u.available_rect_before_wrap().intersect(u.clip_rect());
            self.site_rect = Some((site_url, rect.shrink(1.)));
            self.detail = Some(detail);
            return;
        }
        if self.site_error {
            u.colored_label(MUTED, "Página integrada indisponível. Abra o site no navegador.");
        }
        u.horizontal(|u| {
            for (i, label) in ["Descrição", "Galeria", "Versões", "Compatibilidade"]
                .into_iter()
                .enumerate()
            {
                u.selectable_value(&mut detail.tab, i, label);
            }
        });
        u.separator();
        if detail.task.is_some() {
            u.ctx().request_repaint_after(Duration::from_millis(100));
            u.horizontal(|u| {
                u.spinner();
                u.label("Carregando ficha do Port Watch…");
            });
        }
        let data = detail.data.as_ref().and_then(|r| r.as_ref().ok());
        egui::ScrollArea::vertical().id_salt(("portwatch-detail", &detail.id, detail.tab)).show(u, |u| {
            match detail.tab {
                0 => {
                    u.label(description);
                    if let Some(body) = data.and_then(|m| m["body"].as_str()).filter(|s| !s.trim().is_empty()) {
                        u.add_space(12.);
                        crate::reader::notes(u, body, &egui::FontFamily::Proportional);
                    }
                }
                1 => {
                    let mut photos = data.and_then(|m| m["gallery"].as_array()).into_iter()
                        .flatten().filter_map(Value::as_str).take(8).collect::<Vec<_>>();
                    if photos.is_empty() && !picture.is_empty() { photos.push(&picture); }
                    if !photos.is_empty() {
                        detail.image = detail.image.min(photos.len() - 1);
                        u.horizontal(|u| {
                            for i in 0..photos.len() {
                                u.selectable_value(&mut detail.image, i, format!("Foto {}", i + 1));
                            }
                        });
                        self.preview(u, photos[detail.image], 340.);
                    } else if detail.task.is_none() {
                        u.label("Nenhuma imagem disponível.");
                    }
                }
                2 => {
                    let releases = data.and_then(|m| m["releases"].as_array());
                    if let Some(releases) = releases.filter(|r| !r.is_empty()) {
                        let mut releases = releases.iter().collect::<Vec<_>>();
                        releases.sort_by_key(|r| std::cmp::Reverse(r["publishedAt"].as_u64().unwrap_or(0)));
                        for release in releases.into_iter().take(25) {
                            u.heading(release["version"].as_str().unwrap_or("Versão"));
                            if let Some(notes) = release["changelog"].as_str() {
                                crate::reader::notes(u, notes, &egui::FontFamily::Proportional);
                            }
                            u.separator();
                        }
                    } else if detail.task.is_none() {
                        u.label("Nenhuma versão disponível na ficha.");
                    }
                }
                _ => {
                    u.label("Relatos da comunidade no Port Watch");
                    for (port, (yes, total)) in PORTS.into_iter().zip(votes) {
                        if total > 0 { u.label(format!("{port} · {yes} de {total} relatos positivos")); }
                    }
                }
            }
            if matches!(detail.data, Some(Err(_))) {
                u.colored_label(MUTED, "Ficha completa indisponível. A versão online pode ser aberta no navegador.");
            }
        });
        self.detail = Some(detail);
    }
}
