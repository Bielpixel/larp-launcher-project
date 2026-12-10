using System;
using System.Collections.Generic;
using System.Diagnostics;
using System.Drawing;
using System.Globalization;
using System.IO;
using System.Linq;
using System.Management;
using System.Text;
using System.Text.RegularExpressions;
using System.Threading.Tasks;
using System.Windows.Forms;

internal sealed partial class Launcher
{
    private Label systemInfo, performanceInfo;
    private Task hardwareLoad;
    private string hardwareSummary;
    private static readonly Regex SamplePattern = new Regex(@"^(?<time>\d{4}-\d\d-\d\dT\d\d:\d\d:\d\d(?:\.\d+)?Z).*?\s(?<fps>\d+(?:\.\d+)?) fps, (?<ms>\d+(?:\.\d+)?) ms/frame", RegexOptions.Compiled);
    private static readonly Regex LogAnsi = new Regex(@"\x1b\[[0-9;]*m", RegexOptions.Compiled);

    private Control BuildSystemPanel()
    {
        var panel = new TableLayoutPanel { Dock = DockStyle.Fill, ColumnCount = 2, RowCount = 3, Margin = Padding.Empty };
        panel.ColumnStyles.Add(new ColumnStyle(SizeType.Percent, 61));
        panel.ColumnStyles.Add(new ColumnStyle(SizeType.Percent, 39));
        panel.RowStyles.Add(new RowStyle(SizeType.Absolute, 0));
        panel.RowStyles.Add(new RowStyle(SizeType.Percent, 100));
        panel.RowStyles.Add(new RowStyle(SizeType.Absolute, 51));
        panel.Controls.Add(InfoCard("Hardware e arquivos", out systemInfo), 0, 1);
        panel.Controls.Add(InfoCard("Última sessão", out performanceInfo), 1, 1);
        var actions = new FlowLayoutPanel { Dock = DockStyle.Fill, WrapContents = false };
        var log = MakeButton("Abrir logs", 96, false);
        var cache = MakeButton("Abrir cache", 106, false);
        var export = MakeButton("FPS em CSV", 110, false);
        var report = MakeButton("Relatório ZIP", 140, true);
        report.AccessibleDescription = "Salva um resumo local do hardware, instalação, cache e amostras de FPS.";
        report.Click += delegate { ExportSupportReport(report); };
        var refresh = MakeButton("Atualizar painel", 134, false);
        log.Text = "Ver logs";
        log.Click += delegate { navigatePage(5); };
        cache.Click += delegate { OpenFolder(FindCacheFolder()); };
        export.Click += delegate { ExportFps(); };
        refresh.Click += delegate { hardwareSummary = null; RefreshSystemPanel(); };
        actions.Controls.AddRange(new Control[] { report, export, log, cache, refresh });
        panel.Controls.Add(actions, 0, 2);
        panel.SetColumnSpan(actions, 2);
        return panel;
    }

