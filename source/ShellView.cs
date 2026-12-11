using System;
using System.Diagnostics;
using System.Drawing;
using System.Drawing.Drawing2D;
using System.IO;
using System.Windows.Forms;

internal sealed partial class Launcher
{
    private readonly bool interactive;
    private static readonly Color Rail = Color.FromArgb(28, 24, 34);
    private static readonly Color Line = Color.FromArgb(82, 65, 86);
    private static readonly Color Mint = Color.FromArgb(144, 220, 193);
    private static readonly Color Paper = Color.FromArgb(251, 246, 242);
    private readonly string[] pageNames = { "Biblioteca", "Cache de shaders", "Atualizações", "Configurações", "Sistema e logs", "Prévia dos logs", "Atividade desta sessão", "Histórico de atualizações", "Versões do projeto", "Buscar no launcher", "Saves", "O que mudou no launcher" };
    private readonly Label pageTitle = MakeLabel("", 22, Paper, true);
    private SummaryTile versionTile;
    private readonly Button releaseChip = MakeButton("Atualizações", 195, false);
    private readonly CheckBox autoCheck = new CheckBox { Text = "Verificar ao abrir o launcher", AutoSize = true, ForeColor = Muted };
    private Button notes;
    private Label releaseHeadline, releaseDetail, releaseMeta, cacheSummary, cacheHistory, packageInfo;
    private Artwork cover;
    private Button homeShortcut;
    private Action goBack;
    private TextBox navigationSearch;
    private void OpenSearch()
    {
        navigatePage(9); navigationSearch.Focus(); navigationSearch.SelectAll();
    }
    protected override bool ProcessCmdKey(ref Message msg, Keys keys)
    {
        if (keys == (Keys.Control | Keys.K) && navigationSearch != null) { OpenSearch(); return true; }
        if (keys == (Keys.Alt | Keys.Left) && goBack != null) { goBack(); return true; }
        return base.ProcessCmdKey(ref msg,keys);
    }
    private NavButton updateNav;

    private sealed class CanvasPanel : Panel
    {
        internal CanvasPanel() { DoubleBuffered = true; ResizeRedraw = true; }
    }

    private static void DrawLineOfText(Graphics g, string text, Font f, Color color, Rectangle area, bool center = false)
    {
        TextRenderer.DrawText(g, text, f, area, color, TextFormatFlags.EndEllipsis | TextFormatFlags.NoPadding |
            TextFormatFlags.NoPrefix | TextFormatFlags.SingleLine | TextFormatFlags.VerticalCenter |
            (center ? TextFormatFlags.HorizontalCenter : TextFormatFlags.Left));
    }

    private static void DrawGlyph(Graphics g, string glyph, float size, Color color, Rectangle area)
    {
        using (var font = new Font("Segoe MDL2 Assets", size))
            DrawLineOfText(g, glyph, font, color, area, true);
    }

    private sealed class NavButton : Button
    {
        internal bool Current, HasAlert;
        internal NavButton(string title)
        {
            Text = title;
            FlatStyle = FlatStyle.Flat;
            FlatAppearance.BorderSize = 0;
            BackColor = Rail;
            ForeColor = Muted;
            Font = new Font("Segoe UI Semibold", 10);
            Cursor = Cursors.Hand;
            DoubleBuffered = true;
        }
        protected override void OnPaint(PaintEventArgs e)
        {
            bool over = ClientRectangle.Contains(PointToClient(Cursor.Position));
            RoundedFill(this, e.Graphics, Current ? Color.FromArgb(60, 44, 51) : over ? Surface : Rail, 10);
            if (Current) using (var b = new SolidBrush(Accent))
                e.Graphics.FillRectangle(b, Width / 2 - 12, Height - 3, 24, 2);
            Color ink = Current ? Accent : over ? Paper : Muted;
            DrawLineOfText(e.Graphics, Text, Font, ink, ClientRectangle, true);
            if (HasAlert) using (var b = new SolidBrush(Accent)) e.Graphics.FillEllipse(b, Width - 16, Height / 2 - 3, 6, 6);
            if (Focused && ShowFocusCues) ControlPaint.DrawFocusRectangle(e.Graphics, Rectangle.Inflate(ClientRectangle, -2, -2), Paper, Rail);
        }
    }

