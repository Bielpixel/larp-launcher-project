using System;
using System.Diagnostics;
using System.Drawing;
using System.Windows.Forms;

internal sealed partial class Launcher
{
    private ChoiceField expandedField;

    private static void StyleList(ListBox list)
    {
        list.BorderStyle = BorderStyle.None;
        list.IntegralHeight = false;
        list.DrawMode = DrawMode.OwnerDrawFixed;
        list.ItemHeight = 26;
        list.DrawItem += delegate(object sender, DrawItemEventArgs e) {
            if (e.Index < 0) return;
            bool selected = (e.State & DrawItemState.Selected) != 0;
            using (var b = new SolidBrush(selected ? Color.FromArgb(75,53,64) : list.BackColor))
                e.Graphics.FillRectangle(b, e.Bounds);
            DrawLineOfText(e.Graphics, list.GetItemText(list.Items[e.Index]), list.Font, selected ? Accent : Paper,
                Rectangle.Inflate(e.Bounds, -9, 0));
            if ((e.State & DrawItemState.Focus) != 0) e.DrawFocusRectangle();
        };
    }

    private sealed class ChoiceField : Panel
    {
        internal const int ClosedHeight = 32;
        private readonly Button header = MakeButton("",150,false);
        private readonly TextBox input = new TextBox { BorderStyle=BorderStyle.None, BackColor=Rail, ForeColor=Paper };
        private readonly ListBox options = new ListBox { Dock=DockStyle.Fill, BackColor=Rail, ForeColor=Paper };
        private readonly ScrollFrame body;
        private readonly Timer animation = new Timer { Interval=15 };
        private readonly Stopwatch elapsed = new Stopwatch();
        private bool expanded, editing;
        private int start, goal = ClosedHeight;
        internal event EventHandler SelectedIndexChanged;
        internal event Action ExpansionStarting, ExpansionFinished;
        internal ChoiceField()
        {
            SetStyle(ControlStyles.OptimizedDoubleBuffer | ControlStyles.ResizeRedraw, true);
            Size = new Size(150,ClosedHeight); BackColor=Rail;
            AccessibleRole = AccessibleRole.Grouping;
            header.BackColor=Rail;
            header.AccessibleRole=AccessibleRole.PushButton;
            StyleList(options);
            body = new ScrollFrame(options) { Dock=DockStyle.None, Visible=false };
            Controls.Add(body); Controls.Add(header); Controls.Add(input);
            input.Visible=false;
            header.Click += delegate { SetExpanded(!expanded); };
            header.KeyDown += delegate(object sender, KeyEventArgs e) {
                if(e.KeyCode==Keys.Down || e.KeyCode==Keys.F4) { e.SuppressKeyPress=true; SetExpanded(true); }
            };
            options.KeyDown += delegate(object sender, KeyEventArgs e) {
                if(e.KeyCode==Keys.Enter || e.KeyCode==Keys.Space){ e.SuppressKeyPress=true; Commit(); }
                if(e.KeyCode==Keys.Escape){ e.SuppressKeyPress=true; SetExpanded(false); header.Focus(); }
            };
            options.MouseClick += delegate(object sender, MouseEventArgs e) {
                if(e.Button==MouseButtons.Left && options.IndexFromPoint(e.Location)>=0) Commit();
            };
            input.TextChanged += delegate { if(editing) Text=input.Text; };
            animation.Tick += delegate {
                double t=Math.Min(1,elapsed.Elapsed.TotalMilliseconds/180.0);
                Height=start+(int)Math.Round((goal-start)*(1-Math.Pow(1-t,3)));
                if(t>=1) FinishExpansion();
            };
            VisibleChanged += delegate { if(!Visible) ResetExpansion(); };
            EnabledChanged += delegate { if(!Enabled) ResetExpansion(); };
            Round(this,9); RefreshCaption(); PlaceChildren();
        }
        internal ListBox.ObjectCollection Items { get { return options.Items; } }
        internal bool Editable {
            get { return editing; }
            set { ResetExpansion(); editing=value; header.Visible=!value; input.Visible=value; input.Text=Text; RefreshCaption(); }
        }
        internal object SelectedItem { get { int i=SelectedIndex;return i<0?null:Items[i]; } set { Text=Convert.ToString(value); } }
        internal int SelectedIndex { get { return Items.IndexOf(Text); } set { SelectedItem=value>=0 && value<Items.Count ? Items[value] : null; } }
        public override string Text {
            get { return base.Text; }
            set {
                string v=value??"";
                bool changed=v!=base.Text;
                base.Text=v;
                if(input!=null && input.Text!=v)input.Text=v;
                if(header!=null)RefreshCaption();
                if(changed && SelectedIndexChanged!=null)SelectedIndexChanged(this,EventArgs.Empty);
            }
        }
        private void RefreshCaption()
        {
            bool only = Items.Count==1 && Text=="default" && Convert.ToString(Items[0])=="default";
            header.Text=only ? "default · único valor aceito" : Text + (expanded ? "   ▴" : "   ▾");
            header.Enabled=!only;
            header.AccessibleName=AccessibleName+" — "+header.Text;
            input.AccessibleName=AccessibleName;
            options.AccessibleName=AccessibleName+" — opções";
        }
        internal void SetExpanded(bool open)
        {
            if(expanded==open || (open && (!Enabled || editing || Items.Count==0 || !header.Enabled))) return;
            var form=FindForm() as Launcher;
            if(form!=null && open){
                if(form.expandedField!=null && form.expandedField!=this) form.expandedField.SetExpanded(false);
                form.expandedField=this;
            } else if(form!=null && form.expandedField==this) form.expandedField=null;
            if (ExpansionStarting != null) ExpansionStarting();
            expanded=open; start=Height;
            goal=ClosedHeight+(open ? Math.Min(4,Items.Count)*options.ItemHeight+8 : 0);
            if(open){body.Visible=true;options.SelectedIndex=SelectedIndex; options.Focus();}
            RefreshCaption(); elapsed.Restart();
            if(SystemInformation.IsMenuAnimationEnabled)animation.Start();
            else {Height=goal;FinishExpansion();}
        }
        internal void ResetExpansion()
        {
            bool changed = expanded || Height != ClosedHeight || animation.Enabled;
            animation.Stop(); expanded=false; goal=ClosedHeight; Height=ClosedHeight; body.Visible=false;
            if (changed && ExpansionFinished!=null) ExpansionFinished();
            var form=FindForm() as Launcher;
            if(form!=null && form.expandedField==this)form.expandedField=null;
            RefreshCaption();
        }
        private void FinishExpansion()
        {
            animation.Stop(); body.Visible=expanded; KeepSelectionVisible();
            if (ExpansionFinished!=null) ExpansionFinished();
        }
        private void KeepSelectionVisible()
        {
            if (!expanded || options.SelectedIndex < 0) return;
            int count = Math.Max(1,options.ClientSize.Height/options.ItemHeight);
            if (options.SelectedIndex < options.TopIndex || options.SelectedIndex >= options.TopIndex+count)
                options.TopIndex = options.SelectedIndex;
        }
        protected override void OnHandleCreated(EventArgs e) { base.OnHandleCreated(e); RefreshCaption(); }
        private void Commit()
        {
            if(options.SelectedIndex<0)return;
            SelectedItem=options.SelectedItem;
            SetExpanded(false);header.Focus();
        }
        private void PlaceChildren() {
            if(body==null)return;
            header.SetBounds(0,0,Width,ClosedHeight);
            input.SetBounds(9,Math.Max(0,(ClosedHeight-input.PreferredHeight)/2),Math.Max(1,Width-18),input.PreferredHeight);
            body.SetBounds(4,ClosedHeight,Math.Max(1,Width-8),Math.Max(1,Height-ClosedHeight-4));
        }
        protected override void OnSizeChanged(EventArgs e){base.OnSizeChanged(e);PlaceChildren();}
        protected override void Dispose(bool disposing){if(disposing)animation.Dispose();base.Dispose(disposing);}
    }
}
