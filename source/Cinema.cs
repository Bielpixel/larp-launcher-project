using System;
using System.Collections.Generic;
using System.Drawing;
using System.Drawing.Drawing2D;
using System.Globalization;
using System.IO;
using System.Linq;
using System.Runtime.InteropServices;
using System.Text;
using System.Windows.Forms;

internal sealed partial class Launcher
{
    [DllImport("user32.dll")] private static extern bool ReleaseCapture();
    [DllImport("user32.dll")] private static extern IntPtr SendMessage(IntPtr window,int message,IntPtr w,IntPtr l);

    private static void Round(Control c, int radius)
    {
        EventHandler reshape = delegate {
            int size = Math.Min(radius*2, Math.Min(c.Width,c.Height));
            Region old = c.Region;
            var form = c as Form;
            if(size < 2 || (form != null && form.WindowState == FormWindowState.Maximized)) c.Region = null;
            else using(var path = new GraphicsPath()) {
                path.AddArc(0,0,size,size,180,90); path.AddArc(c.Width-size,0,size,size,270,90);
                path.AddArc(c.Width-size,c.Height-size,size,size,0,90); path.AddArc(0,c.Height-size,size,size,90,90);
                path.CloseFigure(); c.Region = new Region(path);
            }
            if(old != null) old.Dispose();
        };
        if (c is Panel && c.BackColor == Surface) {
            c.Paint += delegate(object sender, PaintEventArgs e) {
                if (c.Width < 3 || c.Height < 3) return;
                e.Graphics.SmoothingMode = SmoothingMode.AntiAlias;
                using (var outline = RoundedPath(new RectangleF(.5f,.5f,c.Width-1,c.Height-1),radius))
                using (var pen = new Pen(Line)) e.Graphics.DrawPath(pen,outline);
            };
        }
        c.SizeChanged += reshape; reshape(c, EventArgs.Empty);
    }

    private static GraphicsPath RoundedPath(RectangleF bounds, float radius)
    {
        float d = Math.Max(1, Math.Min(radius * 2, Math.Min(bounds.Width, bounds.Height)));
        var p = new GraphicsPath();
        p.AddArc(bounds.Left, bounds.Top, d, d, 180, 90);
        p.AddArc(bounds.Right - d, bounds.Top, d, d, 270, 90);
        p.AddArc(bounds.Right - d, bounds.Bottom - d, d, d, 0, 90);
        p.AddArc(bounds.Left, bounds.Bottom - d, d, d, 90, 90);
        p.CloseFigure();
        return p;
    }

    private static void RoundedFill(Control control, Graphics g, Color color, int radius)
    {
        g.Clear(control.Parent == null ? Background : control.Parent.BackColor);
        if (control.Width < 2 || control.Height < 2) return;
        g.SmoothingMode = SmoothingMode.AntiAlias;
        using (var path = RoundedPath(new RectangleF(0, 0, control.Width - 1, control.Height - 1), radius))
        using (var fill = new SolidBrush(color)) g.FillPath(fill, path);
    }

    private sealed class CinemaButton : Button
    {
        private readonly Timer hoverTimer = new Timer { Interval = 15 };
        private float hover;
        private bool over, pressed;
        internal CinemaButton()
        {
            DoubleBuffered = true;
            hoverTimer.Tick += delegate {
                hover = over ? Math.Min(1, hover + .16f) : Math.Max(0, hover - .16f);
                Invalidate();
                if (hover == 0 || hover == 1) hoverTimer.Stop();
            };
        }
        private void SetHover(bool value)
        {
            over = value;
            if (SystemInformation.IsMenuAnimationEnabled) hoverTimer.Start();
            else { hover = over ? 1 : 0; Invalidate(); }
        }
        protected override void OnMouseEnter(EventArgs e) { base.OnMouseEnter(e); SetHover(true); }
        protected override void OnMouseLeave(EventArgs e) { base.OnMouseLeave(e); pressed = false; SetHover(false); }
        protected override void OnMouseDown(MouseEventArgs e) { base.OnMouseDown(e); pressed = e.Button == MouseButtons.Left; Invalidate(); }
        protected override void OnMouseUp(MouseEventArgs e) { base.OnMouseUp(e); pressed = false; Invalidate(); }
        protected override void OnPaint(PaintEventArgs e)
        {
            Color normal = Enabled ? BackColor : Rail;
            Color lit = FlatAppearance.MouseOverBackColor;
            float t = Enabled ? (pressed ? 1 : hover) : 0;
            var color = Color.FromArgb((int)(normal.R + (lit.R-normal.R)*t),
                (int)(normal.G + (lit.G-normal.G)*t), (int)(normal.B + (lit.B-normal.B)*t));
            RoundedFill(this, e.Graphics, color, 9);
            bool center = TextAlign == ContentAlignment.MiddleCenter;
            var r = Rectangle.Inflate(ClientRectangle, center ? -4 : -9, -1);
            DrawLineOfText(e.Graphics, Text, Font, Enabled ? ForeColor : Color.FromArgb(146, 134, 145), r, center);
            if (Focused && ShowFocusCues && Width > 8 && Height > 8)
                using (var p = RoundedPath(Rectangle.Inflate(ClientRectangle, -3, -3), 7))
                using (var pen = new Pen(Enabled && BackColor == Accent ? Background : Paper)) e.Graphics.DrawPath(pen, p);
        }
        protected override void Dispose(bool disposing) { if (disposing) hoverTimer.Dispose(); base.Dispose(disposing); }
    }