    private sealed class SummaryTile : Button
    {
        private readonly string title, icon;
        private string value = "", detail = "", liveValue, liveDetail;
        private CacheProgressBar miniBar;
        internal void ShowQueue(string phase, long pending, long total)
        {
            if (miniBar == null) {
                miniBar = new CacheProgressBar { Maximum = 1000, TabStop = false, BackColor = Surface };
                miniBar.Click += delegate { PerformClick(); };
                Controls.Add(miniBar);
            }
            miniBar.SetBounds(22, Height - 10, Math.Max(1, Width - 44), 5);
            miniBar.Anchor = AnchorStyles.Bottom | AnchorStyles.Left | AnchorStyles.Right;
            bool measured = total > 0 && pending >= 0 && pending <= total;
            miniBar.Style = measured ? ProgressBarStyle.Continuous : ProgressBarStyle.Marquee;
            miniBar.Visible = true;
            liveValue = phase;
            liveDetail = pending < 0 ? "Lendo a fila de pipelines…" :
                pending.ToString("N0", System.Globalization.CultureInfo.GetCultureInfo("pt-BR")) + " pipelines pendentes";
            if (measured) {
                miniBar.Value = (int)(1000.0 * (total - pending) / total);
                liveValue += "  ·  " + (miniBar.Value / 10) + "%";
            }
            AccessibleDescription = liveValue + ". " + liveDetail;
            Invalidate();
        }
        internal void HideQueue()
        {
            if (liveValue == null) return;
            liveValue = liveDetail = null;
            miniBar.Visible = false;
            AccessibleDescription = value + ". " + detail;
            Invalidate();
        }
        internal SummaryTile(string title, string icon)
        {
            this.title = title; this.icon = icon;
            Text = title; AccessibleName = title;
            Dock = DockStyle.Fill; BackColor = Surface; Cursor = Cursors.Hand;
            FlatStyle = FlatStyle.Flat; FlatAppearance.BorderSize = 0;
            DoubleBuffered = true;
        }
        internal void SetSummary(string value, string detail)
        {
            if (this.value == value && this.detail == detail) return;
            this.value = value; this.detail = detail;
            if (liveValue == null) AccessibleDescription = value + ". " + detail;
            Invalidate();
        }
        protected override void OnPaint(PaintEventArgs e)
        {
            bool over = ClientRectangle.Contains(PointToClient(Cursor.Position));
            var g = e.Graphics;
            g.Clear(over ? Color.FromArgb(47,37,47) : Surface);
            int left = 22, top = Math.Max(7,(Height-71)/2);
            DrawGlyph(g, icon, 10, Accent, new Rectangle(left,top,18,20));
            using (var label = new Font("Segoe UI Semibold",9))
                DrawLineOfText(g,title,label,Muted,new Rectangle(left+26,top,Width-left-54,20));
            DrawGlyph(g,"\uE8A7",10,over ? Accent : Muted,new Rectangle(Width-35,top,20,20));
            using (var face = new Font("Segoe UI Semibold",15))
                DrawLineOfText(g,liveValue ?? value,face,Paper,new Rectangle(left,top+20,Width-left-8,30));
            using (var caption = new Font("Segoe UI",9))
                DrawLineOfText(g,liveDetail ?? detail,caption,Muted,new Rectangle(left,top+51,Width-left-8,18));
            if (Focused && ShowFocusCues) ControlPaint.DrawFocusRectangle(e.Graphics, Rectangle.Inflate(ClientRectangle, -3, -3), Paper, Surface);
        }
    }

