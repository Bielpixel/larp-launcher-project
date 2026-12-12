use super::*;
use std::io::Write;
use std::sync::{
    Arc,
    atomic::{AtomicU64, Ordering},
};
#[derive(Clone, Copy, PartialEq, Debug)]
pub(crate) enum Package {
    Menyoo,
    Vise,
    Camera,
}
use Package::*;
impl Package {
    pub fn from_id(id: &str) -> Option<Self> {
        match id {
            "menyoo-dx12" => Some(Menyoo),
            "vise" => Some(Vise),
            "simple-camera" => Some(Camera),
            _ => None,
        }
    }
    pub fn title(self) -> &'static str {
        match self {
            Menyoo => "Menyoo DX12 4.1.0",
            Vise => "VISE 0.4.0",
            Camera => "Simple Camera 0.5.0",
        }
    }
    fn source(self) -> (&'static str, u64, &'static str) {
        match self {
            Menyoo => (
                "joeplenty/menyoo-dx12/releases/download/v4.1.0/Menyoo-DX12-v4.1.0-Windows-x64.zip",
                86097257,
                ZIP,
            ),
            Vise => (
                "letilav0/VISE/releases/download/v0.4.0/VISE-Runner-Bundle-0.4.0-windows-x64.zip",
                4385860,
                "63ff34f61f2b126630fc43480197d867b86408a5a78d6c2753c1d1d8a7e20e6e",
            ),
            Camera => (
                "crxhvrd/simplecameraVI/releases/download/v0.5.0/SimpleCamera_0.5.0.zip",
                864727,
                "18eaadcbe21b9b7bba0008102ed54c0ed9eb5c6da4ffe8d2b4a00649e5862eeb",
            ),
        }
    }
    pub fn size(self) -> u64 {
        self.source().1
    }
}
const CAMERA: &str = "plugins/SimpleCamera.asi";
const CORE: &str = "vise_core.dll";
const LOADER: &str = "xinput1_4.dll";
fn matches_file(p: &Path, expected: &str) -> bool {
    !p.is_symlink()
        && p.metadata()
            .is_ok_and(|m| m.is_file() && m.len() < 32_000_000)
        && fs::File::open(p)
            .and_then(hash)
            .is_ok_and(|s| s == expected)
}
pub fn detect(bin: &Path) -> [bool; 2] {
    [
        matches_file(
            &bin.join(CORE),
            "FFE6CE2996E8A93981E0EB60D647C5E9237B1D4AAB5BF16F00E7591A9FF3D23B",
        ) && matches_file(
            &bin.join(LOADER),
            "FF2C01AADA387598DE92683F8527C15BDB1DB1434DD9EA375A9D07A20659626E",
        ) && bin.join("plugins").is_dir(),
        matches_file(
            &bin.join(CAMERA),
            "5B62272614A5592AFDB1EFC88A1685FE8458717FC14AC99A1948FB2C346D6FC5",
        ),
    ]
}
fn check(bin: &Path, p: Package) -> io::Result<()> {
    if !bin.join("larp.exe").is_file() {
        return Err(err("Instale o port primeiro."));
    }
    let paths: &[&str] = match p {
        Menyoo => {
            if scan(bin)? != Status::Empty {
                return Err(err("Menyoo já instalado ou DLL em uso."));
            }
            &[]
        }
        Vise => &[
            LOADER,
            CORE,
            "plugins",
            "profiles",
            "scripts",
            "vise.ini",
            "vise-bundle.json",
            "licenses",
            "mods",
        ],
        Camera => {
            if !detect(bin)[0] || bin.join("plugins").is_symlink() {
                return Err(err("Instale o VISE 0.4.0 primeiro."));
            }
            &[CAMERA]
        }
    };
    for name in paths {
        if bin.join(name).try_exists()? {
            return Err(err(&format!(
                "Conflito em bin/{name}. Arquivos existentes preservados."
            )));
        }
    }
    Ok(())
}
fn deploy(bin: &Path, file: &Path, p: Package) -> io::Result<()> {
    let mut zip = zip::ZipArchive::new(fs::File::open(file)?)?;
    let stage = tempfile::tempdir_in(bin)?;
    for i in 0..zip.len() {
        let mut entry = zip.by_index(i)?;
        let dest = match p {
            Camera if entry.name() == "VISE/SimpleCamera.asi" => stage.path().join(CAMERA),
            Vise => {
                let Some(name) = entry
                    .name()
                    .strip_prefix("VISE-Runner-Bundle-0.4.0-windows-x64/")
                else {
                    continue;
                };
                if !matches!(
                    name.split('/').next(),
                    Some(
                        "licenses"
                            | "profiles"
                            | "plugins"
                            | "scripts"
                            | "mods"
                            | "vise.ini"
                            | "vise-bundle.json"
                            | CORE
                            | LOADER
                    )
                ) {
                    continue;
                }
                let safe = entry
                    .enclosed_name()
                    .ok_or_else(|| err("Caminho inválido."))?;
                stage
                    .path()
                    .join(safe.components().skip(1).collect::<PathBuf>())
            }
            _ => continue,
        };
        if entry.is_dir() {
            continue;
        }
        fs::create_dir_all(dest.parent().unwrap())?;
        io::copy(&mut entry, &mut fs::File::create_new(dest)?)?;
    }
    if !detect(stage.path())[usize::from(p == Camera)] {
        return Err(err("Pacote incompleto."));
    }
    if jobs::external_runtime() {
        return Err(err("Feche o jogo e o preparador."));
    }
    check(bin, p)?;
    if p == Camera {
        return fs::hard_link(stage.path().join(CAMERA), bin.join(CAMERA));
    }
    let mut entries = fs::read_dir(stage.path())?.collect::<io::Result<Vec<_>>>()?;
    entries.sort_by_key(|e| e.file_name() == LOADER);
    let mut moved: Vec<PathBuf> = vec![];
    for e in entries {
        let to = bin.join(e.file_name());
        let result = if e.path().is_dir() {
            fs::rename(e.path(), &to)
        } else {
            fs::hard_link(e.path(), &to)
        };
        if let Err(error) = result {
            for path in moved.iter().rev() {
                if path.is_dir() {
                    fs::rename(path, stage.path().join(path.file_name().unwrap()))?
                } else {
                    fs::remove_file(path)?
                }
            }
            return Err(error);
        }
        moved.push(to);
    }
    Ok(())
}
pub fn download(bin: &Path, p: Package, mode: usize, progress: Arc<AtomicU64>) -> io::Result<()> {
    check(bin, p)?;
    let (suffix, size, digest) = p.source();
    let mut reader = ureq::AgentBuilder::new()
        .timeout(Duration::from_secs(180))
        .https_only(true)
        .build()
        .get(&format!("https://github.com/{suffix}"))
        .call()
        .map_err(|e| err(&format!("Falha ao baixar do GitHub: {e}")))?
        .into_reader()
        .take(size + 1);
    let mut tmp = tempfile::NamedTempFile::new()?;
    let mut bytes = [0u8; 65536];
    let mut total = 0;
    loop {
        let n = reader.read(&mut bytes)?;
        if n == 0 {
            break;
        }
        tmp.write_all(&bytes[..n])?;
        total += n as u64;
        progress.store(total, Ordering::Relaxed)
    }
    if total != size || !hash(tmp.reopen()?)?.eq_ignore_ascii_case(digest) {
        return Err(err(
            "O ZIP diverge do pacote verificado. Instalação cancelada.",
        ));
    }
    if p == Menyoo {
        install(bin, tmp.path(), mode)
    } else {
        deploy(bin, tmp.path(), p)
    }
}
#[test]
#[ignore = "downloads official packages into a temporary directory"]
fn install_live() {
    let dir = tempfile::tempdir().unwrap();
    let bin = dir.path();
    fs::write(bin.join("larp.exe"), []).unwrap();
    assert!(check(bin, Camera).is_err());
    for p in [Vise, Camera, Menyoo] {
        download(bin, p, 0, Default::default()).unwrap();
        assert!(check(bin, p).is_err());
        println!("OK {}", p.title());
    }
    assert_eq!(detect(bin), [true, true]);
    assert_eq!(inspect(bin), Status::Found(0, true));
}
