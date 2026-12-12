use crate::storage::atomic;
use eframe::egui;
use std::{
    fs, io,
    path::{Path, PathBuf},
};
#[path = "advisor.rs"]
mod advisor;
const FILES: [(&str, &str); 4] = [
    ("Gráficos", "data/7952987A/settings.ini"),
    ("Runtime", "options.ini"),
    ("Controles", "controls.ini"),
    ("Caminho do jogo", "game-dir.txt"),
];
fn read(path: &Path) -> io::Result<Option<String>> {
    match fs::read_to_string(path) {
        Ok(s) => Ok(Some(s)),
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(None),
        Err(e) => Err(e),
    }
}
struct Field {
    help: String,
    line: usize,
    section: String,
    key: String,
    value: String,
    saved: String,
    choices: Vec<String>,
}
struct Editor {
    tab: usize,
    path: PathBuf,
    original: Option<String>,
    base: String,
    fields: Vec<Field>,
    game: String,
    filter: String,
    problem: String,
}
impl Default for Editor {
    fn default() -> Self {
        Self {
            tab: 0,
            path: PathBuf::new(),
            original: None,
            base: String::new(),
            fields: vec![],
            game: String::new(),
            filter: String::new(),
            problem: String::new(),
        }
    }
}
impl Editor {
    pub fn load(&mut self, root: &Path, tab: usize) {
        self.tab = tab;
        self.path = root.join(FILES[tab].1);
        self.filter.clear();
        self.problem.clear();
        self.original = match read(&self.path) {
            Ok(v) => v,
            Err(e) => {
                self.problem = e.to_string();
                None
            }
        };
        self.base=self.original.clone().unwrap_or_else(||match tab{
 0=>"[picture]\r\nresolution = default\r\nupscaler = default\r\nupscaler_mode = default\r\nframe_generation = default\r\ntexture_detail = default\r\n".into(),
 1=>"frame_rate = 60\r\nstream_budget = default\r\nfsr_fg_version = default\r\n".into(),
 2=>fs::read_to_string(root.join("controls.example.ini")).unwrap_or_default(),_=>String::new()});
        self.fields.clear();
        self.game = self.base.trim().to_owned();
        let mut choices = Vec::new();
        let mut section = String::new();
        let mut help = String::new();
        let build = fs::read_to_string(root.join("BUILD.txt")).unwrap_or_default();
        let tag = build
            .split_whitespace()
            .find(|w| w.starts_with('v'))
            .unwrap_or("");
        let mut catalog = std::collections::HashMap::new();
        for row in include_str!("../assets/options.tsv").lines() {
            let parts: Vec<_> = row.split('\t').collect();
            if let [v, sec, k, vals] = parts.as_slice() {
                if *v == tag {
                    catalog.insert((*sec, *k), *vals);
                } else if *v == "alias" && tag == "v1.2.4-amd" {
                    if let Some(&v) = catalog.get(&(*sec, *vals)) {
                        catalog.insert((*sec, *k), v);
                    }
                }
            }
        }

        for (i, line) in self.base.lines().enumerate() {
            let line = line.trim_start_matches('\u{feff}').trim();
            if let Some(list) = line.strip_prefix("; Values:") {
                let list = list
                    .trim()
                    .split(". ")
                    .next()
                    .unwrap_or("")
                    .trim_end_matches('.');
                choices = list
                    .split(',')
                    .map(|s| s.trim().to_string())
                    .filter(|s| !s.is_empty())
                    .collect();
                for v in &mut choices {
                    if v.starts_with("default (") {
                        *v = "default".into();
                    }
                }
                if let [first, last] = choices.as_slice() {
                    if let Some((a, b)) = last.split_once(" to ") {
                        if let (Ok(a), Ok(b)) = (a.parse::<u32>(), b.parse::<u32>()) {
                            if b >= a && b - a <= 50 {
                                choices = std::iter::once(first.clone())
                                    .chain((a..=b).map(|n| n.to_string()))
                                    .collect();
                            }
                        }
                    }
                }
                if choices.iter().any(|v| {
                    v.contains(" to ") || v.contains("folder") || v.contains("path") || v.len() > 24
                }) {
                    choices.clear();
                }
                continue;
            }
            if let Some(note) = line.strip_prefix(';') {
                help = note.trim().to_owned();
                continue;
            }
            if line.starts_with('[') && line.ends_with(']') {
                section = line[1..line.len() - 1].to_owned();
                choices.clear();
            }
            if line.starts_with([';', '#', '[']) || line.is_empty() {
                continue;
            }
            if let Some((key, value)) = line.split_once('=') {
                let key = key.trim();
                if tab == 1 && key == "frame_rate" {
                    choices = ["30", "40", "60"].map(String::from).to_vec();
                }
                let saved = value
                    .split([';', '#'])
                    .next()
                    .unwrap_or("")
                    .trim()
                    .to_string();
                if tab == 0 {
                    if let Some(v) = catalog.get(&(section.as_str(), key)) {
                        choices = v.split(',').map(str::to_owned).collect();
                    }
                }
                self.fields.push(Field {
                    help: std::mem::take(&mut help),
                    section: section.clone(),
                    saved,
                    line: i,
                    key: key.to_string(),
                    value: value
                        .split([';', '#'])
                        .next()
                        .unwrap_or("")
                        .trim()
                        .to_string(),
                    choices: std::mem::take(&mut choices),
                });
            }
        }
    }
    fn render(&self) -> String {
        if self.tab == 3 {
            return shell_path(self.game.trim());
        }
        let mut lines: Vec<String> = self.base.split_inclusive('\n').map(str::to_owned).collect();
        for f in &self.fields {
            let line = &mut lines[f.line];
            let eq = line.find('=').unwrap() + 1;
            let rest = &line[eq..];
            let end = rest.find([';', '#', '\r', '\n']).unwrap_or(rest.len());
            let before = &rest[..end];
            let old = before.trim();
            if old != f.value {
                let offset = before.len() - before.trim_start().len();
                let pos = eq + offset;
                line.replace_range(pos..pos + old.len(), &f.value);
            }
        }
        lines.concat()
    }
    fn dirty(&self) -> bool {
        if self.tab == 3 {
            self.game.trim() != self.base.trim()
        } else {
            self.render() != self.base
        }
    }