    private sealed class Artwork : Panel
    {
        private readonly Bitmap art;
        private Bitmap backdrop;
        internal string Section;
        private string state = "Biblioteca", hint = "";
        private Color stateColor = Accent;
        internal void SetContext(string text, string detail, Color color)
        {
            if (state == text && hint == detail && stateColor == color) return;
            state = text; hint = detail; stateColor = color;
            AccessibleDescription = state + ". " + hint;
            Invalidate();
        }
        internal int ChoiceHeight;
        internal int TitleTop { get { return Math.Max(5,Math.Min((Height-260)*2/3,Height-247-ChoiceHeight)); } }
        internal Artwork()
        {
            DoubleBuffered = true; ResizeRedraw = true; AccessibleName = "Grand Theft Auto VI";
            using (var stream = typeof(Launcher).Assembly.GetManifestResourceStream("Larp.Coast.jpg"))
            using (var image = Image.FromStream(stream)) art = new Bitmap(image);
        }
        protected override void OnPaint(PaintEventArgs e)
        {
            var g = e.Graphics;
            if (Width < 1 || Height < 1) return;
            if (backdrop == null || backdrop.Size != ClientSize) {
                if(backdrop!=null) backdrop.Dispose();
                backdrop=new Bitmap(Width,Height);
                float scale=Math.Max(Width/(float)art.Width, Height/(float)art.Height);
                float w=art.Width*scale,h=art.Height*scale;
                using(var painter=Graphics.FromImage(backdrop))
                using(var fade=new LinearGradientBrush(ClientRectangle,Color.FromArgb(152,19,12,23),Color.FromArgb(0,19,12,23),0f)) {
                    painter.InterpolationMode=InterpolationMode.HighQualityBilinear;
                    painter.DrawImage(art,(Width-w)*.55f,(Height-h)*.52f,w,h);
                    if (Section == null) {
                        fade.InterpolationColors = new ColorBlend {
                            Positions = new float[] { 0, .39f, .78f, 1 },
                            Colors = new Color[] { Color.FromArgb(240,20,14,28), Color.FromArgb(175,37,20,42),
                                Color.FromArgb(24,33,18,31), Color.Transparent }
                        };
                    }
                    painter.FillRectangle(fade,ClientRectangle);
                    if (Section != null) using (var veil=new SolidBrush(Color.FromArgb(94,28,18,38))) painter.FillRectangle(veil,ClientRectangle);
                    if (Section == null) using (var shadow = new LinearGradientBrush(ClientRectangle,
                        Color.FromArgb(0,24,15,30),Color.FromArgb(145,24,15,30),90f))
                        painter.FillRectangle(shadow,ClientRectangle);
                }
            }
            g.DrawImageUnscaled(backdrop,0,0);
            int left = 36;
            if (Section != null) {
                using (var small = new Font("Segoe UI Semibold",9))
                    DrawLineOfText(g, "LARP   /   CINEMA", small, Accent,new Rectangle(left,10,Width-80,22));
                using (var face = new Font("Segoe UI Semibold",27))
                    DrawLineOfText(g,Section,face,Paper,new Rectangle(left,33,Width-180,50));
                return;
            }
            int y=TitleTop;
            g.SmoothingMode=SmoothingMode.AntiAlias;
            using (var caption = new Font("Segoe UI Semibold",9)) {
                int pillWidth=TextRenderer.MeasureText(state,caption).Width+35;
                using (var path=RoundedPath(new RectangleF(left,y,pillWidth,26),13))
                using (var fill=new SolidBrush(Color.FromArgb(188,27,21,33)))
                using (var edge=new Pen(Color.FromArgb(115,stateColor))) {
                    g.FillPath(fill,path);g.DrawPath(edge,path);
                }
                using (var dot=new SolidBrush(stateColor)) g.FillEllipse(dot,left+11,y+10,6,6);
                DrawLineOfText(g,state,caption,Paper,new Rectangle(left+23,y,pillWidth-23,26));
            }
            // The numeral and the two title lines share one optical baseline.
            using (var numeral = new GraphicsPath())
            using (var family = new FontFamily("Georgia"))
            using (var face = new Font("Segoe UI Black",32,FontStyle.Bold)) {
                numeral.AddString("VI",family,(int)FontStyle.Bold,129,new PointF(-10,-10),StringFormat.GenericTypographic);
                RectangleF bounds=numeral.GetBounds();
                using(var align=new Matrix()) {
                    align.Translate(left-bounds.Left,y+41-bounds.Top);
                    numeral.Transform(align);
                }
                bounds=numeral.GetBounds();
                using (var ink=new LinearGradientBrush(bounds,Color.FromArgb(255,220,167),Color.FromArgb(238,120,161),85f))
                    g.FillPath(ink,numeral);
                int tx=(int)Math.Ceiling(bounds.Right)+17;
                // Read the title in its natural order with the numeral as a separate mark.
                DrawLineOfText(g,"GRAND THEFT",face,Paper,new Rectangle(tx,y+38,Width-tx-16,54));
                DrawLineOfText(g,"AUTO",face,Paper,new Rectangle(tx,y+82,Width-tx-16,52));
            }
            using(var body=new Font("Segoe UI",11))
                DrawLineOfText(g,hint,body,Paper,new Rectangle(left,y+145,Width-left*2,27));
        }
        protected override void Dispose(bool disposing) { if (disposing) { art.Dispose(); if(backdrop!=null)backdrop.Dispose(); } base.Dispose(disposing); }
    }

