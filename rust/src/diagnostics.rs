use super::*;
use std::{
    io::{BufRead, BufReader, Write},
    sync::{LazyLock, mpsc},
};
#[derive(Default)]
pub struct Diagnostics {
    pub lines: std::collections::VecDeque<String>,
    pub query: String,
    pub history: String,
    pub previous: Vec<(Page, usize)>,
    pub last_page: Option<(Page, usize)>,
    rx: Option<mpsc::Receiver<io::Result<String>>>,
    csv: Option<String>,
    pub eta: Option<(Instant, u64)>,
}
fn platform_info() -> String {
    use windows_sys::Win32::System::{Registry::*, SystemInformation::*};
    let mut buf = [0u16; 256];
    let mut size = std::mem::size_of_val(&buf) as u32;
    let sub: Vec<u16> = "HARDWARE\\DESCRIPTION\\System\\CentralProcessor\\0"
        .encode_utf16()
        .chain([0])
        .collect();
    let name: Vec<u16> = "ProcessorNameString".encode_utf16().chain([0]).collect();
    let mut info = String::new();
    unsafe {
        if RegGetValueW(
            HKEY_LOCAL_MACHINE,
            sub.as_ptr(),
            name.as_ptr(),
            RRF_RT_REG_SZ,
            std::ptr::null_mut(),
            buf.as_mut_ptr().cast(),
            &mut size,
        ) == 0
        {
            info = String::from_utf16_lossy(
                &buf[..buf.iter().position(|&v| v == 0).unwrap_or(buf.len())],
            )
            .trim()
            .to_owned();
        }
        let mut ram: MEMORYSTATUSEX = std::mem::zeroed();
        ram.dwLength = std::mem::size_of_val(&ram) as u32;
        if GlobalMemoryStatusEx(&mut ram) != 0 {
            info += &format!(
                "\nMemória instalada · {:.1} GiB",
                ram.ullTotalPhys as f64 / 1073741824.
            );
        }
    }
    info
}
fn samples(root: &Path) -> io::Result<String> {
    let logs = root.join("logs");
    let a = logs.join("play.log");
    let b = logs.join("play.log.err");
    let m = |p: &Path| fs::metadata(p).and_then(|v| v.modified()).ok();
    let file = if m(&b) > m(&a) { b } else { a };
    let mut csv = String::from("timestamp_utc,fps,frame_ms\r\n");
    if !file.exists() {
        return Ok(csv);
    }
    static SAMPLE: LazyLock<regex::Regex> = LazyLock::new(|| {
        regex::Regex::new(
            r"^(\d{4}-\d\d-\d\dT\S+?Z).*?\s(\d+(?:\.\d+)?) fps, (\d+(?:\.\d+)?) ms/frame",
        )
        .unwrap()
    });
    static ANSI: LazyLock<regex::Regex> =
        LazyLock::new(|| regex::Regex::new(r"\x1b\[[0-9;]*m").unwrap());
    for line in BufReader::new(fs::File::open(file)?).lines() {
        let line = line?;
        if let Some(c) = SAMPLE.captures(&ANSI.replace_all(&line, "")) {
            csv.push_str(&format!("{},{},{}\r\n", &c[1], &c[2], &c[3]));
        }
    }
    Ok(csv)
}
fn folder(path: &Path) -> io::Result<()> {
    if !path.is_dir() {
        return Err(io::Error::other("Pasta ainda não criada."));
    }
    std::process::Command::new("explorer.exe")
        .arg(path)
        .spawn()?;
    Ok(())
}
fn export(path: &Path, report: &str, csv: &str) -> io::Result<()> {
    let mut out = std::io::Cursor::new(Vec::new());
    {
        let mut z = zip::ZipWriter::new(&mut out);
        let options = zip::write::SimpleFileOptions::default()
            .compression_method(zip::CompressionMethod::Stored);
        z.start_file("resumo.txt", options)?;
        z.write_all(report.as_bytes())?;
        if csv.lines().count() > 1 {
            z.start_file("fps.csv", options)?;
            z.write_all(csv.as_bytes())?;
        }
        z.finish()?;
    }
    storage::atomic(path, &out.into_inner())
}
impl Library {
    pub fn record(&mut self, s: String) {
        if s.is_empty() {
            return;
        }
        if self.diag.lines.len() >= 500 {
            self.diag.lines.pop_front();
        }
        self.diag.lines.push_back(format!(
            "{}   {}",
            chrono::Local::now().format("%H:%M:%S"),
            s
        ));
    }
    pub fn show_folder(&mut self, path: PathBuf) {
        if let Err(e) = folder(&path) {
            self.notice = e.to_string();
        }
    }
    pub fn search_view(&mut self, u: &mut egui::Ui) {
        self.section_head(u, "Buscar no launcher", "LARP   /   CINEMA");
        let focus = u.text_edit_singleline(&mut self.diag.query);
        if self.diag.query.is_empty() {
            focus.request_focus();
        }
        let normalize = |s: &str| {
            s.to_lowercase()
                .replace(['á', 'â', 'ã', 'à'], "a")
                .replace(['é', 'ê'], "e")
                .replace('í', "i")
                .replace(['ó', 'ô', 'õ'], "o")
                .replace('ú', "u")
                .replace('ç', "c")
        };
        let query = normalize(self.diag.query.trim());
        let mut first = true;
        let enter = u.input(|i| i.key_pressed(egui::Key::Enter));
        for (label, p, sub) in [
            ("Biblioteca", Page::Library, 0),
            ("Cache de shaders", Page::Cache, 0),
            ("Mods · Menyoo DX12", Page::Mods, 0),
            ("Servidores online · AmericasM", Page::Servers, 0),
            ("Configurações · Ajustes rápidos", Page::Settings, 0),
            ("Gráficos", Page::Settings, 1),
            ("Inicialização", Page::Settings, 2),
            ("Controles", Page::Settings, 3),
            ("Caminhos", Page::Settings, 4),
            ("Avançadas", Page::Settings, 5),
            ("Todas as opções", Page::Settings, 6),
            ("Hardware e diagnóstico", Page::System, 0),
            ("Prévia dos logs ao vivo", Page::Logs, 0),
            ("Atividade desta sessão", Page::Activity, 0),
            ("Verificar atualização", Page::Updates, 0),
            ("Histórico deste PC", Page::Updates, 3),
            ("Versões do projeto", Page::Updates, 1),
            ("O que mudou no launcher", Page::Updates, 2),
            ("Saves e campanha", Page::Campaign, 0),
        ] {
            if !normalize(label).contains(&query) {
                continue;
            }
            let open = u.button(label).clicked() || (first && enter);
            first = false;
            if open {
                self.page = p;
                if p == Page::Updates {
                    self.studio.notes_tab = sub;
                }
                if p == Page::Settings {
                    self.studio.settings.group = sub;
                }
            }
        }
        if first {
            u.label("Nenhum resultado. Tente outra palavra.");
        }
    }
    pub fn system_tabs(&mut self, u: &mut egui::Ui) {
        u.horizontal(|u| {
            for (s, p) in [
                ("Visão geral", Page::System),
                ("Prévia dos logs", Page::Logs),
                ("Atividade", Page::Activity),
            ] {
                if u.selectable_label(self.page == p, s).clicked() {
                    self.page = p;
                    if p == Page::Logs {
                        self.read_log()
                    }
                }
            }
        });
    }
    pub fn system_view(&mut self, u: &mut egui::Ui) {
        self.section_head(
            u,
            if self.page == Page::Activity {
                "Atividade desta sessão"
            } else {
                "Sistema e logs"
            },
            "LARP   /   CINEMA",
        );
        self.system_tabs(u);
        if self.page == Page::Activity {
            egui::ScrollArea::vertical()
                .stick_to_bottom(true)
                .show(u, |u| {
                    if self.diag.lines.is_empty() {
                        u.label("Nenhuma atividade registrada nesta sessão.");
                    }
                    for l in &self.diag.lines {
                        u.label(l);
                    }
                });
            return;
        }
        if self.diag.csv.is_none() && self.diag.rx.is_none() {
            let (root, (tx, rx)) = (self.root.clone(), mpsc::channel());
            self.diag.rx = Some(rx);
            std::thread::spawn(move || {
                let _ = tx.send(samples(&root));
            });
        }
        if let Some(result) = self.diag.rx.as_ref().and_then(|rx| rx.try_recv().ok()) {
            self.diag.rx = None;
            self.diag.csv = Some(result.unwrap_or_else(|e| {
                self.notice = e.to_string();
                String::new()
            }));
        }
        let mut hardware = format!(
            "{}\n{}\nRuntime {}\nPerfil Xbox Series {}\n",
            self.studio.gpu,
            self.studio.driver,
            self.build,
            if self.studio.x { "X" } else { "S" }
        );
        static PLATFORM: LazyLock<String> = LazyLock::new(platform_info);
        hardware += &PLATFORM;
        for (label, file) in [
            ("Runtime", "bin/larp.exe"),
            ("DirectX Agility SDK", "bin/D3D12/D3D12Core.dll"),
            ("Caminho do jogo", "game-dir.txt"),
        ] {
            hardware += &format!(
                "\n{label} · {}",
                if self.root.join(file).exists() {
                    "Encontrado"
                } else {
                    "Ausente"
                }
            );
        }
        let csv = self.diag.csv.as_deref().unwrap_or("");
        let mut count = 0;
        let mut sum = 0.;
        let mut last = "";
        for l in csv.lines().skip(1) {
            if let Some(v) = l.split(',').nth(1).and_then(|s| s.parse::<f64>().ok()) {
                count += 1;
                sum += v;
                last = l;
            }
        }
        let perf = if count == 0 {
            if self.diag.rx.is_some() {
                "Lendo amostras…"
            } else {
                "O log do Larp ainda não tem amostras de FPS."
            }
            .to_string()
        } else {
            let mut fields = last.split(',');
            let _ = fields.next();
            format!(
                "FPS médio das amostras: {:.1}\nÚltima amostra: {} FPS\nÚltimo tempo de quadro: {} ms\nAmostras no log: {count}",
                sum / count as f64,
                fields.next().unwrap_or(""),
                fields.next().unwrap_or("")
            )
        };
        u.columns(2, |cols| {
            for (col, (heading, body)) in cols
                .iter_mut()
                .zip([("Hardware e arquivos", &hardware), ("Última sessão", &perf)])
            {
                egui::Frame::new()
                    .fill(PANEL)
                    .corner_radius(12)
                    .inner_margin(20)
                    .show(col, |u| {
                        u.set_min_size(Vec2::new(u.available_width(), 190.));
                        u.heading(heading);
                        u.label(body);
                    });
            }
        });
        let mut action = 0;
        u.horizontal(|u| {
            for (i, label) in [
                "Ver logs",
                "Abrir cache",
                "FPS em CSV",
                "Relatório ZIP",
                "Atualizar painel",
            ]
            .iter()
            .enumerate()
            {
                if u.add_enabled(i != 2 || count > 0, egui::Button::new(*label))
                    .clicked()
                {
                    action = i + 1;
                }
            }
        });
        match action {
            1 => {
                self.page = Page::Logs;
                self.read_log();
            }
            2 => {
                let txt = fs::read_to_string(self.root.join("data/7952987A/settings.ini"))
                    .unwrap_or_default();
                let p = txt
                    .lines()
                    .filter_map(|l| l.split_once('='))
                    .find(|(k, _)| k.trim() == "pipeline_cache_dir")
                    .map(|(_, v)| PathBuf::from(v.split([';', '#']).next().unwrap_or("").trim()))
                    .filter(|p| p.is_absolute() && p.is_dir())
                    .unwrap_or_else(|| {
                        let p = self.root.join("cache/pipelines");
                        if p.is_dir() {
                            p
                        } else {
                            self.root.join("cache")
                        }
                    });
                self.show_folder(p);
            }
            3 | 4 => {
                let zip = action == 4;
                if let Some(path) = rfd::FileDialog::new()
                    .set_file_name(if zip {
                        "larp-relatorio.zip"
                    } else {
                        "larp-fps.csv"
                    })
                    .save_file()
                {
                    let result = if zip {
                        export(
                            &path,
                            &format!("{hardware}\n{perf}\nCache: {:?}", self.studio.cache_result),
                            csv,
                        )
                    } else {
                        storage::atomic(&path, csv.as_bytes())
                    };
                    self.notice = result.map_or_else(
                        |e| e.to_string(),
                        |()| format!("Salvo em {}", path.display()),
                    );
                }
            }
            5 => {
                self.diag.csv = None;
                self.refresh();
            }
            _ => {}
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn reports_include_only_summary_and_samples() {
        let t = tempfile::tempdir().unwrap();
        fs::create_dir(t.path().join("logs")).unwrap();
        fs::write(
            t.path().join("logs/play.log"),
            "2026-12-11T13:57:30Z INFO gpu: 45.5 fps, 21.9 ms/frame\n",
        )
        .unwrap();
        let csv = samples(t.path()).unwrap();
        assert!(csv.contains(",45.5,21.9"));
        let path = t.path().join("report.zip");
        export(&path, "Resumo", &csv).unwrap();
        let mut z = zip::ZipArchive::new(fs::File::open(path).unwrap()).unwrap();
        assert_eq!(z.len(), 2);
        assert!(z.by_name("fps.csv").is_ok());
    }
}
