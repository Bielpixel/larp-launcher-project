using System;
using System.ComponentModel;
using System.Diagnostics;
using System.Drawing;
using System.IO;
using System.Management;
using System.Runtime.InteropServices;
using System.Threading.Tasks;
using System.Windows.Forms;

internal sealed partial class Launcher
{
    private Process gameProcess;
    private bool closePending, closeRequested, forcedSession;
    private DateTime gameStart;
    private bool catalogSession;
    private string lastSession = "";

    private string LastSessionPath { get { return Path.Combine(root, "launcher", "last-session.txt"); } }

    private void ReadLastSession()
    {
        try {
            if (File.Exists(LastSessionPath)) {
                string[] fields = File.ReadAllText(LastSessionPath).Split('|');
                long start, minutes;
                if (fields.Length == 2 && long.TryParse(fields[0], out start) && start > 0 &&
                    start <= DateTime.MaxValue.Ticks && long.TryParse(fields[1], out minutes) && minutes >= 0) {
                    DateTime local = new DateTime(start, DateTimeKind.Utc).ToLocalTime();
                    lastSession = "Última sessão em " + local.ToString("dd/MM 'às' HH:mm") +
                        "  ·  " + (minutes == 0 ? "menos de 1 min" : minutes + " min");
                }
            }
        } catch (IOException) { } catch (UnauthorizedAccessException) { }
    }

    private void SaveLastSession(Process process)
    {
        if (catalogSession) return;
        try {
            long minutes = Math.Max(0L, (long)(process.ExitTime.ToUniversalTime()-gameStart).TotalMinutes);
            ConfigEditor.WriteAtomically(LastSessionPath, gameStart.Ticks + "|" + minutes);
            ReadLastSession();
        } catch (IOException) { } catch (UnauthorizedAccessException) { }
        catch (InvalidOperationException) { } catch (Win32Exception) { }
    }
    private Label elapsedLabel;
    [DllImport("shell32.dll",CharSet=CharSet.Unicode)] private static extern IntPtr CommandLineToArgvW(string command,out int count);
    [DllImport("kernel32.dll")] private static extern IntPtr LocalFree(IntPtr ptr);

    private static bool MatchesTitle(string command,string title)
    {
        if(string.IsNullOrEmpty(command) || string.IsNullOrEmpty(title))return false;
        int count;
        IntPtr args=CommandLineToArgvW(command,out count);
        if(args==IntPtr.Zero)return false;
        try {
            if(count<4)return false;
            Func<int,string> arg=i=>Marshal.PtrToStringUni(Marshal.ReadIntPtr(args,i*IntPtr.Size));
            return arg(1)=="run" && string.Equals(Path.GetFullPath(arg(2)),Path.GetFullPath(title),StringComparison.OrdinalIgnoreCase)
                && arg(3)=="--execute";
        } finally { LocalFree(args); }
    }

    [DllImport("kernel32.dll", CharSet = CharSet.Unicode, SetLastError = true)]
    private static extern uint GetFinalPathNameByHandle(Microsoft.Win32.SafeHandles.SafeFileHandle handle,
        System.Text.StringBuilder path, uint size, uint flags);

    private static string FinalPath(string path)
    {
        using (var file = new FileStream(path, FileMode.Open, FileAccess.Read, FileShare.ReadWrite | FileShare.Delete)) {
            var buffer = new System.Text.StringBuilder(512);
            uint size = GetFinalPathNameByHandle(file.SafeFileHandle, buffer, (uint)buffer.Capacity, 0);
            if (size >= buffer.Capacity) {
                buffer.EnsureCapacity((int)size + 1);
                size = GetFinalPathNameByHandle(file.SafeFileHandle, buffer, (uint)buffer.Capacity, 0);
            }
            return size > 0 && size < buffer.Capacity ? buffer.ToString() : null;
        }
    }

    private static bool SameRuntimeFile(string candidate, string installed)
    {
        if (string.Equals(candidate, installed, StringComparison.OrdinalIgnoreCase)) return true;
        string resolved = FinalPath(installed);
        return resolved != null && string.Equals(resolved, FinalPath(candidate), StringComparison.OrdinalIgnoreCase);
    }

