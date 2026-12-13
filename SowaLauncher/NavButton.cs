using System;
using System.Drawing;
using System.Drawing.Drawing2D;
using System.Windows.Forms;

namespace SowaLauncher;

public class NavButton : Control
{
	private bool hover;

	private bool selected;

	private bool focused;

	public string Glyph = "";

	public string IconKind = "";

	public bool Selected
	{
		get
		{
			return selected;
		}
		set
		{
			selected = value;
			Invalidate();
		}
	}

	public NavButton()
	{
		SetStyle(ControlStyles.UserPaint | ControlStyles.SupportsTransparentBackColor | ControlStyles.AllPaintingInWmPaint | ControlStyles.OptimizedDoubleBuffer, value: true);
		BackColor = Color.Transparent;
		Font = Theme.Body(9.5f, FontStyle.Bold);
		Cursor = Cursors.Hand;
		base.TabStop = true;
	}

	protected override void OnPaint(PaintEventArgs e)
	{
		e.Graphics.SmoothingMode = SmoothingMode.AntiAlias;
		Rectangle r = new Rectangle(0, 0, base.Width - 1, base.Height - 1);
		if (selected)
		{
			using (GraphicsPath path = Theme.Round(r, 8))
			using (SolidBrush brush = new SolidBrush(Theme.Accent))
			{
				e.Graphics.FillPath(brush, path);
			}
		}
		else if (hover)
		{
			using (GraphicsPath path = Theme.Round(r, 8))
			using (SolidBrush brush = new SolidBrush(Theme.Alpha(Color.White, 13)))
			{
				e.Graphics.FillPath(brush, path);
			}
		}
		if (focused)
		{
			using (GraphicsPath path = Theme.Round(new Rectangle(1, 1, base.Width - 3, base.Height - 3), 8))
			using (Pen pen = new Pen(selected ? Color.White : Theme.FocusRing, 1.5f))
			{
				e.Graphics.DrawPath(pen, path);
			}
		}
		Color foreColor = selected ? Color.White : (hover ? Theme.MixColor(Theme.Muted, Theme.Text, 0.55) : Theme.Muted);
		Color iconColor = foreColor;
		bool compact = base.Width < 90;
		DrawIcon(e.Graphics, IconKind, new Rectangle(compact ? (base.Width - 18) / 2 : 12, (base.Height - 18) / 2, 18, 18), iconColor, selected);
		if (!compact) TextRenderer.DrawText(e.Graphics, Text, Font, new Rectangle(40, 0, base.Width - 46, base.Height), foreColor, TextFormatFlags.EndEllipsis | TextFormatFlags.NoPrefix | TextFormatFlags.VerticalCenter);
	}

