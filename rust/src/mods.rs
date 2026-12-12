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
    move_exclusive(&src, &dst)
}
fn move_exclusive(src: &Path, dst: &Path) -> io::Result<()> {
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
            "O download do Menyoo DX12 não corresponde à versão 4.1.0.",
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
    pub(crate) catalog: crate::catalog::Catalog,
    installed: Vec<(Package, bool)>,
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
            m.installed = packages::list(&bin);
            m.status = inspect(&bin);
            if let Status::Found(_, on) = m.status {
                m.installed.insert(0, (Package::Menyoo, on));
            }
        }
        ui.add_space(10.);
        let prev = m.catalog.explore;
        m.catalog.tabs(ui);
        if prev && !m.catalog.explore {
            m.status = Status::Unknown;
            m.message.clear();
            ui.ctx().request_repaint();
            return;
        }
        if m.catalog.explore {
            if !m.message.is_empty() {
                ui.colored_label(ACCENT, &m.message);
            }
            m.catalog.view(
                ui,
                &m.installed,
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
        if m.installed.is_empty() {
            return;
        }
        if !m.message.is_empty() {
            ui.colored_label(ACCENT, &m.message);
        }
        let installed = m.installed.clone();
        let mut action = None;
        if !installed.is_empty() {
            let vise = installed.contains(&(Package::Vise, true));
            egui::ScrollArea::vertical().id_salt("installed-mods").show(ui,|u|{
                for &(pkg,on) in &installed {
                    u.push_id(pkg.title(),|u|{
                        egui::Frame::new().fill(PANEL).corner_radius(14).inner_margin(18).show(u,|u|{
                            u.set_width(u.available_width());
                            let waiting=on && pkg.needs_vise()&&!vise;
                            u.horizontal(|u|{
                                u.label(RichText::new(pkg.title()).size(20.).strong().color(PAPER));
                                u.add_space(10.);
                                u.colored_label(if waiting{ACCENT}else if on{C::from_rgb(125,221,199)}else{MUTED},
                                    if waiting{"Aguardando VISE"}else if on{"Ativo"}else{"Desativado"});
                                u.with_layout(egui::Layout::right_to_left(egui::Align::Center),|u|{
                                    let btn=egui::Button::new(if on{"Desativar"}else{"Ativar"}).min_size(Vec2::new(108.,34.));
                                    if u.add_enabled(!active,btn).clicked(){action=Some((pkg,on))}
                                    if u.button("Abrir pasta").clicked(){
                                        let folder=if pkg==Package::Menyoo{bin.join(DATA)}else{pkg.folder(&bin)};
                                        if let Err(e)=std::process::Command::new("explorer.exe").arg(folder).spawn(){m.message=e.to_string()}
                                    }
                                });
                            });
                            if let (Package::Menyoo,Status::Found(i,_))=(pkg,&m.status){
                                u.colored_label(MUTED,format!("{}   ·   F7 abre o menu no jogo",MODES[*i].1));
                            }else if pkg==Package::Vise{
                                u.colored_label(MUTED,"Ao desativar, os mods que dependem do VISE ficam em espera.");
                            }else if pkg.needs_vise(){u.colored_label(MUTED,"Requer VISE");}
                        });
                        u.add_space(6.);
                    });
                }
            });
        }
        if let Some((pkg, on)) = action {
            let result = if jobs::external_runtime() {
                Err(err("Feche o jogo e o preparador."))
            } else if pkg == Package::Menyoo {
                toggle(&bin, &m.status)
            } else {
                packages::switch(&bin, pkg, on)
            };
            m.message = match result {
                Ok(()) => format!(
                    "{} {} para a próxima sessão.",
                    pkg.title(),
                    if on { "desativado" } else { "ativado" }
                ),
                Err(e) => e.to_string(),
            };
            m.status = Status::Unknown;
            ui.ctx().request_repaint();
        }
    }
}

impl Manager {
    pub fn back_from_detail(&mut self) -> bool {
        self.catalog.back_from_detail()
    }
    pub fn reset(&mut self) {
        self.status = Status::Unknown;
        self.message.clear();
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
