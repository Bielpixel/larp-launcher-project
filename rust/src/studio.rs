use crate::{jobs::Job, storage::atomic, *};
use std::{ffi::OsStr, sync::mpsc::TryRecvError};
const UPDATE: &str = "launcher/update-larp.ps1";
const WARM: &str = "launcher/warm-cache.ps1";
const APP: &str = "launcher/studio-update.ps1";
pub fn provision(root: &Path) -> io::Result<()> {
    settings::repair_game_path(root)?;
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
    pub port_preview: String,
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
    pub port_current: bool,
    pub port_error: bool,
    pub install_error: bool,
    pub compiler_status: String,
    pub compiler_available: bool,
    pub selected: String,
    pub gpu: String,
    pub driver: String,
    pub game_start: Option<std::time::SystemTime>,
    pub port: String,
    pub app: String,
    pub beta_channel: bool,
    pub app_target: String,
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
        self.studio.port_preview.clear();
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
        let target = if stage { self.studio.app_target.clone() } else { "check".to_string() };
        self.studio.update_available = false;
        self.studio.app_target.clear();
        self.studio.staged = false;
        self.studio.app = if stage { "Baixando e verificando…" } else { "Consultando o GitHub…" }.into();
        let exe = std::env::current_exe().unwrap();
        self.run(
            if stage { "stage" } else { "app" },
            APP,
            &[
                "-Mode",
                if stage { "Stage" } else { "Check" },
                "-Exe",
                &exe.to_string_lossy(),
                "-Channel",
                if self.studio.beta_channel { "beta" } else { "stable" },
                "-Target",
                &target,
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
            self.studio.app_target = x.to_string();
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
            self.studio.port_current = x.starts_with("current|");
            self.studio.port_error = false;
            return;
        }
        if let Some(tag) = s.strip_prefix("PREVIEW|") {
            self.studio.port_preview = tag.to_owned();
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
        if self
            .studio
            .job
            .as_ref()
            .is_some_and(|j| matches!(j.kind, "probe" | "prepare"))
        {
            if let Some((tag, message)) = s.split_once('|') {
                if matches!(tag, "AVAILABLE" | "OK" | "ERRO" | "ERROR") {
                    self.studio.compiler_available = tag == "AVAILABLE";
                    self.studio.compiler_status = message.into();
                }
            }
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
            self.studio.port_error = s.starts_with("ERROR|") || s.starts_with("ERRO|");
            self.studio.install_error = self.studio.port_error
                && self.studio.job.as_ref().is_some_and(|j| j.kind == "install");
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
    pub fn section_head(&self, ui: &mut egui::Ui, title: &str, _sub: &str) {
        let (r, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 96.), Sense::hover());
        let p = ui.painter();
        p.add(
            egui::epaint::RectShape::filled(r, 14, C::WHITE).with_texture(
                self.art.id(),
                Rect::from_min_max(Pos2::new(0., 0.46), Pos2::new(1., 0.76)),
            ),
        );
        p.rect_filled(r, 14, C::from_black_alpha(115));
        p.text(
            r.left_top() + Vec2::new(36., 10.),
            Align2::LEFT_TOP,
            "LARP   /   CINEMA",
            FontId::proportional(13.),
            ACCENT,
        );
        p.text(
            r.left_bottom() + Vec2::new(36., -13.),
            Align2::LEFT_BOTTOM,
            title,
            FontId::proportional(36.),
            PAPER,
        );
        ui.add_space(10.);
    }
    pub fn updates(&mut self, ui: &mut egui::Ui) {
        self.section_head(
            ui,
            match self.studio.notes_tab {
                1 => "Versões do projeto",
                2 => "O que mudou no launcher",
                3 => "Histórico de atualizações",
                _ => "Atualizações",
            },
            "LARP   /   CINEMA",
        );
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
        let area = cinema_body(ui);
        let top = Rect::from_min_size(area.min, Vec2::new(area.width(), 188.));
        let lower = Rect::from_min_max(top.left_bottom() + Vec2::new(0., 10.), area.max);
        let gap = 6.;
        let package = Rect::from_min_max(lower.min, Pos2::new(lower.center().x - gap, lower.max.y));
        let project = Rect::from_min_max(Pos2::new(lower.center().x + gap, lower.min.y), lower.max);
        let recover = self.root.join(".larp-update/journal.json").is_file();
        let fresh = !self.installed();
        let different = !self.studio.selected.is_empty() && self.studio.selected != self.build;
        let install = fresh || self.studio.port_available || different;
        let mut u = cinema_card(ui, top, "release");
        u.horizontal(|u| {
            cinema_kicker(u, "LARP CITY   /   CANAL OFICIAL");
            u.with_layout(egui::Layout::right_to_left(egui::Align::Center), |u| {
                if u.checkbox(
                    &mut self.studio.check_on_start,
                    "Verificar ao abrir o launcher",
                )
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
        let title = if recover {
            "Recuperar instalação"
        } else if self.studio.port_error {
            if self.studio.install_error { "Falha na instalação" } else { "Consulta indisponível" }
        } else if fresh {
            "Instalação do port"
        } else if install {
            "Atualização disponível"
        } else if self.studio.port_current {
            "Versão estável em dia"
        } else {
            "Verificar versão"
        };
        u.label(RichText::new(title).size(26.).strong());
        u.label(if self.studio.port.is_empty() {
            "Consulte o repositório para encontrar o pacote compatível com sua placa de vídeo."
        } else {
            &self.studio.port
        });
        if !self.studio.port_preview.is_empty() && self.studio.selected.is_empty() {
            u.label(format!(
                "Pré-release {} disponível no seletor de versões.",
                self.studio.port_preview
            ));
        }
        u.horizontal(|u| {
            let (label, mode) = if recover {
                ("Recuperar instalação", "Recover")
            } else if install {
                (
                    if fresh {
                        "Instalar pacote FULL"
                    } else {
                        "Aplicar atualização"
                    },
                    "Install",
                )
            } else {
                ("Verificar agora", "Check")
            };
            if cinema_primary(u, idle, label) {
                self.port_job(mode);
            }
            if u.button("Notas da versão").clicked() {
                self.studio.note_tag = if self.studio.selected.is_empty() {
                    self.studio.stable.clone()
                } else {
                    self.studio.selected.clone()
                };
                self.studio.notes_tab = 1;
            }
        });
        let mut u = cinema_card(ui, package, "package");
        cinema_kicker(&mut u, "RUNTIME");
        u.heading("Pacote do port");
        u.label(if self.studio.package.is_empty() {
            "Os detalhes do pacote aparecem após a consulta."
        } else {
            &self.studio.package
        });
        let mut actions = card_bottom(&mut u, package, 44.);
        actions.horizontal(|u| {
            egui::ComboBox::from_id_salt("releases")
                .width(170.)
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
            if u.add_enabled(idle, egui::Button::new("Consultar versões"))
                .clicked()
            {
                self.port_job("Check");
            }
        });
        let mut u = cinema_card(ui, project, "project");
        cinema_kicker(&mut u, "REPOSITÓRIO DO LAUNCHER");
        u.heading("Larp Launcher Project");
        u.label(format!(
            "Versão instalada   ·   {}",
            env!("CARGO_PKG_VERSION")
        ));
        let mut beta = self.studio.beta_channel;
        u.add_enabled_ui(idle, |ui| {
            ui.horizontal(|ui| {
                ui.label("Canal");
                ui.selectable_value(&mut beta, false, "Estável");
                ui.selectable_value(&mut beta, true, "Beta").on_hover_text("Inclui versões experimentais e estáveis.");
            });
        });
        if beta != self.studio.beta_channel {
            let path = self.root.join("launcher/studio-channel.txt");
            match atomic(&path, if beta { b"beta" } else { b"stable" }) {
                Ok(()) => {
                    self.studio.beta_channel = beta;
                    self.studio.launcher_notes = None;
                    self.studio.app_note_tag.clear();
                    self.app_job(false);
                }
                Err(e) => self.notice = format!("Não foi possível salvar o canal. {e}"),
            }
        }
        u.label(&self.studio.app);
        let mut actions = card_bottom(&mut u, project, 44.);
        actions.horizontal(|u| {
            if cinema_primary(u, true, "Abrir GitHub  ↗") {
                u.ctx().open_url(egui::OpenUrl::new_tab(
                    "https://github.com/Bielpixel/larp-launcher-project",
                ));
            }
            if u.button("O que mudou").clicked() {
                self.studio.notes_tab = 2;
            }
            let label = if self.studio.staged {
                "Reiniciar e aplicar"
            } else if self.studio.update_available {
                if !self.studio.beta_channel && env!("CARGO_PKG_VERSION").contains("-beta.") {
                    "Voltar à estável"
                } else {
                    "Baixar atualização"
                }
            } else {
                "Verificar launcher"
            };
            if u.add_enabled(idle, egui::Button::new(label)).clicked() {
                if self.studio.staged {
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
                } else {
                    self.app_job(self.studio.update_available);
                }
            }
        });
    }
    pub fn cache(&mut self, ui: &mut egui::Ui) {
        self.section_head(ui, "Cache de shaders", "LARP   /   CINEMA");
        let area = cinema_body(ui);
        let bottom = Rect::from_min_max(Pos2::new(area.left(), area.bottom() - 66.), area.max);
        let top = Rect::from_min_max(area.min, Pos2::new(area.right(), bottom.top() - 10.));
        let split = top.left() + top.width() * 0.65;
        let left = Rect::from_min_max(top.min, Pos2::new(split - 10., top.bottom()));
        let right = Rect::from_min_max(Pos2::new(split, top.top()), top.max);
        let busy = self.studio.job.is_some();
        let preparing = self
            .studio
            .job
            .as_ref()
            .is_some_and(|j| j.kind == "prepare");
        let mut u = cinema_card(ui, left, "summary");
        cinema_kicker(&mut u, "CACHE DE SHADERS");
        u.add_space(10.);
        u.label(RichText::new("Preparação offline").size(30.).strong());
        u.add_space(13.);
        if preparing {
            if let Some(left) = self.studio.pending.filter(|_| self.studio.total > 0) {
                let total = self.studio.total;
                let done = total.saturating_sub(left);
                u.add(
                    egui::ProgressBar::new(done as f32 / total as f32)
                        .desired_height(8.)
                        .fill(ACCENT),
                );
                u.label(
                    RichText::new(format!(
                        "{done} de {total} pipelines   ·   {:.1}%",
                        100. * done as f64 / total as f64
                    ))
                    .strong(),
                );
                let (t, initial) = *self.diag.eta.get_or_insert((Instant::now(), left));
                let made = initial.saturating_sub(left);
                if made > 0 && t.elapsed().as_secs() > 1 {
                    let secs = (left as f64 * t.elapsed().as_secs_f64() / made as f64) as u64;
                    u.label(
                        RichText::new(format!(
                            "Tempo restante estimado   ·   {} min {:02} s",
                            secs / 60,
                            secs % 60
                        ))
                        .color(ACCENT),
                    );
                } else {
                    u.label("Calculando tempo restante…");
                }
            } else {
                u.horizontal(|u| {
                    u.spinner();
                    u.label("Aguardando a contagem do compilador…");
                });
            }
        } else if let Some([total, new, reused, missing, failed]) = self.studio.cache_result {
            u.label(format!("{total} pipelines processados"));
            u.label(format!("{new} novos   ·   {reused} reaproveitados   ·   {missing} sem shader   ·   {failed} sem resultado"));
        } else if let Some(n) = self.studio.checkpoint {
            u.label(format!(
                "{n} entradas no último índice salvo. A preparação pode ser retomada."
            ));
        } else {
            u.label("Nenhuma preparação registrada.");
        }
        let mut u = cinema_card(ui, right, "verification");
        u.heading("Verificação da instalação");
        let installed = self.installed();
        let located = self.location_ok();
        let root = self.root.to_string_lossy().into_owned();
        u.add_space(10.);
        u.label(if !installed {
            "Instale o port para obter o compilador compatível."
        } else if !located {
            "Selecione a pasta do jogo em Caminhos."
        } else if !self.studio.compiler_status.is_empty() {
            &self.studio.compiler_status
        } else {
            "Verifique a instalação e o preparador compatível com este runtime."
        });
        u.add_space(20.);
        let available = self.studio.compiler_available;
        if u.add_enabled(
            !busy && installed,
            egui::Button::new(if available {
                "Instalar compilador"
            } else {
                "Verificar instalação"
            }),
        )
        .clicked()
        {
            self.run(
                "probe",
                WARM,
                &[
                    "-LarpRoot",
                    &root,
                    if available {
                        "-InstallCompiler"
                    } else {
                        "-Inspect"
                    },
                ],
            );
        }
        let mut controls = cinema_card(ui, bottom, "cache-controls");
        controls.horizontal_centered(|u| {
            let action = if preparing {
                "Parar preparação"
            } else if !installed {
                "Ir para instalação"
            } else if !located {
                "Selecionar pasta do jogo"
            } else {
                "Preparar cache"
            };
            if cinema_primary(u, preparing || !busy, action) {
                if preparing {
                    self.cancel()
                } else if !installed {
                    self.page = Page::Updates;
                    self.studio.notes_tab = 0;
                } else if located {
                    self.start_preparation()
                } else {
                    self.studio.settings.load(&self.root, 3);
                    self.page = Page::Settings;
                }
            }
            if u.button("Caminhos").clicked() {
                self.page = Page::Settings;
                self.studio.settings.load(&self.root, 3);
            }
            u.with_layout(egui::Layout::right_to_left(egui::Align::Center), |u| {
                u.add_enabled_ui(!busy, |u| {
                    egui::ComboBox::from_id_salt("workers")
                        .width(145.)
                        .selected_text(worker_name(self.studio.workers))
                        .show_ui(u, |u| {
                            for n in [0, 2, 4, 6, 8] {
                                u.selectable_value(&mut self.studio.workers, n, worker_name(n));
                            }
                        });
                });
                u.label("Threads de compilação");
            });
        });
    }
}

fn worker_name(n: i32) -> String {
    if n == 0 {
        "Automático".into()
    } else {
        n.to_string()
    }
}
fn cinema_body(ui: &egui::Ui) -> Rect {
    ui.available_rect_before_wrap().shrink2(Vec2::new(18., 5.))
}
fn cinema_card(parent: &mut egui::Ui, rect: Rect, id: &str) -> egui::Ui {
    parent.painter().rect(
        rect,
        12,
        PANEL,
        egui::Stroke::new(1.0_f32, C::from_rgb(73, 58, 78)),
        egui::StrokeKind::Inside,
    );
    parent.new_child(
        egui::UiBuilder::new()
            .id_salt(id)
            .max_rect(rect.shrink2(Vec2::new(22., if rect.height() < 80. { 8. } else { 18. }))),
    )
}
fn card_bottom(parent: &mut egui::Ui, rect: Rect, height: f32) -> egui::Ui {
    parent.new_child(
        egui::UiBuilder::new()
            .id_salt("actions")
            .max_rect(Rect::from_min_max(
                Pos2::new(rect.left() + 22., rect.bottom() - height - 12.),
                rect.max - Vec2::new(22., 12.),
            )),
    )
}
fn cinema_kicker(ui: &mut egui::Ui, title: &str) {
    ui.label(RichText::new(title).color(ACCENT).size(13.).strong());
}
fn cinema_primary(ui: &mut egui::Ui, enabled: bool, label: &str) -> bool {
    ui.add_enabled(
        enabled,
        egui::Button::new(RichText::new(label).color(BASE).strong())
            .fill(ACCENT)
            .min_size(Vec2::new(145., 38.)),
    )
    .clicked()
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
