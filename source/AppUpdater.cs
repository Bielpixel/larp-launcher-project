using System;
using System.Diagnostics;
using System.Drawing;
using System.IO;
using System.Text;
using System.Threading.Tasks;
using System.Windows.Forms;

internal sealed partial class Launcher
{
    internal const string CinemaVersion = "1.8.0";
    private Button appUpdate;
    private Label appVersionLabel;
    private bool appChecking, appApplying, appAvailable, appRecovery;

    private void AddAppUpdater(Panel panel)
    {
        appUpdate = MakeButton("Verificar launcher", 185, false);
        appUpdate.Height = 32;
        appUpdate.TextAlign = ContentAlignment.MiddleCenter;
        appUpdate.Padding = Padding.Empty;
        appUpdate.Click += delegate { QueryAppUpdate(appAvailable || appRecovery); };
        CardLine(panel, "REPOSITÓRIO DO LAUNCHER", 9, Accent, 20, 21, true);
        CardLine(panel, "Larp Launcher Project", 17, Paper, 46, 34, true);
        appVersionLabel = MakeLabel("Versão instalada  ·  " + CinemaVersion, 10, Muted);
        panel.Controls.Add(appVersionLabel);
        panel.Controls.Add(appUpdate);
        var repository = MakeButton("Abrir GitHub  ↗", 143, true);
        repository.Height = 36;
        repository.Padding = Padding.Empty;
        repository.TextAlign = ContentAlignment.MiddleCenter;
        repository.Click += delegate {
            try {
                Process.Start(new ProcessStartInfo("https://github.com/Bielpixel/larp-launcher-project") { UseShellExecute = true });
            } catch (Exception ex) {
                status.Text = "Falha ao abrir o GitHub. " + ex.Message;
            }
        };
        var changes = MakeButton("O que mudou", 126, false);
        changes.Height = 36;
        changes.TextAlign = ContentAlignment.MiddleCenter;
        changes.Padding = Padding.Empty;
        changes.Click += delegate { navigatePage(11); };
        panel.Controls.Add(changes);
        panel.Controls.Add(repository);
        appVersionLabel.Location = new Point(23, 90);
        panel.Resize += delegate {
            repository.Location = new Point(23, panel.Height - 62);
            changes.Location = new Point(repository.Right + 6, repository.Top);
            appUpdate.Location = new Point(changes.Right + 6, repository.Top);
        };
        appUpdate.Height = repository.Height;
    }

    private ListBox launcherVersions;
    private RichTextBox launcherNotes;
    private readonly System.Collections.Generic.SortedDictionary<Version,string[]> noteIndex =
        new System.Collections.Generic.SortedDictionary<Version,string[]>();

    private void AddLauncherNote(string version,string title,string body) {
        Version key = new Version(version);
        noteIndex[key] = new[]{title,System.Text.RegularExpressions.Regex.Replace(body,@"(?im)^Créditos:.*$","").Trim()};
        if (launcherVersions == null) return;
        launcherVersions.BeginUpdate();
        launcherVersions.Items.Clear();
        foreach (Version v in noteIndex.Keys) launcherVersions.Items.Insert(0,v);
        launcherVersions.SelectedIndex=0;
        launcherVersions.EndUpdate();
    }

    private Control BuildLauncherNotes() {
        using(var reader=new StreamReader(typeof(Launcher).Assembly.GetManifestResourceStream("Larp.ChangeLog"),Encoding.UTF8)){
            foreach(string section in System.Text.RegularExpressions.Regex.Split(reader.ReadToEnd(),@"(?m)^## ")){
                var m=System.Text.RegularExpressions.Regex.Match(section,@"^(\d+\.\d+(?:\.\d+)?)\s+—\s+([^\r\n]+)\r?\n([\s\S]*)");
                if(m.Success) AddLauncherNote(m.Groups[1].Value,m.Groups[2].Value,m.Groups[3].Value);
            }
        }
        var grid=new TableLayoutPanel{ColumnCount=2,RowCount=1,Padding=new Padding(14),BackColor=Surface};
        Round(grid,12);
        grid.ColumnStyles.Add(new ColumnStyle(SizeType.Percent,26));
        grid.ColumnStyles.Add(new ColumnStyle(SizeType.Percent,74));
        grid.RowStyles.Add(new RowStyle(SizeType.Percent,100));
        launcherVersions=new ListBox{Dock=DockStyle.Fill,IntegralHeight=false,BorderStyle=BorderStyle.None,
            Font=new Font("Segoe UI Semibold",11),BackColor=Rail,ForeColor=Paper,AccessibleName="Versões do launcher"};
        StyleList(launcherVersions);
        launcherNotes=new RichTextBox{ReadOnly=true,WordWrap=true,DetectUrls=false,BorderStyle=BorderStyle.None,
            BackColor=Rail,ForeColor=Paper,Dock=DockStyle.Fill,AccessibleName="Novidades do launcher"};
        var detail=new Panel{Dock=DockStyle.Fill,BackColor=Rail,Padding=new Padding(22,16,14,12)};
        detail.Controls.Add(new ScrollFrame(launcherNotes));
        grid.Controls.Add(new ScrollFrame(launcherVersions),0,0);
        grid.Controls.Add(detail,1,0);
        launcherVersions.SelectedIndexChanged+=delegate {
            Version version=launcherVersions.SelectedItem as Version;
            if(version==null)return;
            var info=noteIndex[version];
            RenderReleaseNotes(launcherNotes,"Larp Launcher Project "+version,info[0],info[1]);
        };
        foreach(Version version in noteIndex.Keys)launcherVersions.Items.Insert(0,version);
        if(launcherVersions.Items.Count>0)launcherVersions.SelectedIndex=0;
        return grid;
    }
    private void ReadAppUpdateResult()
    {
        string path = Path.Combine(root, "launcher", "self-update-result.txt");
        try {
            if (!File.Exists(path)) return;
            status.Text = File.ReadAllText(path);
            File.Delete(path);
        } catch (IOException) { } catch (UnauthorizedAccessException) { }
    }

