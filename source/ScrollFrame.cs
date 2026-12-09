using System;
using System.Drawing;
using System.Runtime.InteropServices;
using System.Windows.Forms;

internal sealed partial class Launcher
{
    // Keep the native editor, selection and keyboard behaviour. Paint and operate
    // dark tracks in the reserved gutters. The clipping panel excludes the native
    // non-client bars, even during a resize or a print-to-bitmap preview.
    private sealed class ScrollFrame : Panel
    {
        private readonly Control viewport;
        private readonly Panel clip = new Panel { Margin=Padding.Empty, TabStop=false };
        private bool syncing;
        private int heldHeight;
        private readonly Track vertical, horizontal;
        private readonly Panel corner = new Panel { BackColor = Rail, TabStop = false };
        private readonly Timer refresh = new Timer { Interval = 80 };

        [StructLayout(LayoutKind.Sequential)]
        private struct ScrollInfo { internal int size, mask, min, max, page, pos, track; }
        [StructLayout(LayoutKind.Sequential)]
        private struct BarInfo {
            internal int size, left, top, right, bottom, lineButton, thumbTop, thumbBottom, reserved;
            [MarshalAs(UnmanagedType.ByValArray, SizeConst=6)] internal int[] state;
        }
        [DllImport("user32.dll")] private static extern bool GetScrollInfo(IntPtr hwnd, int bar, ref ScrollInfo info);
        [DllImport("user32.dll")] private static extern bool GetScrollBarInfo(IntPtr hwnd, int id, ref BarInfo info);

        internal ScrollFrame(Control content)
        {
            Dock = DockStyle.Fill;
            Margin = Padding.Empty;
            BackColor = content.BackColor;
            viewport = content;
            viewport.Dock = DockStyle.None;
            viewport.Anchor = AnchorStyles.Top | AnchorStyles.Left;
            clip.BackColor = viewport.BackColor;
            Controls.Add(clip);
            clip.Controls.Add(viewport);
            vertical = new Track(this, true);
            horizontal = new Track(this, false);
            Controls.Add(vertical); Controls.Add(horizontal); Controls.Add(corner);
            vertical.BringToFront(); horizontal.BringToFront(); corner.BringToFront();
            refresh.Tick += delegate { Sync(); };
            VisibleChanged += delegate { refresh.Enabled = Visible; Sync(); };
            viewport.HandleCreated += delegate { Sync(); };
            SizeChanged += delegate { FitViewport(); };
            FitViewport();
            viewport.TextChanged += delegate { Sync(); };
            viewport.MouseWheel += delegate { Sync(); };
            viewport.KeyUp += delegate { Sync(); };
            if (Visible) refresh.Start();
        }

        // During a short vertical disclosure the log keeps its full layout and is
        // clipped. The native edit control reflows once at the final height.
        internal void HoldHeight(int height)
        {
            heldHeight=Math.Max(0,height);
            FitViewport();
        }

        private void FitViewport()
        {
            viewport.Size = new Size(ClientSize.Width,Math.Max(ClientSize.Height,heldHeight));
            clip.Size = ClientSize;
            Sync();
        }

        internal void Sync()
        {
            if (syncing || Disposing || IsDisposed || !Visible || !viewport.IsHandleCreated || !IsHandleCreated) return;
            syncing = true;
            try {
                UpdateTrack(vertical, true);
                UpdateTrack(horizontal, false);
                clip.Size = new Size(vertical.Visible ? Math.Max(0,vertical.Left) : Width,
                    horizontal.Visible ? Math.Max(0,horizontal.Top) : Height);
                corner.Visible = vertical.Visible && horizontal.Visible;
                if (corner.Visible) corner.Bounds = new Rectangle(vertical.Left, horizontal.Top, vertical.Width, horizontal.Height);
            } finally { syncing=false; }
        }

        internal bool AtEnd {
            get {
                var s = new ScrollInfo { size = Marshal.SizeOf(typeof(ScrollInfo)), mask = 7 };
                return !viewport.IsHandleCreated || !GetScrollInfo(viewport.Handle, 1, ref s) || s.pos >= s.max - Math.Max(0,s.page-1) - 1;
            }
        }

        internal void PaintPreview(Graphics g, Point origin)
        {
            // WM_PRINT can paint the native non-client area after its siblings.
            // Use the live track geometry for the exported preview as well.
            Sync();
            foreach (var track in new[] { vertical, horizontal }) {
                if (!track.Visible || track.Width<1 || track.Height<1) continue;
                using (var bitmap = new Bitmap(track.Width,track.Height)) {
                    track.DrawToBitmap(bitmap,track.ClientRectangle);
                    g.DrawImageUnscaled(bitmap,origin.X+track.Left,origin.Y+track.Top);
                }
            }
            if (corner.Visible) using (var b = new SolidBrush(Rail))
                g.FillRectangle(b,origin.X+corner.Left,origin.Y+corner.Top,corner.Width,corner.Height);
        }

