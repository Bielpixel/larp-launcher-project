use super::{Settings, read};
use crate::storage::atomic;
use eframe::egui;
use std::{fs, io, os::windows::process::CommandExt, path::Path, process::Command, sync::mpsc};

const FILES: [&str; 4] = [
    "data/7952987A/settings.ini",
    "data/7952987A/menu_style.ini",
    "options.ini",
    "launcher/studio-profile",
];

#[derive(Default)]
pub(super) struct Advisor {
    pub(super) pending: Option<mpsc::Receiver<io::Result<Review>>>,
    pub(super) review: Option<Review>,
    error: String,
}

pub(super) struct Review {
    hardware: String,
    rows: Vec<(String, String, String)>,
    tips: Vec<String>,
    before: Vec<Option<String>>,
    after: Vec<Option<String>>,
    profile_x: bool,
    build: Option<String>,
}

fn setting<'a>(line: &'a str, key: &str) -> Option<&'a str> {
    let (name, value) = line.trim_start_matches('\u{feff}').split_once('=')?;
    (name.trim() == key).then(|| value.split([';', '#']).next().unwrap_or("").trim())
}

fn put(text: &mut String, key: &str, value: &str, allow_new: bool) -> io::Result<()> {
    let mut matches = text
        .split_inclusive('\n')
        .filter(|line| setting(line, key).is_some());
    if let Some(line) = matches.next() {
        if matches.next().is_some() {
            return Err(io::Error::other(format!("Opção duplicada: {key}")));
        }
        let pos = line.as_ptr() as usize - text.as_ptr() as usize;
        let rest = line.split_once('=').unwrap().1;
        let start = pos + line.len() - rest.trim_start().len();
        let old = setting(line, key).unwrap();
        if old.is_empty() {
            return Err(io::Error::other(format!("Valor vazio: {key}")));
        }
        text.replace_range(start..start + old.len(), value);
    } else if allow_new {
        if !text.is_empty() && !text.ends_with('\n') {
            text.push('\n');
        }
        text.push_str(&format!("{key} = {value}\n"));
    } else {
        return Err(io::Error::other(format!(
            "O port precisa criar a opção {key}. Abra o jogo primeiro."
        )));
    }
    Ok(())
}

fn snapshot(root: &Path) -> io::Result<Vec<Option<String>>> {
    FILES.iter().map(|name| read(&root.join(name))).collect()
}

fn analyze(root: &Path, x: bool) -> io::Result<Review> {
    let before = snapshot(root)?;
    let build = read(&root.join("BUILD.txt"))?;
    let exe = root.join("bin/larp.exe");
    if !exe.is_file() {
        return Err(io::Error::other("Instale o port para analisar este PC."));
    }
    let settings = before[0]
        .as_ref()
        .ok_or_else(|| io::Error::other("Abra o jogo uma vez para criar as configurações."))?;
    let temp = tempfile::tempdir()?;
    let title = temp.path().join("data/7952987A");
    fs::create_dir_all(&title)?;
    fs::write(title.join("settings.ini"), settings)?;
    let mut menu = before[1].clone().unwrap_or_default();
    put(
        &mut menu,
        "console",
        if x { "series-x" } else { "series-s" },
        true,
    )?;
    let budget = before[2]
        .as_deref()
        .unwrap_or("")
        .lines()
        .find_map(|l| setting(l, "stream_budget"))
        .filter(|v| *v != "default");
    let override_budget = budget.is_some();
    if let Some(v) = budget {
        put(&mut menu, "stream_budget", v, true)?;
    }
    fs::write(title.join("menu_style.ini"), menu)?;
    let output = Command::new(exe.canonicalize()?)
        .current_dir(temp.path())
        .creation_flags(0x08000000)
        .env("LARP_DATA_DIR", temp.path().join("data"))
        .env_remove("LARP_GAME_DIR")
        .arg("recommend")
        .output()?;
    let text = String::from_utf8_lossy(&output.stdout);
    if !output.status.success()
        || !text.contains("Recommended (now -> recommended):")
            && !text.contains("Nothing to change:")
    {
        return Err(io::Error::other(
            "O port instalado não retornou recomendações compatíveis. Confira a versão em Atualizações.",
        ));
    }
    let mut review = Review {
        hardware: String::new(),
        rows: vec![],
        tips: vec![],
        after: before.clone(),
        before,
        profile_x: x,
        build,
    };
    for line in text.lines() {
        if let Some(info) = line.strip_prefix("this PC ") {
            review.hardware = info.trim().to_string();
        }
        if let Some(tip) = line.strip_prefix("  - ") {
            review.tips.push(tip.to_owned());
            continue;
        }
        let Some((key, values)) = line.strip_prefix("  ").and_then(|l| l.split_once(" : ")) else {
            continue;
        };
        let Some((from, to)) = values.split_once(" -> ") else {
            continue;
        };
        let label = match key {
            "console" => "Perfil de execução",
            "stream_budget" => "Memória de streaming",
            "card_budget" => "Limite de VRAM",
            "upscaler_mode" => "Modo de upscaling",
            "resolution" => "Resolução",
            "frame_generation" => "Geração de quadros",
            "texture_detail" => "Detalhe das texturas",
            "global_illumination_quality" => "Iluminação global",
            _ => {
                return Err(io::Error::other(format!(
                    "Opção nova do port: {key}. Use o menu F10."
                )));
            }
        };
        if to.is_empty() || to.contains([';', '#', '=', '\0']) {
            return Err(io::Error::other("Recomendação inválida."));
        }
        match key {
            "console" => {
                let profile = match to {
                    "series-s" => "S",
                    "series-x" => "X",
                    _ => return Err(io::Error::other("Perfil desconhecido.")),
                };
                put(review.after[1].get_or_insert_default(), "console", to, true)?;
                review.after[3] = Some(profile.into());
            }
            "card_budget" | "stream_budget" => {
                if key == "stream_budget" && override_budget {
                    put(review.after[2].as_mut().unwrap(), key, to, false)?;
                }
                if to == "default" {
                    if let Some(menu) = &mut review.after[1] {
                        *menu = menu
                            .split_inclusive('\n')
                            .filter(|l| setting(l, key).is_none())
                            .collect();
                    }
                } else {
                    put(review.after[1].get_or_insert_default(), key, to, true)?;
                }
            }
            _ => put(review.after[0].as_mut().unwrap(), key, to, false)?,
        }
        review.rows.push((label.into(), from.into(), to.into()));
    }
    if review.hardware.is_empty()
        || (review.rows.is_empty() && !text.contains("Nothing to change:"))
    {
        return Err(io::Error::other(
            "Não foi possível interpretar a resposta do port.",
        ));
    }
    Ok(review)
}

