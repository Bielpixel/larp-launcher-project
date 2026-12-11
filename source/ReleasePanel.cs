using System;
using System.Diagnostics;
using System.Drawing;
using System.IO;
using System.Text;
using System.Text.RegularExpressions;
using System.Threading.Tasks;
using System.Windows.Forms;

internal sealed partial class Launcher
{
    private readonly Timer releaseTimer = new Timer { Interval = 60 * 60 * 1000 };
    private bool installing;
    private string releaseState = "unknown", releaseTag = "", releaseMessage = "", device = "", packageSummary = "";
    private DateTime checkedAt;

    private Control BuildReleasePage()
    {
        var grid = DetailPage();
        grid.RowStyles[0].Height = 198;
        grid.RowStyles[1].Height = 0;
        var card = DetailCard(grid, 0);
        CardLine(card, "LARP CITY   /   CANAL OFICIAL", 9, Accent, 17, 20, true);
        releaseHeadline = CardLine(card, "", 19, Paper, 42, 40, true);
        releaseDetail = CardLine(card, "", 10, Muted, 84, 29);
        check.TextAlign = ContentAlignment.MiddleCenter; check.Padding = Padding.Empty;
        card.Controls.Add(check); card.Controls.Add(update);
        check.Location = update.Location = new Point(23, 111);
        notes = MakeButton("Notas da versão", 155, false);
        notes.Click += delegate {
            navigatePage(8);
            int index = remoteTags.IndexOf(releaseTag);
            if (index >= 0) remoteList.SelectedIndex = index;
        };
        card.Controls.Add(notes);
        card.Controls.Add(autoCheck);
        card.Resize += delegate {
            autoCheck.Location = new Point(card.Width - autoCheck.Width - 23, 18);
        };
        var details = new TableLayoutPanel { Dock = DockStyle.Fill, ColumnCount = 2, RowCount = 1, Margin = Padding.Empty };
        details.ColumnStyles.Add(new ColumnStyle(SizeType.Percent, 50));
        details.ColumnStyles.Add(new ColumnStyle(SizeType.Percent, 50));
        details.RowStyles.Add(new RowStyle(SizeType.Percent, 100));
        grid.Controls.Add(details, 0, 2);
        var package = DetailCard(details, 0);
        package.Margin = new Padding(0, 0, 6, 10);
        var project = new Panel { Dock = DockStyle.Fill, BackColor = Surface, Margin = new Padding(6, 0, 0, 10) };
        Round(project, 12);
        details.Controls.Add(project, 1, 0);
        AddAppUpdater(project);
        CardLine(package, "RUNTIME", 9, Accent, 20, 21, true);
        CardLine(package, "Pacote do port", 17, Paper, 46, 34, true);
        packageInfo = CardLine(package, "", 10, Muted, 90, 64);
        releaseMeta = CardLine(package, "", 9, Muted, 160, 40);
        package.Resize += delegate { releaseMeta.Top = package.Height - 66; };
        return grid;
    }

    private string PreferencePath()
    {
        return Path.Combine(Environment.GetFolderPath(Environment.SpecialFolder.LocalApplicationData), "LarpLauncher", "preferences.ini");
    }

    private void LoadPreferences()
    {
        autoCheck.Checked = true;
        try
        {
            if (File.Exists(PreferencePath()))
                foreach (string line in File.ReadAllLines(PreferencePath()))
                {
                    if (line == "profile=X") profileChoice.SelectedIndex = 1;
                    if (line == "intro=true") intro.Checked = true;
                    if (line == "checkUpdates=false") autoCheck.Checked = false;
                }
        }
        catch (IOException) { }
        catch (UnauthorizedAccessException) { }
        if (!interactive) return;
        profileChoice.SelectedIndexChanged += delegate { SavePreferences(); };
        intro.CheckedChanged += delegate { SavePreferences(); };
        autoCheck.CheckedChanged += delegate { SavePreferences(); if (autoCheck.Checked) { QueryAppUpdate(false); StartUpdate(false); } };
    }

    private void SavePreferences()
    {
        try
        {
            ConfigEditor.WriteAtomically(PreferencePath(), "profile=" + (profileChoice.SelectedIndex == 1 ? "X" : "S") +
                Environment.NewLine + "intro=" + (intro.Checked ? "true" : "false") + Environment.NewLine +
                "checkUpdates=" + (autoCheck.Checked ? "true" : "false") + Environment.NewLine);
        }
        catch (IOException ex) { status.Text = "Falha ao salvar as preferências. " + ex.Message; }
        catch (UnauthorizedAccessException ex) { status.Text = "Falha ao salvar as preferências. " + ex.Message; }
    }

