using System;
using System.Collections.Generic;
using System.Diagnostics;
using System.Drawing;
using System.Globalization;
using System.IO;
using System.Linq;
using System.Text;
using System.Text.RegularExpressions;
using System.Windows.Forms;
using System.Xml;

internal sealed partial class Launcher
{
    private sealed class Option
    {
        public string File, Section, Key, Value, Draft, Help;
        public string[] Choices;
    }

    private sealed class ConfigEditor : Panel
    {
        private readonly Launcher owner;
        private readonly List<Option> options = new List<Option>();
        private Dictionary<string,string[]> runtimeChoices;
        private readonly Dictionary<string, string> snapshots = new Dictionary<string, string>(StringComparer.OrdinalIgnoreCase);
        private readonly ComboBox category = new ComboBox { DropDownStyle = ComboBoxStyle.DropDownList, Width = 155 };
        private readonly TextBox search = new TextBox { Width = 225 };
        private readonly ListBox list = new ListBox { Dock = DockStyle.Fill, BackColor = Surface, ForeColor = Color.White, BorderStyle = BorderStyle.None };
        private readonly ChoiceField value = new ChoiceField { Width = 230 };
        private readonly TextBox detail = new TextBox { Multiline=true, ReadOnly=true, WordWrap=true, ScrollBars=ScrollBars.Vertical, BorderStyle=BorderStyle.None, BackColor=Surface, ForeColor=Muted, AccessibleName="Descrição do ajuste" };
        private readonly Button detectGame = MakeButton("Detectar pasta do GTA", 194, true);
        private readonly Button browse = MakeButton("Selecionar pasta", 143, false);
        private const string Rtx5060Preset = "RTX 5060 · 1080p / 16 GB";
        private readonly ChoiceField preset = new ChoiceField { Width = 201 };
        private readonly TableLayoutPanel quickRows = new TableLayoutPanel { Dock = DockStyle.Fill, AutoScroll = true, ColumnCount = 2, BackColor = Surface, Padding = new Padding(18, 8, 18, 8) };
        private readonly Dictionary<Option, ChoiceField> quickValues = new Dictionary<Option, ChoiceField>();
        private bool refreshing;
        private bool loaded;
        private static readonly Regex Assignment = new Regex(@"^(\s*)([a-zA-Z0-9_]+)(\s*=\s*)([^;#]*?)(\s*(?:[;#].*)?)$");
        private static readonly Regex ChoicesPattern = new Regex(@"^Values:\s*(.+?)(?:\.\s+[A-Z]|\.$|$)", RegexOptions.IgnoreCase);
        private static readonly Dictionary<string, string> Names = new Dictionary<string, string>
        {
            { "language", "Idioma" }, { "hud_scale", "Escala da interface" }, { "hud_placement", "Posição da interface" },
            { "exposure", "Exposição" }, { "first_person", "Primeira pessoa" },
            { "resolution", "Resolução" }, { "frame_rate", "Limite de FPS" },
            { "upscaler", "Upscaler" }, { "upscaler_mode", "Modo de upscaling" },
            { "upscaler_sharpening", "Nitidez do upscaler" }, { "texture_detail", "Detalhe das texturas" },
            { "frame_generation", "Geração de quadros" }, { "frame_generator", "Gerador de quadros" },
            { "motion_blur", "Desfoque de movimento" }, { "stream_budget", "Memória de streaming (MB)" },
            { "fsr_fg_version", "Versão do FSR Frame Generation" }, { "sync_interval", "Intervalo de sincronização" },
            { "rt_directional_shadows", "Sombras RT do sol" }, { "rt_local_shadows", "Sombras RT locais" },
            { "global_illumination_quality", "Iluminação global" }, { "pipeline_cache_dir", "Pasta dos pipelines" },
            { "keep_graphics_pipelines", "Manter pipelines gráficos na RAM" }, { "game_dir", "Pasta do jogo" },
            { "sensitivity", "Sensibilidade do mouse" }, { "invert_y", "Inverter eixo vertical" }
        };

