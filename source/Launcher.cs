using System;
using System.Diagnostics;
using System.Drawing;
using System.Drawing.Drawing2D;
using System.IO;
using System.Text;
using System.Text.RegularExpressions;
using System.Windows.Forms;

[assembly: System.Reflection.AssemblyFileVersion(Launcher.CinemaVersion + ".0")]

internal sealed partial class Launcher : Form
{
    private readonly string root;
    private static readonly Color Background = Color.FromArgb(20, 18, 26);
    private static readonly Color Surface = Color.FromArgb(39, 33, 46);
    private static readonly Color Muted = Color.FromArgb(213, 202, 220);
    private static readonly Color Accent = Color.FromArgb(255, 174, 149);
    private readonly Button play = MakeButton("Jogar", 156, true);
    private readonly Button prepare = MakeButton("Preparar cache", 170, true);
    private readonly Button update = MakeButton("Instalar atualização", 195, true);
    private readonly Button check = MakeButton("Verificar agora", 156, false);
    private readonly ChoiceField profileChoice = new ChoiceField();
    private readonly ChoiceField workers = new ChoiceField();
    private sealed class CacheProgressBar : ProgressBar
    {
        private readonly Timer animation = new Timer { Interval = 32 };
        private readonly Stopwatch motion = new Stopwatch();

        internal CacheProgressBar()
        {
            SetStyle(ControlStyles.UserPaint | ControlStyles.AllPaintingInWmPaint |
                ControlStyles.OptimizedDoubleBuffer | ControlStyles.ResizeRedraw, true);
            AccessibleName = "Progresso da preparação offline";
            animation.Tick += delegate { Invalidate(); };
            VisibleChanged += delegate { UpdateAnimation(); };
        }

        internal new ProgressBarStyle Style
        {
            get { return base.Style; }
            set { base.Style = value; UpdateAnimation(); Invalidate(); }
        }

        internal new int Value
        {
            get { return base.Value; }
            set { base.Value = value; Invalidate(); }
        }

        private void UpdateAnimation()
        {
            bool active = Visible && Style == ProgressBarStyle.Marquee && SystemInformation.IsMenuAnimationEnabled;
            animation.Enabled = active;
            if (active) motion.Start(); else motion.Reset();
        }

        protected override void OnPaint(PaintEventArgs e)
        {
            var g = e.Graphics;
            g.Clear(Parent == null ? Surface : Parent.BackColor);
            if (Width < 2 || Height < 2) return;
            g.SmoothingMode = SmoothingMode.AntiAlias;
            var track = new RectangleF(.5f, .5f, Width - 1, Height - 1);
            using (var path = RoundedPath(track, track.Height / 2))
            using (var brush = new SolidBrush(Line)) g.FillPath(brush, path);
            bool marquee = Style == ProgressBarStyle.Marquee;
            float width = track.Width * (marquee ? .22f : (Value - Minimum) / (float)Math.Max(1, Maximum - Minimum));
            if (width < 1) return;
            float x = marquee ? (track.Width - width) * (float)(.5 - .5 * Math.Cos(motion.Elapsed.TotalSeconds * 2.8)) : 0;
            var fill = new RectangleF(track.X + x, track.Y, width, track.Height);
            using (var path = RoundedPath(fill, Math.Min(width, track.Height) / 2))
            using (var brush = new LinearGradientBrush(fill, Accent, Color.FromArgb(244, 144, 166), 0f))
                g.FillPath(brush, path);
        }

        protected override void Dispose(bool disposing)
        {
            if (disposing) animation.Dispose();
            base.Dispose(disposing);
        }
    }

    private readonly CacheProgressBar cacheProgress = new CacheProgressBar();
    private readonly CheckBox intro = new CheckBox { Text = "Mostrar introdução", AutoSize = true, ForeColor = Muted };
    private long cacheTotal, initialQueueTotal;
    private static readonly Regex InitialQueue = new Regex(@"\bqueued=(\d+)\s+quad_mask_variants=(\d+)", RegexOptions.Compiled);
    private long cachePending = -1, estimateBaseline = -1;
    private TimeSpan estimateSampleAt, cacheProgressAt;
    private double pipelinesPerSecond;
    private readonly Stopwatch cacheClock = new Stopwatch();
    private Action<int> navigatePage;
    private SummaryTile dashboardHardware, dashboardCache;
    private readonly Label status = MakeLabel("", 10, Muted);
    private readonly Timer timer = new Timer { Interval = 750 };
    private readonly Timer navigationTimer = new Timer { Interval = 15 };
    private Process session;
    private Process updateSession;
    private DateTime started;
    private long logOffset;
    private bool ready;
    private bool preparing, stoppingPreparation, preparationCancelled;
    private bool recordingCatalog, catalogRetry;
    private TimeSpan? catalogWindowAt, catalogCloseAt;
    private readonly Stopwatch catalogClock = new Stopwatch();
    private string unfinished = "";
    private static readonly Regex Timestamp = new Regex(@"^\S+Z", RegexOptions.Compiled);
    private static readonly Regex Pending = new Regex(@"\(([0-9]+) being made\)", RegexOptions.Compiled);
    private static readonly Regex Ansi = new Regex(@"\x1b\[[0-9;]*m", RegexOptions.Compiled);

