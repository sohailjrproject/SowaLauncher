using System;
using System.Drawing;
using System.Drawing.Drawing2D;
using System.Windows.Forms;

namespace PulseLauncher;

public class EmptyStatePanel : Panel
{
	public string Headline = "YOUR LIBRARY IS EMPTY";

	public string Message = "Add a Windows executable or shortcut to get started.";

	private readonly GlowButton actionButton;

	public event EventHandler Action;

	public EmptyStatePanel()
	{
		BackColor = Theme.Bg;
		base.Height = 300;
		DoubleBuffered = true;
		SetStyle(ControlStyles.ResizeRedraw | ControlStyles.AllPaintingInWmPaint | ControlStyles.OptimizedDoubleBuffer, value: true);
		actionButton = new GlowButton();
		actionButton.Text = "ADD GAME";
		actionButton.AccentColor = Theme.Pink;
		actionButton.Filled = true;
		actionButton.Size = new Size(182, 40);
		GlowButton glowButton = actionButton;
		EventHandler value = delegate
		{
			if (this.Action != null)
			{
				this.Action(this, EventArgs.Empty);
			}
		};
		glowButton.Click += value;
		base.Controls.Add(actionButton);
		base.Resize += delegate
		{
			CenterButton();
		};
		CenterButton();
	}

	public void SetContent(string headline, string message, string buttonText)
	{
		Headline = headline;
		Message = message;
		actionButton.Text = buttonText;
		Invalidate();
	}

	private void CenterButton()
	{
		actionButton.Left = Math.Max(0, (base.Width - actionButton.Width) / 2);
		actionButton.Top = 214;
	}

	protected override void OnPaint(PaintEventArgs e)
	{
		base.OnPaint(e);
		e.Graphics.SmoothingMode = SmoothingMode.AntiAlias;
		int num = base.Width / 2;
		int num2 = 86;
		using (Pen pen = new Pen(Theme.Alpha(Theme.Pink, 80), 1.2f))
		{
			pen.DashStyle = DashStyle.Dash;
			e.Graphics.DrawEllipse(pen, num - 50, num2 - 50, 100, 100);
		}
		Rectangle rect = new Rectangle(num - 38, num2 - 38, 76, 76);
		using (GraphicsPath graphicsPath = new GraphicsPath())
		{
			graphicsPath.AddEllipse(rect);
			ColorBlend colorBlend = new ColorBlend();
			colorBlend.Colors = new Color[3]
			{
				Theme.Pink,
				Theme.Violet,
				Theme.Cyan
			};
			colorBlend.Positions = new float[3] { 0f, 0.6f, 1f };
			using (LinearGradientBrush linearGradientBrush = new LinearGradientBrush(rect, Theme.Pink, Theme.Cyan, 45f))
			{
				linearGradientBrush.InterpolationColors = colorBlend;
				e.Graphics.FillPath(linearGradientBrush, graphicsPath);
			}
			using Pen pen2 = new Pen(Theme.Alpha(Color.White, 60), 1f);
			e.Graphics.DrawPath(pen2, graphicsPath);
		}
		using (Pen pen3 = new Pen(Color.White, 3f))
		{
			pen3.StartCap = LineCap.Round;
			pen3.EndCap = LineCap.Round;
			e.Graphics.DrawLine(pen3, num - 11, num2, num + 11, num2);
			e.Graphics.DrawLine(pen3, num, num2 - 11, num, num2 + 11);
		}
		TextRenderer.DrawText(bounds: new Rectangle(20, 140, Math.Max(0, base.Width - 40), 28), dc: e.Graphics, text: Headline, font: Theme.Display(12.5f), foreColor: Theme.Text, flags: TextFormatFlags.EndEllipsis | TextFormatFlags.HorizontalCenter | TextFormatFlags.NoPrefix | TextFormatFlags.VerticalCenter);
		TextRenderer.DrawText(bounds: new Rectangle(40, 170, Math.Max(0, base.Width - 80), 36), dc: e.Graphics, text: Message, font: Theme.Body(9f), foreColor: Theme.Muted, flags: TextFormatFlags.HorizontalCenter | TextFormatFlags.NoPrefix | TextFormatFlags.WordBreak);
	}
}
