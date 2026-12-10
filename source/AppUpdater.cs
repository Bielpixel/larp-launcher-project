using System;
using System.Diagnostics;
using System.Drawing;
using System.IO;
using System.Text;
using System.Threading.Tasks;
using System.Windows.Forms;

internal sealed partial class Launcher
{
    internal const string CinemaVersion = "1.7.8";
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
        panel.Controls.Add(repository);
        appVersionLabel.Location = new Point(23, 90);
        panel.Resize += delegate {
            repository.Location = new Point(23, panel.Height - 62);
            appUpdate.Location = new Point(repository.Right + 10, repository.Top);
        };
        appUpdate.Height = repository.Height;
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
                    if (line.Contains("|")) reply = line;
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