    private Control BuildLogPage()
    {
        var window = new Panel { BackColor = Surface, Padding = new Padding(15) };
        Round(window, 12);
        var clock = new System.Windows.Forms.Timer { Interval = 1000 };
        window.Disposed += delegate { clock.Dispose(); };
        var source = new ChoiceField { Width = 214, AccessibleName = "Origem do log" };
        source.Items.AddRange(new object[] { "Jogo · sessão recente", "Cache · progresso", "Cache · diagnóstico" });
        source.SelectedIndex = 0;
        var live = new CheckBox { Text = "Acompanhar ao vivo", Checked = true, AutoSize = true, ForeColor = Paper };
        var folder = MakeButton("Abrir pasta", 110, false);
        var bar = new FlowLayoutPanel { Dock = DockStyle.Top, Height = 51, WrapContents = false };
        bar.Controls.AddRange(new Control[] { source, live, folder });
        source.SizeChanged += delegate { bar.Height = Math.Max(51,source.Height + 10); };
        var output = new RichTextBox { DetectUrls=false, ReadOnly = true, Multiline = true, WordWrap = true, MaxLength = 0,
            BorderStyle = BorderStyle.None, ScrollBars = RichTextBoxScrollBars.Vertical, BackColor = Rail, ForeColor = Paper,
            Font = new Font("Consolas", 12), AccessibleName = "Linhas recentes" };
        var frame = new ScrollFrame(output);
        var readerPanel = new Panel { Dock=DockStyle.Fill, BackColor=Rail, Padding=new Padding(18,14,12,12) };
        Round(readerPanel,12); readerPanel.Controls.Add(frame);
        var empty = new Panel { Dock = DockStyle.Fill, BackColor = Rail };
        CardLine(empty, "PRÉVIA DOS LOGS", 9, Accent, 18, 22, true);
        CardLine(empty, "Aguardando os primeiros registros", 16, Paper, 50, 38, true);
        var hint = CardLine(empty, "Inicie o jogo para acompanhar as mensagens desta sessão.", 11, Muted, 96, 60);
        frame.Visible = false;
        readerPanel.Controls.Add(empty);
        empty.BringToFront();
        window.Controls.Add(readerPanel); window.Controls.Add(bar);
        source.ExpansionStarting += delegate { frame.HoldHeight(window.ClientSize.Height-window.Padding.Vertical-51); };
        source.ExpansionFinished += delegate { frame.HoldHeight(0); };

        string lastPath = null;
        long lastSize = -1;
        DateTime lastWrite = DateTime.MinValue;
        Action refresh = delegate {
            string path = Path.Combine(root, "logs", "play.log");
            string running = path + ".err";
            if (source.SelectedIndex != 0) path = Path.Combine(root, "launcher", source.SelectedIndex == 1 ? "offline-cache.log" : "offline-cache.err.log");
            else if (File.Exists(running) && File.GetLastWriteTimeUtc(running) >= File.GetLastWriteTimeUtc(path)) path = running;
            string content = "Aguardando registros…";
            try {
                var info = new FileInfo(path);
                long size = info.Exists ? info.Length : -1;
                DateTime stamp = info.Exists ? info.LastWriteTimeUtc : DateTime.MinValue;
                if (lastPath == path && lastSize == size && lastWrite == stamp) return;
                if (size > 0) content = LogAnsi.Replace(ReadLogTail(path,250),"");
                empty.Visible = size <= 0;
                frame.Visible = size > 0;
                hint.Text = source.SelectedIndex == 0 ? "Inicie o jogo para acompanhar as mensagens desta sessão." :
                    "Inicie a preparação do cache para acompanhar este log.";
                bool follow = lastPath != path || output.TextLength == 0 || (output.SelectionLength == 0 && frame.AtEnd);
                int first = (int)SendMessage(output.Handle,0xCE,IntPtr.Zero,IntPtr.Zero);
                int anchor = output.GetFirstCharIndexFromLine(first);
                string line = anchor < 0 ? "" : output.Text.Substring(anchor,Math.Min(80,output.TextLength-anchor));
                int selection = output.SelectionStart, count = output.SelectionLength;
                lastPath = path; lastSize = size; lastWrite = stamp;
                if (output.Text != content.Replace("\r\n", "\n")) {
                    output.Rtf = LogDocument(content);
                    if (follow) { output.Select(output.TextLength,0); output.ScrollToCaret(); }
                    else {
                        content=output.Text; int at = line.Length==0 ? -1 : content.IndexOf(line,StringComparison.Ordinal);
                        int shift = at < 0 ? 0 : at-anchor;
                        int selected = Math.Min(content.Length,Math.Max(0,selection+shift));
                        output.Select(selected,Math.Min(count,content.Length-selected));
                        int target = at < 0 ? first : output.GetLineFromCharIndex(at);
                        int current = (int)SendMessage(output.Handle,0xCE,IntPtr.Zero,IntPtr.Zero);
                        SendMessage(output.Handle,0xB6,IntPtr.Zero,(IntPtr)(target-current));
                    }
                }
            } catch (IOException) { lastPath=null; }
            catch (UnauthorizedAccessException) { empty.Visible=false; frame.Visible=true; lastPath=null; output.Text="Sem acesso para ler este log."; }
            frame.Sync();
        };
        folder.Click += delegate { OpenFolder(Path.Combine(root, source.SelectedIndex == 0 ? "logs" : "launcher")); };
        source.SelectedIndexChanged += delegate { lastPath=null; refresh(); };
        clock.Tick += delegate { refresh(); };
        live.CheckedChanged += delegate { clock.Enabled = live.Checked && window.Visible; if (live.Checked) refresh(); };
        window.VisibleChanged += delegate { clock.Enabled = window.Visible && live.Checked; if(window.Visible) refresh(); };
        return window;
    }