    [STAThread]
    private static void Main(string[] args)
    {
        Application.EnableVisualStyles();
        Application.SetCompatibleTextRenderingDefault(false);
        string root = AppDomain.CurrentDomain.BaseDirectory;

        if ((args.Length == 1 && args[0] == "--check") ||
            (args.Length == 2 && args[0].StartsWith("--preview", StringComparison.Ordinal)))
        {
            using (var window = new Launcher(root, false))
            {
                window.CreateControl();
                if (args.Length == 2)
                {
                    window.Show();
                    if (args[0] == "--preview-logs") window.navigatePage(5);
                    if (args[0] == "--preview-history") window.navigatePage(7);
                    if (args[0] == "--preview-updates") window.navigatePage(2);
                    if (args[0] == "--preview-cache") window.navigatePage(1);
                    if (args[0] == "--preview-launcher-notes") window.navigatePage(11);
                    if (args[0] == "--preview-saves") window.navigatePage(10);
                    if (args[0] == "--preview-settings") window.navigatePage(3);
                    if (args[0] == "--preview-system") window.navigatePage(4);
                    Application.DoEvents();
                    if (window.hardwareLoad != null)
                    {
                        window.hardwareLoad.Wait(3500);
                        Application.DoEvents();
                    }
                    using (var image = new Bitmap(window.ClientSize.Width, window.ClientSize.Height))
                    {
                        window.RenderWindow(image);
                        image.Save(args[1], System.Drawing.Imaging.ImageFormat.Png);
                    }
                }
                Environment.ExitCode = args.Length == 2 || window.InstallationError() == null ? 0 : 1;
            }
            return;
        }
        bool firstInstance;
        using (var instance = new System.Threading.Mutex(true, @"Local\LarpLauncher.UI", out firstInstance))
            if (firstInstance) Application.Run(new Launcher(root));
    }

    private Launcher(string root, bool interactive = true)
    {
        this.root = root;
        this.interactive = interactive;
        Text = "Larp Launcher";
        Icon = Icon.ExtractAssociatedIcon(Application.ExecutablePath);
        AutoScaleDimensions = new SizeF(96, 96);
        AutoScaleMode = AutoScaleMode.Dpi;
        FormBorderStyle = FormBorderStyle.None;
        DoubleBuffered = true;
        Padding = new Padding(4);
        var area = Screen.FromPoint(Cursor.Position).WorkingArea;
        MaximizeBox = false;
        ClientSize = new Size(Math.Min(1240,area.Width),Math.Min(760,area.Height));
        MinimumSize = MaximumSize = Size;
        Round(this, 14);
        StartPosition = FormStartPosition.CenterScreen;
        Font = new Font("Segoe UI", 10);
        BackColor = Background;
        BuildInterface();
        play.Click += delegate { RunPrimaryAction(); };
        prepare.Click += delegate { if (session != null && (preparing || recordingCatalog)) StopPreparation(); else if (externalCachePid != 0) StopExternalPreparation(); else if (compilerAvailable) InstallCompiler(); else StartSession(true); };
        check.Click += delegate { StartUpdate(false); };
        update.Click += delegate { StartUpdate(true); };
        timer.Tick += delegate { PollSession(); };
        FormClosing += delegate(object sender, FormClosingEventArgs e)
        {
            if (installing || appApplying)
            {
                e.Cancel = true;
                status.Text = "Aguarde a operação de atualização terminar.";
            }
        };
        FormClosed += delegate
        {
            timer.Dispose();
            navigationTimer.Dispose();
            releaseTimer.Dispose();
            activityTimer.Dispose();
            if (gameProcess != null) gameProcess.Dispose();
            if (session != null) session.Dispose();
        };
    }

    private static Label MakeLabel(string text, float size, Color color, bool bold = false)
    {
        return new Label
        {
            Text = text, AutoSize = true, BackColor = Color.Transparent, ForeColor = color,
            Font = new Font("Segoe UI", size, bold ? FontStyle.Bold : FontStyle.Regular)
        };
    }

