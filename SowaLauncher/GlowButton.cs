using System;
using System.Drawing;
using System.Drawing.Drawing2D;
using System.Windows.Forms;

namespace SowaLauncher;

public class GlowButton : Control
{
	private Color accentColor = Theme.Pink;

	private bool filled = true;

	private bool hover;

	private bool down;

	private bool focused;

	private bool suppressNextClick;

	public Color AccentColor
	{
		get
		{
			return accentColor;
		}
		set
		{
			accentColor = value;
			Invalidate();
		}
	}

	// -1 = pill (radius = height/2). Set e.g. 9 for the design's rect buttons.
	public int CornerRadius = -1;

	// Flat fill in exactly AccentColor with white text (design PLAY / pills).
	public bool ExactColor;

	// Dark raised surface with hairline border (design secondary buttons).
	public bool Dark;

	public bool Filled
	{
		get
		{
			return filled;
		}
		set
		{
			filled = value;
			Invalidate();
		}
	}

	public GlowButton()
	{
		SetStyle(ControlStyles.UserPaint | ControlStyles.SupportsTransparentBackColor | ControlStyles.AllPaintingInWmPaint | ControlStyles.OptimizedDoubleBuffer, value: true);
		BackColor = Color.Transparent;
		ForeColor = Theme.Text;
		Font = Theme.Body(8.6f, FontStyle.Bold);
		Cursor = Cursors.Hand;
		base.TabStop = true;
	}

	protected override void OnPaint(PaintEventArgs e)
	{
		e.Graphics.SmoothingMode = SmoothingMode.AntiAlias;
		int inset = down ? 1 : 0;
		Rectangle rectangle = new Rectangle(inset, inset, base.Width - 1 - inset * 2, base.Height - 1 - inset * 2);
		int num = CornerRadius >= 0 ? Math.Min(CornerRadius, rectangle.Height / 2) : Math.Max(6, rectangle.Height / 2);
		Color color = Theme.FocusRing;
		Color textColor;
		using (GraphicsPath path = Theme.Round(rectangle, num))
		{
			if (!base.Enabled)
			{
				using (LinearGradientBrush brush = new LinearGradientBrush(rectangle, Theme.Panel2, Theme.ScaleColor(Theme.Panel2, 0.88), LinearGradientMode.Vertical))
				{
					e.Graphics.FillPath(brush, path);
				}
				using (Pen pen = new Pen(Theme.Border, 1f))
				{
					e.Graphics.DrawPath(pen, path);
				}
				textColor = Theme.Muted;
			}
			else if (Dark)
			{
				Color fill = hover && !down ? Theme.CardHover : Theme.Panel2;
				using (SolidBrush brushD = new SolidBrush(fill)) { e.Graphics.FillPath(brushD, path); }
				using (Pen penD = new Pen(Theme.Border, 1f)) { e.Graphics.DrawPath(penD, path); }
				textColor = Theme.Text;
			}
			else if (filled && ExactColor)
			{
				Color fill = down ? Theme.ScaleColor(accentColor, 0.9) : (hover ? Theme.MixColor(accentColor, Color.White, 0.1) : accentColor);
				using (SolidBrush brushE = new SolidBrush(fill)) { e.Graphics.FillPath(brushE, path); }
				textColor = Color.White;
			}
			else if (filled)
			{
				Theme.FilledColors(accentColor, hover, down, out var top, out var bottom, out textColor);
				using (LinearGradientBrush brush2 = new LinearGradientBrush(rectangle, top, bottom, LinearGradientMode.Vertical))
				{
					e.Graphics.FillPath(brush2, path);
				}
				using (Pen pen2 = new Pen(Theme.Alpha(Theme.MixColor(top, Color.White, 0.25), 200), 1f))
				{
					e.Graphics.DrawPath(pen2, path);
				}
				color = ((textColor == Color.White) ? Theme.FocusRing : Theme.Ink);
			}
			else
			{
				int alpha = (down ? 52 : (hover ? 32 : 16));
				using (SolidBrush brush3 = new SolidBrush(Theme.Alpha(accentColor, alpha)))
				{
					e.Graphics.FillPath(brush3, path);
				}
				int alpha2 = ((hover || focused) ? 255 : 170);
				using (Pen pen3 = new Pen(Theme.Alpha(accentColor, alpha2), 1f))
				{
					e.Graphics.DrawPath(pen3, path);
				}
				textColor = Theme.EnsureOnDark(accentColor, Theme.Card, 4.6);
			}
			if (focused && base.Enabled)
			{
				using GraphicsPath path2 = Theme.Round(new Rectangle(2, 2, base.Width - 5, base.Height - 5), Math.Max(1, num - 2));
				using Pen pen4 = new Pen(color, 2f);
				e.Graphics.DrawPath(pen4, path2);
			}
		}
		TextRenderer.DrawText(e.Graphics, Text, Font, base.ClientRectangle, textColor, TextFormatFlags.EndEllipsis | TextFormatFlags.HorizontalCenter | TextFormatFlags.NoPrefix | TextFormatFlags.VerticalCenter);
	}

	protected override void OnClick(EventArgs e)
	{
		if (suppressNextClick)
		{
			suppressNextClick = false;
			return;
		}
		if (Enabled)
		{
			base.OnClick(e);
		}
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
		down = false;
		Invalidate();
		base.OnMouseLeave(e);
	}

	protected override void OnMouseDown(MouseEventArgs e)
	{
		if (e.Button == MouseButtons.Left)
		{
			down = true;
			Invalidate();
		}
		base.OnMouseDown(e);
	}

	protected override void OnMouseUp(MouseEventArgs e)
	{
		bool wasDown = down;
		down = false;
		Invalidate();
		if (wasDown && e.Button == MouseButtons.Left && !ClientRectangle.Contains(e.Location))
		{
			suppressNextClick = true;
		}
		base.OnMouseUp(e);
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

	protected override void OnTextChanged(EventArgs e)
	{
		Invalidate();
		base.OnTextChanged(e);
	}

	protected override void OnEnabledChanged(EventArgs e)
	{
		Cursor = (base.Enabled ? Cursors.Hand : Cursors.Default);
		Invalidate();
		base.OnEnabledChanged(e);
	}

	protected override void OnKeyDown(KeyEventArgs e)
	{
		if ((e.KeyCode == Keys.Return || e.KeyCode == Keys.Space) && Enabled && !down)
		{
			down = true;
			Invalidate();
			OnClick(EventArgs.Empty);
			e.Handled = true;
		}
		base.OnKeyDown(e);
	}

	protected override void OnKeyUp(KeyEventArgs e)
	{
		if (e.KeyCode == Keys.Return || e.KeyCode == Keys.Space)
		{
			down = false;
			Invalidate();
		}
		base.OnKeyUp(e);
	}
}