    private void RefreshReleaseView()
    {
        if (releaseHeadline == null) return;
        UpdatePlayButton();
        bool recovery = File.Exists(Path.Combine(root, ".larp-update", "journal.json")) || releaseState == "recovery";
        bool fresh = !File.Exists(Path.Combine(root,"bin","larp.exe"));
        bool available = releaseState == "available";
        bool busy = updateSession != null;
        string chip = "Ver atualizações", title = "Verificar versão", detail = "Consulte o repositório para encontrar o pacote compatível com sua placa de vídeo.";
        if (releaseState == "current") { chip = "Port atualizado"; title = "Você está em dia"; detail = releaseMessage; }
        if (releaseState == "error") { chip = "Consulta indisponível"; title = "Consulta indisponível"; detail = releaseMessage; }
        if (releaseState == "installError") { chip = "Falha na instalação"; title = "Falha ao instalar o port"; detail = releaseMessage; }
        if (available) { chip = "Nova versão  ·  " + releaseTag; title = fresh ? "Instalação completa disponível" : "Atualização disponível"; detail = releaseMessage; }
        if (recovery) { chip = "Recuperar instalação"; title = "Atualização interrompida"; detail = "Recupere a instalação para voltar a jogar."; }
        if (busy) { chip = installing ? "Atualização em curso" : "Verificando versão…"; title = installing ? "Atualizando o port" : "Procurando atualizações"; detail = installing ? "Acompanhe o andamento na barra de atividade." : "Consultando o canal da sua GPU no repositório oficial."; }
        Color ink = available || recovery ? Accent : releaseState == "current" ? Mint : Muted;
        if ((appAvailable || appRecovery) && !busy && !available && !recovery) {
            chip = appRecovery ? "Recuperar launcher" : "Atualizar launcher";
            ink = Accent;
        }
        releaseChip.Text = chip; releaseChip.AccessibleDescription = title;
        releaseChip.ForeColor = busy ? Muted : ink;
        releaseChip.BackColor = !busy && (available || recovery) ? Color.FromArgb(67, 44, 49) : Surface;
        updateNav.HasAlert = (available || recovery || appAvailable || appRecovery) && !installing;
        updateNav.AccessibleDescription = title; updateNav.Invalidate();
        releaseHeadline.Text = title; releaseDetail.Text = detail;
        releaseMeta.Text = ReadBuildLabel() + (device.Length == 0 ? "" : "   ·   " + device) +
            (checkedAt == default(DateTime) ? "" : Environment.NewLine + "Última consulta concluída às " + checkedAt.ToShortTimeString());
        bool hasAction = recovery || available || installing;
        update.Visible = hasAction; update.Text = recovery ? "Recuperar instalação" : fresh ? "Instalar pacote FULL" : "Instalar atualização";
        check.Location = new Point(hasAction ? update.Right + 7 : 23, 111);
        notes.Location = new Point(check.Right + 6, 111);
        update.Enabled = !busy && session == null && externalActivity.Length == 0;
        check.Enabled = !busy;
        check.BackColor = hasAction ? Surface : Accent;
        check.ForeColor = hasAction ? Muted : Background;
        check.FlatAppearance.MouseOverBackColor = hasAction ? Line : Color.FromArgb(255, 194, 150);
        packageInfo.Text = packageSummary.Length > 0 ? packageSummary : "Os detalhes do pacote aparecem após a consulta.";
        if (versionTile != null) versionTile.SetSummary(fresh ? "Port ainda não instalado" : ReadBuildLabel().Replace("Runtime ", ""),
            recovery ? "Recuperar instalação" : available ? "Disponível: " + releaseTag + "  →" : fresh ? "Consultar pacote para a sua GPU" : "Ver histórico de atualizações");
    }

    private void PostToWindow(Action action)
    {
        if (IsDisposed || Disposing || !IsHandleCreated) return;
        try { BeginInvoke(action); }
        catch (InvalidOperationException) { /* The window may close during a read-only check. */ }
    }

