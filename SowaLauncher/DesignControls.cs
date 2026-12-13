using System;
using System.Drawing;
using System.Drawing.Drawing2D;
using System.IO;
using System.Windows.Forms;

namespace SowaLauncher;

// Small controls drawn in the Figma design's style: pill toggle switches,
// badge pills, circular avatars and a thin accent slider.

// Pill switch: purple = on, gray = off.
public class ToggleSwitch : Control
{
	private bool isOn;
	private bool focused;

	public event EventHandler CheckedChanged;

	public bool Checked
	{
		get { return isOn; }
		set
		{
			if (isOn != value)
			{
				isOn = value;
				Invalidate();
				if (CheckedChanged != null) CheckedChanged(this, EventArgs.Empty);
			}
		}
	}

	// Set without raising CheckedChanged (used while building the page).
	public void SetCheckedSilently(bool value)
	{
		isOn = value;
		Invalidate();
	}

	public ToggleSwitch()
	{
		SetStyle(ControlStyles.UserPaint | ControlStyles.SupportsTransparentBackColor | ControlStyles.AllPaintingInWmPaint | ControlStyles.OptimizedDoubleBuffer, value: true);
		BackColor = Color.Transparent;
		Size = new Size(42, 24);
		Cursor = Cursors.Hand;
		base.TabStop = true;
	}

	protected override void OnClick(EventArgs e)
	{
		if (base.Enabled) Checked = !Checked;
		base.OnClick(e);
	}

	protected override void OnKeyDown(KeyEventArgs e)
	{
		if (e.KeyCode == Keys.Return || e.KeyCode == Keys.Space)
		{
			if (base.Enabled) Checked = !Checked;
			e.Handled = true;
		}
		base.OnKeyDown(e);
	}

	protected override void OnGotFocus(EventArgs e) { focused = true; Invalidate(); base.OnGotFocus(e); }
	protected override void OnLostFocus(EventArgs e) { focused = false; Invalidate(); base.OnLostFocus(e); }

	protected override void OnPaint(PaintEventArgs e)
	{
		e.Graphics.SmoothingMode = SmoothingMode.AntiAlias;
		Rectangle track = new Rectangle(0, 0, base.Width - 1, base.Height - 1);
		using (GraphicsPath path = Theme.Round(track, base.Height / 2))
		using (SolidBrush brush = new SolidBrush(isOn ? Theme.Accent : Color.FromArgb(58, 66, 92)))
		{
			e.Graphics.FillPath(brush, path);
		}
		int knob = base.Height - 6;
		int knobX = isOn ? base.Width - knob - 3 : 3;
		using (SolidBrush white = new SolidBrush(Color.White))
		{
			e.Graphics.FillEllipse(white, knobX, 3, knob, knob);
		}
		if (focused)
		{
			using (GraphicsPath path = Theme.Round(new Rectangle(1, 1, base.Width - 3, base.Height - 3), base.Height / 2))
			using (Pen pen = new Pen(Color.White, 1.4f))
			{
				e.Graphics.DrawPath(pen, path);
			}
		}
	}
}

// Rounded badge pill ("FEATURED", "● Installed", tag pills).
public class PillLabel : Control
{
	public Color PillColor = Color.FromArgb(160, 10, 12, 22);
	public Color TextColor = Color.White;
	public bool Outline;

	public PillLabel()
	{
		SetStyle(ControlStyles.UserPaint | ControlStyles.SupportsTransparentBackColor | ControlStyles.AllPaintingInWmPaint | ControlStyles.OptimizedDoubleBuffer, value: true);
		BackColor = Color.Transparent;
		Font = Theme.Body(7.5f, FontStyle.Bold);
	}

	public void FitToText(int extraWidth)
	{
		Size measured = TextRenderer.MeasureText(Text ?? "", Font);
		Size = new Size(measured.Width + 18 + extraWidth, 22);
	}

	protected override void OnPaint(PaintEventArgs e)
	{
		e.Graphics.SmoothingMode = SmoothingMode.AntiAlias;
		Rectangle r = new Rectangle(0, 0, base.Width - 1, base.Height - 1);
		using (GraphicsPath path = Theme.Round(r, base.Height / 2))
		{
			using (SolidBrush brush = new SolidBrush(PillColor)) e.Graphics.FillPath(brush, path);
			if (Outline)
			{
				using (Pen pen = new Pen(Theme.Alpha(Color.White, 70), 1f)) e.Graphics.DrawPath(pen, path);
			}
		}
		TextRenderer.DrawText(e.Graphics, Text, Font, base.ClientRectangle, TextColor,
			TextFormatFlags.HorizontalCenter | TextFormatFlags.VerticalCenter | TextFormatFlags.NoPrefix | TextFormatFlags.EndEllipsis);
	}
}

// Circular avatar: profile picture if one is saved, otherwise the initial
// on the accent color. Optional green online dot.
public class AvatarPanel : Panel
{
	public string Initial = "S";
	public bool ShowOnlineDot;
	public Color FillColor = Color.Empty; // Empty = live accent

	public AvatarPanel()
	{
		BackColor = Color.Transparent;
		DoubleBuffered = true;
		SetStyle(ControlStyles.ResizeRedraw | ControlStyles.AllPaintingInWmPaint | ControlStyles.OptimizedDoubleBuffer, value: true);
	}

	public static string ProfilePicturePath
	{
		get
		{
			return Path.Combine(
				Environment.GetFolderPath(Environment.SpecialFolder.ApplicationData),
				"SowaLauncher", "profile-picture.png");
		}
	}

	protected override void OnPaint(PaintEventArgs e)
	{
		e.Graphics.SmoothingMode = SmoothingMode.AntiAlias;
		int d = Math.Min(base.Width, base.Height);
		string pic = ProfilePicturePath;
		bool drewPicture = false;
		if (File.Exists(pic))
		{
			try
			{
				using (Image img = Image.FromFile(pic))
				using (GraphicsPath clip = new GraphicsPath())
				{
					clip.AddEllipse(0, 0, d, d);
					e.Graphics.SetClip(clip);
					e.Graphics.DrawImage(img, 0, 0, d, d);
					e.Graphics.ResetClip();
				}
				drewPicture = true;
			}
			catch { }
		}
		if (!drewPicture)
		{
			using (SolidBrush brush = new SolidBrush(FillColor == Color.Empty ? Theme.Accent : FillColor))
			{
				e.Graphics.FillEllipse(brush, 0, 0, d, d);
			}
			string text = string.IsNullOrEmpty(Initial) ? "S" : Initial.Substring(0, 1).ToUpperInvariant();
			TextRenderer.DrawText(e.Graphics, text, Theme.Display(Math.Max(9f, d * 0.36f)),
				new Rectangle(0, 0, d, d), Color.White,
				TextFormatFlags.HorizontalCenter | TextFormatFlags.VerticalCenter | TextFormatFlags.NoPrefix);
		}
		if (ShowOnlineDot)
		{
			int dot = Math.Max(9, d / 4);
			Rectangle dotRect = new Rectangle(d - dot - 1, d - dot - 1, dot, dot);
			using (SolidBrush brush = new SolidBrush(Theme.Green)) e.Graphics.FillEllipse(brush, dotRect);
			using (Pen pen = new Pen(Theme.Sidebar, 2f)) e.Graphics.DrawEllipse(pen, dotRect);
		}
	}
}