    #[cfg(test)]
    fn save_with_runtime_state(&mut self, root: &Path, active: bool) -> io::Result<()> {
        self.validate(active)?;
        atomic(&self.path, self.render().as_bytes())?;
        self.load(root, self.tab);
        Ok(())
    }
    fn validate(&self, active: bool) -> io::Result<()> {
        if active {
            return Err(io::Error::other("Feche o jogo antes de salvar."));
        }
        if !self.problem.is_empty() {
            return Err(io::Error::other(self.problem.clone()));
        }
        if read(&self.path)? != self.original {
            return Err(io::Error::other(
                "O arquivo mudou no disco. Recarregue antes de salvar.",
            ));
        }
        if self.tab == 3
            && !Path::new(self.game.trim())
                .join("game_scarlett_master.exe")
                .is_file()
        {
            return Err(io::Error::other(
                "Escolha a pasta que contém game_scarlett_master.exe.",
            ));
        }
        for f in &self.fields {
            if f.value == f.saved {
                continue;
            }
            let valid = match f.key.as_str() {
                "stream_budget" => {
                    f.value == "default"
                        || (f.value.len() <= 7 && f.value.parse::<u32>().is_ok_and(|v| v > 0))
                }
                "fsr_fg_version" => {
                    f.value == "default"
                        || (f.value.split('.').count() <= 3
                            && f.value
                                .split('.')
                                .all(|n| !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit())))
                }
                "sensitivity" => f
                    .value
                    .parse::<f32>()
                    .is_ok_and(|n| n.is_finite() && n > 0.),
                "pipeline_cache_dir" => f.value == "default" || Path::new(&f.value).is_dir(),
                _ => f.choices.is_empty() || f.choices.contains(&f.value),
            };
            if !valid {
                return Err(io::Error::other(format!("Valor inválido para {}.", f.key)));
            }
            if f.value.contains(['\r', '\n', '\0', ';', '#']) {
                return Err(io::Error::other("Valor inválido."));
            }
        }