        internal ConfigEditor(Launcher launcher)
        {
            owner = launcher;
            Dock = DockStyle.Fill;
            Margin = Padding.Empty;
            BackColor = Background;
            var grid = new TableLayoutPanel { Dock = DockStyle.Fill, ColumnCount = 2, RowCount = 4, Margin = Padding.Empty };
            grid.ColumnStyles.Add(new ColumnStyle(SizeType.Percent, 44));
            grid.ColumnStyles.Add(new ColumnStyle(SizeType.Percent, 56));
            grid.RowStyles.Add(new RowStyle(SizeType.Absolute, 46));
            grid.RowStyles.Add(new RowStyle(SizeType.Absolute, 38));
            grid.RowStyles.Add(new RowStyle(SizeType.Percent, 100));
            grid.RowStyles.Add(new RowStyle(SizeType.Absolute, 50));
            Controls.Add(grid);

            var filters = new FlowLayoutPanel { Dock = DockStyle.Fill, Margin = Padding.Empty, WrapContents = false };
            category.Items.AddRange(new object[] { "Gráficos", "Ajustes rápidos", "Avançadas", "Inicialização", "Controles", "Caminhos", "Todas" });
            category.SelectedIndex = 0;
            search.BackColor = Surface;
            search.ForeColor = Color.White;
            search.BorderStyle = BorderStyle.FixedSingle;
            search.AccessibleName = "Buscar configuração";
            var categories = new FlowLayoutPanel { Dock = DockStyle.Fill, WrapContents = false, Margin = Padding.Empty };
            foreach (string group in new[] { "Ajustes rápidos", "Gráficos", "Inicialização", "Controles", "Caminhos", "Avançadas", "Todas" }) {
                string name = group;
                var tab = MakeButton(name, name == "Ajustes rápidos" ? 137 : name == "Inicialização" ? 114 : 97, false);
                tab.Height = 34;
                tab.Padding = Padding.Empty;
                tab.TextAlign = ContentAlignment.MiddleCenter;
                tab.Click += delegate { category.SelectedItem = name; };
                categories.Controls.Add(tab);
            }
            grid.Controls.Add(categories, 0, 0);
            grid.SetColumnSpan(categories, 2);
            filters.Controls.Add(MakeLabel("Buscar", 10, Muted));
            filters.Controls.Add(search);
            launcher.intro.Margin = new Padding(12, 2, 3, 0);
            filters.Controls.Add(launcher.intro);
            grid.Controls.Add(filters, 0, 1);
            grid.SetColumnSpan(filters, 2);

            var optionsPane = new Panel { Dock = DockStyle.Fill, Margin = new Padding(0, 0, 8, 0), BackColor = Surface };
            Round(optionsPane, 12);
            list.IntegralHeight = false;
            var listFrame = new ScrollFrame(list);
            optionsPane.Controls.Add(listFrame);
            quickRows.ColumnStyles.Add(new ColumnStyle(SizeType.Percent, 55));
            quickRows.ColumnStyles.Add(new ColumnStyle(SizeType.Percent, 45));
            var quickFrame = new ScrollFrame(quickRows);
            optionsPane.Controls.Add(quickFrame);
            grid.Controls.Add(optionsPane, 0, 2);
            var side = new TableLayoutPanel { Dock = DockStyle.Fill, BackColor = Surface, ColumnCount = 1, RowCount = 4, Padding = new Padding(19) };
            side.RowStyles.Add(new RowStyle(SizeType.Absolute, 30));
            side.RowStyles.Add(new RowStyle(SizeType.Absolute, 47));
            side.RowStyles.Add(new RowStyle(SizeType.Percent, 100));
            side.RowStyles.Add(new RowStyle(SizeType.AutoSize));
            side.Controls.Add(MakeLabel("Ajuste selecionado", 11, Accent, true), 0, 0);
            value.SizeChanged += delegate { side.RowStyles[1].Height = value.Height + 12; };
            value.AccessibleName = "Valor da configuração";
            value.Dock = DockStyle.Top;
            side.Controls.Add(value, 0, 1);
            detail.Multiline = true;
            detail.Dock = DockStyle.Fill;
            side.Controls.Add(new ScrollFrame(detail), 0, 2);
            var pathActions = new FlowLayoutPanel { AutoSize = true, Dock = DockStyle.Fill, Margin = Padding.Empty };
            pathActions.Controls.Add(detectGame);
            pathActions.Controls.Add(browse);
            side.Controls.Add(pathActions, 0, 3);
            var rightPane = new Panel { Dock = DockStyle.Fill, Margin = Padding.Empty, BackColor = Surface };
            var presetPane = new FlowLayoutPanel { Dock = DockStyle.Fill, FlowDirection = FlowDirection.TopDown, WrapContents = false, AutoScroll = true, Padding = new Padding(20, 14, 20, 12), BackColor = Surface };
            Round(rightPane, 12);
            rightPane.Controls.Add(side);
            var presetFrame = new ScrollFrame(presetPane);
            rightPane.Controls.Add(presetFrame);
            presetPane.Controls.Add(MakeLabel("Preset gráfico", 14, Paper, true));
            var hint = MakeLabel("Para o preset RTX 5060, selecione Xbox Series S na Biblioteca. Revise os valores antes de salvar.", 10, Muted);
            hint.MaximumSize = new Size(325, 0);
            hint.Margin = new Padding(3, 8, 3, 10);
            presetPane.Controls.Add(hint);
            grid.Controls.Add(rightPane, 1, 2);

            var actions = new FlowLayoutPanel { Dock = DockStyle.Fill, Margin = Padding.Empty, WrapContents = false };
            save = MakeButton("Salvar alterações", 158, true);
            var reload = MakeButton("Recarregar", 100, false);
            var apply = MakeButton("Usar preset", 105, false);
            var capture = MakeButton("Guardar preset", 126, false);
            capture.AccessibleDescription = "Guarda uma cópia dos ajustes rápidos em Meu preset.";
            preset.Items.AddRange(new object[] { "1080p · Desempenho", "1440p · Equilibrado", "4K · Qualidade", Rtx5060Preset });
            preset.SizeChanged += delegate {
                if (preset.Parent == actions) grid.RowStyles[3].Height = 50 + preset.Height - ChoiceField.ClosedHeight;
            };
            preset.SelectedIndex = 1;
            if (File.Exists(PersonalPresetPath)) preset.Items.Add("Meu preset");
            preset.AccessibleName = "Preset gráfico";
            preset.Margin = new Padding(8, 11, 0, 0);
            actions.Controls.AddRange(new Control[] { save, reload, preset, apply, capture });
            grid.Controls.Add(actions, 0, 3);
            grid.SetColumnSpan(actions, 2);

            category.SelectedIndexChanged += delegate {
                foreach (Control tab in categories.Controls) {
                    bool selected = tab.Text == category.Text;
                    tab.BackColor = selected ? Surface : Background;
                    tab.ForeColor = selected ? Accent : Muted;
                }
                bool quick = category.Text == "Ajustes rápidos";
                filters.Visible = !quick;
                launcher.intro.Visible = category.Text == "Inicialização";
                grid.ColumnStyles[0].Width = quick ? 65 : 44;
                grid.ColumnStyles[1].Width = quick ? 35 : 56;
                if (quick) search.Clear();
                grid.RowStyles[1].Height = quick ? 0 : 38;
                preset.ResetExpansion();
                grid.RowStyles[3].Height = 50;
                quickFrame.Visible = presetFrame.Visible = quick;
                listFrame.Visible = side.Visible = !quick;
                var parent = quick ? presetPane : actions;
                parent.Controls.Add(preset);
                parent.Controls.Add(apply);
                actions.Controls.SetChildIndex(capture, actions.Controls.Count - 1);
                foreach (Button tab in categories.Controls) {
                    tab.ForeColor = tab.Text == category.Text ? Accent : Muted;
                    tab.BackColor = tab.Text == category.Text ? Surface : Background;
                }
                Filter();
            };
            search.TextChanged += delegate { Filter(); };
            list.SelectedIndexChanged += delegate { ShowOption(); };
            value.TextChanged += delegate
            {
                var option = list.SelectedItem as Option;
                if (!refreshing && option != null) { option.Draft = value.Text; RefreshChanges(); }
            };
            list.Format += delegate(object sender, ListControlConvertEventArgs e) { e.Value = DisplayName((Option)e.ListItem); };
            list.FormattingEnabled = true;
            list.DrawMode = DrawMode.OwnerDrawFixed;
            list.ItemHeight = 27;
            list.DrawItem += delegate(object sender, DrawItemEventArgs e)
            {
                if (e.Index < 0) return;
                bool selected = (e.State & DrawItemState.Selected) != 0;
                using (var brush = new SolidBrush(selected ? Color.FromArgb(63, 48, 65) : e.Index % 2 == 0 ? Surface : Color.FromArgb(38, 37, 49)))
                    e.Graphics.FillRectangle(brush, e.Bounds);
                if (selected)
                    using (var marker = new SolidBrush(Accent)) e.Graphics.FillRectangle(marker, e.Bounds.X, e.Bounds.Y, 3, e.Bounds.Height);
                var row = (Option)list.Items[e.Index];
                var bounds = Rectangle.Inflate(e.Bounds, -8, 0);
                TextRenderer.DrawText(e.Graphics, (row.Draft == row.Value ? "" : "•  ") + DisplayName(row), e.Font, bounds,
                    selected ? Accent : Color.White, TextFormatFlags.VerticalCenter | TextFormatFlags.EndEllipsis);
                e.DrawFocusRectangle();
            };
            save.Click += delegate { TryAction(Save); };
            reload.Click += delegate
            {
                if (options.Any(o => o.Value != o.Draft) &&
                    MessageBox.Show(this, "Descartar as edições pendentes?", "Recarregar configurações",
                        MessageBoxButtons.YesNo, MessageBoxIcon.Question) != DialogResult.Yes) return;
                TryAction(LoadOptions);
            };
            apply.Click += delegate { TryAction(UsePreset); };
            capture.Click += delegate {
                if (File.Exists(PersonalPresetPath) && MessageBox.Show(this, "Substituir Meu preset pelos ajustes rápidos atuais?",
                    "Guardar preset", MessageBoxButtons.YesNo, MessageBoxIcon.Question) != DialogResult.Yes) return;
                TryAction(delegate { StorePersonalPreset(PersonalPresetPath); });
            };
            detectGame.Click += async delegate
            {
                var option = list.SelectedItem as Option;
                if (option == null || option.Key != "game_dir") return;
                detectGame.Enabled = false;
                owner.status.Text = "Procurando game_scarlett_master.exe nas unidades locais…";
                try
                {
                    var matches = await System.Threading.Tasks.Task.Run((Func<List<string>>)FindGameOnLocalDrives);
                    if (IsDisposed || !options.Contains(option)) return;
                    if (matches.Count != 1)
                    {
                        if (matches.Count > 1)
                            MessageBox.Show(this, "Foram encontradas estas pastas. Use Selecionar pasta para escolher a correta."
                                + Environment.NewLine + Environment.NewLine + string.Join(Environment.NewLine,matches),
                                "Cópias do GTA encontradas", MessageBoxButtons.OK, MessageBoxIcon.Information);
                        owner.status.Text = matches.Count > 1 ? "Há mais de uma cópia do GTA." :
                            "GTA não encontrado nas unidades locais. Use Selecionar pasta para indicar o caminho.";
                        return;
                    }
                    option.Draft = matches[0];
                    if (list.SelectedItem == option) ShowOption();
                    RefreshChanges();
                    owner.status.Text = "Pasta do GTA encontrada. Clique em Salvar alterações.";
                }
                catch (Exception ex) { if (!IsDisposed) owner.status.Text = "Falha na busca. " + ex.Message; }
                finally { if (!IsDisposed) detectGame.Enabled = true; }
            };
            browse.Click += delegate
            {
                var selected = list.SelectedItem as Option;
                if (selected == null) return;
                using (var picker = new FolderBrowserDialog { Description = DisplayName(selected), ShowNewFolderButton = false })
                {
                    if (Directory.Exists(selected.Draft)) picker.SelectedPath = selected.Draft;
                    if (picker.ShowDialog(this) == DialogResult.OK) value.Text = picker.SelectedPath;
                }
            };
            category.SelectedItem = "Ajustes rápidos";
        }

