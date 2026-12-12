#[path = "packages.rs"]
pub(crate) mod packages;
use super::*;
use packages::Package;
use sha2::{Digest, Sha256};
use std::thread::JoinHandle;

const ZIP: &str = "C9B9ACE451625317C0C6F562290246F4B72B9CB0573E951F7CEC2DA9895D0C1F";
const MODES: [(&str, &str, &str); 3] = [
    (
        "trainer",
        "Trainer",
        "FDE476720C90C421AC1342ECB3A1AB72DC751954452EBAD1DF3F71E6ED6E2086",
    ),
    (
        "online",
        "Co-op",
        "63CA483673908CB1CA40BA1174E13240DA2C52153FB701F312636829329D658C",
    ),
    (
        "both",
        "Trainer + Co-op",
        "23EEDAF40CE839DEA647FC2D6C02AC27E5FD77A846EE299E5C6B0699C5585800",
    ),
];
const ON: &str = "dxgi.dll";
const OFF: &str = "dxgi.dll.menyoo-disabled";
const DATA: &str = "menyooStuff";
fn err(msg: &str) -> io::Error {
    io::Error::other(msg)
}
fn hash(mut f: fs::File) -> io::Result<String> {
    let mut h = Sha256::new();
    io::copy(&mut f, &mut h)?;
    Ok(format!("{:X}", h.finalize()))
}
#[derive(Clone, Debug, PartialEq, Default)]
enum Status {
    #[default]
    Unknown,
    Empty,
    Found(usize, bool),
    Blocked(String),
}
fn scan(bin: &Path) -> io::Result<Status> {
    if !bin.join("larp.exe").is_file() {
        return Err(err("Instale o port antes de adicionar mods."));
    }
    let on = bin.join(ON).try_exists()?;
    let off = bin.join(OFF).try_exists()?;
    let data = bin.join(DATA);
    if !on && !off && !data.try_exists()? && !bin.join("version.dll").try_exists()? {
        return Ok(Status::Empty);
    }
    if on == off || !data.is_dir() {
        return Err(err(
            "Arquivos de outra instalação ou mod detectados. Nada será substituído.",
        ));
    }
    let dll = bin.join(if on { ON } else { OFF });
    if dll.is_symlink() || data.is_symlink() || fs::metadata(&dll)?.len() > 128 * 1024 * 1024 {
        return Err(err("Instalação não reconhecida."));
    }
    let sha = hash(fs::File::open(dll)?)?;
    let i = MODES.iter().position(|m| m.2 == sha).ok_or_else(|| {
        err("A DLL não corresponde ao Menyoo 4.1.0. Verifique se há outro mod instalado.")
    })?;
    Ok(Status::Found(i, on))
}
fn inspect(bin: &Path) -> Status {
    scan(bin).unwrap_or_else(|e| Status::Blocked(e.to_string()))
}

fn toggle(bin: &Path, expected: &Status) -> io::Result<()> {
    let Status::Found(_, on) = expected else {
        return Err(err("Mod não identificado."));
    };
    if &scan(bin)? != expected {
        return Err(err("Os arquivos mudaram. Verifique novamente."));
    }
    let (src, dst) = if *on { (ON, OFF) } else { (OFF, ON) };
    let (src, dst) = (bin.join(src), bin.join(dst));
    // A hard link fails if the destination already exists.
    fs::hard_link(&src, &dst)?;
    if let Err(e) = fs::remove_file(src) {
        let _ = fs::remove_file(dst);
        return Err(e);
    }
    Ok(())
}

fn install(bin: &Path, zip: &Path, mode: usize) -> io::Result<()> {
    if scan(bin)? != Status::Empty {
        return Err(err("Instalação existente preservada."));
    }
    let mut file = fs::File::open(zip)?;
    if file.metadata()?.len() != 86097257 || hash(file.try_clone()?)? != ZIP {
        return Err(err(
            "ZIP não reconhecido. Selecione o pacote Menyoo DX12 v4.1.0 Windows x64 compatível.",
        ));
    }
    file.rewind()?;
    let mut archive = zip::ZipArchive::new(file)?;
    let tmp = tempfile::tempdir_in(bin)?;
    let data = tmp.path().join(DATA);
    let proxy = tmp.path().join(ON);
    let selected = format!("bins/{}/dxgi.dll", MODES[mode].0);
    for i in 0..archive.len() {
        let mut entry = archive.by_index(i)?;
        let name = entry
            .name()
            .strip_prefix("Menyoo-DX12-v4.1.0-Windows-x64/")
            .unwrap_or("");
        if name != selected && !name.starts_with("menyooStuff/") {
            continue;
        }
        let safe = entry
            .enclosed_name()
            .ok_or_else(|| err("Caminho inválido no ZIP."))?;
        let dest = if name == selected {
            proxy.clone()
        } else {
            tmp.path()
                .join(safe.components().skip(1).collect::<PathBuf>())
        };
        if entry.is_dir() {
            fs::create_dir_all(dest)?;
            continue;
        }
        fs::create_dir_all(dest.parent().unwrap())?;
        io::copy(&mut entry, &mut fs::File::create_new(dest)?)?;
    }
    if hash(fs::File::open(&proxy)?)? != MODES[mode].2 || !data.join("menyooConfig.ini").is_file() {
        return Err(err("Pacote incompleto."));
    }
    fs::write(data.join("install_mode.txt"), MODES[mode].0)?;
    fs::write(data.join("install_proxy.txt"), ON)?;
    fs::write(data.join(".menyoo_dxgi_installed"), "menyoo-dx12-proxy")?;
    if jobs::external_runtime() || scan(bin)? != Status::Empty {
        return Err(err("Port em uso ou pasta alterada. Tente novamente."));
    }
    let target = bin.join(DATA);
    fs::rename(&data, &target)?;
    if let Err(e) = fs::hard_link(proxy, bin.join(ON)) {
        fs::rename(target, data)?;
        return Err(e);
    }
    Ok(())
}