    private void RenderWindow(Bitmap image)
    {
        using (var g = Graphics.FromImage(image)) g.Clear(Background);
        var frame = Controls[0];
        frame.DrawToBitmap(image, frame.Bounds);
        // WM_PRINT paints child windows without applying their window regions.
        using (var g = Graphics.FromImage(image)) MaskPreviewCorners(frame, frame.Location, g);
    }

    private static void MaskPreviewCorners(Control control, Point origin, Graphics g)
    {
        foreach (Control child in control.Controls) {
            if (!child.Visible || child.Width < 1 || child.Height < 1) continue;
            var next = new Point(origin.X + child.Left, origin.Y + child.Top);
            var state = g.Save();
            g.SetClip(new Rectangle(next,child.Size),CombineMode.Intersect);
            MaskPreviewCorners(child, next, g);
            var scroller = child as ScrollFrame;
            if (scroller != null) scroller.PaintPreview(g,next);
            g.Restore(state);
            if (child.Region == null) continue;
            using (var corners = new Region(child.ClientRectangle))
            using (var brush = new SolidBrush(control.BackColor)) {
                corners.Exclude(child.Region);
                corners.Translate(next.X, next.Y);
                g.FillRegion(brush, corners);
            }
        }
    }

    private void EnableDrag(Control part)
    {
        part.MouseDown += delegate(object sender, MouseEventArgs e) {
            if(e.Button != MouseButtons.Left) return;
            if(e.Clicks > 1) return;
            ReleaseCapture(); SendMessage(Handle,0xA1,(IntPtr)2,IntPtr.Zero);
        };
    }

    private Button HeaderButton(Control parent, string symbol, string name, Action action)
    {
        var b = MakeButton(symbol,40,false); b.AccessibleName=name;
        b.TextAlign=ContentAlignment.MiddleCenter;b.Padding=Padding.Empty;b.BackColor=Rail;
        b.Font=new Font("Segoe UI",14); b.Click+=delegate{action();}; parent.Controls.Add(b);return b;
    }

    private readonly Dictionary<string,string> releaseNotes = new Dictionary<string,string>();
    private readonly List<string> remoteTags = new List<string>();
    private ListBox localList, remoteList;
    private RichTextBox localNotes, remoteNotes;
    private readonly Dictionary<string,string> officialTags = new Dictionary<string,string>();
    private readonly HashSet<string> experimental = new HashSet<string>();
    private string HistoryPath(string file) { return Path.Combine(root,"launcher",file); }

    private void RememberVersion(bool installed)
    {
        if(!interactive) return;
        string build=ReadBuildLabel();
        if(!build.StartsWith("Runtime v")) return;
        string tag=build.Substring(8);
        string path=HistoryPath("version-history.tsv");
        try {
            string[] rows=File.Exists(path)?File.ReadAllLines(path):new string[0];
            string[] last=rows.Length==0 ? new string[0] : rows[rows.Length-1].Split('\t');
            if(last.Length>=2 && last[1]==tag) return;
            string reason=last.Length<2 ? "Primeira versão observada" :
                (installed ? "Atualização instalada" : "Mudança detectada") + " · " + last[1] + " → " + tag;
            string entry=DateTimeOffset.Now.ToString("o")+"\t"+tag+"\t"+reason;
            ConfigEditor.WriteAtomically(path,string.Join(Environment.NewLine,rows.Concat(new[]{entry}))+Environment.NewLine);
        } catch(IOException){status.Text="Não foi possível salvar o histórico de versões.";}
        catch(UnauthorizedAccessException){status.Text="Sem acesso para salvar o histórico de versões.";}
    }