    private async void QueryAppUpdate(bool apply)
    {
        if (appChecking || appApplying || IsDisposed) return;
        if (apply && (session != null || gameProcess != null || externalActivity.Length != 0 ||
                      updateSession != null || installingCompiler || installing)) {
            status.Text = "Aguarde o fim da sessão ou da operação antes de atualizar o launcher.";
            return;
        }
        appChecking = true;
        appUpdate.Enabled = false;
        appVersionLabel.Text = apply ? "Preparando atualização do launcher…" : "Consultando o launcher no GitHub…";
        if (apply) { appApplying = true; Enabled = false; }
        string reply = null;
        try {
            string script = Path.Combine(root, "launcher", "update-launcher.ps1");
            var info = new ProcessStartInfo(PowerShellPath(),
                "-NoProfile -NonInteractive -ExecutionPolicy Bypass -File \"" + script + "\" -LarpRoot \"" +
                root.TrimEnd('\\') + "\" -Mode " + (apply ? "Install -LauncherPid " + Process.GetCurrentProcess().Id : "Check")) {
                WorkingDirectory = root, UseShellExecute = false, CreateNoWindow = true,
                RedirectStandardOutput = true, RedirectStandardError = true, StandardOutputEncoding = Encoding.UTF8
            };
            using (var process = StartPowerShell(info)) {
                var errors = process.StandardError.ReadToEndAsync();
                string line;
                while ((line = await process.StandardOutput.ReadLineAsync()) != null) {
                    if (IsDisposed || Disposing) return;
                    if (apply && line.StartsWith("READY|", StringComparison.Ordinal)) {
                        appApplying = false;
                        Close();
                        return;
                    }
                    if (line.StartsWith("NOTES|")) {
                        string[] parts = line.Split('|');
                        Version tag;
                        if (parts.Length == 3 && Version.TryParse(parts[1], out tag))
                            AddLauncherNote(parts[1], "Atualização disponível", Encoding.UTF8.GetString(Convert.FromBase64String(parts[2])));
                    } else if (line.Contains("|")) reply = line;
                }
                string error = await errors;
                if (reply == null) throw new IOException(string.IsNullOrWhiteSpace(error) ? "Resposta indisponível." : error.Trim());
            }
            if (IsDisposed || Disposing) return;
            appAvailable = reply.StartsWith("AVAILABLE|");
            appRecovery = reply.StartsWith("RECOVER|");
            if (appAvailable) appVersionLabel.Text = "Launcher " + CinemaVersion + " → " + reply.Substring(10);
            else if (appRecovery) appVersionLabel.Text = "Atualização do launcher interrompida";
            else if (reply.StartsWith("CURRENT|")) appVersionLabel.Text = "Launcher " + CinemaVersion + " atualizado";
            else throw new IOException(reply.Substring(reply.IndexOf('|') + 1));
        } catch (Exception ex) {
            if (IsDisposed || Disposing) return;
            appVersionLabel.Text = "Launcher " + CinemaVersion + " · consulta indisponível";
            status.Text = ex.Message;
        } finally {
            if (!IsDisposed && !Disposing) {
                if (appApplying) Enabled = true;
                appApplying = appChecking = false;
                appUpdate.Enabled = true;
                appUpdate.Text = appRecovery ? "Recuperar launcher" : appAvailable ? "Atualizar launcher" : "Verificar launcher";
                appUpdate.BackColor = appAvailable || appRecovery ? Accent : Surface;
                appUpdate.ForeColor = appAvailable || appRecovery ? Background : Muted;
                RefreshReleaseView();
            }
        }
    }
}