    private void BuildInterface()
    {
        var frame = new TableLayoutPanel { Dock = DockStyle.Fill, ColumnCount = 1, RowCount = 3, Margin = Padding.Empty };
        Controls.Add(frame);
        frame.ColumnStyles.Add(new ColumnStyle(SizeType.Percent, 100));
        frame.RowStyles.Add(new RowStyle(SizeType.Absolute, 58));
        frame.RowStyles.Add(new RowStyle(SizeType.Percent, 100));
        frame.RowStyles.Add(new RowStyle(SizeType.Absolute, 44));
        var header = new CanvasPanel { Dock = DockStyle.Fill, Margin = Padding.Empty, BackColor = Rail };
        frame.Controls.Add(header, 0, 0);
        EnableDrag(header);
        var brand = MakeLabel("◢ LARP", 18, Accent, true);
        brand.Location = new Point(29, 12); header.Controls.Add(brand); EnableDrag(brand);

        int[] destinations = { 0, 3, 4, 2 };
        string[] titles = { "Biblioteca", "Configurações", "Sistema e logs", "Atualizações" };
        var nav = new NavButton[titles.Length];
        int x = 153;
        for (int i = 0; i < nav.Length; i++)
        {
            int target = destinations[i];
            nav[i] = new NavButton(titles[i]); nav[i].SetBounds(x, 9, i == 0 ? 100 : 123, 38);
            nav[i].Click += delegate { navigatePage(target); }; header.Controls.Add(nav[i]); Round(nav[i], 10); x += nav[i].Width + 4;
        }
        updateNav = nav[3];
        releaseChip.TextAlign = ContentAlignment.MiddleCenter; releaseChip.Padding = Padding.Empty;
        releaseChip.Font = new Font("Segoe UI Semibold", 9);
        releaseChip.Click += delegate { navigatePage(2); }; header.Controls.Add(releaseChip);
        var searchButton = MakeButton("Buscar   Ctrl K", 132, false);
        searchButton.TextAlign = ContentAlignment.MiddleCenter; searchButton.Padding = Padding.Empty;
        searchButton.AccessibleName = "Buscar no launcher (Ctrl K)";
        searchButton.Click += delegate { OpenSearch(); }; header.Controls.Add(searchButton);
        var minimize = HeaderButton(header, "−", "Minimizar", delegate { WindowState = FormWindowState.Minimized; });

        var close = HeaderButton(header, "×", "Fechar launcher", Close);
        Action placeHeader = delegate {
            int right = header.ClientSize.Width - 8;
            close.SetBounds(right - 40, 9, 40, 38); minimize.SetBounds(right - 83, 9, 39, 38);
            releaseChip.SetBounds(right - 280, 12, 185, 32);
            bool showRelease = releaseChip.Left > nav[3].Right + 95;
            releaseChip.Visible = showRelease;
            int edge = showRelease ? releaseChip.Left - 8 : minimize.Left - 8;
            int room = Math.Min(132,edge-nav[3].Right-7);
            searchButton.Visible = room >= 65;
            searchButton.Text = room >= 118 ? "Buscar   Ctrl K" : "Buscar";
            searchButton.SetBounds(edge-Math.Max(1,room),12,Math.Max(1,room),32);
        };
        header.Resize += delegate { placeHeader(); }; placeHeader();

        var host = new CanvasPanel { Dock = DockStyle.Fill, Margin = Padding.Empty };
        frame.Controls.Add(host, 0, 1);
        var footer = new Panel { Dock = DockStyle.Fill, BackColor = Rail, Margin = Padding.Empty, Padding = new Padding(26,4,16,4) };
        frame.Controls.Add(footer, 0, 2);
        status.AutoSize = false; status.Dock = DockStyle.Fill; status.TextAlign = ContentAlignment.MiddleLeft;
        status.Font = new Font("Segoe UI", 9);
        footer.Controls.Add(status);
        elapsedLabel = MakeLabel("", 9, Mint);
        elapsedLabel.AutoSize = false;
        elapsedLabel.Width = 185;
        elapsedLabel.Dock = DockStyle.Right;
        elapsedLabel.TextAlign = ContentAlignment.MiddleRight;
        footer.Controls.Add(elapsedLabel);
        var activity = MakeButton("Atividade   ↗", 115, false);
        activity.TextAlign = ContentAlignment.MiddleCenter; activity.Dock = DockStyle.Right; activity.Click += delegate { navigatePage(6); }; footer.Controls.Add(activity);
        status.TextChanged += delegate { RecordActivity(status.Text); };
        status.Text = InstallationError() ?? "Pronto para jogar.";

        editor = new ConfigEditor(this);
        var pages = new Control[] { BuildHome(), BuildCachePage(), BuildReleasePage(), editor, BuildSystemPanel(),
            BuildLogPage(), BuildActivityPage(), BuildHistoryPage(false), BuildHistoryPage(true), BuildNavigationSearch(), BuildSavePage(), BuildLauncherNotes() };
        var deck = new CanvasPanel { Dock = DockStyle.Fill, Margin = Padding.Empty };
        var banner = new Artwork { Section = "Biblioteca", Dock = DockStyle.Top, Height = 96 };
        Round(banner, 12);
        var back = MakeButton("←   Voltar", 104, false);
        back.TextAlign = ContentAlignment.MiddleCenter; back.Padding = Padding.Empty;
        back.AccessibleDescription = "Voltar à tela anterior (Alt + seta para a esquerda)";
        back.Click += delegate { if (goBack != null) goBack(); };
        banner.Controls.Add(back);
        banner.Resize += delegate { back.SetBounds(banner.Width-125, 27, 104, 38); };
        var tabs = new FlowLayoutPanel { Dock = DockStyle.Top, Height = 49, Padding = new Padding(25,5,0,0), WrapContents = false };
        host.Controls.Add(deck); host.Controls.Add(tabs); host.Controls.Add(banner);
        foreach (Control page in pages) { page.Visible = false; page.Dock = DockStyle.None; deck.Controls.Add(page); }
        var history = new System.Collections.Generic.Stack<int>();
        bool returning = false;
        goBack = delegate {
            if (history.Count == 0) return;
            returning = true;
            try { navigatePage(history.Pop()); } finally { returning = false; }
        };
        int active = -1; var motion = new Stopwatch();
        Action place = delegate {
            if (active < 0) return;
            int pad = active == 0 ? 0 : 26, top = active == 0 ? 0 : 8;
            pages[active].SetBounds(pad, top, Math.Max(1, deck.Width - pad*2), Math.Max(1,deck.Height-top*2));
        };
        deck.Resize += delegate { place(); };
        navigationTimer.Tick += delegate {
            double rest = Math.Pow(1 - Math.Min(1, motion.Elapsed.TotalMilliseconds / 175), 3);
            pages[active].Left = (active == 0 ? 0 : 26) + (int)Math.Round(12 * rest);
            if (rest == 0) navigationTimer.Stop();
        };
        navigatePage = page =>
        {
            if (active == page) return;
            if (page == 0) history.Clear();
            else if (active >= 0 && !returning) history.Push(active);
            bool animate = interactive && active >= 0 && SystemInformation.IsMenuAnimationEnabled;
            navigationTimer.Stop();
            if (active >= 0) pages[active].Hide();
            active = page;
            banner.Visible = page != 0; banner.Section = pageNames[page]; banner.Invalidate();
            pageTitle.Text = pageNames[page];
            bool sys = page == 4 || page == 5 || page == 6;
            bool releases = page == 2 || page == 7 || page == 8;
            tabs.SuspendLayout();
            while(tabs.Controls.Count > 0) tabs.Controls[0].Dispose();
            tabs.Visible = sys || releases;
            if (tabs.Visible) {
                var ids = sys ? new[]{4,5,6} : new[]{2,7,8};
                var labels = sys ? new[]{"Visão geral","Prévia dos logs","Atividade"} : new[]{"Verificar atualização","Histórico deste PC","Versões do projeto"};
                for(int i=0;i<ids.Length;i++) {
                    int target=ids[i]; var button=MakeButton(labels[i], 153, false);
                    button.Width = target == 2 ? 176 : 153; button.TextAlign = ContentAlignment.MiddleCenter;
                    button.Height=33; button.ForeColor=target==page ? Accent : Muted;
                    button.BackColor=target==page ? Surface : Background;
                    button.Click+=delegate{navigatePage(target);}; tabs.Controls.Add(button);
                }
            }
            tabs.ResumeLayout(); host.PerformLayout(); place(); pages[page].Show();
            int selected = page == 9 ? -1 : sys ? 2 : (releases || page==11) ? 3 : (page==3 || page==10) ? 1 : 0;
            for(int i=0;i<nav.Length;i++){nav[i].Current=i==selected;nav[i].Invalidate();}
            if(animate){pages[page].Left+=12;motion.Restart();navigationTimer.Start();}
            if(page==0 || page==1) RefreshDashboard();
            if(page==1 && IsHandleCreated) CheckCacheReadiness();
            if(page==3) editor.OpenPage();
            if(page==10) RefreshSavePage();
            if(page==4 && IsHandleCreated) RefreshSystemPanel();
            if(page==7) RememberVersion(false);
            if(page==7 || page==8) RefreshHistory();
            if(page==8 && interactive && (checkedAt==default(DateTime) || remoteTags.Count<2)) StartUpdate(false);
        };
        ReadLastSession(); LoadPreferences(); navigatePage(0); RefreshReleaseView(); UpdatePlayButton();
        Shown += delegate { if (NeedsInitialCache()) CheckCacheReadiness(); };
        Shown += delegate {
            RefreshHardware();
            if(interactive) { DetectGameFolder(); status.Text = InstallationError() ?? "Pronto para jogar."; RememberVersion(false); DetectExternalSession(); activityTimer.Start(); releaseTimer.Start(); }
            if (interactive) { ReadAppUpdateResult(); if (autoCheck.Checked) QueryAppUpdate(false); }
            if(interactive && autoCheck.Checked && !NeedsPortInstallation()) StartUpdate(false);
        };
        activityTimer.Tick += delegate { DetectExternalSession(); };
        releaseTimer.Tick += delegate { if (autoCheck.Checked && session == null && !appApplying) { QueryAppUpdate(false); if (!NeedsPortInstallation()) StartUpdate(false); } };
    }