    // Locate complete UTF-8 lines from the end. A long record can span many blocks.
    private static string ReadLogTail(string path, int lines)
    {
        using (var file = new FileStream(path,FileMode.Open,FileAccess.Read,FileShare.ReadWrite|FileShare.Delete)) {
            long end=file.Length, start=end;
            byte[] block=new byte[8192];
            int breaks=0;
            while(start>0 && breaks<lines) {
                int n=(int)Math.Min(start,block.Length);
                start-=n; file.Position=start;
                int read=0;
                while(read<n) {
                    int next=file.Read(block,read,n-read);
                    if(next==0) throw new IOException("O log foi modificado durante a leitura.");
                    read+=next;
                }
                for(int i=n-1;i>=0;i--) {
                    if(block[i]==10 && start+i<end-1 && ++breaks==lines) { start+=i+1; break; }
                }
            }
            file.Position=start;
            using(var reader=new StreamReader(file,Encoding.UTF8,true))
                return reader.ReadToEnd().Replace("\r\n","\n").Replace("\n",Environment.NewLine);
        }
    }

    private static Panel InfoCard(string heading, out Label body)
    {
        var panel = new Panel { Dock = DockStyle.Fill, BackColor = Surface, Padding = new Padding(13), Margin = new Padding(3, 0, 5, 7) };
        var title = MakeLabel(heading, 12, Accent, true);
        title.AutoSize = false;
        title.Height = 35;
        title.Dock = DockStyle.Top;
        body = MakeLabel("", 10, Muted);
        body.AutoSize = false;
        body.Dock = DockStyle.Fill;
        Round(panel,12);
        panel.Controls.Add(body);
        panel.Controls.Add(title);
        return panel;
    }

    private string ReadBuildLabel()
    {
        try
        {
            using (var reader = File.OpenText(Path.Combine(root, "BUILD.txt")))
            {
                var version = Regex.Match(reader.ReadLine() ?? "", @"\bv\d+\.\d+\.\d+(?:-[\w.]+)*");
                if (version.Success) return "Runtime " + version.Value;
            }
        }
        catch (IOException) { }
        return "Runtime Larp";
    }

    private void RefreshDashboard()
    {
        if (dashboardHardware == null || dashboardCache == null) return;
        string gpu = (hardwareSummary ?? "").Split(new[] { Environment.NewLine }, StringSplitOptions.RemoveEmptyEntries).FirstOrDefault(line => line.Contains(" · driver "));
        string[] fields = (gpu ?? (hardwareSummary == null ? "Consultando hardware…" : "GPU física não identificada")).Split(new[] { " · driver " }, StringSplitOptions.None);
        dashboardHardware.SetSummary(fields[0], fields.Length > 1 ? "Driver " + fields[1] : "Ver hardware e logs");

        string log = Path.Combine(root, "launcher", "offline-cache.log");
        dashboardCache.SetSummary("Sem preparação registrada", "Preparar cache offline");
        if (preparing && session != null) return;
        cacheSummary.Text = "Preparação offline";
        cacheHistory.Text = "Nenhuma preparação concluída nesta instalação.";
        if (!File.Exists(log)) return;
        try
        {
                string report = ReadCacheTail();
                var marker = Regex.Matches(report, @"(?m)^offline-(?:checkpoint|manifest) (\d+)");
                var done = Regex.Match(report, @"(?m)^offline-done (\d+) (\d+) (\d+) (\d+) (\d+)");
                long count;
                if (done.Success && long.TryParse(done.Groups[1].Value, out count))
                {
                    dashboardCache.SetSummary(count.ToString("N0", CultureInfo.GetCultureInfo("pt-BR")) + " pipelines", "Última preparação concluída");
                    var pt = CultureInfo.GetCultureInfo("pt-BR");
                    cacheSummary.Text = count.ToString("N0", pt) + " pipelines processados";
                    cacheHistory.Text = File.GetLastWriteTime(log).ToString("dd/MM/yyyy  ·  HH:mm", pt) + Environment.NewLine +
                        done.Groups[3].Value + " reaproveitados   ·   " + done.Groups[2].Value + " gravados" +
                        Environment.NewLine + done.Groups[4].Value + " sem shader   ·   " + done.Groups[5].Value + " sem resultado";
                }
                else if (marker.Count > 0)
                {
                    cacheHistory.Text = marker[marker.Count - 1].Groups[1].Value + " entradas no último índice salvo. A preparação pode ser retomada.";
                    dashboardCache.SetSummary(marker[marker.Count - 1].Groups[1].Value + " entradas salvas", "Retomar preparação");
                }
        }
        catch (IOException) { }
    }

