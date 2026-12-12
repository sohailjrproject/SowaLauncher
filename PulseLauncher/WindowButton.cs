using System;
using System.Drawing;
using System.Drawing.Drawing2D;
using System.Windows.Forms;

namespace PulseLauncher;

public class WindowButton : Control
{
	private bool hover;

	private bool focused;

	public bool Danger;

	public string Kind = "";

	public WindowButton()
	{
		SetStyle(ControlStyles.UserPaint | ControlStyles.SupportsTransparentBackColor | ControlStyles.AllPaintingInWmPaint | ControlStyles.OptimizedDoubleBuffer, value: true);
		BackColor = Color.Transparent;
		ForeColor = Theme.Text;
		Font = Theme.Body(9.5f, FontStyle.Bold);
		Cursor = Cursors.Hand;
		base.TabStop = true;
	}

	protected override void OnPaint(PaintEventArgs e)
	{
		e.Graphics.SmoothingMode = SmoothingMode.AntiAlias;
		Rectangle r = new Rectangle(1, 1, base.Width - 3, base.Height - 3);
		if (hover || focused)
		{
			using GraphicsPath path = Theme.Round(r, 8);
			using SolidBrush brush = new SolidBrush((hover && Danger) ? Theme.Alpha(Theme.Red, 75) : Theme.Alpha(Theme.Text, 18));
			e.Graphics.FillPath(brush, path);
		}
		Color color = ((!hover) ? Theme.MixColor(Theme.Muted, Theme.Text, 0.3) : (Danger ? Color.White : Theme.Text));
		float num = (float)base.Width / 2f;
		float num2 = (float)base.Height / 2f;
		using (Pen pen = new Pen(color, 1.8f))
		{
			pen.StartCap = LineCap.Round;
			pen.EndCap = LineCap.Round;
			if (Kind == "close")
			{
				float num3 = 6f;
				e.Graphics.DrawLine(pen, num - num3, num2 - num3, num + num3, num2 + num3);
				e.Graphics.DrawLine(pen, num + num3, num2 - num3, num - num3, num2 + num3);
			}
			else if (Kind == "maximize")
			{
				e.Graphics.DrawRectangle(pen, num - 6.5f, num2 - 6.5f, 13f, 13f);
			}
			else if (Kind == "minimize")
			{
				e.Graphics.DrawLine(pen, num - 6.5f, num2, num + 6.5f, num2);
			}
			else
			{
				TextRenderer.DrawText(e.Graphics, Text, Font, base.ClientRectangle, color, TextFormatFlags.HorizontalCenter | TextFormatFlags.NoPrefix | TextFormatFlags.VerticalCenter);
			}
		}
		if (!focused)
		{
			return;
		}
		using GraphicsPath path2 = Theme.Round(new Rectangle(1, 1, base.Width - 3, base.Height - 3), 8);
		using Pen pen2 = new Pen(Theme.FocusRing, 1.6f);
		e.Graphics.DrawPath(pen2, path2);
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
}