    private Control BuildNavigationSearch()
    {
        var panel = new Panel { Padding = new Padding(16), BackColor = Surface };
        Round(panel,12);
        navigationSearch = new TextBox { Font = new Font("Segoe UI",13), BackColor = Rail,
            ForeColor = Paper, BorderStyle = BorderStyle.None, Dock = DockStyle.Fill,
            AccessibleName = "Pesquisar telas e recursos" };
        var input = new Panel { Dock = DockStyle.Top, Height = 43, BackColor = Rail, Padding = new Padding(12,8,12,6) };
        Round(input,8); input.Controls.Add(navigationSearch);
        var results = new ListBox { BackColor = Surface, ForeColor = Paper, Font = new Font("Segoe UI",11),
            AccessibleName = "Resultados da busca" };
        StyleList(results); results.ItemHeight = 34;
        var scroll = new ScrollFrame(results) { Dock = DockStyle.Fill };
        var count = MakeLabel("",9,Muted); count.Dock=DockStyle.Top; count.Height=32; count.AutoSize=false;
        count.TextAlign=ContentAlignment.MiddleLeft;
        panel.Controls.Add(scroll); panel.Controls.Add(count); panel.Controls.Add(input);
        string[] labels = { "Biblioteca", "Cache de shaders · instalar preparador e compilar pipelines", "Atualizações do port e do launcher",
            "Ajustes rápidos", "Hardware e diagnóstico", "Prévia dos logs ao vivo", "Atividade desta sessão",
            "Histórico de atualizações", "Versões do port para instalar", "Pasta do jogo · detectar e configurar caminhos",
            "Gráficos", "Controles do jogo" };
        int[] pages = { 0,1,2,3,4,5,6,7,8,3,3,3 };
        var compare = System.Globalization.CultureInfo.GetCultureInfo("pt-BR").CompareInfo;
        Action filter = delegate {
            results.BeginUpdate(); results.Items.Clear();
            string query=navigationSearch.Text.Trim();
            foreach (string label in labels)
                if (compare.IndexOf(label,query,System.Globalization.CompareOptions.IgnoreCase |
                    System.Globalization.CompareOptions.IgnoreNonSpace) >= 0) results.Items.Add(label);
            if (results.Items.Count > 0) results.SelectedIndex=0;
            results.EndUpdate();
            count.Text = results.Items.Count == 0 ? "Nenhum resultado. Tente outra palavra." : results.Items.Count + " resultado(s)   ·   Enter para abrir";
        };
        Action open = delegate {
            int index=Array.IndexOf(labels,results.SelectedItem as string);
            if (index < 0) return;
            if (pages[index] == 3) OpenConfigGroup(index == 9 ? "Caminhos" : index == 10 ? "Gráficos" : index == 11 ? "Controles" : "Ajustes rápidos");
            else navigatePage(pages[index]);
        };
        navigationSearch.TextChanged += delegate { filter(); };
        navigationSearch.KeyDown += delegate(object sender,KeyEventArgs e) {
            if (e.KeyCode == Keys.Enter) { e.SuppressKeyPress=true; open(); }
            if ((e.KeyCode == Keys.Down || e.KeyCode == Keys.Up) && results.Items.Count > 0) {
                e.SuppressKeyPress=true; results.SelectedIndex=Math.Max(0,Math.Min(results.Items.Count-1,results.SelectedIndex+(e.KeyCode==Keys.Down?1:-1)));
            }
        };
        results.KeyDown += delegate(object sender,KeyEventArgs e) { if (e.KeyCode == Keys.Enter) { e.SuppressKeyPress=true; open(); } };
        results.MouseClick += delegate(object sender,MouseEventArgs e) { if (e.Button==MouseButtons.Left && results.IndexFromPoint(e.Location)>=0) open(); };
        filter(); return panel;
    }