    private static Button MakeButton(string text, int width, bool primary)
    {
        var button = new CinemaButton
        {
            Text = text, Width = width, Height = 42, FlatStyle = FlatStyle.Flat,
            BackColor = primary ? Accent : Surface,
            ForeColor = primary ? Background : Muted,
            Font = new Font("Segoe UI Semibold", 10),
            Cursor = Cursors.Hand, UseVisualStyleBackColor = false,
            TextAlign = primary ? ContentAlignment.MiddleCenter : ContentAlignment.MiddleLeft,
            Padding = primary ? Padding.Empty : new Padding(12, 0, 0, 0)
        };
        button.FlatAppearance.BorderSize = 0;
        button.FlatAppearance.MouseOverBackColor = primary ? Color.FromArgb(255, 194, 150) : Color.FromArgb(55, 49, 64);
        Round(button,9);
        return button;
    }

    private bool NeedsPortInstallation()
    {
        return !File.Exists(Path.Combine(root, "BUILD.txt")) &&
            !File.Exists(Path.Combine(root, "bin", "larp.exe"));
    }

    private string InitialCacheMarker()
    {
        return Path.Combine(root, "launcher", "initial-cache.pending");
    }

    private bool NeedsInitialCache()
    {
        return File.Exists(InitialCacheMarker());
    }

    private void RunPrimaryAction()
    {
        if ((session != null && (preparing || recordingCatalog)) || externalCachePid != 0) { navigatePage(1); return; }
        if (gameProcess != null) { RequestGameClose(); return; }
        if (NeedsPortInstallation() || File.Exists(Path.Combine(root, ".larp-update", "journal.json")))
        {
            initialSetup = NeedsPortInstallation();
            navigatePage(2);
            StartUpdate(true);
            return;
        }
        DetectGameFolder();
        if (InstallationError() != null) { OpenConfigGroup("Caminhos"); return; }
        if (NeedsInitialCache() && cacheCompatible)
        {
            navigatePage(1);
            CheckCacheReadiness(startAfterCheck: true);
            return;
        }
        if (NeedsCampaignChoice()) { navigatePage(10); return; }
        StartSession(false);
    }

    private bool DetectGameFolder()
    {
        try
        {
            string saved = ReadGameFolder();
            if (File.Exists(Path.Combine(saved, "game_scarlett_master.exe")) && saved.Length != 0)
                return true;
            string directory = Path.GetFullPath(root);
            DirectoryInfo parent = Directory.GetParent(directory.TrimEnd(Path.DirectorySeparatorChar));
            string nearby = parent != null && parent.Parent != null ? parent.FullName : directory;
            var matches = FindGameFolders(nearby, 3, 1024);
            if (matches.Count != 1) return false;
            ConfigEditor.WriteAtomically(Path.Combine(root,"game-dir.txt"),matches[0] + Environment.NewLine);
            return true;
        }
        catch (IOException) { return false; }
        catch (UnauthorizedAccessException) { return false; }
        catch (ArgumentException) { return false; }
    }

    private static System.Collections.Generic.List<string> FindGameOnLocalDrives()
    {
        var drives = new System.Collections.Generic.List<string>();
        foreach (DriveInfo drive in DriveInfo.GetDrives())
        {
            try
            {
                if (drive.IsReady && (drive.DriveType == DriveType.Fixed || drive.DriveType == DriveType.Removable))
                    drives.Add(drive.RootDirectory.FullName);
            }
            catch (IOException) {}
            catch (UnauthorizedAccessException) {}
        }
        var matches = new System.Collections.Generic.List<string>();
        foreach (string name in new[] { "GTA6.Xbox.v1.0.2.1-CYBERLEEK", "GTA6.Xbox.v1.0.2.1" })
        {
            foreach (string drive in drives)
            {
                foreach (string folder in FindNamedFolders(drive, name))
                {
                    foreach (string game in FindGameFolders(folder, 3, 1024))
                    {
                        if (!matches.Exists(path => string.Equals(path,game,StringComparison.OrdinalIgnoreCase)))
                            matches.Add(game);
                        if (matches.Count >= 2) return matches;
                    }
                }
            }
            if (matches.Count != 0) return matches;
        }
        foreach (string drive in drives)
        {
            matches.AddRange(FindGameFolders(drive, int.MaxValue, int.MaxValue));
            if (matches.Count >= 2) break;
        }
        return matches;
    }

