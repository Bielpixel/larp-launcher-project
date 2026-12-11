use crate::{jobs::Job, storage::atomic, *};
use std::{ffi::OsStr, sync::mpsc::TryRecvError};
const UPDATE: &str = "launcher/update-larp.ps1";
const WARM: &str = "launcher/warm-cache.ps1";
const APP: &str = "launcher/studio-update.ps1";
pub fn provision(root: &Path) -> io::Result<()> {
    for (file, bytes) in [
        (
            "prepare.ps1",
            include_bytes!("../helpers/prepare.ps1").as_slice(),
        ),
        (
            "studio-update.ps1",
            include_bytes!("../helpers/studio-update.ps1").as_slice(),
        ),
        (
            "update-larp.ps1",
            include_bytes!("../helpers/update-larp.ps1").as_slice(),
        ),
        (
            "warm-cache.ps1",
            include_bytes!("../helpers/warm-cache.ps1").as_slice(),
        ),
        (
            "generated-compiler.ps1",
            include_bytes!("../helpers/generated-compiler.ps1").as_slice(),
        ),
        (
            "launch-series-x.ps1",
            include_bytes!("../helpers/launch-series-x.ps1").as_slice(),
        ),
    ] {
        let dest = root.join("launcher").join(file);
        if fs::read(&dest).ok().as_deref() != Some(bytes) {
            atomic(&dest, bytes)?
        }
    }
    Ok(())
}
#[derive(Default)]
pub struct Studio {
    pub job: Option<Job>,
    pub settings: crate::settings::Settings,
    pub versions: Vec<String>,
    pub notes: std::collections::BTreeMap<String, String>,
    pub stable: String,
    pub notes_tab: usize,
    pub note_tag: String,
    pub app_note_tag: String,
    pub launcher_notes: Option<(String, String)>,
    pub checkpoint: Option<u64>,
    pub cache_result: Option<[u64; 5]>,
    pub check_on_start: bool,
    pub first_setup: bool,
    pub close_requested: bool,
    pub package: String,
    pub follow_check: bool,
    pub port_available: bool,
    pub selected: String,
    pub gpu: String,
    pub driver: String,
    pub game_start: Option<std::time::SystemTime>,
    pub port: String,
    pub app: String,
    pub update_available: bool,
    pub staged: bool,
    pub x: bool,
    pub intro: bool,
    pub workers: i32,
    pub total: u64,
    pub pending: Option<u64>,
    pub phase: String,
    pub last_cache: Option<Instant>,

