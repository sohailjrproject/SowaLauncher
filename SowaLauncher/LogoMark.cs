using System;
using System.Drawing;
using System.Drawing.Drawing2D;
using System.Windows.Forms;

namespace SowaLauncher;

// Purple rounded-square logo tile with a white play triangle (Figma design).
public class LogoMark : Control
{
	public LogoMark()
	{
		SetStyle(ControlStyles.UserPaint | ControlStyles.SupportsTransparentBackColor | ControlStyles.AllPaintingInWmPaint | ControlStyles.OptimizedDoubleBuffer, value: true);
		BackColor = Color.Transparent;
	}

	protected override void OnPaint(PaintEventArgs e)
	{
		e.Graphics.SmoothingMode = SmoothingMode.AntiAlias;
		Rectangle rect = new Rectangle(0, 0, base.Width - 1, base.Height - 1);
		using (GraphicsPath path = Theme.Round(rect, 9))
		using (SolidBrush brush = new SolidBrush(Theme.Accent))
		{
			e.Graphics.FillPath(brush, path);
		}
		float w = base.Width;
		float h = base.Height;
		PointF[] triangle = new PointF[]
		{
			new PointF(w * 0.40f, h * 0.30f),
			new PointF(w * 0.40f, h * 0.70f),
			new PointF(w * 0.72f, h * 0.50f)
		};
		using (SolidBrush white = new SolidBrush(Color.White))
		{
			e.Graphics.FillPolygon(white, triangle);
		}
	}
}
