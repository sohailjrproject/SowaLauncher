using System;
using System.Drawing;
using System.Drawing.Drawing2D;
using System.Windows.Forms;

namespace PulseLauncher;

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
		using (GraphicsPath path = Theme.Round(rect, 8))
		{
			ColorBlend blend = new ColorBlend();
			blend.Colors = new Color[] { Color.FromArgb(102, 192, 244), Color.FromArgb(26, 159, 255), Color.FromArgb(64, 180, 110) };
			blend.Positions = new float[] { 0f, 0.55f, 1f };
			using (LinearGradientBrush brush = new LinearGradientBrush(rect, Color.FromArgb(102, 192, 244), Color.FromArgb(64, 180, 110), 45f))
			{
				brush.InterpolationColors = blend;
				e.Graphics.FillPath(brush, path);
			}
			using (Pen pen = new Pen(Theme.Alpha(Color.White, 90), 1f))
			{
				e.Graphics.DrawPath(pen, path);
			}
		}
		// Pulse waveform bars
		float w = base.Width;
		float h = base.Height;
		float[] heights = new float[] { 0.28f, 0.52f, 0.78f, 0.44f, 0.64f };
		float barW = Math.Max(2f, w * 0.09f);
		float gap = w * 0.075f;
		float total = heights.Length * barW + (heights.Length - 1) * gap;
		float x = (w - total) / 2f;
		using (SolidBrush white = new SolidBrush(Color.White))
		{
			for (int i = 0; i < heights.Length; i++)
			{
				float bh = h * heights[i];
				float y = (h - bh) / 2f;
				using (GraphicsPath bar = Theme.Round(new Rectangle((int)x, (int)y, (int)barW, (int)bh), (int)(barW / 2f)))
				{
					e.Graphics.FillPath(white, bar);
				}
				x += barW + gap;
			}
		}
	}
}