    private string ReadCacheTail()
    {
        string log = Path.Combine(root, "launcher", "offline-cache.log");
        if (!File.Exists(log)) return "";
        using (var stream = new FileStream(log, FileMode.Open, FileAccess.Read, FileShare.ReadWrite | FileShare.Delete))
        using (var reader = new StreamReader(stream))
        {
            stream.Position = Math.Max(0, stream.Length - 16384);
            return reader.ReadToEnd();
        }
    }

    private void OpenFolder(string path)
    {
        try
        {
            if (!Directory.Exists(path)) throw new DirectoryNotFoundException("A pasta ainda não foi criada.");
            Process.Start(new ProcessStartInfo(path) { UseShellExecute = true });
        }
        catch (Exception error) { status.Text = error.Message; }
    }

    private string FindCacheFolder()
    {
        string fallback = Path.Combine(root, "cache", "pipelines");
        try
        {
            string settings = TitleSettings(root, ReadGameFolder());
            if (settings != null && File.Exists(settings))
            {
                string contents = File.ReadAllText(settings);
                var match = Regex.Match(contents, @"(?m)^\s*pipeline_cache_dir\s*=\s*([^;#\r\n]+)");
                if (match.Success && Directory.Exists(match.Groups[1].Value.Trim()))
                    return match.Groups[1].Value.Trim();
            }
        }
        catch (IOException) { }
        catch (System.Xml.XmlException) { }
        return Directory.Exists(fallback) ? fallback : Path.Combine(root, "cache");
    }

    private string ReadGameFolder()
    {
        string path = Path.Combine(root, "game-dir.txt");
        return File.Exists(path) ? File.ReadAllText(path).Trim() : "";
    }

    private void RefreshSystemPanel()
    {
        RefreshHardware();
        if (samplesLoading) return;
        samplesLoading = true;
        Task.Run(delegate
        {
            string summary;
            try
            {
                var samples = ReadSamples();
                if (samples.Count > 0)
                {
                    double average = samples.Average(m => double.Parse(m.Groups["fps"].Value, CultureInfo.InvariantCulture));
                    var last = samples[samples.Count - 1];
                    summary = "FPS médio das amostras: " + average.ToString("F1") + Environment.NewLine +
                        "Última amostra: " + last.Groups["fps"].Value + " FPS" + Environment.NewLine +
                        "Último tempo de quadro: " + last.Groups["ms"].Value + " ms" + Environment.NewLine +
                        "Amostras no log: " + samples.Count + Environment.NewLine + Environment.NewLine +
                        "Estatísticas periódicas do Larp.";
                }
                else summary = "O log do Larp ainda não tem amostras de FPS.";
            }
            catch (IOException) { summary = "O log ainda está sendo escrito."; }
            catch (UnauthorizedAccessException) { summary = "Sem acesso ao log de desempenho."; }
            PostToWindow(delegate { samplesLoading = false; performanceInfo.Text = summary; });
        });
    }

    private bool samplesLoading;