    private void CacheCatalog(List<string> rows)
    {
        string path=HistoryPath("release-notes.txt");
        try {
            ConfigEditor.WriteAtomically(path,string.Join(Environment.NewLine,rows));
        } catch(IOException){} catch(UnauthorizedAccessException){}
        LoadCatalog(rows);
    }

    private void LoadCatalog(IEnumerable<string> rows)
    {
        remoteTags.Clear(); experimental.Clear(); officialTags.Clear();
        foreach(string row in rows) {
            int split=row.IndexOf('|'); if(split<1) continue;
            string tag=row.Substring(0,split);
            try {
                var fields=row.Substring(split+1).Split('|');
                releaseNotes[tag]=Encoding.UTF8.GetString(Convert.FromBase64String(fields[0]));
                officialTags[tag]=fields.Length>1 ? fields[1] : tag;
                if(fields.Length>2 && fields[2]=="1") experimental.Add(tag);
                if(!remoteTags.Contains(tag)) remoteTags.Add(tag);
            } catch(FormatException){}
        }
    }

    private Control localEmpty, remoteEmpty, localHistoryContent, remoteHistoryContent;

    private Control BuildHistoryPage(bool remote)
    {
        var panel = new TableLayoutPanel {ColumnCount=2,RowCount=1,Padding=new Padding(12),BackColor=Surface};
        Round(panel,12);panel.ColumnStyles.Add(new ColumnStyle(SizeType.Percent,34));panel.ColumnStyles.Add(new ColumnStyle(SizeType.Percent,66));
        var list = new ListBox {Dock=DockStyle.Fill,BackColor=Rail,ForeColor=Paper,BorderStyle=BorderStyle.None,
            Font=new Font("Segoe UI Semibold",11),IntegralHeight=false,AccessibleName=remote?"Versões do projeto":"Histórico deste PC"};
        var body = new RichTextBox {Multiline=true,ReadOnly=true,DetectUrls=false,WordWrap=true,ScrollBars=RichTextBoxScrollBars.Vertical,Dock=DockStyle.Fill,BorderStyle=BorderStyle.None,
            Font=new Font("Segoe UI",12),BackColor=Rail,ForeColor=Paper,Margin=new Padding(18,8,8,8),AccessibleName="Detalhes da versão"};
        StyleList(list);
        var details = new Panel { Dock = DockStyle.Fill, Padding = new Padding(20, 14, 12, 10), BackColor=Rail };
        details.Controls.Add(new ScrollFrame(body));
        if (remote) {
            var official = MakeButton("Abrir release oficial ↗", 180, false);
            var actions = new FlowLayoutPanel { Dock = DockStyle.Bottom, Height = 48 };
            var choose = MakeButton("Instalar versão selecionada", 215, true);
            choose.Enabled = false;
            list.SelectedIndexChanged += delegate { choose.Enabled = list.SelectedItem is HistoryRow; };
            actions.Controls.Add(choose);
            actions.Controls.Add(official);
            choose.Click += delegate {
                var selected = list.SelectedItem as HistoryRow;
                if (selected == null || installing || updateSession != null) return;
                bool fresh = !File.Exists(Path.Combine(root,"bin","larp.exe"));
                string package = fresh ? "FULL" : "UPDATE";
                if (MessageBox.Show(this, "Instalar " + selected.Tag + " pelo pacote " + package + "?", "Instalar versão",
                    MessageBoxButtons.YesNo, MessageBoxIcon.Question, MessageBoxDefaultButton.Button2) != DialogResult.Yes) return;
                navigatePage(2);
                StartUpdate(true, selected.Tag);
            };
            details.Controls.Add(actions);
            official.Click += delegate {
                var selected = list.SelectedItem as HistoryRow;
                string url = "https://github.com/larpcity/larp/releases";
                if (selected != null) url += "/tag/" + Uri.EscapeDataString(officialTags.ContainsKey(selected.Tag) ? officialTags[selected.Tag] : selected.Tag);
                try { System.Diagnostics.Process.Start(new System.Diagnostics.ProcessStartInfo(url) { UseShellExecute = true }); }
                catch (System.ComponentModel.Win32Exception ex) { status.Text = ex.Message; }
            };
        }
        panel.Controls.Add(new ScrollFrame(list),0,0);panel.Controls.Add(details,1,0);
        if(remote){remoteList=list;remoteNotes=body;}else{localList=list;localNotes=body;}
        list.SelectedIndexChanged+=delegate {
            var item=list.SelectedItem as HistoryRow;
            if(item==null) return;
            string note;
            if(!releaseNotes.TryGetValue(item.Tag,out note) || string.IsNullOrWhiteSpace(note)) note="Notas desta versão indisponíveis.";
            RenderReleaseNotes(body,item.Tag,item.Reason,note);
        };
        var host = new Panel { BackColor = Surface };
        Round(host,12);
        panel.Dock = DockStyle.Fill;
        panel.Visible = false;
        host.Controls.Add(panel);
        var empty = new Panel { Dock = DockStyle.Fill, BackColor = Surface };
        CardLine(empty, remote ? "VERSÕES DO PROJETO" : "HISTÓRICO DESTE PC", 9, Accent, 25, 22, true);
        CardLine(empty, remote ? "Nenhuma versão na lista" : "Nenhuma atualização registrada", 17, Paper, 56, 38, true);
        CardLine(empty, remote ? "Consulte o repositório para listar as versões compatíveis com sua placa." :
            "As versões registradas neste PC vão aparecer aqui com a data e as notas da atualização.", 11, Muted, 103, 45);
        if (remote) {
            var query = MakeButton("Verificar atualização", 182, true);
            query.Location = new Point(22, 162);
            query.Click += delegate { navigatePage(2); StartUpdate(false); };
            empty.Controls.Add(query);
            remoteEmpty = empty;
            remoteHistoryContent = panel;
        } else { localEmpty = empty; localHistoryContent = panel; }
        host.Controls.Add(empty);
        empty.BringToFront();
        return host;
    }
    private sealed class HistoryRow {
        internal string Tag,Caption,Reason;
        public override string ToString(){return Caption;}
    }
    private void RefreshHistory()
    {
        if(remoteList==null || localList==null)return;
        try {
            string path=HistoryPath("release-notes.txt");
            if(remoteTags.Count==0 && File.Exists(path))LoadCatalog(File.ReadAllLines(path));
            FillHistory(remoteList, remoteTags.Select(tag=>new HistoryRow{Tag=tag,Caption=tag + (experimental.Contains(tag) ? "  ·  Teste" : ""),Reason=experimental.Contains(tag) ? "Pré-release do port" : "Release oficial do port"}));
            if(remoteList.Items.Count==0) remoteNotes.Text="Use Verificar atualização para consultar as versões do seu canal.";
            var entries=new List<HistoryRow>();
            path=HistoryPath("version-history.tsv");
            if(File.Exists(path)) foreach(string row in File.ReadAllLines(path).Reverse()) {
                string[] f=row.Split('\t'); DateTimeOffset date;
                if(f.Length==3 && DateTimeOffset.TryParse(f[0],out date))
                    entries.Add(new HistoryRow{Tag=f[1],Caption=f[1]+"   ·   "+date.ToLocalTime().ToString("dd/MM/yyyy"),Reason=f[2]});
            }
            FillHistory(localList,entries);
            if(entries.Count==0)localNotes.Text="O histórico começa na primeira abertura desta versão do launcher.";
        }catch(IOException){}catch(UnauthorizedAccessException){}
        remoteEmpty.Visible = remoteList.Items.Count == 0;
        localEmpty.Visible = localList.Items.Count == 0;
        remoteHistoryContent.Visible = remoteList.Items.Count > 0;
        localHistoryContent.Visible = localList.Items.Count > 0;
    }
    private static void FillHistory(ListBox list, IEnumerable<HistoryRow> rows)
    {
        string selected=Convert.ToString(list.SelectedItem); list.BeginUpdate();list.Items.Clear();
        foreach(var row in rows)list.Items.Add(row);
        int index=list.FindStringExact(selected);if(list.Items.Count>0)list.SelectedIndex=Math.Max(index,0);list.EndUpdate();
    }
}