    private static System.Collections.Generic.IEnumerable<string> FindNamedFolders(string drive, string name)
    {
        var queue = new System.Collections.Generic.Queue<Tuple<string,int>>();
        queue.Enqueue(Tuple.Create(drive,0));
        int inspected = 0;
        while (queue.Count > 0 && inspected++ < 4096)
        {
            var entry = queue.Dequeue();
            if (string.Equals(Path.GetFileName(entry.Item1),name,StringComparison.OrdinalIgnoreCase))
            {
                yield return entry.Item1;
                continue;
            }
            if (entry.Item2 >= 4) continue;
            foreach (string child in SearchableGameDirectories(entry.Item1))
            {
                if (queue.Count + inspected >= 4096) break;
                queue.Enqueue(Tuple.Create(child,entry.Item2+1));
            }
        }
    }

    private static string[] SearchableGameDirectories(string directory)
    {
        try
        {
            var list = new System.Collections.Generic.List<string>();
            foreach (var child in new DirectoryInfo(directory).EnumerateDirectories())
            {
                if ((child.Attributes & (FileAttributes.ReparsePoint | FileAttributes.Hidden | FileAttributes.System)) != 0) continue;
                if (child.Name == ".larp-update" || child.Name == "$RECYCLE.BIN") continue;
                list.Add(child.FullName);
            }
            return list.ToArray();
        }
        catch (IOException) { return new string[0]; }
        catch (UnauthorizedAccessException) { return new string[0]; }
    }

    private static System.Collections.Generic.List<string> FindGameFolders(string directory, int depth, int limit)
    {
        var queue = new System.Collections.Generic.Queue<Tuple<string,int>>();
        var matches = new System.Collections.Generic.List<string>();
        queue.Enqueue(Tuple.Create(directory, 0));
        int inspected = 0;
        while (queue.Count != 0 && inspected++ < limit)
        {
            var item = queue.Dequeue();
            if (File.Exists(Path.Combine(item.Item1,"game_scarlett_master.exe")))
                matches.Add(item.Item1);
            if (matches.Count == 2) break;
            if (item.Item2 >= depth) continue;
            foreach (string child in SearchableGameDirectories(item.Item1))
            {
                if (queue.Count + inspected >= limit) break;
                queue.Enqueue(Tuple.Create(child,item.Item2+1));
            }
        }
        return matches;
    }

    private string InstallationError()
    {
        if (!File.Exists(Path.Combine(root, "series-s.cmd")) ||
            !File.Exists(Path.Combine(root, "bin", "launch.ps1")) ||
            !File.Exists(Path.Combine(root, "bin", "larp.exe")))
            return "A instalação do Larp não foi encontrada.";
        try {
            string game = ReadGameFolder();
            if (game.Length == 0 || !File.Exists(Path.Combine(game, "game_scarlett_master.exe")))
                return "Escolha a pasta do jogo em Configurações > Caminhos.";
        }
        catch (Exception error) {
            if (!(error is IOException || error is UnauthorizedAccessException || error is ArgumentException)) throw;
            return "Não foi possível ler a pasta do jogo. Confira Configurações > Caminhos.";
        }
        return null;
    }

    private static string PowerShellPath()
    {
        return Path.Combine(Environment.SystemDirectory, @"WindowsPowerShell\v1.0\powershell.exe");
    }

    private static Process StartPowerShell(ProcessStartInfo info)
    {
        // A launcher opened from pwsh can inherit only PowerShell 7 modules.
        string nativeModules = Path.Combine(Path.GetDirectoryName(info.FileName), "Modules");
        string inherited = info.EnvironmentVariables["PSModulePath"];
        if (!string.IsNullOrEmpty(inherited))
            info.EnvironmentVariables["PSModulePath"] = nativeModules + Path.PathSeparator + inherited;
        return Process.Start(info);
    }

    private readonly Timer activityTimer = new Timer { Interval = 3000 };
    private string externalActivity = "";
    private int externalCachePid;

    private static readonly string[] CacheProcessNames = {
        "larp-offline", "larp-offline-v1.2.4-amd", "larp-offline-v1.2.4-nvidia",
        "larp-offline-v1.3.0-amd", "larp-offline-v1.3.0-nvidia", "larp-offline-auto"
    };

    private bool IsLocalCacheProcess(Process process)
    {
        string name = process.ProcessName;
        if (Array.IndexOf(CacheProcessNames, name) < 0) return false;
        try { return SameRuntimeFile(process.MainModule.FileName, Path.Combine(root,"bin",name+".exe")); }
        catch (System.ComponentModel.Win32Exception) { return false; }
        catch (InvalidOperationException) { return false; }
        catch (IOException) { return false; }
    }

    private void StopExternalPreparation()
    {
        try {
            using (var process = Process.GetProcessById(externalCachePid)) {
                var handle = process.Handle;
                if (IsLocalCacheProcess(process)) {
                    process.Kill();
                    status.Text = "Preparação interrompida. Os pontos de retomada já gravados foram mantidos.";
                }
            }
        } catch (ArgumentException) {}
        catch (InvalidOperationException) {}
        catch (System.ComponentModel.Win32Exception ex) { status.Text = ex.Message; }
        DetectExternalSession();
    }