    private Control BuildHome()
    {
        var grid = new TableLayoutPanel { RowCount=2, ColumnCount=3, Margin=Padding.Empty };
        foreach(int weight in new[]{34,35,31}) grid.ColumnStyles.Add(new ColumnStyle(SizeType.Percent, weight));
        grid.RowStyles.Add(new RowStyle(SizeType.Percent,100)); grid.RowStyles.Add(new RowStyle(SizeType.Absolute,112));
        cover = new Artwork { Dock=DockStyle.Fill, Margin=new Padding(14,3,14,0) }; Round(cover,18);
        grid.Controls.Add(cover,0,0);grid.SetColumnSpan(cover,3);
        profileChoice.Items.AddRange(new object[]{"Xbox Series S","Xbox Series X"});
        profileChoice.AccessibleName="Perfil de execução";profileChoice.SelectedIndex=0;
        play.Text="▶   Jogar";play.Font=new Font("Segoe UI",12,FontStyle.Bold); play.AccessibleName="Jogar";
        homeShortcut = MakeButton("Ajustes rápidos", 160, false);
        homeShortcut.TextAlign = ContentAlignment.MiddleCenter;
        homeShortcut.Padding = Padding.Empty;
        homeShortcut.Click += delegate {
            if (gameProcess != null) navigatePage(5);
            else if (compilerAvailable) navigatePage(1);
            else OpenConfigGroup("Ajustes rápidos");
        };
        Round(homeShortcut,9); Round(play,9);
        cover.Controls.Add(play);cover.Controls.Add(profileChoice);cover.Controls.Add(homeShortcut);
        intro.BackColor=Color.FromArgb(43,32,43); intro.Padding=new Padding(6,3,6,3); Round(intro,7);
        Action placeLaunch = delegate {
            cover.ChoiceHeight = profileChoice.Height - ChoiceField.ClosedHeight;
            int y=cover.TitleTop+180;
            play.SetBounds(37,y,175,44);profileChoice.SetBounds(228,y+6,168,profileChoice.Height);
            homeShortcut.SetBounds(gameProcess != null ? 228 : 410,y+6,164,32);
            cover.Invalidate();
        };
        cover.Resize += delegate { placeLaunch(); };
        profileChoice.SizeChanged += delegate { placeLaunch(); };
        dashboardCache=new SummaryTile("Cache de shaders","\uE81E");
        dashboardHardware=new SummaryTile("Placa de vídeo","\uE7F4");
        versionTile=new SummaryTile("Runtime instalado","\uE896");
        var tiles=new[]{dashboardCache,dashboardHardware,versionTile};
        var shelf = new TableLayoutPanel { Dock=DockStyle.Fill, BackColor=Line, Margin=new Padding(14,9,14,6), ColumnCount=3, RowCount=1 };
        foreach(int weight in new[]{34,35,31}) shelf.ColumnStyles.Add(new ColumnStyle(SizeType.Percent,weight));
        shelf.RowStyles.Add(new RowStyle(SizeType.Percent,100));
        grid.Controls.Add(shelf,0,1); grid.SetColumnSpan(shelf,3); Round(shelf,14);
        for(int i=0;i<tiles.Length;i++){tiles[i].Margin=new Padding(0,0,i<tiles.Length-1 ? 1 : 0,0); shelf.Controls.Add(tiles[i],i,0);}
        dashboardCache.Click+=delegate{navigatePage(1);};dashboardHardware.Click+=delegate{navigatePage(4);};
        versionTile.Click+=delegate{navigatePage(releaseState == "available" || NeedsPortInstallation() || releaseState == "recovery" ? 2 : 7);};
        return grid;
    }