        private void UpdateTrack(Track track, bool y)
        {
            var b = new BarInfo { size = Marshal.SizeOf(typeof(BarInfo)), state = new int[6] };
            var s = new ScrollInfo { size = Marshal.SizeOf(typeof(ScrollInfo)), mask = 7 };
            bool shown = GetScrollBarInfo(viewport.Handle, y ? -5 : -6, ref b)
                && (b.state[0] & 0x8000) == 0 && b.right > b.left && b.bottom > b.top
                && GetScrollInfo(viewport.Handle, y ? 1 : 0, ref s);
            if (shown) {
                Point at = PointToClient(new Point(b.left, b.top));
                track.Bounds = Rectangle.Intersect(ClientRectangle,new Rectangle(at,new Size(b.right-b.left,b.bottom-b.top)));
                track.UpdateRange(s.min, s.max, s.page, s.pos);
            }
            track.Visible = shown;
        }

        private void ScrollTo(bool y, int newPos, int oldPos)
        {
            var panel = viewport as ScrollableControl;
            var list = viewport as ListBox;
            if (panel != null && panel.AutoScroll) {
                Point p = panel.AutoScrollPosition;
                panel.AutoScrollPosition = new Point(y ? -p.X : newPos, y ? newPos : -p.Y);
            }
            else if (y && list != null && list.Items.Count > 0) list.TopIndex = Math.Min(newPos, list.Items.Count - 1);
            else if (y && viewport is TextBoxBase) SendMessage(viewport.Handle, 0xB6, IntPtr.Zero, (IntPtr)(newPos-oldPos));
            else SendMessage(viewport.Handle, y ? 0x115 : 0x114, (IntPtr)((newPos << 16) | 4), IntPtr.Zero);
            Sync();
        }

        protected override void Dispose(bool disposing) { if (disposing) refresh.Dispose(); base.Dispose(disposing); }

        private sealed class Track : Control
        {
            private readonly ScrollFrame owner;
            private readonly bool vertical;
            private int low, high, page, position, grab;
            private bool dragging, over;
            internal Track(ScrollFrame owner, bool y)
            {
                this.owner = owner; vertical = y;
                TabStop = false; Visible = false; DoubleBuffered = true;
                AccessibleRole = AccessibleRole.ScrollBar;
                AccessibleName = y ? "Rolagem vertical" : "Rolagem horizontal";
                ResizeRedraw = true;
            }
            internal void UpdateRange(int min,int max,int visible,int pos)
            {
                int last = Math.Max(min, max - Math.Max(visible-1, 0));
                if (low == min && high == last && page == visible && position == pos) return;
                low=min; high=last; page=visible; position=pos; Invalidate();
            }
            private int Length { get { return Math.Max(1,(vertical ? Height : Width)-4); } }
            private int Thumb { get { return Math.Min(Length, Math.Max(22,(int)((long)Length * Math.Max(1,page) / Math.Max(1,high-low+page)))); } }
            private int Start { get { return 2+(int)((long)(Length-Thumb)*(position-low)/Math.Max(1,high-low)); } }
            protected override void OnPaint(PaintEventArgs e)
            {
                e.Graphics.Clear(Rail);
                if (high <= low) return;
                var area = vertical ? new RectangleF(4,Start,Math.Max(1,Width-8),Thumb) :
                    new RectangleF(Start,4,Thumb,Math.Max(1,Height-8));
                e.Graphics.SmoothingMode=System.Drawing.Drawing2D.SmoothingMode.AntiAlias;
                using (var path=RoundedPath(area,5))
                using (var ink=new SolidBrush(dragging ? Accent : over ? Muted : Color.FromArgb(134,114,130))) e.Graphics.FillPath(ink,path);
            }
            private void MoveTo(int value) { owner.ScrollTo(vertical,Math.Max(low,Math.Min(high,value)),position); }
            protected override void OnMouseDown(MouseEventArgs e)
            {
                base.OnMouseDown(e);
                if(e.Button!=MouseButtons.Left || high<=low)return;
                int at=vertical ? e.Y : e.X;
                if(at >= Start && at < Start+Thumb){grab=at-Start; dragging=true; Capture=true;}
                else MoveTo(position+(at<Start?-1:1)*Math.Max(1,page));
                Invalidate();
            }
            protected override void OnMouseMove(MouseEventArgs e) {
                base.OnMouseMove(e);
                if(dragging)MoveTo(low+(int)Math.Round(((vertical?e.Y:e.X)-grab-2)*(double)(high-low)/Math.Max(1,Length-Thumb)));
            }
            protected override void OnMouseWheel(MouseEventArgs e) {
                base.OnMouseWheel(e);
                int lines=SystemInformation.MouseWheelScrollLines;
                MoveTo(position-Math.Sign(e.Delta)*(lines<0?Math.Max(1,page):Math.Max(1,lines)));
            }
            protected override void OnMouseUp(MouseEventArgs e){base.OnMouseUp(e); Capture=false;}
            protected override void OnMouseCaptureChanged(EventArgs e){base.OnMouseCaptureChanged(e);dragging=false;Invalidate();}
            protected override void OnMouseEnter(EventArgs e){base.OnMouseEnter(e);over=true;Invalidate();}
            protected override void OnMouseLeave(EventArgs e){base.OnMouseLeave(e);over=false;Invalidate();}
        }
    }
}