    pub quit: bool,
}
impl Library {
    pub fn installed(&self) -> bool {
        self.root.join("bin/larp.exe").is_file() && self.root.join("BUILD.txt").is_file()
    }
    pub fn location_ok(&self) -> bool {
        fs::read_to_string(self.root.join("game-dir.txt")).is_ok_and(|s| {
            Path::new(s.trim())
                .join("game_scarlett_master.exe")
                .is_file()
        })
    }
    pub fn primary_title(&self) -> &'static str {
        if self.studio.job.as_ref().is_some_and(|j| j.kind == "game") {
            return if self.studio.close_requested {
                "Forçar fechamento"
            } else {
                "Fechar jogo"
            };
        }
        if self
            .studio
            .job
            .as_ref()
            .is_some_and(|j| j.kind == "prepare")
        {
            return "Acompanhar cache";
        }
        if self.root.join(".larp-update/journal.json").is_file() {
            return "Recuperar instalação";
        }
        if !self.installed() {
            "Instalar o port"
        } else if !self.location_ok() {
            "Localizar o jogo"
        } else if self.root.join("launcher/initial-cache.pending").exists() {
            "Preparar shaders"
        } else {
            "Jogar"
        }
    }
    fn run(&mut self, kind: &'static str, file: &str, args: &[&str]) {
        if self.studio.job.is_some() {
            return;
        }
        if matches!(kind, "prepare" | "install" | "game" | "recover") && jobs::external_runtime() {
            self.notice = "Feche o jogo ou o compilador em execução antes de continuar.".into();
            return;
        }
        let args: Vec<&OsStr> = args.iter().map(OsStr::new).collect();
        match Job::start(kind, &self.root, file, &args) {
            Ok(j) => {
                self.record(format!("Iniciada operação: {kind}"));
                if matches!(kind, "game" | "prepare") {
                    self.studio.total = 0;
                    self.studio.pending = None;
                    self.studio.last_cache = None;
                }
                if kind == "game" {
                    self.studio.close_requested = false;
                    self.studio.game_start =
                        Some(std::time::SystemTime::now() - Duration::from_secs(1));
                }
                self.studio.job = Some(j);
                self.studio.phase = "Iniciando…".into();
                self.notice.clear();
            }
            Err(e) => self.notice = e.to_string(),
        }
    }
    pub fn port_job(&mut self, mode: &str) {
        if mode == "Install" && !self.installed() {
            self.studio.first_setup = true;
        }
        let root = self.root.to_string_lossy().into_owned();
        let tag = self.studio.selected.clone();
        let mut args = vec!["-LarpRoot", &root, "-Mode", mode];
        if !tag.is_empty() {
            args.extend(["-Version", &tag]);
        }
        self.run(
            match mode {
                "Install" => "install",
                "Recover" => "recover",
                _ => "check",
            },
            UPDATE,
            &args,
        )
    }
    fn app_job(&mut self, stage: bool) {
        let exe = std::env::current_exe().unwrap();
        self.run(
            if stage { "stage" } else { "app" },
            APP,
            &[
                "-Mode",
                if stage { "Stage" } else { "Check" },
                "-Exe",
                &exe.to_string_lossy(),
                "-Current",
                env!("CARGO_PKG_VERSION"),
            ],
        );
    }
    pub fn cancel(&mut self) {
        if let Some(j) = self.studio.job.as_mut() {
            if j.kind == "game" && !self.studio.close_requested {
                self.studio.close_requested = true;
                self.notice = match jobs::request_close(j.child.id()) {
                    Ok(()) => {
                        "Fechamento solicitado. Se o jogo continuar aberto, use Forçar fechamento."
                            .into()
                    }
                    Err(e) => e.to_string(),
                };
                self.studio.phase = self.notice.clone();
                return;
            }
            if matches!(j.kind, "prepare" | "game") {
                if let Err(e) = j.cancel() {
                    self.notice = e.to_string()
                }
            }
        }
    }
    pub fn primary(&mut self) {
        if self.studio.job.as_ref().is_some_and(|j| j.kind == "game") {
            self.cancel();
            return;
        }
        if self
            .studio
            .job
            .as_ref()
            .is_some_and(|j| j.kind == "prepare")
        {
            self.page = Page::Cache;
            return;
        }
        if self.root.join(".larp-update/journal.json").is_file() {
            self.page = Page::Updates;
            self.port_job("Recover");
            return;
        }
        if !self.installed() {
            self.studio.first_setup = true;
            self.page = Page::Updates;
            self.port_job("Install");
            return;
        }
        self.find_game_if_needed();
        if !self.location_ok() {
            self.page = Page::Settings;
            self.studio.settings.load(&self.root, 3);
            return;
        }
        if self.root.join("launcher/initial-cache.pending").exists() {
            self.start_preparation();
            return;
        }
        if self.campaign_choice() {
            self.page = Page::Campaign;
            return;
        }
        let root = self.root.to_string_lossy().into_owned();
        let (script, mut args) = if self.studio.x {
            (
                "launcher/launch-series-x.ps1",
                vec!["-LarpRoot", root.as_str()],
            )
        } else {
            ("bin/launch.ps1", vec!["-SeriesS"])
        };
        if self.studio.intro {
            args.push("-Intro");
        }
        self.run("game", script, &args);
    }
    fn find_game_if_needed(&mut self) {
        if !self.location_ok() {
            let paths = settings::game_folders(&self.root);
            if let [path] = paths.as_slice() {
                if let Err(e) = atomic(
                    &self.root.join("game-dir.txt"),
                    path.to_string_lossy().as_bytes(),
                ) {
                    self.notice = e.to_string();
                }
            }
        }
    }
    pub fn campaign_choice(&self) -> bool {
        self.mission == "Escolher campanha"
            && !self
                .root
                .join("data/7952987A/launcher-campaign.txt")
                .is_file()
    }
    pub fn start_preparation(&mut self) {
        self.page = Page::Cache;
        self.diag.eta = None;
        let root = self.root.to_string_lossy().into_owned();
        self.run(
            "prepare",
            "launcher/prepare.ps1",
            &[
                "-LarpRoot",
                &root,
                "-Workers",
                &self.studio.workers.to_string(),
                "-Profile",
                if self.studio.x { "X" } else { "S" },
            ],
        );
    }
    fn line(&mut self, s: String) {
        if let Some((tag, data)) = s.strip_prefix("APPNOTES|").and_then(|s| s.split_once('|')) {
            use base64::Engine;
            if let Ok(bytes) = base64::engine::general_purpose::STANDARD.decode(data) {
                if let Ok(note) = String::from_utf8(bytes) {
                    self.studio.launcher_notes = Some((tag.to_owned(), note));
                }
            }
            return;
        }
        if let Some(x) = s.strip_prefix("RELEASE|") {
            let mut fields = x.split('|');
            if let Some(tag) = fields.next() {
                use base64::Engine;
                if let Some(note) = fields
                    .next()
                    .and_then(|v| base64::engine::general_purpose::STANDARD.decode(v).ok())
                    .and_then(|b| String::from_utf8(b).ok())
                {
                    self.studio.notes.insert(tag.to_string(), note);
                }

                if !self.studio.versions.iter().any(|v| v == tag) {
                    self.studio.versions.push(tag.into())
                }
            }
            return;
        }
        if let Some(x) = s.strip_prefix("DEVICE|") {
            self.studio.gpu = x.split('|').next_back().unwrap_or(x).into();
            return;
        }
        if let Some(x) = s.strip_prefix("RUSTAVAILABLE|") {
            self.studio.update_available = true;
            self.studio.app = format!("Versão {x} disponível.");
            return;
        }
        if s.starts_with("STAGED|") {
            self.studio.staged = true;
            self.studio.app = "Download verificado. Pronto para aplicar.".into();
            return;
        }
        if let Some(x) = s.strip_prefix("STATE|") {
            self.studio.port_available = x.starts_with("available|");
            return;
        }
        if let Some(x) = s.strip_prefix("PACKAGE|") {
            let v: Vec<_> = x.split('|').collect();
            if let [tag, size, date, stage, ..] = v.as_slice() {
                if let Ok(bytes) = size.parse::<u64>() {
                    self.studio.package = format!(
                        "{tag}   ·   {stage}   ·   {:.1} MiB\nPublicado em {date}",
                        bytes as f64 / 1048576.
                    );
                }
            }

            if self.studio.selected.is_empty() {
                self.studio.stable = x.split('|').next().unwrap_or("").into();
            }
            return;
        }
        let text = s
            .strip_prefix("OK|")
            .or_else(|| s.strip_prefix("ERROR|"))
            .or_else(|| s.strip_prefix("ERRO|"))
            .unwrap_or(&s)
            .to_owned();
        if self
            .studio
            .job
            .as_ref()
            .is_some_and(|j| matches!(j.kind, "app" | "stage"))
        {
            self.studio.app = text.clone();
        }
        if self
            .studio
            .job
            .as_ref()
            .is_some_and(|j| matches!(j.kind, "check" | "install" | "recover"))
        {
            self.studio.port = text.clone();
        }
        self.record(text.clone());
        self.studio.phase = text;
    }
    pub fn poll(&mut self) {
        if self.studio.job.is_none() {
            return;
        }
        let mut drained = false;
        for _ in 0..128 {
            match self.studio.job.as_ref().unwrap().rx.try_recv() {
                Ok(s) => self.line(s),
                Err(TryRecvError::Disconnected) => {
                    drained = true;
                    break;
                }
                Err(TryRecvError::Empty) => break,
            }
        }
        if self
            .studio
            .job
            .as_ref()
            .is_some_and(|j| j.kind == "prepare")
            && self
                .studio
                .last_cache
                .is_none_or(|x| x.elapsed() > Duration::from_secs(1))
        {
            self.studio.last_cache = Some(Instant::now());
            if let Ok(txt) = tail(&self.root.join("launcher/offline-cache.log")) {
                for l in txt.lines() {
                    let v: Vec<_> = l.split_whitespace().collect();
                    match v.as_slice() {
                        ["offline-queued", a, b, _] => {
                            self.studio.total = a
                                .parse::<u64>()
                                .unwrap_or(0)
                                .saturating_add(b.parse().unwrap_or(0))
                        }
                        ["offline-pending", n] => self.studio.pending = n.parse().ok(),
                        _ => {}
                    }
                }
            }
        }
        if self.studio.job.as_ref().is_some_and(|j| j.kind == "game")
            && self
                .studio
                .last_cache
                .is_none_or(|t| t.elapsed() >= Duration::from_secs(1))
        {
            self.studio.last_cache = Some(Instant::now());
            for name in ["logs/play.log", "logs/play.log.err"] {
                let path = self.root.join(name);
                if fs::metadata(&path).and_then(|m| m.modified()).ok() > self.studio.game_start {
                    if let Ok(log) = tail(&path) {
                        self.studio.read_game_queue(&log);
                    }
                }
            }
        }
        if !drained {
            return;
        }
        let result = self.studio.job.as_mut().unwrap().child.try_wait();
        let Ok(Some(status)) = result else { return };
        let j = self.studio.job.take().unwrap();
        if j.cancelled {
            self.notice = "Operação interrompida.".into();
        } else if !status.success() {
            self.notice = format!("Falha · {}", self.studio.phase);
            if j.kind == "prepare" {
                if let Ok(err) = tail(&self.root.join("launcher/offline-cache.err.log")) {
                    if let Some(s) = err.lines().last() {
                        self.notice = format!("Falha · {s}")
                    }
                }
            }
        } else {
            self.notice = match j.kind {
                "game" => "Sessão encerrada.".into(),
                "prepare" => "Preparação concluída.".into(),
                _ => self.studio.phase.clone(),
            };
            if j.kind == "prepare" {
                self.studio.pending = Some(0);
            }
            if j.kind == "prepare" && self.campaign_choice() {
                self.page = Page::Campaign;
                self.studio.first_setup = false;
            }
            if j.kind == "install" {
                self.refresh();
                self.find_game_if_needed();
                let hist = self.root.join("launcher/version-history.tsv");
                let mut data = fs::read_to_string(&hist).unwrap_or_default();
                if !self.build.is_empty()
                    && data.lines().last().and_then(|l| l.split('\t').nth(1))
                        != Some(self.build.as_str())
                {
                    data += &format!(
                        "{}\t{}\tInstalada pelo launcher\n",
                        chrono::Local::now().to_rfc3339(),
                        self.build
                    );
                    if let Err(e) = atomic(&hist, data.as_bytes()) {
                        self.notice = e.to_string();
                    }
                }
                if !self.location_ok() {
                    self.page = Page::Settings;
                    self.studio.settings.load(&self.root, 3)
                } else if self.studio.first_setup {
                    self.start_preparation()
                } else {
                    self.page = Page::Cache;
                }
            }
        }
        self.refresh();
        if j.kind == "check" && self.studio.follow_check {
            self.studio.follow_check = false;
            self.app_job(false)
        }
    }
    pub fn section_head(&self, ui: &mut egui::Ui, title: &str, sub: &str) {
        let (r, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 102.), Sense::hover());
        let p = ui.painter();
        p.add(
            egui::epaint::RectShape::filled(r, 14, C::WHITE).with_texture(
                self.art.id(),
                Rect::from_min_max(Pos2::new(0., 0.46), Pos2::new(1., 0.76)),
            ),
        );
        p.rect_filled(r, 14, C::from_black_alpha(115));
        p.text(
            r.left_top() + Vec2::new(22., 14.),
            Align2::LEFT_TOP,
            sub,
            FontId::proportional(13.),
            ACCENT,
        );
        p.text(
            r.left_bottom() + Vec2::new(22., -13.),
            Align2::LEFT_BOTTOM,
            title,
            FontId::new(35., self.display.clone()),
            PAPER,
        );
        ui.add_space(10.);
    }
    pub fn updates(&mut self, ui: &mut egui::Ui) {
        self.section_head(ui, "Atualizações", "DISTRIBUIÇÃO   /   GITHUB");
        ui.horizontal(|u| {
            for (idx, label) in [
                (0, "Verificar atualização"),
                (3, "Histórico deste PC"),
                (1, "Versões do projeto"),
                (2, "O que mudou no launcher"),
            ] {
                u.selectable_value(&mut self.studio.notes_tab, idx, label);
            }
        });
        if self.studio.notes_tab == 3 {
            let entries = fs::read_to_string(self.root.join("launcher/version-history.tsv"))
                .unwrap_or_default();
            ui.columns(2, |cols| {
                cols[0].heading("Histórico deste PC");
                egui::ScrollArea::vertical()
                    .id_salt("hist-list")
                    .show(&mut cols[0], |u| {
                        if entries.is_empty() {
                            u.label("Ainda não há versões registradas neste PC.");
                        }
                        for row in entries.lines().rev() {
                            let mut fields = row.split('\t');
                            let date = fields.next().unwrap_or("");
                            let tag = fields.next().unwrap_or("");
                            if self.diag.history.is_empty() {
                                self.diag.history = tag.to_owned();
                            }
                            if u.selectable_label(
                                self.diag.history == tag,
                                format!("{tag}   ·   {}", date.split('T').next().unwrap_or(date)),
                            )
                            .clicked()
                            {
                                self.diag.history = tag.to_owned();
                            }
                        }
                    });
                egui::ScrollArea::vertical()
                    .id_salt(("hist-note", &self.diag.history))
                    .show(&mut cols[1], |u| {
                        u.heading(&self.diag.history);
                        if let Some(note) = self.studio.notes.get(&self.diag.history) {
                            reader::notes(u, note, &self.display);
                        } else {
                            u.label("Não há notas locais para esta versão.");
                        }
                    });
            });
            return;
        }
        if self.studio.notes_tab != 0 {
            let port = self.studio.notes_tab == 1;
            let mut entries: Vec<(&str, &str)> = Vec::new();
            if port {
                for tag in &self.studio.versions {
                    if let Some(note) = self.studio.notes.get(tag) {
                        entries.push((tag, note));
                    }
                }
                for (tag, note) in self.studio.notes.iter().rev() {
                    if !entries.iter().any(|(t, _)| t == tag) {
                        entries.push((tag, note));
                    }
                }
            } else {
                if let Some((tag, note)) = &self.studio.launcher_notes {
                    entries.push((tag, note));
                }
                for part in include_str!("../assets/cinema-changelog.md")
                    .split("\n## ")
                    .skip(1)
                {
                    if let Some((heading, body)) = part.split_once('\n') {
                        entries.push((heading.trim(), body.trim()));
                    }
                }
            }
            let selected = if port {
                &mut self.studio.note_tag
            } else {
                &mut self.studio.app_note_tag
            };
            if !entries.iter().any(|(tag, _)| tag == selected) {
                *selected = entries
                    .iter()
                    .find(|(tag, _)| port && *tag == self.build)
                    .or(entries.first())
                    .map_or("", |e| e.0)
                    .to_owned();
            }
            let mut consult = false;
            ui.columns(2, |cols| {
                egui::ScrollArea::vertical()
                    .id_salt(("versions", port))
                    .show(&mut cols[0], |u| {
                        if entries.is_empty() {
                            u.label("Nenhuma versão na lista.");
                            consult = u.button("Verificar atualização").clicked();
                        }
                        for (tag, _) in &entries {
                            if u.selectable_label(*selected == *tag, *tag).clicked() {
                                *selected = (*tag).into();
                            }
                        }
                    });
                egui::ScrollArea::vertical()
                    .id_salt(("version-notes", port, selected.as_str()))
                    .show(&mut cols[1], |u| {
                        if let Some((title, body)) = entries.iter().find(|(tag, _)| tag == selected)
                        {
                            u.heading(*title);
                            u.separator();
                            reader::notes(u, body, &self.display);
                        }
                    });
            });
            if consult {
                self.port_job("Check");
            }
            return;
        }
        let idle = self.studio.job.is_none();
        ui.columns(2, |cols| {
            egui::Frame::new()
                .fill(PANEL)
                .corner_radius(14)
                .inner_margin(20)
                .show(&mut cols[0], |u| {
                    u.set_min_width(u.available_width() - 1.);
                    u.heading("Port LarpCity");
                    u.label(if self.build.is_empty() {
                        "Primeira instalação"
                    } else {
                        &self.build
                    });
                    if !self.studio.gpu.is_empty() {
                        u.label(&self.studio.gpu);
                    }
                    u.add_space(12.);
                    egui::ComboBox::from_id_salt("releases")
                        .selected_text(if self.studio.selected.is_empty() {
                            "Estável recomendada"
                        } else {
                            &self.studio.selected
                        })
                        .show_ui(u, |u| {
                            u.selectable_value(
                                &mut self.studio.selected,
                                String::new(),
                                "Estável recomendada",
                            );
                            for tag in &self.studio.versions {
                                u.selectable_value(&mut self.studio.selected, tag.clone(), tag);
                            }
                        });
                    let recover = self.root.join(".larp-update/journal.json").exists();
                    u.add_space(12.);
                    if u.add_enabled(
                        idle,
                        egui::Button::new(
                            RichText::new(if recover {
                                "Recuperar instalação"
                            } else if self.installed() {
                                "Aplicar atualização"
                            } else {
                                "Instalar pacote FULL"
                            })
                            .color(BASE)
                            .strong(),
                        )
                        .fill(ACCENT),
                    )
                    .clicked()
                    {
                        self.port_job(if recover { "Recover" } else { "Install" })
                    }
                    if u.add_enabled(idle, egui::Button::new("Consultar versões"))
                        .clicked()
                    {
                        self.studio.versions.clear();
                        self.port_job("Check")
                    }
                    u.add_space(8.);
                    u.label(&self.studio.port);
                    u.label(&self.studio.package);
                });
            egui::Frame::new()
                .fill(PANEL)
                .corner_radius(14)
                .inner_margin(20)
                .show(&mut cols[1], |u| {
                    u.set_min_width(u.available_width() - 1.);
                    u.label(RichText::new("REPOSITÓRIO DO LAUNCHER").color(ACCENT));
                    u.heading("Larp Launcher Project");
                    u.hyperlink_to(
                        "Abrir GitHub  ↗",
                        "https://github.com/Bielpixel/larp-launcher-project",
                    );
                    if u.button("O que mudou").clicked() {
                        self.studio.notes_tab = 2;
                    }
                    u.label(format!("Rust   ·   {}", env!("CARGO_PKG_VERSION")));
                    u.add_space(12.);
                    if u.add_enabled(idle, egui::Button::new("Verificar launcher"))
                        .clicked()
                    {
                        self.studio.update_available = false;
                        self.app_job(false)
                    }
                    if self.studio.update_available
                        && !self.studio.staged
                        && u.add_enabled(idle, egui::Button::new("Baixar atualização"))
                            .clicked()
                    {
                        self.app_job(true)
                    }
                    if self.studio.staged
                        && u.add_enabled(idle, egui::Button::new("Reiniciar e aplicar"))
                            .clicked()
                    {
                        let exe = std::env::current_exe().unwrap();
                        let result = jobs::powershell(&self.root, &self.root.join(APP))
                            .args(["-Mode", "Apply", "-Exe"])
                            .arg(exe)
                            .args(["-ParentId", &std::process::id().to_string()])
                            .spawn();
                        match result {
                            Ok(_) => {
                                self.studio.quit = true;
                                u.ctx().send_viewport_cmd(egui::ViewportCommand::Close)
                            }
                            Err(e) => self.notice = e.to_string(),
                        }
                    }
                    u.add_space(8.);
                    u.label(&self.studio.app);
                    if u.checkbox(&mut self.studio.check_on_start, "Verificar ao abrir")
                        .changed()
                    {
                        if let Err(e) = atomic(
                            &self.root.join("launcher/studio-auto-check"),
                            if self.studio.check_on_start {
                                b"1"
                            } else {
                                b"0"
                            },
                        ) {
                            self.notice = e.to_string();
                        }
                    }
                });
        });
    }
    pub fn cache(&mut self, ui: &mut egui::Ui) {
        self.section_head(ui, "Cache de shaders", "LARP   /   CINEMA");
        if ui.button("Caminhos").clicked() {
            self.page = Page::Settings;
            self.studio.settings.load(&self.root, 3);
        }
        let busy = self.studio.job.is_some();
        let preparing = self
            .studio
            .job
            .as_ref()
            .is_some_and(|j| j.kind == "prepare");
        if !preparing && self.studio.cache_result.is_none() {
            if let Some(n) = self.studio.checkpoint {
                ui.label(format!(
                    "{n} entradas no último índice salvo. A preparação pode ser retomada."
                ));
            }
        }
        if preparing || self.studio.cache_result.is_some() {
            egui::Frame::new()
                .fill(C::from_rgb(51, 35, 48))
                .corner_radius(16)
                .inner_margin(22)
                .show(ui, |u| {
                    u.set_min_width(u.available_width() - 1.);
                    u.label(
                        RichText::new(if preparing {
                            "EM PREPARAÇÃO"
                        } else {
                            "ÚLTIMA PREPARAÇÃO"
                        })
                        .color(ACCENT),
                    );
                    if preparing {
                        let total = self.studio.total;
                        if let Some(left) = self.studio.pending.filter(|_| total > 0) {
                            let done = total.saturating_sub(left);
                            u.heading(format!("{done} de {total} pipelines"));
                            let (t, initial) = *self.diag.eta.get_or_insert((Instant::now(), left));
                            let made = initial.saturating_sub(left);
                            if made > 0 && t.elapsed().as_secs() > 1 {
                                let secs =
                                    (left as f64 * t.elapsed().as_secs_f64() / made as f64) as u64;
                                u.label(format!(
                                    "Tempo restante estimado · {} min {:02} s",
                                    secs / 60,
                                    secs % 60
                                ));
                            } else {
                                u.label("Calculando tempo restante…");
                            }
                            u.add(
                                egui::ProgressBar::new(done as f32 / total as f32)
                                    .fill(ACCENT)
                                    .show_percentage(),
                            );
                        } else {
                            u.horizontal(|u| {
                                u.spinner();
                                u.label("Aguardando a contagem do compilador");
                            });
                        }
                    } else if let Some([total, new, reused, missing, failed]) =
                        self.studio.cache_result
                    {
                        u.label(
                            RichText::new(format!("{total} pipelines processados"))
                                .font(FontId::new(28., self.display.clone())),
                        );
                        u.add_space(8.);
                        u.columns(4, |cols| {
                            for (col, (n, label)) in cols.iter_mut().zip([
                                (reused, "Reaproveitados"),
                                (new, "Novos"),
                                (missing, "Sem shader"),
                                (failed, "Sem resultado"),
                            ]) {
                                col.label(RichText::new(n.to_string()).color(ACCENT).size(21.));
                                col.label(label);
                            }
                        });
                    }
                });
            ui.add_space(10.);
        }
        egui::Frame::new().fill(PANEL).corner_radius(16).inner_margin(22).show(ui,|u|{
 u.set_min_width(u.available_width()-1.);u.heading(if preparing{"Preparação em andamento"}else{"Compilador offline"});u.add_space(8.);
 u.label(if !self.installed(){"Instale o port para obter o compilador compatível."}else if !self.location_ok(){"Selecione primeiro a pasta que contém o jogo."}else{"Na primeira preparação, o jogo poderá abrir brevemente para registrar o catálogo."});
 u.add_space(12.);u.horizontal(|u|{u.label("Threads");for n in [0,2,4,6,8]{u.add_enabled_ui(!busy,|u|{u.selectable_value(&mut self.studio.workers,n,if n==0{"Auto".into()}else{n.to_string()});});}});
 let root=self.root.to_string_lossy().into_owned();u.add_space(12.);
 if preparing{if u.button("Parar preparação").clicked(){self.cancel()}}
 else if !self.installed(){if u.button("Ir para instalação").clicked(){self.page=Page::Updates}}
 else if !self.location_ok(){if u.button("Selecionar pasta do jogo").clicked(){self.page=Page::Settings;self.studio.settings.load(&self.root,3)}}
 else{u.horizontal(|u|{
 if u.add_enabled(!busy,egui::Button::new("Preparar shaders")).clicked(){self.start_preparation()}
 for(label,arg)in [("Verificar compilador","-Inspect"),("Instalar compilador","-InstallCompiler")]{if u.add_enabled(!busy,egui::Button::new(label)).clicked(){self.run("probe",WARM,&["-LarpRoot",&root,arg])}}
 });}
 });
    }
}