    private void DetectExternalSession()
    {
        TrackGame();
        if (session != null || installing) return;
        string activity = "";
        externalCachePid = 0;
        var processes = CombineActiveProcesses();
        try
        {
            foreach (var process in processes) {
                if (IsLocalCacheProcess(process)) externalCachePid = process.Id;
                activity = process.ProcessName.Equals("larp", StringComparison.OrdinalIgnoreCase)
                    ? "O jogo está em execução." : "A preparação do cache está em execução.";
            }
        }
        finally { foreach (var process in processes) process.Dispose(); }
        if (externalActivity == activity) { RefreshPrepareButton(); return; }
        string previous = externalActivity;
        externalActivity = activity;
        if (activity.Length > 0) status.Text = activity;
        else if (status.Text == previous) status.Text = InstallationError() ?? "Pronto para jogar.";
        SetActionsEnabled(activity.Length == 0);
    }

    private void SetActionsEnabled(bool enabled)
    {
        profileChoice.Enabled = intro.Enabled = workers.Enabled = enabled;
        UpdatePlayButton();
        RefreshPrepareButton();
        RefreshReleaseView();
    }

    private static Process[] CombineActiveProcesses()
    {
        var active = new System.Collections.Generic.List<Process>(Process.GetProcessesByName("larp"));
        foreach (string name in CacheProcessNames) active.AddRange(Process.GetProcessesByName(name));
        return active.ToArray();
    }

    private void StartSession(bool cacheOnly, bool captureCatalog = false, bool retry = false)
    {
        if (session != null || installing) return;
        if (cacheOnly && !cacheCompatible) { CheckCacheReadiness(); return; }
        if (File.Exists(Path.Combine(root, ".larp-update", "journal.json")))
        {
            status.Text = "Abra Atualizações e clique em Recuperar instalação.";
            return;
        }
        string error = InstallationError();
        if (error != null)
        {
            status.Text = error;
            return;
        }

        Process[] existing = CombineActiveProcesses();
        try
        {
            if (existing.Length > 0)
            {
                status.Text = "Já existe uma sessão do Larp aberta. Feche-a antes de iniciar outra.";
                return;
            }
        }
        finally
        {
            foreach (Process process in existing) process.Dispose();
        }

        try
        {
            // Use the same switches as the installed CMD launchers without their console pause.
            bool seriesX = profileChoice.SelectedIndex == 1;
            string script = cacheOnly
                ? Path.Combine(root, "launcher", "warm-cache.ps1")
                : seriesX ? Path.Combine(root, "launcher", "launch-series-x.ps1")
                : Path.Combine(root, "bin", "launch.ps1");
            string arguments = cacheOnly || seriesX ? " -LarpRoot \"" + root.TrimEnd('\\') + "\"" : " -SeriesS";
            if (!cacheOnly && !captureCatalog && intro.Checked) arguments += " -Intro";
            if (cacheOnly && workers.SelectedIndex > 0) arguments += " -Workers " + workers.SelectedItem;
            forcedSession = false;
            preparationCancelled = false;
            started = DateTime.UtcNow;
            session = StartPowerShell(new ProcessStartInfo(PowerShellPath(),
                "-NoProfile -ExecutionPolicy Bypass -File \"" + script + "\"" + arguments)
            {
                WorkingDirectory = root,
                UseShellExecute = false,
                CreateNoWindow = true
            });
            logOffset = 0;
            unfinished = "";
            ready = false;
            initialQueueTotal = 0;
            dashboardCache.HideQueue();
            preparing = cacheOnly;
            recordingCatalog = captureCatalog;
            catalogRetry = retry;
            if (captureCatalog)
            {
                catalogWindowAt = catalogCloseAt = null;
                catalogClock.Restart();
            }
            if (preparing)
            {
                cacheProgress.Visible = true;
                cacheSummary.Text = "Preparando shaders";
                cacheHistory.Text = "Lendo o catálogo de pipelines…";
                cacheTotal = 0;
                dashboardCache.ShowQueue("Preparação offline", -1, 0);
                cachePending = estimateBaseline = -1;
                estimateSampleAt = cacheProgressAt = TimeSpan.Zero;
                pipelinesPerSecond = 0;
                cacheClock.Restart();
                cacheEstimate.Text = "Tempo restante · medindo o ritmo…";
                cacheProgress.Value = 0;
                cacheProgress.Style = ProgressBarStyle.Marquee;
            }
            SetActionsEnabled(false);
            status.Text = cacheOnly
                ? "Carregando o catálogo de pipelines. O jogo permanece fechado."
                : captureCatalog ? "Primeira preparação: abrindo o jogo para registrar os pipelines…" : "Iniciando o Larp...";
            timer.Start();
        }
        catch (Exception ex)
        {
            status.Text = "Falha ao iniciar o Larp. " + ex.Message;
        }
    }