    private void TrackGame()
    {
        if(gameProcess!=null && gameProcess.HasExited) {
            SaveLastSession(gameProcess);
            gameProcess.Dispose();
            gameProcess = null;
            closeRequested = closePending = false;
            if (session == null) status.Text = "Sessão do jogo encerrada.";
        }
        if(gameProcess==null && !installing && !(session!=null && preparing)) {
            foreach(var candidate in Process.GetProcessesByName("larp")) {
                try {
                    string binary=Path.Combine(root,"bin","larp.exe");
                    string image = candidate.MainModule.FileName;
                    if (!SameRuntimeFile(image, binary)) continue;
                    // Open and retain this process handle before querying its command line.
                    IntPtr handle=candidate.Handle;
                    using(var instance=new ManagementObject("Win32_Process.Handle='"+candidate.Id+"'")) {
                        if (recordingCatalog && Convert.ToInt32(instance["ParentProcessId"]) != session.Id) continue;
                        if(!MatchesTitle(Convert.ToString(instance["CommandLine"]),Path.Combine(ReadGameFolder(),"game_scarlett_master.exe")) || candidate.HasExited)continue;
                    }
                    gameStart=candidate.StartTime.ToUniversalTime();catalogSession=recordingCatalog;gameProcess=candidate;break;
                } catch(InvalidOperationException){} catch(Win32Exception){} catch(ManagementException){}
                catch(IOException){} catch(UnauthorizedAccessException){} catch(ArgumentException){}
                finally{if(candidate!=gameProcess)candidate.Dispose();}
            }
        }
        UpdatePlayButton();
    }

    private void UpdatePlayButton()
    {
        bool running=gameProcess!=null && !gameProcess.HasExited;
        bool idle=session==null && externalActivity.Length==0 && !installing;
        bool fresh = NeedsPortInstallation();
        bool recovery = File.Exists(Path.Combine(root, ".larp-update", "journal.json"));
        bool workingCache = (session != null && (preparing || recordingCatalog)) || externalCachePid != 0;
        string problem = fresh ? null : InstallationError();
        string action = recovery ? "Recuperar instalação" : fresh ? "Instalar o port" :
            problem != null ? "Configurar jogo" : NeedsInitialCache() && cacheCompatible ? "Preparar cache" : "▶   Jogar";
        if (cover != null && homeShortcut != null) {
            string state = "Pronto para jogar", hint = lastSession;
            Color color = Mint;
            if (workingCache) {
                state = recordingCatalog ? "Registrando pipelines" : "Preparando cache";
                hint = recordingCatalog ? "O launcher fecha a sessão de registro quando houver dados suficientes."
                    : cacheEstimate != null && cacheEstimate.Text.Length > 0 ? cacheEstimate.Text : "Acompanhe o progresso na tela de cache.";
                color = Accent;
            } else if (running) { state = "Jogo em execução"; hint = "Os logs desta sessão estão disponíveis no launcher."; }
            else if (installing) { state = "Atualizando o port"; hint = "Acompanhe a instalação em Atualizações."; color = Accent; }
            else if (recovery) { state = "Recuperação"; hint = "A instalação foi interrompida. Recupere os arquivos para continuar."; color = Accent; }
            else if (fresh) { state = "Primeira instalação"; hint = "Baixe o port para a sua placa de vídeo. Depois, escolha a pasta do jogo."; color = Accent; }
            else if (problem != null) { state = "Configuração do jogo"; hint = problem; color = Accent; }
            else if (action == "Preparar cache") { state = "Primeira preparação"; hint = "Prepare os pipelines da sua placa antes da primeira partida."; color = Accent; }
            else if (compilerAvailable) { hint = "O preparador offline está disponível. Você já pode jogar."; }
            cover.SetContext(state,hint,color);
            profileChoice.Visible = !fresh && !recovery && problem == null && !workingCache && !running && !installing;
            homeShortcut.Visible = !fresh && !recovery && problem == null && !installing && !workingCache;
            homeShortcut.Left = running ? 228 : 410;
            homeShortcut.Text = running ? "Ver logs da sessão" : compilerAvailable ? "Ver preparador" : "Ajustes rápidos";
        }
        play.Text=workingCache ? "Acompanhar cache" : running ? closePending ? "Fechando…" : closeRequested ? "Opções de saída" : "■   Fechar jogo" :
            idle ? action : session!=null && !preparing ? "Iniciando…" : "Aguarde";
        play.AccessibleName=play.Text.Trim('▶','■',' ');
        play.Enabled=workingCache || (running ? !closePending && !recordingCatalog : idle && (!(fresh || recovery) || updateSession == null));
        if(elapsedLabel!=null) elapsedLabel.Text=running ? "Em execução   ·   "+(DateTime.UtcNow-gameStart).ToString(@"hh\:mm\:ss") : "";
    }