    private void StartUpdate(bool install, string version = "")
    {
        if (appApplying || updateSession != null || (install && (session != null || externalActivity.Length != 0))) return;
        if (version.Length != 0 && !Regex.IsMatch(version, @"\Av\d+\.\d+\.\d+(?:-(?:amd|nvidia)(?:\.\d+)?)?(?:-rc\.\d+)?\z")) return;
        bool recover = install && (releaseState == "recovery" || File.Exists(Path.Combine(root, ".larp-update", "journal.json")));
        string script = Path.Combine(root, "launcher", "update-larp.ps1");
        try
        {
            var info = new ProcessStartInfo(PowerShellPath(),
                "-NoProfile -NonInteractive -ExecutionPolicy Bypass -File \"" + script + "\" -LarpRoot \"" +
                root.TrimEnd('\\') + "\" -Mode " + (recover ? "Recover" : install ? "Install" : "Notify") +
                (version.Length == 0 || recover ? "" : " -Version " + version))
            {
                WorkingDirectory = root, UseShellExecute = false, CreateNoWindow = true,
                RedirectStandardOutput = true, RedirectStandardError = true,
                StandardOutputEncoding = Encoding.UTF8, StandardErrorEncoding = Encoding.UTF8
            };
            var process = StartPowerShell(info);
            updateSession = process; installing = install;
            if (install) { SetActionsEnabled(false); status.Text = recover ? "Recuperando a instalação…" : "Consultando o pacote oficial…"; }
            RefreshReleaseView();
            Task.Run(delegate
            {
                var catalog = new System.Collections.Generic.List<string>();
                string state = "error", tag = "", message = "", gpu = "", package = "";
                try
                {
                    using (process)
                    {
                        var errors = process.StandardError.ReadToEndAsync();
                        string line;
                        while ((line = process.StandardOutput.ReadLine()) != null)
                        {
                            var part = line.Split(new[] { '|' }, 3);
                            if (part[0] == "STATE" && part.Length >= 2)
                            {
                                if (part[1] == "recovery") state = "recovery";
                                else if (part[1] == "recovered") state = "recovered";
                                else if (part.Length == 3 && (part[1] == "available" || part[1] == "current") &&
                                    Regex.IsMatch(part[2], @"^v\d+\.\d+\.\d+(?:-(?:amd|nvidia)(?:\.\d+)?)?(?:-rc\.\d+)?$"))
                                { state = part[1]; tag = part[2]; }
                            }
                            else if (part[0] == "RELEASE" && part.Length == 3) catalog.Add(line.Substring(8));
                            else if (part[0] == "PACKAGE")
                            {
                                string[] fields = line.Split('|');
                                long bytes; DateTime date;
                                if (fields.Length == 6 && long.TryParse(fields[2], out bytes) &&
                                    DateTime.TryParseExact(fields[3], "yyyy-MM-dd", System.Globalization.CultureInfo.InvariantCulture,
                                        System.Globalization.DateTimeStyles.None, out date))
                                {
                                    package = fields[1] + "   ·   " + fields[4] + "   ·   " +
                                        (bytes / 1048576.0).ToString("N1") + " MiB" + Environment.NewLine + "Publicado em " + date.ToString("dd/MM/yyyy");
                                    if (fields[5] == "full") package += Environment.NewLine + "O projeto informa que esta versão exige reconstruir o cache de shaders.";
                                }
                            }
                            else if (part[0] == "DEVICE" && part.Length == 3) gpu = part[2] + "  ·  " + part[1];
                            else if (line.StartsWith("OK|") || line.StartsWith("ERROR|")) message = line.Substring(line.IndexOf('|') + 1);
                            else if (install)
                            {
                                string progress = line;
                                PostToWindow(delegate { status.Text = progress; });
                            }
                        }
                        process.WaitForExit();
                        string error = errors.GetAwaiter().GetResult().Trim();
                        if (process.ExitCode != 0) { state = "error"; if (message.Length == 0) message = error; }
                    }
                }
                catch (Exception ex) { state = "error"; message = ex.Message; }
                if (message.Length == 0) message = "Não foi possível consultar a versão. Tente novamente.";
                PostToWindow(delegate
                {
                    updateSession = null; installing = false;
                    releaseState = install && state == "error" ? "installError" : state; releaseTag = tag; releaseMessage = message; packageSummary = package;
                    if (catalog.Count > 0) CacheCatalog(catalog);
                    if (install) RememberVersion(state == "current");
                    RefreshHistory();
                    if (gpu.Length > 0) device = gpu;
                    if (state == "available" || state == "current") checkedAt = DateTime.Now;
                    if (install)
                    {
                        if (state == "current") DetectGameFolder();
                        SetActionsEnabled(true);
                        status.Text = message;
                        CheckCacheReadiness();
                        if (state == "current" && InstallationError() != null) OpenConfigGroup("Caminhos");
                        else if (state == "current" && initialSetup) ContinueInitialSetup();
                        else if (state == "current") navigatePage(0);
                    }
                    RefreshReleaseView();
                    if (state == "recovered" && autoCheck.Checked) StartUpdate(false);
                });
            });
        }
        catch (Exception ex)
        {
            installing = false; updateSession = null; releaseState = install ? "installError" : "error"; releaseTag = "";
            releaseMessage = "Falha ao abrir o atualizador. " + ex.Message;
            RefreshReleaseView();
        }
    }
}
