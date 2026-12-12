using System;
using System.Drawing;
using System.Drawing.Drawing2D;
using System.Windows.Forms;

namespace PulseLauncher;

public class IconView : Control
{
	public Image IconImage;

	public Color Surface = Theme.Panel2;

	public IconView()
	{
		SetStyle(ControlStyles.UserPaint | ControlStyles.SupportsTransparentBackColor | ControlStyles.AllPaintingInWmPaint | ControlStyles.OptimizedDoubleBuffer, value: true);
		BackColor = Color.Transparent;
	}

	protected override void OnPaint(PaintEventArgs e)
	{
		e.Graphics.SmoothingMode = SmoothingMode.AntiAlias;
		if (IconImage != null)
		{
			e.Graphics.InterpolationMode = InterpolationMode.HighQualityBicubic;
			Rectangle rectangle2 = new Rectangle(4, 4, base.Width - 8, base.Height - 8);
			double num = Math.Min((double)rectangle2.Width / (double)Math.Max(1, IconImage.Width), (double)rectangle2.Height / (double)Math.Max(1, IconImage.Height));
			int num2 = Math.Max(1, (int)Math.Round((double)IconImage.Width * num));
			int num3 = Math.Max(1, (int)Math.Round((double)IconImage.Height * num));
			Rectangle rect = new Rectangle(rectangle2.X + (rectangle2.Width - num2) / 2, rectangle2.Y + (rectangle2.Height - num3) / 2, num2, num3);
			e.Graphics.DrawImage(IconImage, rect);
		}
	}
}