    private void RefreshPrepareButton()
    {
        bool active = (session != null && (preparing || recordingCatalog)) || externalCachePid != 0;
        prepare.Text = stoppingPreparation ? "Parando…" : active ? "Parar preparação" : installingCompiler ? "Instalando…" : compilerAvailable ? "Instalar preparador" : "Preparar cache";
        prepare.Enabled = active ? !stoppingPreparation : (compilerAvailable || cacheCompatible) && !installingCompiler && session == null &&
            !installing && externalActivity.Length == 0;
    }

    private async void StopPreparation()
    {
        Process target = session;
        if (target == null || (!preparing && !recordingCatalog) || stoppingPreparation || target.HasExited) return;
        stoppingPreparation = true;
        RefreshPrepareButton();
        status.Text = "Interrompendo a preparação…";
        try
        {
            int result = await System.Threading.Tasks.Task.Run(() =>
            {
                if (target.HasExited) return 0;
                using (var stop = Process.Start(new ProcessStartInfo(
                    Path.Combine(Environment.SystemDirectory, "taskkill.exe"), "/PID " + target.Id + " /T /F") {
                        UseShellExecute = false, CreateNoWindow = true
                    }))
                {
                    stop.WaitForExit();
                    return stop.ExitCode;
                }
            });
            preparationCancelled = result == 0;
            if (!IsDisposed && result != 0)
                status.Text = "Não foi possível interromper a preparação.";
        }
        catch (Exception ex)
        {
            if (!IsDisposed) status.Text = "Falha ao parar a preparação. " + ex.Message;
        }
        finally
        {
            stoppingPreparation = false;
            if (!IsDisposed) RefreshPrepareButton();
        }
    }

    private bool HasRecordedCatalog()
    {
        try
        {
            string folder = FindCacheFolder();
            if (string.Equals(folder, Path.Combine(root,"cache"), StringComparison.OrdinalIgnoreCase))
                folder = Path.Combine(folder,"pipelines");
            foreach (string name in new[] { "created-pipelines.bin", "created-shaders.bin" })
            {
                var file = new FileInfo(Path.Combine(folder,name));
                if (!file.Exists || file.Length <= 64) return false;
            }
            return true;
        }
        catch (IOException) { return false; }
        catch (UnauthorizedAccessException) { return false; }
    }

    private void PollCatalogCapture()
    {
        if (!recordingCatalog || stoppingPreparation || session.HasExited) return;
        TimeSpan now = catalogClock.Elapsed;
        if (gameProcess != null && !gameProcess.HasExited)
        {
            try
            {
                gameProcess.Refresh();
                if (!catalogWindowAt.HasValue && gameProcess.MainWindowHandle != IntPtr.Zero)
                    catalogWindowAt = now;
                if (catalogWindowAt.HasValue && now - catalogWindowAt.Value >= TimeSpan.FromSeconds(10))
                {
                    if (!catalogCloseAt.HasValue && !HasRecordedCatalog())
                    {
                        status.Text = "Aguardando o jogo gravar os pipelines. Se estiver no menu, entre na partida.";
                        return;
                    }
                    if (!catalogCloseAt.HasValue)
                    {
                        catalogCloseAt = now;
                        gameProcess.CloseMainWindow();
                        status.Text = "Fechando o jogo para preparar o cache…";
                    }
                    else if (now - catalogCloseAt.Value >= TimeSpan.FromSeconds(5))
                        gameProcess.Kill();
                }
            }
            catch (InvalidOperationException) {}
            catch (System.ComponentModel.Win32Exception ex) { status.Text = "Falha ao encerrar o jogo: " + ex.Message; }
        }
        if (!catalogWindowAt.HasValue && now >= TimeSpan.FromMinutes(2))
            StopPreparation();
    }