impl Studio {
    fn read_game_queue(&mut self, log: &str) {
        use std::sync::LazyLock;
        static QUEUE: LazyLock<regex::Regex> = LazyLock::new(|| {
            regex::Regex::new(r"\bqueued=(\d+)\s+quad_mask_variants=(\d+)").unwrap()
        });
        static LEFT: LazyLock<regex::Regex> =
            LazyLock::new(|| regex::Regex::new(r"\((\d+) being made\)").unwrap());
        for line in log.lines() {
            if let Some(c) = QUEUE.captures(line) {
                if let (Ok(a), Ok(b)) = (c[1].parse::<u64>(), c[2].parse::<u64>()) {
                    self.total = a.saturating_add(b);
                    self.pending = Some(self.total);
                }
            }
            if let Some(c) = LEFT.captures(line) {
                if let Ok(n) = c[1].parse() {
                    self.pending = Some(n);
                }
            }
        }
    }
}
#[cfg(test)]
mod queue_tests {
    use super::*;
    #[test]
    fn preview_follows_game_queue() {
        let mut s = Studio::default();
        s.read_game_queue("pipelines are queued queued=90 quad_mask_variants=10\n(64 being made)");
        assert_eq!((s.total, s.pending), (100, Some(64)));
        s.read_game_queue("(0 being made)");
        assert_eq!(s.pending, Some(0));
    }
}