        internal void OpenPage()
        {
            if (!loaded) TryAction(LoadOptions);
        }

        private readonly Button save;
        internal void OpenGroup(string group)
        {
            OpenPage();
            search.Clear();
            category.SelectedItem = group;
            Filter();
        }

        private void RefreshChanges()
        {
            int changes = options.Count(o => o.Draft != o.Value);
            save.Text = changes == 0 ? "Salvar alterações" : "Salvar alterações (" + changes + ")";
            save.Enabled = changes > 0;
            refreshing = true;
            foreach (var pair in quickValues) {
                if (pair.Value.Text == pair.Key.Draft) continue;
                pair.Value.Text = pair.Key.Draft;
            }
            refreshing = false;
            list.Invalidate();
        }

        private static bool IsQuickOption(Option o)
        {
            if (Path.GetFileName(o.File) == "options.ini") return o.Key == "frame_rate";
            return o.Section == "picture" && (o.Key == "resolution" || o.Key == "upscaler" ||
                o.Key == "upscaler_mode" || o.Key == "frame_generation" || o.Key == "texture_detail" || o.Key == "motion_blur");
        }

        private void TryAction(Action action)
        {
            try { action(); }
            catch (Exception error) { owner.status.Text = error.Message; }
        }

        private void LoadOptions()
        {
            options.Clear();
            snapshots.Clear();
            runtimeChoices = LoadRuntimeChoices(owner.ReadBuildLabel().Replace("Runtime ", ""));
            string location = Path.Combine(owner.root, "game-dir.txt");
            string game = File.Exists(location) ? File.ReadAllText(location).Trim() : "";
            snapshots.Add(location, File.Exists(location) ? File.ReadAllText(location) : null);
            Add(new Option { File = location, Section = "path", Key = "game_dir", Value = game,
                Help = "Selecione a pasta que contém game_scarlett_master.exe. Ao trocar de jogo, salve esse caminho primeiro e recarregue as opções." });
            string optionsPath = Path.Combine(owner.root, "options.ini");
            ReadIni(optionsPath);
            Ensure(optionsPath, "", "frame_rate", "60", "30,40,60", "Prevalece sobre o limite do menu F10.");
            Ensure(optionsPath, "", "stream_budget", "default", null, "Use default ou um inteiro positivo em MB.");
            Ensure(optionsPath, "", "fsr_fg_version", "default", null, "Use default ou uma versão numérica, como 3.1.");
            ReadIni(Path.Combine(owner.root, "controls.ini"));
            string settingsPath = TitleSettings(owner.root, game);
            if (settingsPath != null)
            {
                ReadIni(settingsPath);
                Ensure(settingsPath, "picture", "resolution", "default", null, "Resolução de saída. Vale na próxima inicialização.");
                Ensure(settingsPath, "picture", "upscaler", "default", null, "Escolha o upscaler compatível com a GPU.");
                Ensure(settingsPath, "picture", "upscaler_mode", "default", null, "Modo do upscaler.");
                Ensure(settingsPath, "picture", "frame_generation", "default", "default,off,2x,3x,4x,5x,6x", "Multiplicador de geração de quadros.");
                Ensure(settingsPath, "picture", "frame_generator", "default", "default,dlss,fsr,mvfg,ditto", "Tecnologia usada para gerar quadros.");
                Ensure(settingsPath, "picture", "reflex", "default", "default,off,on,boost", "Modo de baixa latência NVIDIA.");
                Ensure(settingsPath, "picture", "texture_detail", "default", "default,full,1 level down,2 levels down", "Detalhe das texturas em streaming.");
                Ensure(settingsPath, "layer", "pipeline_cache_dir", "default", null, "Pasta absoluta de cache. Use default para manter o cache local.");
            }
            loaded = true;
            BuildQuickRows();
            Filter();
            RefreshChanges();
        }

