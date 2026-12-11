using System;
using System.IO;
using System.IO.Compression;
using System.Drawing;
using System.Linq;
using System.Windows.Forms;

internal sealed partial class Launcher {
    private bool initialSetup;
    private Label campaignLabel, backupLabel;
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
        startCampaign=MakeButton("Jogar desde o início",185,true);
        startCampaign.Location=new Point(22,100);
        campaign.Controls.Add(startCampaign);
        var island=DetailCard(grid,1);
        grid.RowStyles[1].Height=170;
        CardLine(island,"Island Dreams",16,Paper,14,36,true);
        CardLine(island,"Ponto de início após o prólogo, em validação.",10,Muted,55,28);
        useIsland=MakeButton("Usar Island Dreams",190,false);
        useIsland.Location=new Point(22,96);
        island.Controls.Add(useIsland);
        var backup=DetailCard(grid,2);
        backupLabel=CardLine(backup,"",11,Muted,14,37);
        restoreCampaign=MakeButton("Restaurar último backup",212,false);
        restoreCampaign.Location=new Point(22,59);
        backup.Controls.Add(restoreCampaign);
        startCampaign.Click+=delegate { SaveAction(delegate {
            if(InstallationError()!=null || NeedsInitialCache() && cacheCompatible){RunPrimaryAction();return;}
            Directory.CreateDirectory(TitleData);
            File.WriteAllText(ChoiceMarker,"chosen");
            StartSession(false);
        }); };
        useIsland.Click+=delegate { SaveAction(delegate {
            if(MessageBox.Show(this,"Usar o save Island Dreams? Qualquer pasta de saves existente será guardada antes da troca.","Escolher campanha",MessageBoxButtons.YesNo,MessageBoxIcon.Question,MessageBoxDefaultButton.Button2)!=DialogResult.Yes)return;
            SwitchCampaign(false);
            status.Text="Island Dreams instalado. Clique em Continuar jogo.";
        }); };
        restoreCampaign.Click+=delegate { SaveAction(delegate {
            if(MessageBox.Show(this,"Restaurar o último backup? A campanha atual também será guardada.","Restaurar campanha",MessageBoxButtons.YesNo,MessageBoxIcon.Question,MessageBoxDefaultButton.Button2)!=DialogResult.Yes)return;
            SwitchCampaign(true);
            status.Text="Backup restaurado.";
        }); };
        return grid;
    }
    private void RefreshSavePage() {
        try {
            bool existing=HasCampaign();
            campaignLabel.Text=existing?"Sua campanha":"Onde quer começar?";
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
