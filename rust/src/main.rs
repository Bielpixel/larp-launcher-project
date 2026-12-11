#![windows_subsystem = "windows"]

mod diagnostics;
mod island;
mod jobs;
mod reader;
mod settings;
mod storage;
mod studio;
use eframe::egui::{self, Align2, Color32 as C, FontId, Pos2, Rect, RichText, Sense, Vec2};
use std::{
    fs,
    io::{self, Read, Seek, SeekFrom},
    path::{Path, PathBuf},
    time::{Duration, Instant},
};

const PAPER: C = C::from_rgb(250, 244, 237);
const MUTED: C = C::from_rgb(186, 178, 190);
const ACCENT: C = C::from_rgb(255, 173, 148);
const PANEL: C = C::from_rgb(39, 33, 46);
const BASE: C = C::from_rgb(20, 17, 24);
const LOGS: [&str; 3] = ["Sessão", "Preparação", "Diagnóstico"];

fn has_save_slot(dir: &Path, depth: u8) -> bool {
    depth > 0
        && fs::read_dir(dir).into_iter().flatten().flatten().any(|e| {
            e.file_type().is_ok_and(|f| f.is_dir())
                && (e.file_name().to_string_lossy().starts_with("SARC")
                    || has_save_slot(&e.path(), depth - 1))
        })
}
fn mission(saves: &Path) -> Option<(i64, String)> {
    let mut best = None;
    // Account / title / SARC slot / version / header. Ignore junctions and other slots.
    fn dirs(p: &Path) -> impl Iterator<Item = PathBuf> + use<> {
        fs::read_dir(p)
            .into_iter()
            .flatten()
            .flatten()
            .filter(|e| e.file_type().is_ok_and(|t| t.is_dir()))
            .map(|e| e.path())
    }
    for slot in dirs(saves).flat_map(|a| dirs(&a)).flat_map(|a| dirs(&a)) {
        if !slot.file_name()?.to_string_lossy().starts_with("SARC") {
            continue;
        }
        for v in dirs(&slot) {
            let mut b = [0u8; 296];
            let Ok(mut f) = fs::File::open(v.join("1")) else {
                continue;
            };
            if !f.metadata().is_ok_and(|m| m.len() == 296)
                || f.read_exact(&mut b).is_err()
                || b[..4] != 6u32.to_le_bytes()
            {
                continue;
            }
            let stamp = i64::from_le_bytes(b[16..24].try_into().unwrap());
            if !(1..=253402300799).contains(&stamp) {
                continue;
            }
            let units: Vec<_> = b[36..292]
                .chunks_exact(2)
                .map(|v| u16::from_le_bytes([v[0], v[1]]))
                .take_while(|n| *n != 0)
                .collect();
            let Ok(name) = String::from_utf16(&units) else {
                continue;
            };
            let name = name
                .trim()
                .trim_start_matches("(Salvamento automático) ")
                .trim();
            if !name.is_empty()
                && !name.chars().any(char::is_control)
                && best.as_ref().is_none_or(|(old, _)| stamp > *old)
            {
                best = Some((stamp, name.to_owned()));
            }
        }
    }
    best
}
fn tail(path: &Path) -> io::Result<String> {
    let mut f = fs::File::open(path)?;
    let len = f.metadata()?.len();
    let mut start = len;
    let mut breaks = 0usize;
    let mut buffer = [0u8; 8192];
    while start > 0 && breaks < 250 {
        let count = start.min(buffer.len() as u64) as usize;
        start -= count as u64;
        f.seek(SeekFrom::Start(start))?;
        f.read_exact(&mut buffer[..count])?;
        for i in (0..count).rev() {
            if buffer[i] == b'\n' && start + i as u64 + 1 < len {
                breaks += 1;
                if breaks == 250 {
                    start += i as u64 + 1;
                    break;
                }
            }
        }
    }
    f.seek(SeekFrom::Start(start))?;
    let mut b = Vec::new();
    f.take(len - start).read_to_end(&mut b)?;
    Ok(String::from_utf8_lossy(&b)
        .lines()
        .collect::<Vec<_>>()
        .join("\n"))
}

#[derive(Clone, Copy, PartialEq)]
enum Page {
    System,
    Search,
    Activity,
    Library,
    Logs,
    Campaign,
    Settings,
    Cache,
    Updates,
}

struct Library {
    diag: diagnostics::Diagnostics,
    root: PathBuf,
    art: egui::TextureHandle,
    numeral: egui::TextureHandle,
    logo: egui::TextureHandle,
    display: egui::FontFamily,
    mission: String,
    saved_at: String,
    build: String,
    page: Page,
    backups: Vec<String>,
    chosen: usize,
    studio: studio::Studio,
    source: usize,
    live: bool,
    text: String,
    last: Instant,