        private void BuildQuickRows()
        {
            quickRows.SuspendLayout();
            while (quickRows.Controls.Count > 0) quickRows.Controls[0].Dispose();
            quickValues.Clear();
            quickRows.RowStyles.Clear();
            quickRows.RowCount = 1;
            var title = MakeLabel("Imagem e desempenho", 14, Paper, true);
            quickRows.Controls.Add(title, 0, 0);
            quickRows.SetColumnSpan(title, 2);
            quickRows.RowStyles.Add(new RowStyle(SizeType.Absolute, 40));
            foreach (string key in new[] { "resolution", "upscaler", "upscaler_mode", "frame_rate", "frame_generation", "texture_detail", "motion_blur" }) {
                var option = options.FirstOrDefault(o => IsQuickOption(o) && o.Key == key);
                if (option == null) continue;
                var choice = new ChoiceField { Anchor = AnchorStyles.Top | AnchorStyles.Left | AnchorStyles.Right, AccessibleName = DisplayName(option) };
                choice.Editable = option.Choices == null;
                if (option.Choices != null) choice.Items.AddRange(option.Choices);
                var label = MakeLabel(DisplayName(option), 10, Paper);
                label.Anchor = AnchorStyles.Left;
                int row = quickRows.RowCount++;
                quickRows.RowStyles.Add(new RowStyle(SizeType.Absolute, 41));
                quickRows.Controls.Add(label, 0, row);
                quickRows.Controls.Add(choice, 1, row);
                choice.SizeChanged += delegate { if (row < quickRows.RowStyles.Count) quickRows.RowStyles[row].Height = choice.Height + 9; };
                quickValues.Add(option, choice);
                choice.TextChanged += delegate {
                    if (!refreshing) { option.Draft = choice.Text; RefreshChanges(); }
                };
            }
            quickRows.RowStyles.Add(new RowStyle(SizeType.Percent, 100));
            quickRows.RowCount++;
            quickRows.ResumeLayout();
        }