    private void UpdateCacheEstimate()
    {
        if (ready || cachePending < 0) return;
        TimeSpan now = cacheClock.Elapsed;
        if (cachePending == 0)
        {
            cacheEstimate.Text = "Finalizando e salvando o cache…";
            return;
        }
        if (estimateBaseline < 0 || cachePending > estimateBaseline)
        {
            estimateBaseline = cachePending;
            estimateSampleAt = cacheProgressAt = now;
            pipelinesPerSecond = 0;
        }
        double elapsed = (now - estimateSampleAt).TotalSeconds;
        if (elapsed >= 10 && cachePending < estimateBaseline)
        {
            double rate = (estimateBaseline - cachePending) / elapsed;
            pipelinesPerSecond = pipelinesPerSecond == 0 ? rate : pipelinesPerSecond * .65 + rate * .35;
            estimateBaseline = cachePending;
            estimateSampleAt = cacheProgressAt = now;
        }
        if ((now - cacheProgressAt).TotalSeconds >= 30)
            cacheEstimate.Text = "Tempo restante · aguardando avanço na fila…";
        else if (pipelinesPerSecond > 0)
            cacheEstimate.Text = "Tempo restante estimado · " + FormatCacheDuration(cachePending / pipelinesPerSecond);
        else
            cacheEstimate.Text = "Tempo restante · medindo o ritmo…";
    }

    private static string FormatCacheDuration(double seconds)
    {
        if (seconds < 60) return "menos de 1 min";
        double minutes = Math.Ceiling(seconds / 60);
        if (minutes < 60) return minutes.ToString("0") + " min";
        return Math.Floor(minutes / 60).ToString("0") + " h " + (minutes % 60).ToString("00") + " min";
    }

    private void PollSession()
    {
        if (recordingCatalog) PollCatalogCapture();
        else ReadNewLog();
        if (preparing && !stoppingPreparation) UpdateCacheEstimate();
        if (stoppingPreparation || !session.HasExited) return;
        ReadNewLog();
        timer.Stop();
        int exit = session.ExitCode;
        session.Dispose();
        session = null;
        dashboardCache.HideQueue();
        if (recordingCatalog)
        {
            recordingCatalog = false;
            catalogClock.Stop();
            TrackGame();
            SetActionsEnabled(true);
            if (preparationCancelled)
                status.Text = "Registro de pipelines interrompido.";
            else if (HasRecordedCatalog())
                StartSession(true, retry: true);
            else
                status.Text = "O jogo fechou antes de registrar os pipelines. Consulte logs\\play.log.";
            return;
        }
        SetActionsEnabled(true);

        if (preparing)
        {
            if (exit == 0 && ready && NeedsInitialCache())
            {
                try { File.Delete(InitialCacheMarker()); }
                catch (IOException ex) { status.Text = "Cache preparado. Não foi possível registrar a conclusão: " + ex.Message; }
                catch (UnauthorizedAccessException ex) { status.Text = "Cache preparado. Não foi possível registrar a conclusão: " + ex.Message; }
                UpdatePlayButton();
            }
            cacheClock.Stop();
            cacheEstimate.Text = exit == 0 && ready
                ? "Preparação concluída em " + FormatCacheDuration(cacheClock.Elapsed.TotalSeconds)
                : "";
            cacheProgress.Style = ProgressBarStyle.Continuous;
            RefreshDashboard();
            if (preparationCancelled && !ready)
            {
                cacheProgress.Visible = false;
                status.Text = "Preparação interrompida. Os pontos de retomada já gravados foram mantidos.";
                return;
            }
            if (exit != 0 || !ready)
            {
                string errorPath = Path.Combine(root, "launcher", "offline-cache.err.log");
                var lines = File.Exists(errorPath) ? File.ReadAllLines(errorPath) : new string[0];
                if (Array.Exists(lines, line => line.Contains("No usable recorded pipelines")))
                {
                    cacheProgress.Visible = false;
                    if (!catalogRetry) StartSession(false, captureCatalog: true);
                    else status.Text = "O catálogo gravado ainda não tem pipelines utilizáveis. Entre na partida e tente novamente.";
                    return;
                }
                cacheCompatible = false;
                RefreshPrepareButton();
                UpdatePlayButton();
                string last = Array.FindLast(lines, line => line.StartsWith("ERRO|"));
                status.Text = last == null
                    ? "A preparação falhou. Consulte launcher\\offline-cache.err.log."
                    : last.Substring(5);
            }
            if (exit == 0 && ready && NeedsCampaignChoice()) navigatePage(10);
            return;
        }

        // launch.ps1 merges stderr into play.log and removes play.log.err at exit.
        if (!ready)
        {
            logOffset = 0;
            unfinished = "";
            ReadLog(Path.Combine(root, "logs", "play.log"));
        }

        dashboardCache.HideQueue();
        if (forcedSession) { forcedSession = false; status.Text = "Sessão encerrada pelo launcher."; }
        else if (exit != 0)
            status.Text = "O Larp encerrou com erro (" + exit + "). Consulte logs\\play.log.";
        else
            status.Text = "Sessão do " + profileChoice.SelectedItem + " encerrada.";
    }