    private void RefreshHardware()
    {
        if (hardwareSummary != null)
        {
            systemInfo.Text = hardwareSummary + CheckFiles();
            return;
        }
        systemInfo.Text = "Consultando o hardware…" + CheckFiles();
        if (hardwareLoad != null && !hardwareLoad.IsCompleted) return;
        hardwareLoad = Task.Run(delegate
        {
            var result = new StringBuilder();
            try
            {
                using (var query = new ManagementObjectSearcher("SELECT Name,DriverVersion,PNPDeviceID FROM Win32_VideoController"))
                using (var adapters = query.Get())
                    foreach (ManagementObject gpu in adapters)
                        using (gpu)
                        {
                            string id = Convert.ToString(gpu["PNPDeviceID"]);
                            if (id.StartsWith(@"PCI\VEN_", StringComparison.OrdinalIgnoreCase))
                                result.AppendLine(Convert.ToString(gpu["Name"]) + " · driver " + Convert.ToString(gpu["DriverVersion"]));
                        }
                using (var query = new ManagementObjectSearcher("SELECT Name FROM Win32_Processor"))
                using (var processors = query.Get())
                    foreach (ManagementObject cpu in processors)
                        using (cpu) result.AppendLine(Convert.ToString(cpu["Name"]).Trim());
                using (var query = new ManagementObjectSearcher("SELECT TotalPhysicalMemory FROM Win32_ComputerSystem"))
                using (var systems = query.Get())
                    foreach (ManagementObject pc in systems)
                        using (pc) result.AppendLine("RAM: " + (Convert.ToDouble(pc["TotalPhysicalMemory"]) / 1073741824).ToString("F0") + " GiB");
            }
            catch (ManagementException) { result.AppendLine("Inventário de hardware indisponível."); }
            catch (UnauthorizedAccessException) { result.AppendLine("Inventário de hardware sem acesso."); }
            PostToWindow(delegate
            {
                hardwareSummary = result.ToString();
                systemInfo.Text = hardwareSummary + CheckFiles();
                RefreshDashboard();
            });
        });
    }

    private string CheckFiles()
    {
        string game;
        try { game = ReadGameFolder(); } catch (IOException) { game = ""; }
        return Environment.NewLine + "Runtime Larp: " + Found(Path.Combine(root, "bin", "larp.exe")) +
            Environment.NewLine + "DirectX Agility SDK: " + Found(Path.Combine(root, "bin", "D3D12", "D3D12Core.dll")) +
            Environment.NewLine + "Executável do jogo: " + Found(Path.Combine(game, "game_scarlett_master.exe")) +
            Environment.NewLine + "Cache: " + FindCacheFolder();
    }

    private static string Found(string path) { return File.Exists(path) ? "Encontrado" : "Ausente"; }

    private List<Match> ReadSamples()
    {
        string folder = Path.Combine(root, "logs");
        string live = Path.Combine(folder, "play.log.err");
        string path = File.Exists(live) && (session != null || !File.Exists(Path.Combine(folder, "play.log"))) ? live : Path.Combine(folder, "play.log");
        var samples = new List<Match>();
        if (!File.Exists(path)) return samples;
        using (var stream = new FileStream(path, FileMode.Open, FileAccess.Read, FileShare.ReadWrite | FileShare.Delete))
        using (var reader = new StreamReader(stream))
        {
            string line;
            while ((line = reader.ReadLine()) != null)
            {
                Match sample = SamplePattern.Match(LogAnsi.Replace(line, ""));
                double fps;
                if (sample.Success && double.TryParse(sample.Groups["fps"].Value, NumberStyles.AllowDecimalPoint,
                    CultureInfo.InvariantCulture, out fps)) samples.Add(sample);
            }
        }
        return samples;
    }

    private void ExportFps()
    {
        try
        {
            var samples = ReadSamples();
            if (samples.Count == 0) { status.Text = "Sem amostras de FPS para exportar."; return; }
            using (var dialog = new SaveFileDialog { FileName = "larp-fps.csv", Filter = "CSV (*.csv)|*.csv" })
            {
                if (dialog.ShowDialog(this) != DialogResult.OK) return;
                var lines = new[] { "timestamp_utc,fps,frame_ms" }.Concat(samples.Select(m =>
                    m.Groups["time"].Value + "," + m.Groups["fps"].Value + "," + m.Groups["ms"].Value));
                File.WriteAllLines(dialog.FileName, lines, new UTF8Encoding(false));
                status.Text = samples.Count + " amostras exportadas.";
            }
        }
        catch (IOException error) { status.Text = error.Message; }
    }
}