        private void Ensure(string file, string section, string key, string initial, string choices, string help)
        {
            var existing = options.FirstOrDefault(o => o.File == file && o.Section == section && o.Key == key);
            if (existing != null) {
                if (existing.Choices == null && choices != null && Path.GetFileName(file) == "options.ini") existing.Choices = choices.Split(',');
                return;
            }
            Add(new Option { File = file, Section = section, Key = key, Value = initial, Help = help,
                Choices = choices == null ? null : choices.Split(',') });
        }

        private void Add(Option option)
        {
            if (Path.GetFileName(option.File).Equals("settings.ini",StringComparison.OrdinalIgnoreCase)) {
                string[] choices;
                if (runtimeChoices.TryGetValue(option.Section+"."+option.Key,out choices)) option.Choices=choices;
                if (runtimeChoices.Count>0 && option.Section=="layer" && option.Key=="keep_graphics_pipelines") option.Choices=new[]{"default","off","on"};
            }
            option.Draft = option.Value;
            options.Add(option);
        }

        private static Dictionary<string,string[]> LoadRuntimeChoices(string build)
        {
            var values = new Dictionary<string,string[]>(StringComparer.OrdinalIgnoreCase);
            using (var stream = typeof(Launcher).Assembly.GetManifestResourceStream("Larp.RuntimeOptions.tsv"))
            using (var reader = new StreamReader(stream)) {
                string line;
                while ((line = reader.ReadLine()) != null) {
                    var f = line.Split('\t');
                    if (f[0] == build) values[f[1]+"."+f[2]] = f[3].Split(',');
                    else if (f[0]=="alias" && build=="v1.2.4-amd") {
                        string[] choices;
                        if (values.TryGetValue(f[1]+"."+f[3],out choices)) values[f[1]+"."+f[2]]=choices;
                    }
                }
            }
            return values;
        }

        private void ReadIni(string path)
        {
            string contents = File.Exists(path) ? File.ReadAllText(path) : null;
            snapshots[path] = contents;
            string section = "";
            var comments = new List<string>();
            foreach (string line in Lines(contents))
            {
                string trimmed = line.Trim();
                if (trimmed.StartsWith("[") && trimmed.EndsWith("]")) section = trimmed.Trim('[', ']');
                if (trimmed.StartsWith(";") || trimmed.StartsWith("#"))
                {
                    comments.Add(trimmed.Substring(1).Trim());
                    continue;
                }
                Match entry = Assignment.Match(line);
                if (entry.Success)
                {
                    string key = entry.Groups[2].Value;
                    string raw = entry.Groups[4].Value.Trim();
                    string allowed = comments.Select(c => ChoicesPattern.Match(c)).Where(m => m.Success)
                        .Select(m => m.Groups[1].Value).LastOrDefault();
                    string[] choices = AllowedChoices(allowed);
                    if (key == "frame_rate" && Path.GetFileName(path) == "options.ini") choices = new[] { "30", "40", "60" };
                    var previous = options.LastOrDefault(o => o.File == path && o.Key == key && o.Section == section);
                    if (previous != null) previous.Draft = previous.Value = raw;
                    else Add(new Option { File = path, Section = section, Key = key, Value = raw,
                            Choices = choices, Help = string.Join(" ", comments.Where(c => !ChoicesPattern.IsMatch(c)).ToArray()) });
                }
                comments.Clear();
            }
        }

