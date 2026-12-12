using System;
using System.Drawing;
using System.Drawing.Drawing2D;
using System.Windows.Forms;

namespace PulseLauncher;

public class ThemeCheckBox : Control
{
	private sealed class ThemeCheckBoxAccessibleObject : AccessibleObject
	{
		private readonly ThemeCheckBox owner;

		public override AccessibleRole Role => AccessibleRole.CheckButton;

		public override string Name => owner.Text;

		public override string DefaultAction => "Toggle";

		public override AccessibleStates State
		{
			get
			{
				if (!owner.Checked)
				{
					return AccessibleStates.None;
				}
				return AccessibleStates.Checked;
			}
		}

		internal ThemeCheckBoxAccessibleObject(ThemeCheckBox owner)
		{
			this.owner = owner;
		}

		public override void DoDefaultAction()
		{
			if (owner.Enabled)
			{
				owner.Checked = !owner.Checked;
			}
		}
	}

	private bool hover;

	private bool focused;

	private bool isChecked;

	public bool Checked
	{
		get
		{
			return isChecked;
		}
		set
		{
			if (isChecked != value)
			{
				isChecked = value;
				Invalidate();
				if (this.CheckedChanged != null)
				{
					this.CheckedChanged(this, EventArgs.Empty);
				}
			}
		}
	}

	public event EventHandler CheckedChanged;

	public ThemeCheckBox()
	{
		SetStyle(ControlStyles.UserPaint | ControlStyles.SupportsTransparentBackColor | ControlStyles.AllPaintingInWmPaint | ControlStyles.OptimizedDoubleBuffer, value: true);
		BackColor = Color.Transparent;
		base.TabStop = true;
		Cursor = Cursors.Hand;
	}

	protected override void OnClick(EventArgs e)
	{
		if (base.Enabled)
		{
			Checked = !Checked;
		}
		base.OnClick(e);
	}

	protected override void OnPaint(PaintEventArgs e)
	{
		e.Graphics.SmoothingMode = SmoothingMode.AntiAlias;
		int num = 17;
		int num2 = Math.Max(0, (base.Height - num) / 2);
		Rectangle rectangle = new Rectangle(1, num2, num, num);
		using (GraphicsPath path = Theme.Round(rectangle, 5))
		{
			if (isChecked && base.Enabled)
			{
				Theme.FilledColors(Theme.Pink, hover, down: false, out var top, out var bottom, out var _);
				using (LinearGradientBrush brush = new LinearGradientBrush(rectangle, top, bottom, LinearGradientMode.Vertical))
				{
					e.Graphics.FillPath(brush, path);
				}
				using Pen pen = new Pen(Theme.Alpha(Color.White, 80), 1f);
				e.Graphics.DrawPath(pen, path);
			}
			else
			{
				using (SolidBrush brush2 = new SolidBrush(base.Enabled ? Theme.Panel : Theme.Panel2))
				{
					e.Graphics.FillPath(brush2, path);
				}
				Color color = ((!base.Enabled) ? Theme.Border : ((hover || focused) ? Theme.BorderStrong : Theme.MixColor(Theme.Border, Theme.BorderStrong, 0.5)));
				using Pen pen2 = new Pen(color, 1.2f);
				e.Graphics.DrawPath(pen2, path);
			}
		}
		if (isChecked && base.Enabled)
		{
			using Pen pen3 = new Pen(Color.White, 2.2f);
			pen3.StartCap = LineCap.Round;
			pen3.EndCap = LineCap.Round;
			pen3.LineJoin = LineJoin.Round;
			e.Graphics.DrawLines(pen3, new PointF[3]
			{
				new PointF((float)rectangle.X + 4f, (float)rectangle.Y + 9f),
				new PointF((float)rectangle.X + 7.5f, (float)rectangle.Y + 12.5f),
				new PointF((float)rectangle.X + 13f, (float)rectangle.Y + 5f)
			});
		}
		if (focused)
		{
			using GraphicsPath path2 = Theme.Round(new Rectangle(0, num2 - 1, num + 2, num + 2), 6);
			using Pen pen4 = new Pen(Theme.FocusRing, 1.6f);
			e.Graphics.DrawPath(pen4, path2);
		}
		Color foreColor = (base.Enabled ? Theme.Text : Theme.Muted);
		TextRenderer.DrawText(e.Graphics, Text, Font, new Rectangle(num + 8, 0, Math.Max(0, base.Width - num - 8), base.Height), foreColor, TextFormatFlags.EndEllipsis | TextFormatFlags.NoPrefix | TextFormatFlags.VerticalCenter);
	}

	protected override void OnMouseEnter(EventArgs e)
	{
		hover = true;
		Invalidate();
		base.OnMouseEnter(e);
	}

	protected override void OnMouseLeave(EventArgs e)
	{
		hover = false;
		Invalidate();
		base.OnMouseLeave(e);
	}

	protected override void OnGotFocus(EventArgs e)
	{
		focused = true;
		Invalidate();
		base.OnGotFocus(e);
	}

	protected override void OnLostFocus(EventArgs e)
	{
		focused = false;
		Invalidate();
		base.OnLostFocus(e);
	}

	protected override void OnKeyDown(KeyEventArgs e)
	{
		if (e.KeyCode == Keys.Return || e.KeyCode == Keys.Space)
		{
			OnClick(EventArgs.Empty);
			e.Handled = true;
		}
		base.OnKeyDown(e);
	}

	protected override AccessibleObject CreateAccessibilityInstance()
	{
		return new ThemeCheckBoxAccessibleObject(this);
	}
}
