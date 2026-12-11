using System;
using System.Collections.Generic;
using System.Diagnostics;
using System.Drawing;
using System.Globalization;
using System.IO;
using System.IO.Compression;
using System.Linq;
using System.Text;
using System.Text.RegularExpressions;
using System.Threading.Tasks;
using System.Windows.Forms;

internal sealed partial class Launcher
{
    private ConfigEditor editor;
    private Button verifyCache;
    private Label cacheReadiness;
    private bool cacheCompatible;
    private bool compilerAvailable, installingCompiler;
    private int probeGeneration;
    private readonly Queue<string> activityLines = new Queue<string>();

    private ListBox activityList;

    private void OpenConfigGroup(string group)
    {
        navigatePage(3);
        editor.OpenGroup(group);
    }

    private async void CheckCacheReadiness(bool startAfterCheck = false)
    {
        if (installingCompiler) return;
        compilerAvailable = false;
        int generation = ++probeGeneration;
        cacheCompatible = false;
        verifyCache.Text = "Verificando…";
        verifyCache.Enabled = false;
        RefreshPrepareButton();
        cacheReadiness.ForeColor = Muted;
        cacheReadiness.Text = "Verificando jogo, DirectX e assinatura do runtime…";
        string result;
        try { result = await Task.Run(() => RunCompilerCommand(false)); }
        catch (Exception) { result = "Falha ao consultar o auxiliar de cache. Confira os arquivos do launcher."; }
        if (generation != probeGeneration || IsDisposed || Disposing) return;
        cacheCompatible = result.StartsWith("OK|", StringComparison.Ordinal);
        compilerAvailable = result.StartsWith("AVAILABLE|", StringComparison.Ordinal);
        cacheReadiness.Text = compilerAvailable ? result.Substring(10) : cacheCompatible ? result.Substring(3) : result;
        cacheReadiness.ForeColor = cacheCompatible ? Mint : Accent;
        verifyCache.Text = compilerAvailable ? "Instalar preparador" : "Verificar instalação";
        verifyCache.Enabled = true;
        UpdatePlayButton();
        RefreshPrepareButton();
        if (startAfterCheck)
        {
            if (cacheCompatible) { initialSetup=false; StartSession(true); }
            else if (initialSetup && compilerAvailable) InstallCompiler();
            else status.Text = cacheReadiness.Text;
        }
    }

    private async void InstallCompiler()
    {
        if (!compilerAvailable || installingCompiler || installing || session != null) return;
        installingCompiler = true;
        ++probeGeneration;
        verifyCache.Enabled = false;
        RefreshPrepareButton();
        cacheReadiness.ForeColor = Muted;
        cacheReadiness.Text = "Baixando e verificando o preparador…";
        string result;
        try { result = await Task.Run(() => RunCompilerCommand(true)); }
        catch (Exception ex) { result = "Falha ao instalar o preparador. " + ex.Message; }
        if (IsDisposed || Disposing) return;
        installingCompiler = false;
        if (result.StartsWith("OK|", StringComparison.Ordinal)) {
            status.Text = result.Substring(3);
            CheckCacheReadiness(startAfterCheck:initialSetup);
        } else {
            cacheReadiness.ForeColor = Accent;
            cacheReadiness.Text = result;
            verifyCache.Enabled = true;
            RefreshPrepareButton();
        }
    }

    private string RunCompilerCommand(bool install)
    {
        string script = Path.Combine(root, "launcher", "warm-cache.ps1");
        if (!File.Exists(script)) return "Falta o auxiliar launcher\\warm-cache.ps1.";
        var info = new ProcessStartInfo(PowerShellPath(), "-NoProfile -NonInteractive -ExecutionPolicy Bypass -File \"" +
            script + "\" -LarpRoot \"" + root.TrimEnd('\\') + "\"" + (install ? " -InstallCompiler" : " -Inspect"))
        {
            WorkingDirectory = root, UseShellExecute = false, CreateNoWindow = true,
            RedirectStandardOutput = true, RedirectStandardError = true, StandardOutputEncoding = Encoding.UTF8
        };
        using (var process = StartPowerShell(info))
        {
            var output = process.StandardOutput.ReadToEndAsync();
            var errors = process.StandardError.ReadToEndAsync();
            if (!process.WaitForExit(install ? 210000 : 15000))
            {
                process.Kill();
                return "A verificação demorou mais que o esperado. Clique em Verificar instalação.";
            }
            string value = output.GetAwaiter().GetResult().Trim();
            errors.GetAwaiter().GetResult();
            if (process.ExitCode == 0 && (value.StartsWith("OK|") || value.StartsWith("AVAILABLE|"))) return value;
            if (value.StartsWith("ERRO|")) return value.Substring(5);
            return "Verificação indisponível. Confira se o auxiliar de cache acompanha esta versão do launcher.";
        }
    }