        private static string[] AllowedChoices(string allowed)
        {
            if (string.IsNullOrEmpty(allowed)) return null;
            var parts = allowed.Split(',').Select(s => Regex.Replace(s.Trim(), @"^default\s*\([^)]*\)$", "default", RegexOptions.IgnoreCase)).ToArray();
            if (parts.Length == 1 && parts[0] == "default") return parts;
            var range = parts.Length == 2 ? Regex.Match(parts[1], @"^(\d+) to (\d+)$") : Match.Empty;
            if (range.Success)
            {
                int first = int.Parse(range.Groups[1].Value), last = int.Parse(range.Groups[2].Value);
                if (last >= first && last - first <= 50)
                    return new[] { parts[0] }.Concat(Enumerable.Range(first, last - first + 1)
                        .Select(n => n.ToString(CultureInfo.InvariantCulture))).ToArray();
            }
            return parts.Length > 1 && parts.All(s => Regex.IsMatch(s, @"^[\w.+% /-]{1,24}$") &&
                !s.Contains(" to ") && !s.Contains("folder") && !s.Contains("path")) ? parts : null;
        }

        private static string DisplayName(Option option)
        {
            string label;
            if (option.Key == "frame_rate" && option.Section == "picture") return "Limite de FPS (F10)";
            return Names.TryGetValue(option.Key, out label) ? label : option.Key.Replace('_', ' ');
        }

        private static string Group(Option option)
        {
            if (option.Section == "path" || option.Key == "pipeline_cache_dir") return "Caminhos";
            if (Path.GetFileName(option.File) == "options.ini") return "Inicialização";
            if (Path.GetFileName(option.File) == "controls.ini") return "Controles";
            if (option.Section == "picture") return "Gráficos";
            return "Avançadas";
        }

        private void Filter()
        {
            var selected = list.SelectedItem as Option;
            list.BeginUpdate();
            list.Items.Clear();
            string group = category.Text;
            foreach (var item in options.Where(o => (group == "Todas" || Group(o) == group || (group == "Ajustes rápidos" && IsQuickOption(o))) &&
                (DisplayName(o).IndexOf(search.Text, StringComparison.OrdinalIgnoreCase) >= 0 ||
                 o.Key.IndexOf(search.Text, StringComparison.OrdinalIgnoreCase) >= 0)))
                list.Items.Add(item);
            if (selected != null && list.Items.Contains(selected)) list.SelectedItem = selected;
            else if (list.Items.Count > 0) list.SelectedIndex = 0;
            else ShowOption();
            list.EndUpdate();
        }

        private void ShowOption()
        {
            var option = list.SelectedItem as Option;
            refreshing = true;
            value.Items.Clear();
            value.Enabled = option != null;
            detectGame.Visible = option != null && option.Key == "game_dir";
            browse.Visible = option != null && (option.Key == "game_dir" || option.Key == "pipeline_cache_dir");
            value.Editable = option == null || option.Choices == null;
            if (option != null)
            {
                if (option.Choices != null)
                {
                    value.Items.AddRange(option.Choices);
                    value.SelectedItem = option.Draft;
                }
                else value.Text = option.Draft;
                string help = option.Help;
                if (option.Key == "stream_budget") help = "Digite default ou um orçamento em MB, por exemplo 2000.";
                if (option.Key == "fsr_fg_version") help = "Digite default ou uma versão numérica, por exemplo 3.1.";
                if (option.Key == "pipeline_cache_dir") help = "Digite default para usar o cache do port ou selecione uma pasta.";
                if (option.Key == "antilag2") help = "AMD Anti-Lag 2. Selecione off, on ou default para seguir o runtime.";
                if (option.Choices != null && !option.Choices.Contains(option.Draft))
                    help = "Valor já salvo: " + option.Draft + ". Escolha outra opção para substituí-lo. " + help;
                if (option.Key == "frame_rate" && option.Section == "picture")
                    help = "O limite da aba Inicialização prevalece ao abrir o jogo pelo launcher. " + help;
                detail.Text = option.Key + Environment.NewLine + Environment.NewLine + help;
            }
            else
            {
                value.Text = "";
                detail.Text = "Nenhuma configuração encontrada.";
            }
            refreshing = false;
        }