impl Review {
    fn apply(&self, root: &Path, x: &mut bool) -> io::Result<()> {
        if self.profile_x != *x
            || snapshot(root)? != self.before
            || read(&root.join("BUILD.txt"))? != self.build
        {
            return Err(io::Error::other(
                "A configuração mudou. Analise o PC novamente.",
            ));
        }
        for (i, file) in FILES.iter().enumerate() {
            if self.before[i] == self.after[i] {
                continue;
            }
            let result = atomic(&root.join(file), self.after[i].as_ref().unwrap().as_bytes());
            if let Err(error) = result {
                for j in (0..i).rev() {
                    let path = root.join(FILES[j]);
                    if self.before[j] != self.after[j] && read(&path)? == self.after[j] {
                        if let Some(data) = &self.before[j] {
                            atomic(&path, data.as_bytes())?;
                        } else {
                            fs::remove_file(path)?;
                        }
                    }
                }
                return Err(error);
            }
        }
        if self.before[3] != self.after[3] {
            *x = self.after[3].as_deref() == Some("X");
        }
        Ok(())
    }
}

impl Settings {
    pub(super) fn advisor_ui(
        &mut self,
        u: &mut egui::Ui,
        root: &Path,
        x: &mut bool,
        enabled: bool,
        notice: &mut String,
    ) {
        let dirty = self.editors.iter().flatten().any(|e| e.dirty());
        let advisor = &mut self.advisor;
        if let Some(rx) = &advisor.pending {
            match rx.try_recv() {
                Ok(result) => {
                    advisor.pending = None;
                    match result {
                        Ok(r) => advisor.review = Some(r),
                        Err(e) => advisor.error = e.to_string(),
                    }
                }
                Err(mpsc::TryRecvError::Disconnected) => {
                    advisor.pending = None;
                    advisor.error = "Análise interrompida.".into();
                }
                Err(mpsc::TryRecvError::Empty) => {
                    u.spinner();
                    u.label("Analisando hardware e configurações…");
                    return;
                }
            }
        }
        if let Some(r) = &advisor.review {
            u.label(
                egui::RichText::new("Recomendações do Larp")
                    .size(20.)
                    .color(crate::ACCENT),
            );
            u.label(&r.hardware);
            egui::ScrollArea::vertical().max_height(200.).show(u, |u| {
                if r.rows.is_empty() {
                    u.label("As configurações já seguem as recomendações para este PC.");
                } else {
                    egui::Grid::new("pc-review")
                        .spacing([22., 7.])
                        .show(u, |u| {
                            u.strong("Opção");
                            u.strong("Atual");
                            u.strong("Recomendado");
                            u.end_row();
                            for (key, from, to) in &r.rows {
                                u.label(key);
                                u.label(from);
                                u.colored_label(crate::ACCENT, to);
                                u.end_row();
                            }
                        });
                }
                if !r.tips.is_empty() {
                    u.separator();
                    u.collapsing("Dicas do port", |u| {
                        for tip in &r.tips {
                            u.label(tip);
                        }
                    });
                }
            });
            let mut close = false;
            u.horizontal(|u| {
                if !r.rows.is_empty()
                    && u.add_enabled(
                        enabled && !dirty,
                        egui::Button::new(
                            egui::RichText::new("Aplicar recomendações").color(crate::BASE),
                        )
                        .fill(crate::ACCENT),
                    )
                    .clicked()
                {
                    if crate::jobs::external_runtime() {
                        advisor.error = "Feche o jogo e o compilador antes de aplicar.".into();
                    } else {
                        match r.apply(root, x) {
                            Ok(()) => {
                                for e in self.editors.iter_mut().flatten() {
                                    e.load(root, e.tab);
                                }
                                *notice = "Recomendações aplicadas e salvas.".into();
                                close = true;
                            }
                            Err(e) => advisor.error = e.to_string(),
                        }
                    }
                }
                close |= u.button("Voltar aos presets").clicked();
            });
            if close {
                advisor.review = None;
                advisor.error.clear();
            }
        } else {
            u.separator();
            if u.add_enabled(
                enabled && !dirty,
                egui::Button::new(egui::RichText::new("Otimizar para meu PC").color(crate::BASE))
                    .fill(crate::ACCENT),
            )
            .clicked()
            {
                let (tx, rx) = mpsc::channel();
                advisor.pending = Some(rx);
                advisor.error.clear();
                let root = root.to_owned();
                let profile = *x;
                std::thread::spawn(move || {
                    let _ = tx.send(analyze(&root, profile));
                });
            }
            u.label("Compare os ajustes atuais com os sugeridos pelo port antes de aplicar.");
        }
        if dirty {
            u.label("Salve ou recarregue as alterações antes de otimizar.");
        }
        if !advisor.error.is_empty() {
            u.colored_label(crate::ACCENT, &advisor.error);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keeps_comments_and_rejects_ambiguous_keys() {
        let mut ini = "upscaler_mode = performance ; keep\r\nother = yes\r\n".to_string();
        put(&mut ini, "upscaler_mode", "quality", false).unwrap();
        assert_eq!(ini, "upscaler_mode = quality ; keep\r\nother = yes\r\n");
        ini.push_str("upscaler_mode = default\n");
        assert!(put(&mut ini, "upscaler_mode", "quality", false).is_err());
    }

    #[test]
    #[ignore = "Requires a local Larp installation and GPU"]
    fn review_real_runtime_in_isolated_folder() {
        let source = std::path::PathBuf::from(std::env::var_os("LARP_TEST_SOURCE").unwrap());
        let lab = tempfile::tempdir().unwrap();
        let root = lab.path();
        fs::create_dir_all(root.join("bin")).unwrap();
        fs::copy(source.join("bin/larp.exe"), root.join("bin/larp.exe")).unwrap();
        let settings = fs::read_to_string(source.join(FILES[0]))
            .unwrap()
            .replace("upscaler_mode = quality", "upscaler_mode = performance");
        atomic(&root.join(FILES[0]), settings.as_bytes()).unwrap();
        atomic(&root.join(FILES[1]), b"card_budget = 99999\nstyle = new\n").unwrap();
        atomic(
            &root.join(FILES[2]),
            b"stream_budget = 99999\nframe_rate = 60\n",
        )
        .unwrap();
        let mut x = true;
        let r = analyze(root, x).unwrap();
        println!("{} {:?}", r.hardware, r.rows);
        assert!(!r.rows.is_empty());
        assert_eq!(snapshot(root).unwrap(), r.before);
        fs::write(root.join(FILES[2]), "frame_rate = 30").unwrap();
        assert!(r.apply(root, &mut x).is_err());
        assert_eq!(fs::read_to_string(root.join(FILES[0])).unwrap(), settings);
        fs::write(root.join(FILES[2]), r.before[2].as_ref().unwrap()).unwrap();
        r.apply(root, &mut x).unwrap();
        assert_eq!(snapshot(root).unwrap(), r.after);
        if !x {
            assert!(
                fs::read_to_string(root.join(FILES[1]))
                    .unwrap()
                    .contains("console = series-s")
            );
        }
        assert!(analyze(root, x).unwrap().rows.is_empty());
    }
}