	private void DrawIcon(Graphics g, string kind, Rectangle box, Color color, bool active)
	{
		if (string.IsNullOrEmpty(kind))
		{
			using (Font font = new Font("Segoe UI Symbol", 12f, FontStyle.Regular))
			{
				TextRenderer.DrawText(g, Glyph, font, box, color, TextFormatFlags.HorizontalCenter | TextFormatFlags.NoPrefix | TextFormatFlags.VerticalCenter);
				return;
			}
		}
		float num = (float)box.X + (float)box.Width / 2f;
		float num2 = (float)box.Y + (float)box.Height / 2f;
		using Pen pen = new Pen(color, 1.5f);
		pen.StartCap = LineCap.Round;
		pen.EndCap = LineCap.Round;
		pen.LineJoin = LineJoin.Round;
		switch (kind)
		{
		case "library":
		{
			int num7 = 9;
			int num8 = 3;
			int num9 = box.X + (box.Width - (num7 * 2 + num8)) / 2;
			int num10 = box.Y + (box.Height - (num7 * 2 + num8)) / 2;
			using SolidBrush brush2 = new SolidBrush(Theme.Alpha(color, active ? 255 : 205));
			for (int k = 0; k < 2; k++)
			{
				for (int l = 0; l < 2; l++)
				{
					using GraphicsPath path = Theme.Round(new Rectangle(num9 + l * (num7 + num8), num10 + k * (num7 + num8), num7, num7), 2);
					g.FillPath(brush2, path);
				}
			}
			break;
		}
		case "favorites":
		{
			PointF[] array2 = new PointF[10];
			for (int j = 0; j < 10; j++)
			{
				double num5 = (double)(-90 + j * 36) * Math.PI / 180.0;
				double num6 = ((j % 2 == 0) ? 10.0 : 4.2);
				ref PointF reference2 = ref array2[j];
				reference2 = new PointF(num + (float)(Math.Cos(num5) * num6), num2 + (float)(Math.Sin(num5) * num6));
			}
			using GraphicsPath graphicsPath2 = new GraphicsPath();
			graphicsPath2.AddPolygon(array2);
			using SolidBrush brush = new SolidBrush(Theme.Alpha(color, active ? 255 : 190));
			g.FillPath(brush, graphicsPath2);
			break;
		}
		case "lowend":
		{
			PointF[] points = new PointF[7]
			{
				new PointF(num + 3.5f, (float)box.Y + 1f),
				new PointF(num - 5.5f, num2 + 1.5f),
				new PointF(num - 0.5f, num2 + 1.5f),
				new PointF(num - 2.5f, (float)box.Y + 23f),
				new PointF(num + 6.5f, num2 - 2.5f),
				new PointF(num + 1.5f, num2 - 2.5f),
				new PointF(num + 5f, (float)box.Y + 1f)
			};
			using GraphicsPath graphicsPath3 = new GraphicsPath();
			graphicsPath3.AddPolygon(points);
			using (SolidBrush brush3 = new SolidBrush(Theme.Alpha(color, active ? 255 : 210))) { g.FillPath(brush3, graphicsPath3); }
			break;
		}
		case "settings":
		{
			PointF[] array = new PointF[16];
			for (int i = 0; i < 16; i++)
			{
				double num3 = (-90.0 + (double)i * 22.5) * Math.PI / 180.0;
				double num4 = ((i % 2 == 0) ? 10.5 : 8.4);
				ref PointF reference = ref array[i];
				reference = new PointF(num + (float)(Math.Cos(num3) * num4), num2 + (float)(Math.Sin(num3) * num4));
			}
			using GraphicsPath graphicsPath = new GraphicsPath();
			graphicsPath.FillMode = FillMode.Alternate;
			graphicsPath.AddPolygon(array);
			graphicsPath.AddEllipse(num - 3.6f, num2 - 3.6f, 7.2f, 7.2f);
			using (SolidBrush brush4 = new SolidBrush(Theme.Alpha(color, active ? 255 : 200))) { g.FillPath(brush4, graphicsPath); }
			break;
		}
		case "xbox":
		{
			g.DrawEllipse(pen, box.X + 2, box.Y + 2, box.Width - 4, box.Height - 4);
			g.DrawLine(pen, box.X + 5, box.Y + 5, box.X + box.Width - 5, box.Y + box.Height - 5);
			g.DrawLine(pen, box.X + box.Width - 5, box.Y + 5, box.X + 5, box.Y + box.Height - 5);
			break;
		}
		case "music":
		{
			g.DrawLine(pen, box.X + 7, box.Y + 3, box.X + 7, box.Y + 13);
			g.DrawLine(pen, box.X + 7, box.Y + 3, box.X + 14, box.Y + 5);
			g.DrawLine(pen, box.X + 14, box.Y + 5, box.X + 14, box.Y + 13);
			using (SolidBrush brush = new SolidBrush(Theme.Alpha(color, active ? 255 : 210)))
			{
				g.FillEllipse(brush, box.X + 3, box.Y + 11, 6, 5);
				g.FillEllipse(brush, box.X + 10, box.Y + 11, 6, 5);
			}
			break;
		}
		case "home":
		{
			g.DrawLines(pen, new PointF[] { new PointF(box.X + 2, num2), new PointF(num, box.Y + 2), new PointF(box.X + box.Width - 2, num2) });
			g.DrawLines(pen, new PointF[] { new PointF(box.X + 4, num2 - 1), new PointF(box.X + 4, box.Y + box.Height - 2), new PointF(box.X + box.Width - 4, box.Y + box.Height - 2), new PointF(box.X + box.Width - 4, num2 - 1) });
			break;
		}
		case "store":
		{
			g.DrawLines(pen, new PointF[] { new PointF(box.X + 2, box.Y + 3), new PointF(box.X + 5, box.Y + 3), new PointF(box.X + 7, box.Y + 12), new PointF(box.X + box.Width - 2, box.Y + 12) });
			using (SolidBrush brushS = new SolidBrush(color)) { g.FillEllipse(brushS, box.X + 6, box.Y + box.Height - 3, 3, 3); g.FillEllipse(brushS, box.X + box.Width - 5, box.Y + box.Height - 3, 3, 3); }
			break;
		}
		case "profile":
		{
			g.DrawEllipse(pen, num - 3.5f, box.Y + 2, 7, 7);
			g.DrawArc(pen, box.X + 2, box.Y + 9, box.Width - 4, 12, 180, 180);
			break;
		}
		default:
			g.DrawEllipse(pen, box.X + 4, box.Y + 4, box.Width - 8, box.Height - 8);
			break;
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