    private void ReadNewLog()
    {
        ReadLog(preparing
            ? Path.Combine(root, "launcher", "offline-cache.log")
            : Path.Combine(root, "logs", "play.log.err"));
    }

    private void ReadLog(string path)
    {
        if (ready || !File.Exists(path)) return;
        try
        {
            if (File.GetLastWriteTimeUtc(path) < started) return;
            using (var stream = new FileStream(path, FileMode.Open, FileAccess.Read, FileShare.ReadWrite | FileShare.Delete))
            using (var reader = new StreamReader(stream))
            {
                if (stream.Length < logOffset)
                {
                    logOffset = 0;
                    unfinished = "";
                }
                stream.Position = logOffset;
                string pendingText = unfinished + reader.ReadToEnd();
                logOffset = stream.Position;
                string[] lines = pendingText.Split('\n');
                unfinished = lines[lines.Length - 1];
                for (int i = 0; i < lines.Length - 1 && !ready; i++)
                    ReadLine(Ansi.Replace(lines[i], ""));
            }
        }
        catch (IOException)
        {
            // The runtime can replace or merge its log while the launcher polls.
        }
    }

    private void ReadLine(string line)
    {
        if (preparing)
        {
            string[] parts = line.Trim().Split(' ');
            if (parts[0] == "offline-queued" && parts.Length == 4)
            {
                long baseCount, variants;
                if (long.TryParse(parts[1], out baseCount) && long.TryParse(parts[2], out variants))
                    cacheTotal = baseCount + variants;
                status.Text = parts[1] + " pipelines registrados · " + parts[3] + " sem shader arquivado.";
            }
            if (parts[0] == "offline-pending" && parts.Length == 2)
            {
                long pending;
                if (cacheTotal > 0 && long.TryParse(parts[1], out pending))
                {
                    cachePending = pending;
                    long processed = Math.Max(0, cacheTotal - pending);
                    cacheSummary.Text = string.Format(System.Globalization.CultureInfo.GetCultureInfo("pt-BR"), "Preparando shaders  ·  {0:0}%", 100.0 * processed / cacheTotal);
                    cacheHistory.Text = string.Format(System.Globalization.CultureInfo.GetCultureInfo("pt-BR"), "{0:N0} de {1:N0} pipelines processados", processed, cacheTotal);
                    dashboardCache.ShowQueue("Preparação offline", pending, cacheTotal);
                    cacheProgress.Style = ProgressBarStyle.Continuous;
                    cacheProgress.Value = (int)Math.Max(0, Math.Min(1000, 1000.0 * (cacheTotal - pending) / cacheTotal));
                }
                status.Text = "Pipelines pendentes: " + parts[1] + ".";
            }
            if (parts[0] == "offline-done" && parts.Length == 6)
            {
                ready = true;
                dashboardCache.HideQueue();
                cacheProgress.Style = ProgressBarStyle.Continuous;
                cacheProgress.Value = 1000;
                status.Text = parts[1] + " processados · " + parts[2] + " novos · " +
                    parts[3] + " reaproveitados · " + parts[4] + " sem shader · " + parts[5] + " sem resultado.";
            }
            return;
        }
        DateTime stamp;
        Match timestamp = Timestamp.Match(line);
        if (!timestamp.Success || !DateTime.TryParse(timestamp.Value, out stamp) ||
            stamp.ToUniversalTime() < started) return;

        if (line.Contains("pipelines: every queued one is made, the title gets its input"))
        {
            ready = true;
            dashboardCache.HideQueue();
            status.Text = "A fila inicial de pipelines terminou. O jogo está pronto para receber comandos.";
            return;
        }

        if (line.Contains("are queued")) {
            Match queue = InitialQueue.Match(line);
            long queued, variants;
            if (queue.Success && long.TryParse(queue.Groups[1].Value, out queued) &&
                long.TryParse(queue.Groups[2].Value, out variants) && queued <= long.MaxValue - variants) {
                initialQueueTotal = queued + variants;
                if (initialQueueTotal > 0) dashboardCache.ShowQueue("Preparando no jogo", initialQueueTotal, initialQueueTotal);
            }
        }
        Match count = Pending.Match(line);
        long remaining;
        if (count.Success && long.TryParse(count.Groups[1].Value, out remaining)) {
            if (remaining > 0 || initialQueueTotal > 0) dashboardCache.ShowQueue("Preparando no jogo", remaining, initialQueueTotal);
            status.Text = "Pipelines iniciais pendentes: " + count.Groups[1].Value +
                ". Aguarde a liberação dos controles na janela do jogo.";
        }
    }
}