        Ok(())
    }
    fn path_controls(&mut self, ui: &mut egui::Ui, root: &Path, notice: &mut String) {
        ui.label("Pasta que contém game_scarlett_master.exe");
        ui.text_edit_singleline(&mut self.game);
        if ui.button("Selecionar pasta").clicked() {
            if let Some(p) = rfd::FileDialog::new().pick_folder() {
                self.game = shell_path(&p.to_string_lossy());
            }
        }
        if ui.button("Detectar pasta do GTA").clicked() {
            let matches = game_folders(root);
            let found = if matches.len() == 1 {
                matches.into_iter().next()
            } else if matches.len() > 1 {
                *notice = "Mais de uma instalação encontrada. Escolha a pasta desejada.".into();
                rfd::FileDialog::new()
                    .set_directory(&matches[0])
                    .pick_folder()
            } else {
                None
            };
            if let Some(p) = found {
                self.game = p.to_string_lossy().into_owned()
            } else {
                *notice = "Pasta não encontrada. Cole o caminho acima.".into()
            }
        }
    }
}
// Windows PowerShell 5.1 cannot resolve verbatim drive paths in Join-Path.
fn shell_path(value: &str) -> String {
    use std::path::{Component, Prefix};
    if let Some(Component::Prefix(prefix)) = Path::new(value).components().next() {
        match prefix.kind() {
            Prefix::VerbatimDisk(_) => return value[4..].to_owned(),
            Prefix::VerbatimUNC(..) => return format!(r"\\{}", &value[8..]),
            _ => {}
        }
    }
    value.to_owned()
}

pub fn repair_game_path(root: &Path) -> io::Result<()> {
    let file = root.join("game-dir.txt");
    if !file.is_file() || file.is_symlink() {
        return Ok(());
    }
    let Ok(raw) = fs::read_to_string(&file) else {
        return Ok(());
    };
    let old = raw.trim();
    let normal = shell_path(old);
    if normal != old
        && Path::new(&normal)
            .join("game_scarlett_master.exe")
            .is_file()
        && fs::canonicalize(old)? == fs::canonicalize(&normal)?
    {
        atomic(&file, normal.as_bytes())?;
    }
    Ok(())
}