    private async void RequestGameClose()
    {
        var target=gameProcess;
        if(target==null || closePending)return;
        closePending=true;
        try {
            if(target.HasExited)return;
            if(!closeRequested) {
                closeRequested=true; UpdatePlayButton();
                target.Refresh(); target.CloseMainWindow();
                status.Text="Aguardando o jogo encerrar…";
                await Task.Delay(4500);
            }
            if(IsDisposed || Disposing || target!=gameProcess || target.HasExited)return;
            using (var dim = new Form { FormBorderStyle = FormBorderStyle.None, ShowInTaskbar = false,
                StartPosition = FormStartPosition.Manual, Bounds = Bounds, BackColor = Color.Black, Opacity = .42 })
            using(var prompt=CreateStopDialog()) {
                Round(dim, 14);
                dim.Show(this);
                DialogResult result;
                using (var monitor = new Timer { Interval = 200 }) {
                    monitor.Tick += delegate {
                        if (target != gameProcess || target.HasExited) prompt.DialogResult = DialogResult.Cancel;
                    };
                    monitor.Start();
                    result = prompt.ShowDialog(dim);
                }
                if(target!=gameProcess || target.HasExited)return;
                if(result==DialogResult.Yes) {
                    target.Kill();
                    forcedSession=session!=null;
                    status.Text="Fechamento solicitado para esta sessão do jogo.";
                } else status.Text="Aguardando o jogo. Use Opções de saída para voltar.";
            }
        } catch(InvalidOperationException){} catch(Win32Exception ex){status.Text="Não foi possível fechar esta sessão. "+ex.Message;}
        finally{ if(!IsDisposed && !Disposing && target==gameProcess){closePending=false;UpdatePlayButton();} }
    }

    private Form CreateStopDialog()
    {
        var dialog=new Form {Text="Forçar fechamento?",FormBorderStyle=FormBorderStyle.None,StartPosition=FormStartPosition.CenterParent,
            BackColor=Surface,Font=Font,ClientSize=new Size(490,218),ShowInTaskbar=false};
        Round(dialog,16);
        var title=MakeLabel("Forçar fechamento?",22,Paper,true); title.Location=new Point(22,31);
        var eyebrow=MakeLabel("GRAND THEFT AUTO VI",9,Accent,true);eyebrow.Location=new Point(25,12);
        var body=MakeLabel("O jogo continua aberto. Se você encerrar o processo agora, poderá perder o progresso desde o último salvamento.",11,Muted);
        body.AutoSize=false;body.SetBounds(25,83,440,62);
        var wait=MakeButton("Continuar aguardando",191,false);wait.Location=new Point(72,153);wait.DialogResult=DialogResult.Cancel;
        var force=MakeButton("Forçar fechamento",183,true);force.Location=new Point(275,153);force.DialogResult=DialogResult.Yes;
        dialog.Controls.AddRange(new Control[]{eyebrow,title,body,wait,force});dialog.AcceptButton=wait;dialog.CancelButton=wait;dialog.ActiveControl=wait;
        return dialog;
    }
}
