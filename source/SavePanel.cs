using System;
using System.IO;
using System.IO.Compression;
using System.Drawing;
using System.Linq;
using System.Windows.Forms;

internal sealed partial class Launcher {
    private bool initialSetup;
    private Control campaignOverview, prologueChoice;
    private Label campaignLabel, campaignDetail, backupLabel;
    private Button restoreCampaign, startCampaign, useIsland;
    private string TitleData { get { return Path.Combine(root,"data","7952987A"); } }
    private string ActiveSaves { get { return Path.Combine(TitleData,"saves"); } }
    private string Backups { get { return Path.Combine(TitleData,"launcher-backups"); } }
    private string ChoiceMarker { get { return Path.Combine(TitleData,"launcher-campaign.txt"); } }
    private string LatestBackup() {
        return Directory.Exists(Backups) ? Directory.GetDirectories(Backups,"backup-*").OrderByDescending(x=>x,StringComparer.Ordinal).FirstOrDefault() : null;
    }
    private bool HasCampaign() {
        return Directory.Exists(ActiveSaves) && Directory.EnumerateDirectories(ActiveSaves,"SARC*",SearchOption.AllDirectories).Any();
    }
    private bool NeedsCampaignChoice() {
        try { return !File.Exists(ChoiceMarker) && !HasCampaign(); }
        catch (IOException) { return false; }
        catch (UnauthorizedAccessException) { return false; }
    }
    private void ContinueInitialSetup() {
        if (InstallationError()!=null) { OpenConfigGroup("Caminhos"); return; }
        navigatePage(1);
        CheckCacheReadiness(startAfterCheck:true);
    }
    private Control BuildSavePage() {
        var grid=DetailPage();
        var campaign=DetailCard(grid,0);
        CardLine(campaign,"CAMPANHA",9,Accent,14,22,true);
        campaignLabel=CardLine(campaign,"",18,Paper,42,40,true);
        campaignLabel.AutoEllipsis=true;
        campaignDetail=CardLine(campaign,"",10,Muted,79,25);
        startCampaign=MakeButton("Jogar desde o início",185,true);
        startCampaign.Location=new Point(22,110);
        campaign.Controls.Add(startCampaign);
        var island=DetailCard(grid,1);
        grid.RowStyles[1].Height=170;
        CardLine(island,"Island Dreams",16,Paper,14,36,true);
        CardLine(island,"Continue após o prólogo. A campanha atual será guardada em um backup.",10,Muted,55,28);
        useIsland=MakeButton("Usar Island Dreams",190,false);
        useIsland.Location=new Point(22,96);
        island.Controls.Add(useIsland);
        var backup=DetailCard(grid,2);
        backupLabel=CardLine(backup,"",11,Muted,14,37);
        restoreCampaign=MakeButton("Restaurar último backup",212,false);
        restoreCampaign.Location=new Point(22,59);
        backup.Controls.Add(restoreCampaign);
        var choice=new Panel { Dock=DockStyle.Top, Height=174, BackColor=Surface };
        Round(choice,12);
        CardLine(choice,"CAMPANHA",9,Accent,14,22,true);
        CardLine(choice,"Pular prólogo?",18,Paper,42,40,true);
        CardLine(choice,"Você pode começar a história do início ou continuar logo após o prólogo.",10,Muted,80,25);
        var skip=MakeButton("Sim, pular prólogo",185,true);
        var playIntro=MakeButton("Não, jogar o prólogo",198,false);
        skip.Location=new Point(22,116);
        playIntro.Location=new Point(219,116);
        choice.Controls.Add(skip);
        choice.Controls.Add(playIntro);
        var host=new Panel();
        grid.Dock=DockStyle.Fill;
        host.Controls.Add(grid);
        host.Controls.Add(choice);
        campaignOverview=grid;
        prologueChoice=choice;
        EventHandler play=delegate { SaveAction(delegate {
            if(InstallationError()!=null || NeedsInitialCache() && cacheCompatible){RunPrimaryAction();return;}
            Directory.CreateDirectory(TitleData);
            File.WriteAllText(ChoiceMarker,"chosen");
            StartSession(false);
        }); };
        startCampaign.Click+=play;
        playIntro.Click+=play;
        EventHandler import=delegate { SaveAction(delegate {
            SwitchCampaign(false);
            status.Text="Island Dreams instalado. Clique em Continuar jogo.";
        }); };
        useIsland.Click+=import;
        skip.Click+=import;
        restoreCampaign.Click+=delegate { SaveAction(delegate {
            SwitchCampaign(true);
            status.Text="Backup restaurado.";
        }); };
        return host;
    }
    // SARC v6 stores the game timestamp and the UTF-16 save title in header file 1.
    private static string LatestSaveTitle(string saves, out DateTime savedAt) {
        savedAt=DateTime.MinValue;
        string title=null;
        if(!Directory.Exists(saves))return null;
        foreach(var slot in Directory.EnumerateDirectories(saves,"SARC*",SearchOption.AllDirectories)){
            foreach(var version in Directory.EnumerateDirectories(slot,"v*")){
                try {
                    using(var input=new FileStream(Path.Combine(version,"1"),FileMode.Open,FileAccess.Read,FileShare.ReadWrite|FileShare.Delete))
                    using(var reader=new BinaryReader(input)){
                        if(input.Length!=296 || reader.ReadInt32()!=6)continue;
                        input.Position=16;
                        long seconds=reader.ReadInt64();
                        if(seconds<=0 || seconds>253402300799L)continue;
                        var stamp=new DateTime(1970,1,1,0,0,0,DateTimeKind.Utc).AddSeconds(seconds);
                        if(stamp<=savedAt)continue;
                        input.Position=36;
                        var name=System.Text.Encoding.Unicode.GetString(reader.ReadBytes(256)).Split('\0')[0].Trim();
                        if(name.Length==0 || name.Any(char.IsControl))continue;
                        title=name;
                        savedAt=stamp;
                    }
                } catch(IOException){} catch(UnauthorizedAccessException){}
            }
        }
        return title;
    }
    private void RefreshSavePage() {
        try {
            bool existing=HasCampaign();
            bool ask=!existing && !File.Exists(ChoiceMarker);
            prologueChoice.Visible=ask;
            campaignOverview.Visible=!ask;
            DateTime savedAt;
            var title=LatestSaveTitle(ActiveSaves,out savedAt);
            campaignLabel.Text=title ?? (existing?"Missão não identificada":"Onde quer começar?");
            campaignDetail.Text=title!=null?"Último ponto salvo no jogo · "+savedAt.ToLocalTime().ToString("dd/MM/yyyy HH:mm"):
                existing?"O save está presente, mas não foi possível ler o nome da missão.":"Comece pelo prólogo ou use o save Island Dreams abaixo.";
            startCampaign.Text=existing?"Continuar jogo":"Jogar desde o início";
            restoreCampaign.Enabled=LatestBackup()!=null;
            backupLabel.Text=restoreCampaign.Enabled?"Backup disponível nesta instalação.":"Os backups desta instalação aparecerão aqui.";
        } catch(Exception ex){status.Text=ex.Message;}
    }
    private void SaveAction(Action action) {
        try {
            var processes=CombineActiveProcesses();
            try { if(processes.Length!=0 || session!=null || installing)throw new IOException("Feche o jogo e aguarde o término das operações."); }
            finally { foreach(var process in processes)process.Dispose(); }
            action();
        } catch(Exception ex){status.Text=ex.Message;}
        RefreshSavePage();
    }
    private static void CopySaveTree(string source,string target) {
        if((File.GetAttributes(source)&FileAttributes.ReparsePoint)!=0)throw new IOException("Pasta de save vinculada: "+source);
        Directory.CreateDirectory(target);
        foreach(var f in Directory.GetFiles(source)){
            if((File.GetAttributes(f)&FileAttributes.ReparsePoint)!=0)throw new IOException("Arquivo de save vinculado.");
            File.Copy(f,Path.Combine(target,Path.GetFileName(f)));
        }
        foreach(var dir in Directory.GetDirectories(source))CopySaveTree(dir,Path.Combine(target,Path.GetFileName(dir)));
    }
    private void SwitchCampaign(bool restore) {
        Directory.CreateDirectory(Backups);
        using(var gate=new FileStream(Path.Combine(Backups,"operation.lock"),FileMode.OpenOrCreate,FileAccess.ReadWrite,FileShare.None)){
            string previous=LatestBackup();
            string id=DateTime.UtcNow.ToString("yyyyMMddHHmmssfff");
            string staged=Path.Combine(Backups,"stage-"+id), saved=Path.Combine(Backups,"backup-"+id);
            if(restore && previous==null)throw new IOException("Nenhum backup disponível.");
            Directory.CreateDirectory(staged);
            try {
                if(restore)CopySaveTree(previous,staged);
                else {
                    if(Directory.Exists(ActiveSaves))CopySaveTree(ActiveSaves,staged);
                    using(var stream=typeof(Launcher).Assembly.GetManifestResourceStream("Larp.IslandDreams"))
                    using(var zip=new ZipArchive(stream,ZipArchiveMode.Read)){
                        foreach(var group in zip.Entries.GroupBy(e=>string.Join("/",e.FullName.Split('/').Take(3)))){
                            // Replace the imported container as a unit, including its version directory.
                            string container=Path.Combine(staged,group.Key);
                            if(Directory.Exists(container))Directory.Delete(container,true);
                            foreach(var e in group){
                                string dest=Path.Combine(staged,e.FullName);
                                Directory.CreateDirectory(Path.GetDirectoryName(dest));
                                using(var input=e.Open()) using(var output=File.Open(dest,FileMode.CreateNew,FileAccess.Write)) input.CopyTo(output);
                            }
                        }
                    }
                }
                bool had=Directory.Exists(ActiveSaves);
                if(had)Directory.Move(ActiveSaves,saved);
                try { Directory.Move(staged,ActiveSaves); }
                catch { if(had)Directory.Move(saved,ActiveSaves);throw; }
            } finally { if(Directory.Exists(staged))Directory.Delete(staged,true); }
        }
    }
}