        private void UsePreset()
        {
            if (!options.Any(o => o.Key == "resolution")) throw new InvalidOperationException("Configure a pasta do jogo primeiro.");
            if (Convert.ToString(preset.SelectedItem) == "Meu preset") { ApplyPersonalPreset(PersonalPresetPath); return; }
            if (Convert.ToString(preset.SelectedItem) == Rtx5060Preset)
            {
                SetDraft("picture", "resolution", "1920x1080");
                SetDraft("picture", "upscaler", "dlss");
                SetDraft("picture", "upscaler_mode", "quality");
                SetDraft("picture", "frame_generation", "2x");
                SetDraft("picture", "frame_generator", "dlss");
                SetDraft("picture", "reflex", "on");
                SetDraft("picture", "texture_detail", "1 level down");
                SetDraft("", "frame_rate", "40");
                SetDraft("", "stream_budget", "2500");
                ShowOption();
                RefreshChanges();
                owner.status.Text = "Preset RTX 5060 carregado. Use Xbox Series S na Biblioteca.";
                return;
            }
            SetDraft("picture", "resolution", new[] { "1920x1080", "2560x1440", "3840x2160" }[preset.SelectedIndex]);
            SetDraft("picture", "upscaler_mode", new[] { "performance", "balanced", "quality" }[preset.SelectedIndex]);
            SetDraft("", "frame_rate", preset.SelectedIndex == 2 ? "30" : "60");
            Option upscaler = options.FirstOrDefault(o => o.Key == "upscaler");
            if (upscaler != null && (upscaler.Draft == "off" || upscaler.Draft == "default"))
                upscaler.Draft = "fsr";
            ShowOption();
            RefreshChanges();
            owner.status.Text = "Preset carregado. Você pode ajustar os valores antes de salvar.";
        }

        private string PersonalPresetPath
        {
            get { return Path.Combine(Path.GetDirectoryName(owner.PreferencePath()), "preset-rapido.ini"); }
        }

        private static string PresetKey(Option option)
        {
            return (option.Section.Length == 0 ? "inicio" : option.Section) + "." + option.Key;
        }

        private void StorePersonalPreset(string path)
        {
            var quick = options.Where(IsQuickOption).ToArray();
            if (!quick.Any(o => o.Key == "resolution")) throw new InvalidOperationException("Selecione a pasta do jogo antes de guardar um preset.");
            foreach (var option in quick) Validate(option);
            WriteAtomically(path, string.Join(Environment.NewLine, quick.Select(o => PresetKey(o) + "=" + o.Draft)) + Environment.NewLine);
            if (!preset.Items.Contains("Meu preset")) preset.Items.Add("Meu preset");
            preset.SelectedItem = "Meu preset";
            owner.status.Text = "Meu preset guardado com os ajustes rápidos atuais.";
        }

        private void ApplyPersonalPreset(string path)
        {
            var quick = options.Where(IsQuickOption).ToDictionary(PresetKey);
            var changes = new Dictionary<Option, string>();
            foreach (string line in File.ReadAllLines(path))
            {
                int split = line.IndexOf('=');
                Option item;
                if (split < 1 || !quick.TryGetValue(line.Substring(0, split), out item)) continue;
                string draft = line.Substring(split + 1).Trim();
                Validate(new Option { File = item.File, Key = item.Key, Section = item.Section, Choices = item.Choices, Draft = draft });
                changes[item] = draft;
            }
            if (changes.Count == 0) throw new InvalidOperationException("Este preset não contém ajustes compatíveis com a instalação.");
            foreach (var pair in changes) pair.Key.Draft = pair.Value;
            ShowOption(); RefreshChanges();
            owner.status.Text = "Meu preset carregado. Revise os ajustes e clique em Salvar alterações para aplicá-los.";
        }

        private void SetDraft(string section, string key, string draft)
        {
            var option = options.FirstOrDefault(o => o.Key == key && o.Section == section);
            if (option != null) option.Draft = draft;
        }

        private void Save()
        {
            if (owner.session != null || owner.installing)
                throw new InvalidOperationException("Aguarde a operação em andamento terminar.");
            var active = CombineActiveProcesses();
            try
            {
                if (active.Length != 0) throw new InvalidOperationException("Feche o jogo para salvar as configurações.");
            }
            finally { foreach (var process in active) process.Dispose(); }
            var changed = options.Where(o => o.Value != o.Draft).ToArray();
            if (changed.Length == 0) { owner.status.Text = "Nenhuma alteração para salvar."; return; }
            if (changed.Any(o => o.Key == "game_dir") && changed.Length != 1)
                throw new InvalidOperationException("Salve a troca de pasta do jogo separadamente das outras configurações.");
            var writes = new Dictionary<string, string>(StringComparer.OrdinalIgnoreCase);
            foreach (var group in changed.GroupBy(o => o.File, StringComparer.OrdinalIgnoreCase))
            {
                string current = File.Exists(group.Key) ? File.ReadAllText(group.Key) : null;
                if (!string.Equals(current, snapshots[group.Key], StringComparison.Ordinal))
                    throw new InvalidOperationException("O arquivo foi alterado fora do launcher. Recarregue antes de salvar.");
                foreach (var option in group) Validate(option);
                writes[group.Key] = group.First().Key == "game_dir"
                    ? group.First().Draft.Trim() + Environment.NewLine
                    : Rewrite(current, group);
            }
            var saved = new List<string>();
            try
            {
                foreach (var write in writes)
                {
                    WriteAtomically(write.Key, write.Value);
                    saved.Add(write.Key);
                }
            }
            catch
            {
                foreach (var file in saved)
                    if (snapshots[file] == null) File.Delete(file); else WriteAtomically(file, snapshots[file]);
                throw;
            }
            LoadOptions();
            owner.status.Text = changed.Length + " configuração(ões) salva(s) para a próxima sessão.";
        }