    private void RecordActivity(string message)
    {
        if (string.IsNullOrWhiteSpace(message)) return;
        string entry = DateTime.Now.ToString("HH:mm:ss") + "   " + message;
        activityLines.Enqueue(entry);
        if (activityLines.Count > 200) activityLines.Dequeue();
        if (activityList == null || activityList.IsDisposed) return;
        activityList.Items.Add(entry);
        if (activityList.Items.Count > 200) activityList.Items.RemoveAt(0);
        activityList.TopIndex = activityList.Items.Count - 1;
    }

    private Control BuildActivityPage()
    {
        var panel = new Panel { BackColor=Surface, Padding=new Padding(18) }; Round(panel,12);
        activityList = new ListBox { Dock = DockStyle.Fill, IntegralHeight = false, HorizontalScrollbar = true,
            BackColor = Surface, ForeColor = Paper, BorderStyle = BorderStyle.None, AccessibleName = "Mensagens recentes do launcher" };
        activityList.Items.AddRange(activityLines.ToArray());
        if (activityList.Items.Count > 0) activityList.TopIndex = activityList.Items.Count - 1;
        var heading = MakeLabel("Mensagens do launcher", 13, Paper, true);
        heading.AutoSize = false; heading.Height = 40; heading.Dock = DockStyle.Top;
        panel.Controls.Add(new ScrollFrame(activityList)); panel.Controls.Add(heading); return panel;
    }

    private async void ExportSupportReport(Button button)
    {
        using (var picker = new SaveFileDialog { Filter = "Relatório ZIP (*.zip)|*.zip", FileName = "Larp-diagnostico-" + DateTime.Now.ToString("yyyyMMdd-HHmm") + ".zip" })
        {
            if (picker.ShowDialog(this) != DialogResult.OK) return;
            string file = picker.FileName;
            string hardware = hardwareSummary ?? "Inventário indisponível.";
            string profile = profileChoice.Text;
            button.Enabled = false;
            try
            {
                await Task.Run(delegate { WriteSupportReport(file, hardware, profile); });
                if (!IsDisposed) status.Text = "Relatório local salvo.";
            }
            catch (Exception ex) { if (!IsDisposed) status.Text = "Falha ao exportar o relatório. " + ex.Message; }
            finally { if (!IsDisposed) button.Enabled = true; }
        }
    }

    private void WriteSupportReport(string path, string hardware, string profile)
    {
        string temporary = path + "." + Guid.NewGuid().ToString("N") + ".tmp";
        try
        {
            var samples = ReadSamples();
            var summary = new StringBuilder();
            summary.AppendLine(ReadBuildLabel()).AppendLine("Perfil selecionado: " + profile).AppendLine(hardware.Trim());
            summary.AppendLine("Runtime: " + Found(Path.Combine(root, "bin", "larp.exe")));
            summary.AppendLine("DirectX Agility SDK: " + Found(Path.Combine(root, "bin", "D3D12", "D3D12Core.dll")));
            summary.AppendLine("Instalação para jogar: " + (InstallationError() == null ? "Encontrada" : "Incompleta"));
            summary.AppendLine("Amostras de FPS no log: " + samples.Count);
            if (samples.Count > 0)
                summary.AppendLine("FPS médio das amostras: " + samples.Average(m => double.Parse(m.Groups["fps"].Value, CultureInfo.InvariantCulture)).ToString("F1", CultureInfo.InvariantCulture));
            var outcome = Regex.Match(ReadCacheTail(), @"(?m)^offline-done (\d+) (\d+) (\d+) (\d+) (\d+)");
            if (outcome.Success) summary.AppendLine("Última preparação registrada (processados / novos / reaproveitados / sem shader / sem resultado): " + string.Join(" / ", outcome.Groups.Cast<Group>().Skip(1).Select(g => g.Value)));
            using (var file = new FileStream(temporary, FileMode.CreateNew, FileAccess.Write, FileShare.None))
            using (var zip = new ZipArchive(file, ZipArchiveMode.Create))
            {
                using (var writer = new StreamWriter(zip.CreateEntry("resumo.txt").Open(), Encoding.UTF8)) writer.Write(summary);
                if (samples.Count > 0)
                    using (var writer = new StreamWriter(zip.CreateEntry("fps.csv").Open(), Encoding.UTF8))
                    {
                        writer.WriteLine("timestamp_utc,fps,frame_ms");
                        foreach (var sample in samples)
                            writer.WriteLine(sample.Groups["time"].Value + "," + sample.Groups["fps"].Value + "," + sample.Groups["ms"].Value);
                    }
            }
            if (File.Exists(path)) File.Replace(temporary, path, null);
            else File.Move(temporary, path);
        }
        finally { if (File.Exists(temporary)) File.Delete(temporary); }
    }
}