    notice: String,
}
impl Library {
    fn new(cc: &eframe::CreationContext<'_>, root: PathBuf) -> Self {
        let mut fonts = egui::FontDefinitions::default();
        if let Some(windows) = std::env::var_os("WINDIR") {
            let folder = PathBuf::from(windows).join("Fonts");
            if let Ok(bytes) = fs::read(folder.join("segmdl2.ttf")) {
                fonts.font_data.insert(
                    "library-icons".into(),
                    std::sync::Arc::new(egui::FontData::from_owned(bytes)),
                );
                fonts
                    .families
                    .get_mut(&egui::FontFamily::Proportional)
                    .unwrap()
                    .push("library-icons".into());
                fonts.families.insert(
                    egui::FontFamily::Name("LibraryIcons".into()),
                    vec!["library-icons".into()],
                );
            }
            if let Ok(bytes) = fs::read(folder.join("seguibl.ttf")) {
                fonts.font_data.insert(
                    "studio-title".into(),
                    std::sync::Arc::new(egui::FontData::from_owned(bytes)),
                );
                fonts.families.insert(
                    egui::FontFamily::Name("Studio".into()),
                    vec!["studio-title".into()],
                );
            }
        }
        let display = if fonts
            .families
            .contains_key(&egui::FontFamily::Name("Studio".into()))
        {
            egui::FontFamily::Name("Studio".into())
        } else {
            egui::FontFamily::Proportional
        };
        cc.egui_ctx.set_fonts(fonts);
        let mut style = (*cc.egui_ctx.style()).clone();
        style.visuals = egui::Visuals::dark();
        style.visuals.panel_fill = BASE;
        style.visuals.override_text_color = Some(PAPER);
        style.visuals.widgets.inactive.bg_fill = PANEL;
        style.visuals.selection.bg_fill = C::from_rgb(105, 62, 76);
        style.spacing.button_padding = Vec2::new(12., 7.);
        style.visuals.widgets.hovered.bg_fill = C::from_rgb(88, 57, 74);
        style.visuals.widgets.inactive.corner_radius = egui::CornerRadius::same(8);
        style
            .text_styles
            .insert(egui::TextStyle::Body, FontId::proportional(15.));
        style
            .text_styles
            .insert(egui::TextStyle::Button, FontId::proportional(15.));
        style.spacing.item_spacing = Vec2::new(10., 8.);
        cc.egui_ctx.set_style(style);
        let mut img = image::load_from_memory(include_bytes!("coast.jpg"))
            .unwrap()
            .into_rgba8();
        let limit = cc.egui_ctx.input(|i| i.max_texture_side) as u32;
        if img.width().max(img.height()) > limit {
            img = image::DynamicImage::ImageRgba8(img)
                .resize(limit, limit, image::imageops::FilterType::Triangle)
                .into_rgba8();
        }
        let (w, h) = img.dimensions();
        for (x, y, p) in img.enumerate_pixels_mut() {
            let dark = 0.09
                + 0.49 * (1. - x as f32 / w as f32).powi(2)
                + 0.40 * (y as f32 / h as f32).powi(2);
            for (k, c) in [26., 16., 32.].iter().enumerate() {
                p[k] = (p[k] as f32 * (1. - dark) + c * dark) as u8;
            }
        }
        let art = cc.egui_ctx.load_texture(
            "Costa",
            egui::ColorImage::from_rgba_unmultiplied([w as _, h as _], img.as_raw()),
            Default::default(),
        );
        let icon = launcher_icon();
        let logo = cc.egui_ctx.load_texture(
            "LARP",
            egui::ColorImage::from_rgba_unmultiplied(
                [icon.width as usize, icon.height as usize],
                &icon.rgba,
            ),
            Default::default(),
        );
        let vi = image::load_from_memory(include_bytes!("../assets/vi.png"))
            .unwrap()
            .into_rgba8();
        let numeral = cc.egui_ctx.load_texture(
            "VI",
            egui::ColorImage::from_rgba_unmultiplied(
                [vi.width() as usize, vi.height() as usize],
                vi.as_raw(),
            ),
            Default::default(),
        );
        let mut s = Self {
            diag: Default::default(),
            numeral,
            logo,
            root,
            art,
            display,
            mission: String::new(),
            saved_at: String::new(),
            build: String::new(),
            page: Page::Library,
            backups: Vec::new(),
            chosen: 0,
            studio: studio::Studio::default(),
            source: 0,
            live: true,
            text: String::new(),
            last: Instant::now(),

            notice: String::new(),
        };
        let legacy = std::env::var_os("LOCALAPPDATA")
            .and_then(|d| {
                fs::read_to_string(PathBuf::from(d).join("LarpLauncher/preferences.ini")).ok()
            })
            .unwrap_or_default();
        s.studio.x = fs::read_to_string(s.root.join("launcher/studio-profile")).map_or_else(
            |_| legacy.lines().any(|l| l.trim() == "profile=X"),
            |v| v.trim() == "X",
        );
        s.studio.intro = fs::read_to_string(s.root.join("launcher/studio-intro")).map_or_else(
            |_| legacy.lines().any(|l| l.trim() == "intro=true"),
            |v| v.trim() == "1",
        );
        s.studio.check_on_start = fs::read_to_string(s.root.join("launcher/studio-auto-check"))
            .map_or_else(
                |_| !legacy.lines().any(|l| l.trim() == "checkUpdates=false"),
                |v| v.trim() != "0",
            );
        s.refresh();
        if let Ok(catalog) = fs::read_to_string(s.root.join("launcher/release-notes.txt")) {
            for l in catalog.lines() {
                if let Some((tag, rest)) = l.split_once('|') {
                    use base64::Engine;
                    if let Ok(bytes) = base64::engine::general_purpose::STANDARD
                        .decode(rest.split('|').next().unwrap_or(""))
                    {
                        if let Ok(note) = String::from_utf8(bytes) {
                            s.studio.notes.insert(tag.to_owned(), note);
                        }
                    }
                }
            }
        }
        s.record("Launcher iniciado.".into());
        if s.studio.check_on_start {
            s.studio.follow_check = true;
            s.port_job("Check");
        }
        match std::env::args().nth(1).as_deref() {
            Some("--campaign") => s.page = Page::Campaign,
            Some("--logs") => {
                s.page = Page::Logs;
                s.read_log();
            }
            Some("--system") => s.page = Page::System,
            Some("--launcher-notes") => {
                s.page = Page::Updates;
                s.studio.notes_tab = 2;
            }
            Some("--graphics") => {
                s.page = Page::Settings;
                s.studio.settings.group = 1;
            }
            Some("--history") => {
                s.page = Page::Updates;
                s.studio.notes_tab = 3;
            }
            Some("--search") => s.page = Page::Search,
            Some("--settings") => s.page = Page::Settings,
            Some("--notes") => {
                s.page = Page::Updates;
                s.studio.notes_tab = 1;
            }
            Some("--updates") => s.page = Page::Updates,
            Some("--cache") => s.page = Page::Cache,
            _ => {}
        }
        s
    }
    fn refresh(&mut self) {
        self.studio.checkpoint = tail(&self.root.join("launcher/offline-cache.log"))
            .ok()
            .and_then(|s| {
                s.lines().rev().find_map(|l| {
                    l.strip_prefix("offline-checkpoint ")
                        .or_else(|| l.strip_prefix("offline-manifest "))
                        .and_then(|v| v.split_whitespace().next()?.parse().ok())
                })
            });
        self.studio.cache_result = tail(&self.root.join("launcher/offline-cache.log"))
            .ok()
            .and_then(|text| {
                text.lines().rev().find_map(|l| {
                    let f: Vec<_> = l.split_whitespace().collect();
                    match f.as_slice() {
                        ["offline-done", total, new, reused, missing, failed] => Some([
                            total.parse().ok()?,
                            new.parse().ok()?,
                            reused.parse().ok()?,
                            missing.parse().ok()?,
                            failed.parse().ok()?,
                        ]),
                        _ => None,
                    }
                })
            });
        if self.studio.driver.is_empty() || self.studio.gpu.is_empty() {
            if let Ok(log) = tail(&self.root.join("launcher/offline-cache.log")) {
                if let Some(version) =
                    log.lines()
                        .filter_map(|l| l.strip_prefix("gpu "))
                        .find_map(|l| {
                            l.split_once(", driver ")
                                .and_then(|(_, v)| v.split(',').next())
                        })
                {
                    self.studio.driver = format!("Driver {version}");
                }
                if let Some(name) = log.lines().find_map(|line| {
                    line.strip_prefix("gpu ")
                        .and_then(|v| v.trim().split_once(" (vendor"))
                        .map(|x| x.0)
                }) {
                    self.studio.gpu = name.to_owned();
                }
            }
        }
        let folder = self.root.join("data/7952987A/launcher-backups");
        self.backups = fs::read_dir(folder)
            .into_iter()
            .flatten()
            .flatten()
            .filter(|e| e.file_type().is_ok_and(|t| t.is_dir()))
            .filter_map(|e| e.file_name().into_string().ok())
            .filter(|s| {
                s.strip_prefix("backup-")
                    .is_some_and(|id| id.len() == 17 && id.bytes().all(|b| b.is_ascii_digit()))
            })
            .collect();
        self.backups.sort_unstable_by(|a, b| b.cmp(a));
        self.chosen = 0;
        let saves = self.root.join("data/7952987A/saves");
        self.saved_at.clear();
        self.mission = if let Some((stamp, name)) = mission(&saves) {
            if let Some(t) = chrono::DateTime::from_timestamp(stamp, 0) {
                self.saved_at = t
                    .with_timezone(&chrono::Local)
                    .format("%d/%m/%Y %H:%M")
                    .to_string();
            }
            name
        } else if has_save_slot(&saves, 3) {
            "Missão não identificada".into()
        } else {
            "Escolher campanha".into()
        };
        self.build = fs::read_to_string(self.root.join("BUILD.txt"))
            .ok()
            .and_then(|s| {
                s.split_whitespace()
                    .find(|w| w.starts_with('v') && w.contains('.'))
                    .map(str::to_owned)
            })
            .unwrap_or_default();
    }
    fn open(&mut self, route: &str) {
        self.notice.clear();
        match route {
            "primary" => self.primary(),
            "campaign" => {
                self.refresh();
                self.page = Page::Campaign
            }
            "diagnostics" => {
                self.page = Page::System;
                self.source = 2;
                self.read_log();
            }
            "cache" => self.page = Page::Cache,
            "settings" => self.page = Page::Settings,
            "system" | "updates" => self.page = Page::Updates,
            _ => {}
        }
    }
    fn read_log(&mut self) {
        let path = match self.source {
            0 => {
                let p = self.root.join("logs/play.log");
                let e = self.root.join("logs/play.log.err");
                let modified = |p: &Path| fs::metadata(p).and_then(|m| m.modified()).ok();
                if e.is_file() && modified(&e) >= modified(&p) {
                    e
                } else {
                    p
                }
            }
            1 => self.root.join("launcher/offline-cache.log"),
            _ => self.root.join("launcher/offline-cache.err.log"),
        };
        self.text = match tail(&path) {
            Ok(s) => {
                static ANSI: std::sync::LazyLock<regex::Regex> =
                    std::sync::LazyLock::new(|| regex::Regex::new(r"\x1b\[[0-9;]*m").unwrap());
                ANSI.replace_all(&s, "").into_owned()
            }
            Err(e) if e.kind() == io::ErrorKind::NotFound => String::new(),
            Err(e) => {
                self.notice = format!("Falha na leitura: {e}");
                String::new()
            }
        };
        self.last = Instant::now();
    }
    fn library(&mut self, ui: &mut egui::Ui) {
        let w = ui.available_width();
        let (hero, _) = ui.allocate_exact_size(
            Vec2::new(w, (ui.available_height() - 126.).max(270.)),
            Sense::hover(),
        );
        let p = ui.painter();
        let ratio = self.art.size()[0] as f32 / self.art.size()[1] as f32;
        let view = hero.width() / hero.height();
        let uv = Vec2::new((view / ratio).min(1.), (ratio / view).min(1.));
        p.add(egui::Shape::from(
            egui::epaint::RectShape::filled(hero, 18, C::WHITE).with_texture(
                self.art.id(),
                Rect::from_center_size(Pos2::new(0.5, 0.5), uv),
            ),
        ));
        let x = hero.left() + 44.;
        let y = hero.center().y - 10.;
        let installed = self.installed();
        let (state, hint) = match self.studio.job.as_ref().map(|j| j.kind) {
            Some("prepare") => (
                "Preparando shaders",
                "Acompanhe o progresso na tela de cache.",
            ),
            Some("game") => (
                "Jogo em execução",
                "Os logs desta sessão estão disponíveis no launcher.",
            ),
            Some("install") => (
                "Atualizando o port",
                "Acompanhe a instalação em Atualizações.",
            ),
            _ if self.root.join(".larp-update/journal.json").exists() => (
                "Recuperação",
                "A instalação foi interrompida. Recupere os arquivos para continuar.",
            ),
            _ if !installed => (
                "Primeira instalação",
                "Baixe o port para a sua placa de vídeo. Depois, escolha a pasta do jogo.",
            ),
            _ if !self.location_ok() => (
                "Configuração do jogo",
                "Selecione a pasta que contém o jogo.",
            ),
            _ if self.root.join("launcher/initial-cache.pending").exists() => (
                "Primeira preparação",
                "Prepare os pipelines da sua placa antes da primeira partida.",
            ),
            _ => ("Pronto para jogar", ""),
        };
        if !hint.is_empty() {
            p.text(
                Pos2::new(x, y + 77.),
                Align2::LEFT_CENTER,
                hint,
                FontId::proportional(15.),
                PAPER,
            );
        }
        let badge = Rect::from_min_size(Pos2::new(x, y - 63.), Vec2::new(148., 26.));
        p.rect_filled(badge, 13, BASE);
        p.circle_filled(
            badge.left_center() + Vec2::new(12., 0.),
            3.,
            C::from_rgb(143, 215, 195),
        );
        p.text(
            badge.left_center() + Vec2::new(21., 0.),
            Align2::LEFT_CENTER,
            state,
            FontId::proportional(13.),
            PAPER,
        );
        let mark = Rect::from_min_size(Pos2::new(x, y - 25.), self.numeral.size_vec2() * 0.5);
        p.image(
            self.numeral.id(),
            mark,
            Rect::from_min_max(Pos2::ZERO, Pos2::new(1., 1.)),
            C::WHITE,
        );
        p.text(
            Pos2::new(mark.right() + 17., y - 25.),
            Align2::LEFT_TOP,
            "GRAND THEFT",
            FontId::new(40., self.display.clone()),
            PAPER,
        );
        p.text(
            Pos2::new(mark.right() + 17., y + 16.),
            Align2::LEFT_TOP,
            "AUTO",
            FontId::new(40., self.display.clone()),
            PAPER,
        );
        let rect = Rect::from_min_size(Pos2::new(x, y + 100.), Vec2::new(174., 42.));
        let hit = ui
            .interact(rect, ui.id().with("primary"), Sense::click())
            .on_hover_cursor(egui::CursorIcon::PointingHand);
        p.rect_filled(
            rect,
            9,
            if hit.hovered() {
                C::from_rgb(255, 200, 172)
            } else {
                ACCENT
            },
        );
        p.text(
            rect.center(),
            Align2::CENTER_CENTER,
            format!("▶   {}", self.primary_title()),
            FontId::proportional(16.),
            BASE,
        );
        if hit.clicked() {
            self.open("primary");
        }
        let controls =
            Rect::from_min_size(rect.right_top() + Vec2::new(15., 3.), Vec2::new(490., 38.));
        {
            let mut u = ui.new_child(egui::UiBuilder::new().max_rect(controls));
            u.horizontal(|u| {
                let mut profile = self.studio.x;
                egui::ComboBox::from_id_salt("library-profile")
                    .width(154.)
                    .selected_text(if profile {
                        "Xbox Series X"
                    } else {
                        "Xbox Series S"
                    })
                    .show_ui(u, |u| {
                        u.selectable_value(&mut profile, false, "Xbox Series S");
                        u.selectable_value(&mut profile, true, "Xbox Series X");
                    });
                if profile != self.studio.x {
                    match storage::atomic(
                        &self.root.join("launcher/studio-profile"),
                        if profile { b"X" } else { b"S" },
                    ) {
                        Ok(()) => self.studio.x = profile,
                        Err(e) => self.notice = e.to_string(),
                    }
                }
                if self.studio.job.as_ref().is_some_and(|j| j.kind == "game") {
                    if u.button("Ver logs da sessão").clicked() {
                        self.page = Page::Logs;
                        self.source = 0;
                        self.read_log();
                    }
                } else if u.button("Ajustes rápidos").clicked() {
                    self.studio.settings.group = 0;
                    self.open("settings");
                }
                if u.button("Campanha").clicked() {
                    self.open("campaign");
                }
            });
        }
        ui.add_space(5.);
        let cache = self.studio.cache_result.map_or_else(
            || {
                self.studio.checkpoint.map_or_else(
                    || "Sem preparação registrada".into(),
                    |n| format!("{n} entradas salvas"),
                )
            },
            |v| format!("{} pipelines", v[0]),
        );
        let kind = self.studio.job.as_ref().map(|j| j.kind);
        let live = kind == Some("prepare")
            || (kind == Some("game") && self.studio.pending.is_some_and(|n| n > 0));
        let fraction = self
            .studio
            .pending
            .filter(|&left| self.studio.total > 0 && left <= self.studio.total)
            .map(|left| 1. - left as f32 / self.studio.total as f32);
        let live_title = match (kind, fraction) {
            (Some("game"), _) => "Preparando no jogo",
            _ => "Preparação offline",
        };
        let cache = if live {
            fraction.map_or_else(
                || live_title.to_owned(),
                |v| format!("{live_title}  ·  {:.0}%", v * 100.),
            )
        } else {
            cache
        };
        let driver = self.studio.driver.as_str();
        let cache_detail = if live {
            self.studio.pending.map_or_else(
                || "Lendo a fila de pipelines…".into(),
                |n| format!("{n} pipelines pendentes"),
            )
        } else if self.studio.cache_result.is_some() {
            "Última preparação concluída".into()
        } else {
            if self.studio.checkpoint.is_some() {
                "Retomar preparação".into()
            } else {
                "Preparar cache offline".into()
            }
        };
        ui.columns(3, |cols| {
            for (i, (label, value, route)) in [
                ("Cache de shaders", cache.as_str(), "cache"),
                (
                    "Placa de vídeo",
                    if self.studio.gpu.is_empty() {
                        "Ver diagnóstico"
                    } else {
                        self.studio.gpu.as_str()
                    },
                    "diagnostics",
                ),
                (
                    "Runtime instalado",
                    if self.build.is_empty() {
                        if installed {
                            "Ver instalação"
                        } else {
                            "Aguardando instalação"
                        }
                    } else {
                        self.build.as_str()
                    },
                    "system",
                ),
            ]
            .into_iter()
            .enumerate()
            {
                let u = &mut cols[i];
                let (r, hit) =
                    u.allocate_exact_size(Vec2::new(u.available_width(), 89.), Sense::click());
                let over =
                    u.ctx()
                        .animate_bool_with_time(hit.id.with("hover"), hit.hovered(), 0.13);
                let p = u.painter();
                p.rect_filled(
                    r,
                    12,
                    C::from_rgb(
                        PANEL.r() + (15. * over) as u8,
                        PANEL.g() + (10. * over) as u8,
                        PANEL.b() + (12. * over) as u8,
                    ),
                );
                let icons = FontId::new(
                    15.,
                    if u.fonts(|f| {
                        f.families()
                            .contains(&egui::FontFamily::Name("LibraryIcons".into()))
                    }) {
                        egui::FontFamily::Name("LibraryIcons".into())
                    } else {
                        egui::FontFamily::Proportional
                    },
                );
                p.text(
                    r.min + Vec2::new(18., 13.),
                    Align2::LEFT_TOP,
                    ["\u{e81e}", "\u{e7f4}", "\u{e896}"][i],
                    icons.clone(),
                    ACCENT,
                );
                p.text(
                    r.right_top() + Vec2::new(-15., 13.),
                    Align2::RIGHT_TOP,
                    "\u{e8a7}",
                    icons,
                    MUTED,
                );
                p.text(
                    r.min + Vec2::new(43., 13.),
                    Align2::LEFT_TOP,
                    label,
                    FontId::proportional(14.),
                    MUTED,
                );
                let clipped = p.with_clip_rect(r.shrink(10.));
                clipped.text(
                    r.min + Vec2::new(18., 33.),
                    Align2::LEFT_TOP,
                    value,
                    FontId::proportional(19.),
                    PAPER,
                );
                let detail = match i {
                    0 => cache_detail.as_str(),
                    1 if !driver.is_empty() => driver,
                    1 => "Ver diagnóstico",
                    _ => "Ver atualizações",
                };
                clipped.text(
                    r.min + Vec2::new(18., 58.),
                    Align2::LEFT_TOP,
                    detail,
                    FontId::proportional(13.),
                    MUTED,
                );
                if i == 0 && live {
                    let track = Rect::from_min_size(
                        r.left_bottom() + Vec2::new(18., -9.),
                        Vec2::new(r.width() - 36., 4.),
                    );
                    p.rect_filled(track, 2, C::from_rgb(78, 62, 78));
                    let (start, len) = fraction.map_or_else(
                        || {
                            let t = u.input(|i| i.time) as f32;
                            (0.78 * (0.5 + 0.5 * (t * 3.).sin()), 0.22)
                        },
                        |f| (0., f),
                    );
                    if len > 0. {
                        p.rect_filled(
                            Rect::from_min_size(
                                track.min + Vec2::new(start * track.width(), 0.),
                                Vec2::new(track.width() * len, 4.),
                            ),
                            2,
                            ACCENT,
                        );
                    }
                    u.ctx().request_repaint_after(Duration::from_millis(100));
                }
                if hit.clicked() {
                    return Some(route);
                }
            }
            None
        })
        .map(|r| self.open(r));
    }
    fn save_action(&mut self, id: &str) {
        if self.studio.job.is_some() {
            return;
        }
        if jobs::external_runtime() {
            self.notice = "Feche o jogo antes de trocar o save.".into();
            return;
        }
        self.notice = match storage::switch(&self.root, id) {
            Ok(()) => "Campanha atualizada.".into(),
            Err(e) => e.to_string(),
        };
        self.refresh();
    }
    fn campaign_view(&mut self, ui: &mut egui::Ui) {
        let active = !self.campaign_choice();
        let title = if active {
            self.mission.as_str()
        } else {
            "Pular prólogo?"
        };
        let (r, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 172.), Sense::hover());
        let p = ui.painter();
        p.add(
            egui::epaint::RectShape::filled(r, 16, C::WHITE).with_texture(
                self.art.id(),
                Rect::from_min_max(Pos2::new(0., 0.3), Pos2::new(1., 0.86)),
            ),
        );
        p.rect_filled(r, 16, C::from_black_alpha(103));
        p.text(
            r.left_top() + Vec2::new(24., 22.),
            Align2::LEFT_TOP,
            if active {
                "CAMPANHA   /   ÚLTIMO PONTO SALVO"
            } else {
                "CAMPANHA   /   PRIMEIRO ACESSO"
            },
            FontId::proportional(13.),
            ACCENT,
        );
        ui.scope_builder(
            egui::UiBuilder::new().max_rect(r.shrink2(Vec2::new(24., 52.))),
            |u| {
                u.label(
                    RichText::new(title)
                        .font(FontId::new(32., self.display.clone()))
                        .color(PAPER),
                );
            },
        );
        ui.add_space(10.);
        egui::Frame::new()
            .fill(PANEL)
            .corner_radius(12)
            .inner_margin(16)
            .show(ui, |ui| {
                ui.set_min_width(ui.available_width() - 2.);
                if !self.saved_at.is_empty() {
                    ui.label(format!("Último ponto salvo no jogo · {}", self.saved_at));
                }
                ui.label(if active {
                    "Começar a partir do fim do prólogo guarda a campanha atual em um backup."
                } else {
                    "Comece a explorar a cidade com o prólogo concluído."
                });
                if ui
                    .add_enabled(
                        self.studio.job.is_none(),
                        egui::Button::new(if self.mission == "Escolher campanha" {
                            "Sim, pular prólogo"
                        } else {
                            "Usar Island Dreams"
                        }),
                    )
                    .clicked()
                {
                    self.save_action("island");
                }
                if ui
                    .add_enabled(
                        self.studio.job.is_none(),
                        egui::Button::new(if active {
                            "Continuar jogo"
                        } else {
                            "Não, jogar o prólogo"
                        }),
                    )
                    .clicked()
                {
                    if !self.installed()
                        || self.root.join("launcher/initial-cache.pending").exists()
                    {
                        self.primary();
                    } else {
                        match storage::atomic(
                            &self.root.join("data/7952987A/launcher-campaign.txt"),
                            b"chosen",
                        ) {
                            Ok(()) => self.primary(),
                            Err(e) => self.notice = e.to_string(),
                        }
                    }
                }
            });
        ui.add_space(16.);
        ui.heading(format!("Backups da campanha  ·  {}", self.backups.len()));
        if self.backups.is_empty() {
            ui.label("Ainda não há backups nesta instalação.");
            return;
        }
        ui.label("A campanha atual será guardada antes da restauração.");
        egui::ScrollArea::vertical()
            .max_height(215.)
            .show(ui, |ui| {
                for (i, b) in self.backups.iter().enumerate() {
                    let id = &b[7..];
                    let date = format!(
                        "{}/{}/{} · {}:{}:{} UTC",
                        &id[6..8],
                        &id[4..6],
                        &id[..4],
                        &id[8..10],
                        &id[10..12],
                        &id[12..14]
                    );
                    if ui.selectable_label(self.chosen == i, date).clicked() {
                        self.chosen = i;
                    }
                }
            });
        if ui
            .add_enabled(
                self.studio.job.is_none(),
                egui::Button::new("Restaurar backup selecionado"),
            )
            .clicked()
        {
            let id = self.backups[self.chosen].clone();
            self.save_action(&id);
        }
    }
    fn log_view(&mut self, ui: &mut egui::Ui) {
        self.section_head(ui, "Prévia dos logs", "LARP   /   CINEMA");
        self.system_tabs(ui);
        ui.add_space(12.);
        ui.horizontal(|u| {
            for (i, n) in LOGS.iter().enumerate() {
                if u.selectable_label(self.source == i, *n).clicked() {
                    self.source = i;
                    self.read_log();
                }
            }
            u.separator();
            u.checkbox(&mut self.live, "Acompanhar ao vivo");
            if u.button("Abrir pasta").clicked() {
                self.show_folder(self.root.join(if self.source == 0 {
                    "logs"
                } else {
                    "launcher"
                }));
            }
            if u.add_enabled(!self.text.is_empty(), egui::Button::new("Copiar prévia"))
                .clicked()
            {
                u.ctx().copy_text(self.text.clone());
                self.notice = "Prévia copiada.".into();
            }
        });
        if self.live && self.last.elapsed() > Duration::from_secs(1) {
            self.read_log();
        }
        ui.add_space(8.);
        egui::Frame::new()
            .fill(PANEL)
            .corner_radius(12)
            .inner_margin(16)
            .show(ui, |ui| {
                ui.set_min_width(ui.available_width() - 2.);
                egui::ScrollArea::vertical()
                    .stick_to_bottom(self.live)
                    .show(ui, |ui| {
                        if self.text.is_empty() {
                            ui.label("Aguardando registros desta origem.");
                        } else {
                            ui.spacing_mut().item_spacing.y = 5.;
                            for line in self.text.lines() {
                                ui.add(
                                    egui::Label::new(reader::log_line(line))
                                        .selectable(true)
                                        .wrap(),
                                );
                            }
                        }
                    });
            });
    }
}
impl eframe::App for Library {
    fn update(&mut self, ctx: &egui::Context, _: &mut eframe::Frame) {
        self.poll();
        if ctx.input_mut(|i| i.consume_key(egui::Modifiers::ALT, egui::Key::ArrowLeft)) {
            self.page = self.diag.previous.pop().unwrap_or(Page::Library);
            self.diag.last_page = Some(self.page);
        }

        if ctx.input_mut(|i| i.consume_key(egui::Modifiers::CTRL, egui::Key::K)) {
            self.diag.query.clear();
            self.page = Page::Search;
        }
        if self.diag.last_page != Some(self.page) {
            if let Some(prev) = self.diag.last_page {
                self.diag.previous.push(prev);
            }
            self.diag.last_page = Some(self.page);
        }

        if ctx.input(|i| i.viewport().close_requested())
            && self.studio.job.is_some()
            && !self.studio.quit
        {
            ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
            self.notice = "Aguarde a operação ou use Parar antes de fechar.".into();
        }
        ctx.request_repaint_after(Duration::from_millis(300));
        egui::TopBottomPanel::top("chrome")
            .exact_height(56.)
            .frame(egui::Frame::new().fill(BASE).inner_margin(10))
            .show(ctx, |ui| {
                ui.horizontal_centered(|ui| {
                    ui.image((self.logo.id(), Vec2::splat(30.)));
                    ui.label(RichText::new("LARP").strong().size(24.).color(ACCENT));
                    ui.add_space(12.);
                    for (label, page) in [
                        ("Biblioteca", Page::Library),
                        ("Configurações", Page::Settings),
                        ("Sistema e logs", Page::System),
                        ("Atualizações", Page::Updates),
                    ] {
                        let active = self.page == page
                            || (page == Page::System
                                && matches!(self.page, Page::Activity | Page::Logs))
                            || (page == Page::Library
                                && matches!(self.page, Page::Cache | Page::Campaign));
                        let hit = ui.selectable_label(
                            active,
                            RichText::new(label).size(15.).color(if active {
                                ACCENT
                            } else {
                                PAPER
                            }),
                        );
                        if active {
                            let y = hit.rect.bottom();
                            ui.painter().line_segment(
                                [
                                    Pos2::new(hit.rect.center().x - 11., y),
                                    Pos2::new(hit.rect.center().x + 11., y),
                                ],
                                (2., ACCENT),
                            );
                        }
                        if hit.clicked() {
                            self.page = page;
                            if page == Page::Logs {
                                self.source = 0;
                                self.read_log()
                            }
                            if page == Page::Library {
                                self.refresh()
                            }
                        }
                    }
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if ui.button("×").on_hover_text("Fechar").clicked() {
                            ctx.send_viewport_cmd(egui::ViewportCommand::Close)
                        }
                        if ui.button("−").on_hover_text("Minimizar").clicked() {
                            ctx.send_viewport_cmd(egui::ViewportCommand::Minimized(true))
                        }
                        if ui
                            .button(if self.studio.update_available {
                                "Atualizar launcher"
                            } else if self.studio.port_available {
                                "Atualização disponível"
                            } else {
                                "Verificar atualização"
                            })
                            .clicked()
                        {
                            self.page = Page::Updates;
                        }
                        if ui.button("Buscar    Ctrl K").clicked() {
                            self.page = Page::Search;
                            self.diag.query.clear();
                        }
                        let drag = ui.allocate_response(ui.available_size(), Sense::drag());
                        if drag.drag_started() {
                            ctx.send_viewport_cmd(egui::ViewportCommand::StartDrag)
                        }
                    });
                });
            });
        egui::TopBottomPanel::bottom("status")
            .frame(egui::Frame::new().fill(PANEL).inner_margin(8))
            .show(ctx, |ui| {
                ui.horizontal(|u| {
                    if u.button("Atividade  ↗").clicked() {
                        self.page = Page::Activity;
                    }
                    if let Some(j) = &self.studio.job {
                        u.spinner();
                        u.label(&self.studio.phase);
                        if matches!(j.kind, "game" | "prepare") && u.button("Parar").clicked() {
                            self.cancel()
                        }
                    } else {
                        u.label(
                            RichText::new(if self.notice.is_empty() {
                                "Pronto"
                            } else {
                                &self.notice
                            })
                            .color(MUTED),
                        );
                    }
                });
            });
        egui::CentralPanel::default()
            .frame(egui::Frame::new().fill(BASE).inner_margin(12))
            .show(ctx, |ui| {
                let banner_origin = ui.available_rect_before_wrap().right_top();
                let original_page = self.page;
                if self.page == Page::Search {
                    egui::ScrollArea::vertical().show(ui, |u| self.search_view(u));
                } else if matches!(self.page, Page::System | Page::Activity) {
                    self.system_view(ui);
                } else if self.page == Page::Updates {
                    self.updates(ui)
                } else if self.page == Page::Cache {
                    self.cache(ui)
                } else if self.page == Page::Settings {
                    self.section_head(ui, "Configurações", "PREFERÊNCIAS   /   RUNTIME");
                    ui.horizontal(|u| {
                        if u.button("Saves").clicked() {
                            self.page = Page::Campaign;
                        }
                        if u.checkbox(&mut self.studio.intro, "Mostrar introdução")
                            .changed()
                        {
                            if let Err(e) = storage::atomic(
                                &self.root.join("launcher/studio-intro"),
                                if self.studio.intro { b"1" } else { b"0" },
                            ) {
                                self.notice = e.to_string();
                            }
                        }
                        u.label("Perfil de execução");
                        for (label, x) in [("Xbox Series S", false), ("Xbox Series X", true)] {
                            if u.selectable_label(self.studio.x == x, label).clicked() {
                                match storage::atomic(
                                    &self.root.join("launcher/studio-profile"),
                                    if x { b"X" } else { b"S" },
                                ) {
                                    Ok(_) => self.studio.x = x,
                                    Err(e) => self.notice = e.to_string(),
                                }
                            }
                        }
                    });
                    let lacked_path = self.studio.first_setup && !self.location_ok();
                    self.studio.settings.ui(
                        ui,
                        &self.root,
                        &mut self.notice,
                        self.studio.job.is_none(),
                    );
                    if lacked_path && self.location_ok() {
                        self.start_preparation();
                    }
                } else if self.page == Page::Campaign {
                    self.campaign_view(ui)
                } else if self.page == Page::Logs {
                    self.log_view(ui)
                } else {
                    self.library(ui)
                }
                if original_page != Page::Library {
                    let rect = Rect::from_min_size(
                        banner_origin + Vec2::new(-119., 27.),
                        Vec2::new(102., 33.),
                    );
                    let hit = ui.put(rect, egui::Button::new("Voltar").fill(PANEL));
                    if hit.clicked() {
                        self.page = self.diag.previous.pop().unwrap_or(Page::Library);
                        self.diag.last_page = Some(self.page);
                    }
                }
            });
    }
}
fn launcher_icon() -> egui::IconData {
    let image = image::load_from_memory(include_bytes!("../assets/launcher.ico"))
        .expect("launcher icon")
        .into_rgba8();
    egui::IconData {
        width: image.width(),
        height: image.height(),
        rgba: image.into_raw(),
    }
}
fn installation_root(exe: &Path) -> PathBuf {
    let dir = exe.parent().expect("executable directory");
    if exe
        .file_name()
        .is_some_and(|n| n.eq_ignore_ascii_case("LarpLauncher.exe"))
        || dir.join("BUILD.txt").is_file()
        || dir
            .file_name()
            .is_some_and(|n| n.eq_ignore_ascii_case("Larp"))
    {
        dir.to_owned()
    } else {
        dir.join("Larp")
    }
}
fn main() -> eframe::Result {
    let exe = std::env::current_exe().unwrap();
    let root = installation_root(&exe);
    if let Err(e) = studio::provision(&root) {
        return Err(eframe::Error::AppCreation(Box::new(e)));
    }
    use std::os::windows::fs::OpenOptionsExt;
    let lock = fs::OpenOptions::new()
        .create(true)
        .truncate(false)
        .read(true)
        .write(true)
        .share_mode(0)
        .open(root.join("launcher/studio-instance.lock"));
    let _instance = match lock {
        Ok(f) => f,
        Err(e) if e.raw_os_error() == Some(32) => return Ok(()),
        Err(e) => return Err(eframe::Error::AppCreation(Box::new(e))),
    };
    let opts = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_icon(launcher_icon())
            .with_inner_size([1240., 760.])
            .with_resizable(false)
            .with_decorations(false),
        ..Default::default()
    };
    eframe::run_native(
        "Larp Launcher Project",
        opts,
        Box::new(move |cc| Ok(Box::new(Library::new(cc, root)))),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn upgrade_and_portable_open_same_runtime() {
        let root = tempfile::tempdir().unwrap();
        let port = root.path().join("Larp");
        assert_eq!(installation_root(&port.join("LarpLauncher.exe")), port);
        assert_eq!(
            installation_root(&root.path().join("LarpBiblioteca.exe")),
            port
        );
    }
    #[test]
    fn last_250_complete_lines() {
        let path = std::env::temp_dir().join(format!("larp-log-{}.txt", std::process::id()));
        let data = (0..300)
            .map(|i| format!("{i} {}", "á".repeat(80)))
            .collect::<Vec<_>>()
            .join("\r\n");
        fs::write(&path, data + "\r\n").unwrap();
        let view = tail(&path).unwrap();
        fs::remove_file(path).unwrap();
        assert_eq!(view.lines().count(), 250);
        assert!(view.starts_with("50 á"));
    }
    #[test]
    fn long_unicode_line_is_preserved() {
        let path = std::env::temp_dir().join(format!("larp-long-{}.txt", std::process::id()));
        let data = "missão ".repeat(50000);
        fs::write(&path, &data).unwrap();
        assert_eq!(tail(&path).unwrap(), data);
        fs::remove_file(path).unwrap();
    }
    #[test]
    fn missing_save_is_empty() {
        assert!(mission(Path::new("absent-test-save-folder")).is_none());
    }
}