#[test]
fn powershell_paths() {
    assert_eq!(shell_path(r"\\?\F:\GTA 6\game"), r"F:\GTA 6\game");
    assert_eq!(shell_path(r"\\?\UNC\pc\share\game"), r"\\pc\share\game");
    assert_eq!(shell_path(r"F:\GTA 6"), r"F:\GTA 6");
    assert_eq!(shell_path(r"\\?\Volume{abc}\"), r"\\?\Volume{abc}\");
    let temp = tempfile::tempdir().unwrap();
    let dir = temp.path().join("GTA 6");
    fs::create_dir(&dir).unwrap();
    fs::write(dir.join("game_scarlett_master.exe"), []).unwrap();
    let file = temp.path().join("game-dir.txt");
    fs::write(&file, dir.canonicalize().unwrap().to_str().unwrap()).unwrap();
    repair_game_path(temp.path()).unwrap();
    let saved = fs::read_to_string(file).unwrap();
    assert!(!saved.starts_with(r"\\?\"));
    assert!(game_folders(temp.path()).contains(&PathBuf::from(saved)));
}

pub fn game_folders(root: &Path) -> Vec<PathBuf> {
    let nearby = root.ancestors().take(4).map(Path::to_path_buf);
    let drives = (b'C'..=b'Z').map(|d| PathBuf::from(format!("{}:\\", d as char)));
    let mut matches = std::collections::BTreeSet::new();
    for p in nearby.chain(drives) {
        for base in ["", "game", "games", "GTA 6"] {
            for release in ["GTA6.Xbox.v1.0.2.1-CYBERLEEK", "GTA6.Xbox.v1.0.2.1", ""] {
                let candidate = p.join(base).join(release);
                if candidate.join("game_scarlett_master.exe").is_file() {
                    if let Ok(path) = fs::canonicalize(candidate) {
                        matches.insert(PathBuf::from(shell_path(&path.to_string_lossy())));
                    }
                }
            }
        }
    }
    matches.into_iter().collect()
}
fn field_name(f: &Field) -> String {
    if f.key == "frame_rate" && f.section == "picture" {
        return "Limite de FPS (F10)".into();
    }
    match f.key.as_str() {
        "language" => "Idioma".into(),
        "hud_scale" => "Escala da interface".into(),
        "hud_placement" => "Posição da interface".into(),
        "exposure" => "Exposição".into(),
        "first_person" => "Primeira pessoa".into(),
        "resolution" => "Resolução".into(),
        "frame_rate" => "Limite de FPS".into(),
        "upscaler" => "Upscaler".into(),
        "upscaler_mode" => "Modo de upscaling".into(),
        "upscaler_sharpening" => "Nitidez do upscaler".into(),
        "texture_detail" => "Detalhe das texturas".into(),
        "frame_generation" => "Geração de quadros".into(),
        "frame_generator" => "Gerador de quadros".into(),
        "motion_blur" => "Desfoque de movimento".into(),
        "stream_budget" => "Memória de streaming (MB)".into(),
        "fsr_fg_version" => "Versão do FSR Frame Generation".into(),
        "sync_interval" => "Intervalo de sincronização".into(),
        "rt_directional_shadows" => "Sombras RT do sol".into(),
        "rt_local_shadows" => "Sombras RT locais".into(),
        "global_illumination_quality" => "Iluminação global".into(),
        "pipeline_cache_dir" => "Pasta dos pipelines".into(),
        "keep_graphics_pipelines" => "Manter pipelines gráficos na RAM".into(),
        "game_dir" => "Pasta do jogo".into(),
        "sensitivity" => "Sensibilidade do mouse".into(),
        "invert_y" => "Inverter eixo vertical".into(),
        other => other.replace('_', " "),
    }
}
fn draw_field(u: &mut egui::Ui, f: &mut Field) {
    u.horizontal(|u| {
        u.add_sized([235., 26.], egui::Label::new(field_name(f)));
        if f.choices.len() == 1 && f.choices[0] == "default" && f.value == "default" {
            u.label("default · único valor aceito");
        } else if f.choices.is_empty() {
            u.text_edit_singleline(&mut f.value);
        } else {
            egui::ComboBox::from_id_salt("value")
                .width(240.)
                .selected_text(&f.value)
                .show_ui(u, |u| {
                    for v in &f.choices {
                        u.selectable_value(&mut f.value, v.clone(), v);
                    }
                });
        }
    });
}
const GROUPS: [&str; 7] = [
    "Ajustes rápidos",
    "Gráficos",
    "Inicialização",
    "Controles",
    "Caminhos",
    "Avançadas",
    "Todas",
];
const QUICK: [&str; 7] = [
    "resolution",
    "upscaler",
    "upscaler_mode",
    "frame_rate",
    "frame_generation",
    "texture_detail",
    "motion_blur",
];
const PRESETS: [&str; 4] = [
    "1080p · Desempenho",
    "1440p · Equilibrado",
    "4K · Qualidade",
    "Meu preset",
];
fn quick(tab: usize, f: &Field) -> bool {
    (tab == 1 && f.key == "frame_rate")
        || (tab == 0
            && f.section == "picture"
            && f.key != "frame_rate"
            && QUICK.contains(&f.key.as_str()))
}
fn personal() -> PathBuf {
    PathBuf::from(std::env::var_os("LOCALAPPDATA").unwrap_or_default())
        .join("LarpLauncher/preset-rapido.ini")
}
#[derive(Default)]
pub struct Settings {
    advisor: advisor::Advisor,
    tab: usize,
    pub group: usize,
    preset: usize,
    selected: Option<(usize, usize)>,
    filter: String,
    editors: [Option<Editor>; 4],
}
impl Settings {
    pub fn load(&mut self, root: &Path, tab: usize) {
        self.tab = tab;
        self.group = [1, 2, 3, 4][tab];
        self.ensure(root, tab);
    }
    fn ensure(&mut self, root: &Path, i: usize) {
        if self.editors[i].is_none() {
            let mut e = Editor::default();
            e.load(root, i);
            self.editors[i] = Some(e);
        }
    }
    fn preset_data(&self) -> String {
        let mut out = String::new();
        for e in self.editors.iter().flatten() {
            for f in &e.fields {
                if quick(e.tab, f) {
                    out.push_str(&format!(
                        "{}.{}={}\n",
                        if e.tab == 1 { "inicio" } else { "picture" },
                        f.key,
                        f.value
                    ));
                }
            }
        }
        out
    }
    fn save_drafts(&mut self, root: &Path, active: bool) -> io::Result<()> {
        let dirty: Vec<_> = self
            .editors
            .iter()
            .flatten()
            .filter(|e| e.dirty())
            .map(|e| e.tab)
            .collect();
        for &i in &dirty {
            self.editors[i].as_ref().unwrap().validate(active)?;
        }
        for (n, &i) in dirty.iter().enumerate() {
            let e = self.editors[i].as_ref().unwrap();
            let result = e
                .validate(active)
                .and_then(|_| atomic(&e.path, e.render().as_bytes()));
            if let Err(error) = result {
                for &j in dirty[..n].iter().rev() {
                    let prev = self.editors[j].as_ref().unwrap();
                    if read(&prev.path)?.as_deref() != Some(prev.render().as_str()) {
                        return Err(io::Error::other(
                            "Um arquivo mudou durante a recuperação. Recarregue antes de salvar.",
                        ));
                    }
                    if let Some(original) = &prev.original {
                        atomic(&prev.path, original.as_bytes())?;
                    } else {
                        fs::remove_file(&prev.path)?;
                    }
                }
                return Err(error);
            }
        }
        for i in dirty {
            self.editors[i].as_mut().unwrap().load(root, i);
        }
        Ok(())
    }
    fn use_preset(&mut self) -> io::Result<()> {
        let stored = if self.preset == 3 {
            fs::read_to_string(personal())?
        } else {
            String::new()
        };
        for e in self.editors.iter_mut().flatten() {
            for f in &mut e.fields {
                if !quick(e.tab, f) {
                    continue;
                }
                if self.preset == 3 {
                    let prefix = format!(
                        "{}.{}=",
                        if e.tab == 1 { "inicio" } else { "picture" },
                        f.key
                    );
                    if let Some(v) = stored.lines().find_map(|l| l.strip_prefix(&prefix)) {
                        f.value = v.trim().into();
                    }
                } else {
                    let v = match f.key.as_str() {
                        "resolution" => ["1920x1080", "2560x1440", "3840x2160"][self.preset],
                        "upscaler_mode" => ["performance", "balanced", "quality"][self.preset],
                        "frame_rate" => {
                            if self.preset == 2 {
                                "30"
                            } else {
                                "60"
                            }
                        }
                        "upscaler" if matches!(f.value.as_str(), "off" | "default") => "fsr",
                        _ => continue,
                    };
                    f.value = v.into();
                }
            }
        }
        Ok(())
    }
    pub fn tabs(&mut self, u: &mut egui::Ui) {
        for (i, g) in GROUPS.iter().enumerate() {
            if u.selectable_value(&mut self.group, i, *g).clicked() {
                self.filter.clear();
            }
        }
    }
    pub fn ui(
        &mut self,
        ui: &mut egui::Ui,
        root: &Path,
        notice: &mut String,
        enabled: bool,
        x: &mut bool,
    ) {
        for i in 0..4 {
            self.ensure(root, i);
        }
        if self.group == 0 {
            ui.columns(2, |cols| {
                egui::Frame::new()
                    .fill(crate::PANEL)
                    .corner_radius(12)
                    .inner_margin(16)
                    .show(&mut cols[0], |u| {
                        u.set_min_width(u.available_width());
                        u.heading("Imagem e desempenho");
                        for key in QUICK {
                            for e in self.editors.iter_mut().flatten() {
                                for f in &mut e.fields {
                                    if f.key == key && quick(e.tab, f) {
                                        u.push_id((e.tab, f.line), |u| draw_field(u, f));
                                    }
                                }
                            }
                        }
                    });
                egui::Frame::new()
                    .fill(crate::PANEL)
                    .corner_radius(12)
                    .inner_margin(16)
                    .show(&mut cols[1], |u| {
                        u.set_min_width(u.available_width());
                        if self.advisor.review.is_none() && self.advisor.pending.is_none() {
                            u.label("Preset gráfico");
                            egui::ComboBox::from_id_salt("preset")
                                .selected_text(PRESETS[self.preset])
                                .show_ui(u, |u| {
                                    for (i, p) in PRESETS.iter().enumerate() {
                                        if i < 3 || personal().is_file() {
                                            u.selectable_value(&mut self.preset, i, *p);
                                        }
                                    }
                                });
                            if u.button("Usar preset").clicked() {
                                *notice = match self.use_preset() {
                                    Ok(()) => "Preset carregado. Revise antes de salvar.".into(),
                                    Err(e) => e.to_string(),
                                }
                            }
                            if u.button("Guardar preset").clicked() {
                                *notice = match atomic(&personal(), self.preset_data().as_bytes()) {
                                    Ok(()) => {
                                        self.preset = 3;
                                        "Meu preset guardado.".into()
                                    }
                                    Err(e) => e.to_string(),
                                }
                            }
                        }
                        self.advisor_ui(u, root, x, enabled, notice);
                    });
            });
        } else {
            ui.horizontal(|u| {
                u.label("Buscar opção");
                u.text_edit_singleline(&mut self.filter);
            });
        }
        if self.group != 0 {
            let filter = self.filter.to_lowercase();
            let mut rows = Vec::new();
            for e in self.editors.iter().flatten() {
                if e.tab == 3 {
                    if (self.group == 4 || self.group == 6)
                        && ("pasta do jogo game_dir".contains(&filter))
                    {
                        rows.push((3, 0, "Pasta do jogo".to_string()));
                    }
                    continue;
                }
                for (i, f) in e.fields.iter().enumerate() {
                    let group = match (e.tab, f.key.as_str(), f.section.as_str()) {
                        (_, "pipeline_cache_dir", _) => 4,
                        (1, _, _) => 2,
                        (2, _, _) => 3,
                        (_, _, "picture") => 1,
                        _ => 5,
                    };
                    if (self.group == 6 || self.group == group)
                        && (f.key.to_lowercase().contains(&filter)
                            || field_name(f).to_lowercase().contains(&filter)
                            || f.help.to_lowercase().contains(&filter))
                    {
                        rows.push((e.tab, i, field_name(f)));
                    }
                }
            }
            if !rows.iter().any(|(t, i, _)| Some((*t, *i)) == self.selected) {
                self.selected = rows.first().map(|r| (r.0, r.1));
            }
            ui.columns(2, |cols| {
                egui::ScrollArea::vertical()
                    .id_salt(("fields", self.group))
                    .max_height((cols[0].available_height() - 65.).max(80.))
                    .show(&mut cols[0], |u| {
                        for (t, i, label) in &rows {
                            u.selectable_value(&mut self.selected, Some((*t, *i)), label);
                        }
                    });
                egui::Frame::new()
                    .fill(crate::PANEL)
                    .corner_radius(12)
                    .inner_margin(16)
                    .show(&mut cols[1], |u| {
                        if let Some((t, i)) = self.selected {
                            let e = self.editors[t].as_mut().unwrap();
                            if t == 3 {
                                e.path_controls(u, root, notice);
                            } else {
                                let f = &mut e.fields[i];
                                u.label(FILES[t].1);
                                u.heading(field_name(f));
                                u.push_id((t, i), |u| draw_field(u, f));
                                u.label(&f.help);
                                if f.key == "pipeline_cache_dir"
                                    && u.button("Selecionar pasta").clicked()
                                {
                                    if let Some(path) = rfd::FileDialog::new().pick_folder() {
                                        f.value = shell_path(&path.to_string_lossy());
                                    }
                                }
                            }
                            if !e.problem.is_empty() {
                                u.label(&e.problem);
                            }
                        } else {
                            u.label("Nenhuma opção encontrada.");
                        }
                    });
            });
        }
        let changed = self.editors.iter().flatten().filter(|e| e.dirty()).count();
        ui.separator();
        ui.horizontal(|u| {
            if u.add_enabled(
                enabled && changed > 0,
                egui::Button::new("Salvar alterações"),
            )
            .clicked()
            {
                let active = crate::jobs::external_runtime();
                let result = self.save_drafts(root, active);
                *notice =
                    result.map_or_else(|e| e.to_string(), |()| "Configurações salvas.".into());
            }
            if u.button("Recarregar").clicked() {
                for e in self.editors.iter_mut().flatten() {
                    e.load(root, e.tab);
                }
            }
            if changed > 0 {
                u.label("Alterações pendentes");
            }
        });
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn presets_save_across_files_and_refuse_conflicts() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        let graphics = root.join(FILES[0].1);
        fs::create_dir_all(graphics.parent().unwrap()).unwrap();
        fs::write(
            &graphics,
            "[picture]\nresolution = default\nupscaler_mode = default\nupscaler = default\n",
        )
        .unwrap();
        let options = root.join(FILES[1].1);
        fs::write(&options, "frame_rate = 60\n").unwrap();
        let mut settings = Settings::default();
        for i in 0..4 {
            settings.ensure(root, i);
        }
        settings.preset = 2;
        settings.use_preset().unwrap();
        fs::write(&options, "frame_rate = 40\n").unwrap();
        assert!(settings.save_drafts(root, false).is_err());
        assert!(
            fs::read_to_string(&graphics)
                .unwrap()
                .contains("resolution = default")
        );
        settings.editors[1].as_mut().unwrap().load(root, 1);
        settings.use_preset().unwrap();
        settings.save_drafts(root, false).unwrap();
        assert!(fs::read_to_string(&graphics).unwrap().contains("3840x2160"));
        assert_eq!(fs::read_to_string(&options).unwrap(), "frame_rate = 30\n");
    }
    #[test]
    fn navigate_all_tabs_with_unsaved_edits() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        fs::write(root.join("options.ini"), "frame_rate = 60\n").unwrap();
        let mut settings = Settings::default();
        settings.load(root, 0);
        settings.editors[0].as_mut().unwrap().fields[0].value = "1920x1080".into();
        for tab in 1..4 {
            settings.load(root, tab);
            assert_eq!(settings.tab, tab);
        }
        settings.load(root, 1);
        settings.editors[1].as_mut().unwrap().fields[0].value = "40".into();
        settings.load(root, 0);
        let graphics = settings.editors[0].as_mut().unwrap();
        assert_eq!(graphics.fields[0].value, "1920x1080");
        graphics.save_with_runtime_state(root, false).unwrap();
        settings.load(root, 1);
        assert!(settings.editors[1].as_ref().unwrap().dirty());
        assert_eq!(
            fs::read_to_string(root.join("options.ini")).unwrap(),
            "frame_rate = 60\n"
        );
        settings.editors[1]
            .as_mut()
            .unwrap()
            .save_with_runtime_state(root, false)
            .unwrap();
        assert_eq!(
            fs::read_to_string(root.join("options.ini")).unwrap(),
            "frame_rate = 40\n"
        );
    }
    #[test]
    fn consecutive_edits_preserve_comments_and_handle_conflicts() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        let p = root.join("options.ini");
        fs::write(
            &p,
            "; configuração\r\nframe_rate = 60 ; limite\r\ncustom = xyz\r\n",
        )
        .unwrap();
        let mut cfg = Editor::default();
        cfg.load(root, 1);
        for fps in ["40", "30"] {
            cfg.fields[0].value = fps.into();
            assert!(cfg.dirty());
            cfg.save_with_runtime_state(root, false).unwrap();
            cfg.load(root, 1);
            assert_eq!(cfg.fields[0].value, fps);
            assert!(!cfg.dirty());
        }
        assert_eq!(
            fs::read_to_string(&p).unwrap(),
            "; configuração\r\nframe_rate = 30 ; limite\r\ncustom = xyz\r\n"
        );
        cfg.fields[0].value = "40".into();
        fs::write(&p, "frame_rate = 60").unwrap();
        assert!(cfg.save_with_runtime_state(root, false).is_err());
    }
}