    private static TableLayoutPanel DetailPage()
    {
        var grid = new TableLayoutPanel { RowCount = 3, ColumnCount = 1, Margin = Padding.Empty };
        grid.ColumnStyles.Add(new ColumnStyle(SizeType.Percent, 100));
        grid.RowStyles.Add(new RowStyle(SizeType.Absolute, 174));
        grid.RowStyles.Add(new RowStyle(SizeType.Absolute, 108));
        grid.RowStyles.Add(new RowStyle(SizeType.Percent, 100));
        return grid;
    }

    private static Panel DetailCard(TableLayoutPanel grid, int row)
    {
        var card = new Panel { Dock = DockStyle.Fill, Margin = new Padding(0, 0, 0, 10), BackColor = Surface };
        Round(card,12); grid.Controls.Add(card, 0, row); return card;
    }

    private static Label CardLine(Panel card, string text, float size, Color ink, int top, int height, bool bold = false)
    {
        var label = MakeLabel(text, size, ink, bold);
        label.AutoSize = false;
        label.SetBounds(22, top, Math.Max(1, card.Width - 44), height);
        card.Resize += delegate { label.Width = Math.Max(1, card.Width - 44); };
        card.Controls.Add(label); return label;
    }

    private Label cacheEstimate;

    private Control BuildCachePage()
    {
        var grid = new TableLayoutPanel { RowCount = 2, ColumnCount = 2, Margin = Padding.Empty };
        grid.ColumnStyles.Add(new ColumnStyle(SizeType.Percent, 65));
        grid.ColumnStyles.Add(new ColumnStyle(SizeType.Percent, 35));
        grid.RowStyles.Add(new RowStyle(SizeType.Percent, 100));
        grid.RowStyles.Add(new RowStyle(SizeType.Absolute, 76));

        var summary = DetailCard(grid, 0);
        summary.Margin = new Padding(0, 0, 10, 10);
        CardLine(summary, "CACHE DE SHADERS", 10, Accent, 22, 24, true);
        cacheSummary = CardLine(summary, "Preparação offline", 22, Paper, 53, 52, true);
        cacheEstimate = CardLine(summary, "", 11, Accent, 128, 27, true);
        cacheHistory = CardLine(summary, "", 11, Muted, 160, 84);
        cacheProgress.Maximum = 1000;
        cacheProgress.Visible = false;
        summary.Controls.Add(cacheProgress);
        summary.Resize += delegate {
            cacheProgress.SetBounds(22, 112, Math.Max(10, summary.Width - 44), 8);
        };

        var probe = new Panel { Dock = DockStyle.Fill, BackColor = Surface, Margin = new Padding(0, 0, 0, 10) };
        Round(probe, 12);
        grid.Controls.Add(probe, 1, 0);
        CardLine(probe, "Verificação da instalação", 14, Paper, 20, 36, true);
        cacheReadiness = CardLine(probe, "Verificando instalação e compilador offline…", 11, Muted, 65, 90);
        verifyCache = MakeButton("Verificar instalação", 170, false);
        verifyCache.Location = new Point(21, 148);
        verifyCache.Click += delegate { if (compilerAvailable) InstallCompiler(); else CheckCacheReadiness(); };
        probe.Controls.Add(verifyCache);

        var controls = DetailCard(grid, 1);
        grid.SetColumnSpan(controls, 2);
        controls.Controls.Add(prepare);
        prepare.Location = new Point(15, 12);
        var paths = MakeButton("Caminhos", 104, false);
        paths.Location = new Point(196, 12);
        paths.Click += delegate { OpenConfigGroup("Caminhos"); };
        controls.Controls.Add(paths);
        var threads = MakeLabel("Threads de compilação", 10, Muted);
        controls.Controls.Add(threads);
        workers.Items.AddRange(new object[] { "Automático", "2", "4", "6", "8" });
        workers.SizeChanged += delegate { grid.RowStyles[1].Height = 76 + workers.Height - ChoiceField.ClosedHeight; };
        workers.SelectedIndex = 0;
        workers.AccessibleName = "Threads de compilação";
        controls.Controls.Add(workers);
        controls.Resize += delegate {
            workers.SetBounds(controls.Width - 162, 17, 146, workers.Height);
            threads.Location = new Point(workers.Left - threads.Width - 12, 22);
        };
        return grid;
    }
}