#[derive(Default)]
pub struct Manager {
    catalog: crate::catalog::Catalog,
    installed: [bool; 2],
    progress: std::sync::Arc<std::sync::atomic::AtomicU64>,
    package: Option<Package>,
    status: Status,
    mode: usize,
    task: Option<JoinHandle<io::Result<()>>>,
    message: String,
}
impl Library {
    pub fn mods_view(&mut self, ui: &mut egui::Ui) {
        self.section_head(ui, "Mods", "BIBLIOTECA   /   MODS");
        let bin = self.root.join("bin");
        let active = self.studio.job.is_some();
        let m = &mut self.mods;
        if m.task.as_ref().is_some_and(|t| t.is_finished()) {
            let result = m
                .task
                .take()
                .unwrap()
                .join()
                .unwrap_or_else(|_| Err(err("Falha na instalação.")));
            m.message = match result {
                Ok(()) => format!(
                    "{} instalado. A alteração vale para a próxima sessão.",
                    m.package.unwrap_or(Package::Menyoo).title()
                ),
                Err(e) => e.to_string(),
            };
            m.status = Status::Unknown;
        }
        if m.status == Status::Unknown {
            m.installed = packages::detect(&bin);
            m.status = inspect(&bin)
        }
        ui.add_space(10.);
        m.catalog.tabs(ui);
        if m.catalog.explore {
            if !m.message.is_empty() {
                ui.colored_label(ACCENT, &m.message);
            }
            m.catalog.view(
                ui,
                [
                    matches!(m.status, Status::Found(..)),
                    m.installed[0],
                    m.installed[1],
                ],
                !active && bin.join("larp.exe").is_file(),
                &mut m.mode,
            );
            if let Some(pkg) = m.catalog.request.take() {
                if jobs::external_runtime() {
                    m.message = "Feche o jogo e aguarde o fim da preparação.".into();
                } else {
                    m.package = Some(pkg);
                    m.message.clear();
                    m.progress = Default::default();
                    let progress = m.progress.clone();
                    let mode = m.mode;
                    m.task = Some(std::thread::spawn(move || {
                        packages::download(&bin, pkg, mode, progress)
                    }));
                }
            }
            return;
        }
        ui.columns(2, |cols| {
        m.catalog.local_preview(&mut cols[1]);
for (i,pkg) in [Package::Vise,Package::Camera].iter().enumerate(){
if m.installed[i]{cols[1].colored_label(ACCENT,format!("{}  ·  Instalado",pkg.title()));}
}
        let ui=&mut cols[0];
        ui.horizontal(|u| {
            u.heading("Instalação local");
            if u.add_enabled(m.task.is_none(), egui::Button::new("Verificar novamente"))
                .clicked()
            {
                m.installed=packages::detect(&bin);
            m.status = inspect(&bin);
                m.message.clear()
            }
        });
        ui.add_space(10.);
        egui::Frame::new()
            .fill(PANEL)
            .corner_radius(14)
            .inner_margin(22)
            .show(ui, |u| {
                u.set_width(u.available_width());
                u.colored_label(ACCENT, "MOD LOCAL   /   WINDOWS x64");
                u.add_space(8.);
                u.label(RichText::new("Menyoo DX12").size(27.).strong().color(PAPER));
                u.add_space(8.);
                let mut action = None;
                match m.status.clone() {
                    Status::Found(i, on) => {
                        u.colored_label(
                            if on { C::from_rgb(125, 221, 199) } else { MUTED },
                            format!(
                                "{}   ·   v4.1.0   ·   {}",
                                if on { "Ativo" } else { "Desativado" },
                                MODES[i].1
                            ),
                        );
                        u.add_space(12.);
                        u.label(if on {
                            "Pressione F7 no jogo para abrir o menu."
                        } else {
                            "O menu não será carregado ao iniciar o jogo."
                        });
                        u.label("Desativar mantém as configurações, veículos e trajes salvos.");
                        u.add_space(16.);
                        u.horizontal(|u| {
                            if u.add_enabled(!active, egui::Button::new(if on { "Desativar" } else { "Ativar" }))
                                .clicked()
                            {
                                action = Some(None)
                            }
                            if u.button("Abrir pasta do mod").clicked() {
                                if let Err(e) = std::process::Command::new("explorer.exe").arg(bin.join(DATA)).spawn() {
                                    m.message = e.to_string()
                                }
                            }
                        });
                    }
                    Status::Empty => {
                        u.label("Não instalado   ·   Pacote compatível v4.1.0");
                        u.add_space(12.);
                        u.horizontal(|u| {
                            for (i, mode) in MODES.iter().enumerate() {
                                u.selectable_value(&mut m.mode, i, mode.1);
                            }
                        });
                        u.add_space(10.);
                        u.label(
                            "Use o ZIP original do Menyoo DX12 para Windows x64. O mod executa código dentro do jogo.",
                        );
                        u.add_space(14.);
                        if u.add_enabled(
                            !active,
                            egui::Button::new(RichText::new("Instalar do ZIP").color(BASE).strong()).fill(ACCENT),
                        )
                        .clicked()
                        {
                            if let Some(path) = rfd::FileDialog::new().add_filter("Menyoo DX12", &["zip"]).pick_file() {
                                action = Some(Some(path))
                            }
                        }
                    }
                    Status::Blocked(msg) => {
                        u.colored_label(ACCENT, msg);
                    }
                    _ => {}
                }
                if active {
                    u.label("Aguarde o fim da tarefa ou feche o jogo para alterar mods.");
                }
                if let Some(path) = action {
                    if jobs::external_runtime() {
                        m.message = "Feche o jogo e o preparador antes de continuar.".into()
                    } else if let Some(path) = path {
                        let mode = m.mode;
                        m.package=None; m.task = Some(std::thread::spawn(move || install(&bin, &path, mode)));
                        m.message.clear()
                    } else {
                        m.message = match toggle(&bin, &m.status) {
                            Ok(()) => "Alteração salva para a próxima sessão.".into(),
                            Err(e) => e.to_string(),
                        };
                        m.installed=packages::detect(&bin);
            m.status = inspect(&bin)
                    }
                }
            });
        ui.add_space(12.);
        ui.colored_label(ACCENT, &m.message);
        });
    }
}
impl Manager {
    pub fn reset(&mut self) {
        self.status = Status::Unknown
    }
    pub fn show_progress(&self, ui: &mut egui::Ui) {
        ui.add_space(ui.available_height() * 0.36);
        ui.vertical_centered(|u| {
            let p = self.package.unwrap_or(Package::Menyoo);
            u.colored_label(ACCENT, "MODS    /    INSTALAÇÃO");
            u.heading(p.title());
            u.add_space(14.);
            let count = self.progress.load(std::sync::atomic::Ordering::Relaxed);
            let fraction = if self.package.is_none() {
                1.0
            } else {
                count as f32 / p.size() as f32
            };
            u.add(
                egui::ProgressBar::new(fraction)
                    .desired_width(440.)
                    .fill(ACCENT)
                    .show_percentage(),
            );
            u.add_space(10.);
            u.label(if fraction < 1. {
                "Baixando do GitHub…"
            } else {
                "Verificando o pacote e instalando…"
            });
        });
    }
    pub fn busy(&self) -> bool {
        self.task.as_ref().is_some_and(|t| !t.is_finished())
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    #[ignore = "Read-only check against an existing Trainer installation"]
    fn detect_existing() {
        let path = PathBuf::from(std::env::var_os("MENYOO_TEST_BIN").unwrap());
        assert_eq!(inspect(&path), Status::Found(0, true));
    }
    fn mock() -> tempfile::TempDir {
        let t = tempfile::tempdir().unwrap();
        fs::write(t.path().join("larp.exe"), b"").unwrap();
        t
    }
    #[test]
    fn conflict() {
        let t = mock();
        let b = t.path();
        fs::write(b.join(ON), "other").unwrap();
        assert!(scan(b).is_err());
        fs::create_dir(b.join(DATA)).unwrap();
        assert!(toggle(b, &Status::Found(0, true)).is_err());
        assert_eq!(fs::read(b.join(ON)).unwrap(), b"other");
    }
    #[test]
    fn bad_zip() {
        let t = mock();
        let b = t.path();
        assert!(install(b, &b.join("larp.exe"), 0).is_err());
        assert_eq!(inspect(b), Status::Empty);
    }
    #[test]
    #[ignore = "requires a local Menyoo 4.1.0 distribution"]
    fn real_package() {
        let path = PathBuf::from(std::env::var_os("MENYOO_ZIP").unwrap());
        for i in 0..3 {
            let t = mock();
            let b = t.path();
            install(b, &path, i).unwrap();
            assert_eq!(inspect(b), Status::Found(i, true));
            let ini = b.join(DATA).join("menyooConfig.ini");
            fs::write(&ini, b"custom").unwrap();
            toggle(b, &inspect(b)).unwrap();
            assert_eq!(inspect(b), Status::Found(i, false));
            assert!(!b.join(ON).exists());
            assert!(install(b, &path, i).is_err());
            toggle(b, &inspect(b)).unwrap();
            assert_eq!(inspect(b), Status::Found(i, true));
            assert_eq!(fs::read(ini).unwrap(), b"custom");
        }
    }
}