        private static void Validate(Option option)
        {
            string input = option.Draft.Trim();
            if (option.Choices != null && !option.Choices.Contains(input))
                throw new InvalidOperationException("Valor inválido para " + DisplayName(option) + ".");
            if (input.IndexOfAny(new[] { '\r', '\n', '\0' }) >= 0 || (option.Key != "game_dir" && input.IndexOfAny(new[] { ';', '#' }) >= 0))
                throw new InvalidOperationException("O valor contém caracteres inválidos para o arquivo.");
            if (option.Key == "game_dir" && !File.Exists(Path.Combine(input, "game_scarlett_master.exe")))
                throw new InvalidOperationException("A pasta selecionada precisa conter game_scarlett_master.exe.");
            if (option.Key == "pipeline_cache_dir" && input != "default" && !Directory.Exists(input))
                throw new InvalidOperationException("Escolha uma pasta de pipelines existente ou use default.");
            if (option.Key == "stream_budget" && !Regex.IsMatch(input, @"^(default|[1-9][0-9]{0,6})$"))
                throw new InvalidOperationException("A memória de streaming aceita default ou um número positivo em MB.");
            if (option.Key == "fsr_fg_version" && !Regex.IsMatch(input, @"^(default|[0-9]+(\.[0-9]+){0,2})$"))
                throw new InvalidOperationException("A versão do FSR aceita default ou um número como 3.1.");
            if (option.Key == "sensitivity")
            {
                decimal sensitivity;
                if (!decimal.TryParse(input, NumberStyles.AllowDecimalPoint, CultureInfo.InvariantCulture, out sensitivity) || sensitivity <= 0)
                    throw new InvalidOperationException("Use uma sensibilidade positiva com ponto decimal, como 1.2.");
            }
        }

        private static string[] Lines(string text)
        {
            return (text ?? "").Replace("\r\n", "\n").Split('\n');
        }

        private static string Rewrite(string input, IEnumerable<Option> changes)
        {
            string newline = input == null || input.Contains("\r\n") ? "\r\n" : "\n";
            var lines = Lines(input).ToList();
            foreach (var option in changes)
            {
                string section = "";
                int insertion = option.Section.Length == 0 ? 0 : -1;
                int lastAssignment = -1;
                for (int i = 0; i < lines.Count; i++)
                {
                    string trimmed = lines[i].Trim();
                    if (trimmed.StartsWith("[") && trimmed.EndsWith("]"))
                        section = trimmed.Trim('[', ']');
                    if (section != option.Section) continue;
                    insertion = i + 1;
                    Match entry = Assignment.Match(lines[i]);
                    if (!entry.Success || entry.Groups[2].Value != option.Key) continue;
                    lastAssignment = i;
                }
                if (lastAssignment >= 0) {
                    var entry = Assignment.Match(lines[lastAssignment]);
                    lines[lastAssignment] = entry.Groups[1].Value + option.Key + entry.Groups[3].Value + option.Draft.Trim() + entry.Groups[5].Value;
                    continue;
                }
                if (insertion < 0)
                {
                    if (lines.LastOrDefault() != "") lines.Add("");
                    lines.Add("[" + option.Section + "]");
                    insertion = lines.Count;
                }
                if (insertion == lines.Count && lines.LastOrDefault() == "") insertion--;
                lines.Insert(Math.Max(insertion, 0), option.Key + " = " + option.Draft.Trim());
            }
            if (lines.LastOrDefault() != "") lines.Add("");
            return string.Join(newline, lines);
        }

        internal static void WriteAtomically(string path, string contents)
        {
            Directory.CreateDirectory(Path.GetDirectoryName(path));
            string temporary = path + "." + Guid.NewGuid().ToString("N") + ".tmp";
            try
            {
                File.WriteAllText(temporary, contents, new UTF8Encoding(false));
                if (File.Exists(path)) File.Replace(temporary, path, null);
                else File.Move(temporary, path);
            }
            finally { if (File.Exists(temporary)) File.Delete(temporary); }
        }
    }

    private static string TitleSettings(string root, string game)
    {
        if (!Directory.Exists(game)) return null;
        uint id = 0;
        string config = Path.Combine(game, "MicrosoftGame.config");
        if (File.Exists(config))
        {
            var xml = new XmlDocument { XmlResolver = null };
            xml.LoadXml(File.ReadAllText(config));
            var node = xml.SelectSingleNode("/*[local-name()='Game']/*[local-name()='TitleId']");
            if (node != null) uint.TryParse(node.InnerText.Trim(), NumberStyles.HexNumber, CultureInfo.InvariantCulture, out id);
        }
        return Path.Combine(root, "data", id.ToString("X8"), "settings.ini");
    }
}
