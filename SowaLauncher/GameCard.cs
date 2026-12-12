using System;
using System.Drawing;
using System.Drawing.Drawing2D;
using System.IO;
using System.Windows.Forms;

namespace SowaLauncher;

public class GameCard : Panel
{
	private readonly LauncherForm owner;

	private readonly GameEntry game;

	private ContextMenuStrip menu;

	private Image iconImage;

	private Image coverImage;

	private bool hover;

	private GlowButton playButton;

	private Label metaLabel;

	private Label titleLabel;

	private Label pathLabel;

	private Label favoriteLabel;

	private GlowButton menuButton;

	private bool focused;

	public GameCard(LauncherForm ownerForm, GameEntry entry)
	{
		owner = ownerForm;
		game = entry;
		base.Width = 184;
		base.Height = 272;
		base.Margin = new Padding(0, 0, 12, 16);
		BackColor = Theme.Card;
		Cursor = Cursors.Hand;
		base.TabStop = true;
		AccessibleName = game.Name;
		AccessibleDescription = "Press Enter to launch. Press F to toggle favorite.";
		DoubleBuffered = true;
		SetStyle(ControlStyles.ResizeRedraw | ControlStyles.AllPaintingInWmPaint | ControlStyles.OptimizedDoubleBuffer, value: true);
		try { if (!string.IsNullOrEmpty(game.CoverPath) && File.Exists(game.CoverPath)) { using (FileStream fs = File.OpenRead(game.CoverPath)) { coverImage = Image.FromStream(fs); } } } catch { coverImage = null; }
		BuildChildren();
		BuildMenu();
		ApplyState();
	}

	private void BuildChildren()
	{
		IconView iconView = new IconView();
		iconView.Location = new Point(14, 14);
		iconView.Size = new Size(52, 52);
		iconImage = LoadIcon(game.FilePath);
		iconView.IconImage = iconImage;
		iconView.Visible = coverImage == null;
		base.Controls.Add(iconView);
		favoriteLabel = new Label();
		Label label = favoriteLabel;
		label.Text = (game.Favorite ? "★" : "☆");
		label.Font = new Font("Segoe UI Symbol", 14f, FontStyle.Regular);
		label.ForeColor = (game.Favorite ? Theme.Gold : Theme.Muted);
		label.BackColor = Color.Transparent;
		label.TextAlign = ContentAlignment.MiddleCenter;
		label.Size = new Size(32, 32);
		label.Location = new Point(base.Width - 42, 8);
		label.Cursor = Cursors.Hand;
		label.Tag = "nolaunch";
		label.AccessibleName = game.Favorite ? "Remove favorite" : "Add favorite";
		label.Click += delegate
		{
			owner.ToggleFavorite(game);
		};
		base.Controls.Add(label);
		titleLabel = new Label();
		Label label2 = titleLabel;
		label2.Text = game.Name;
		label2.Font = Theme.Display(10f);
		label2.ForeColor = Theme.Text;
		label2.BackColor = Color.Transparent;
		label2.AutoEllipsis = true;
		label2.UseMnemonic = false;
		label2.Location = new Point(10, 194);
		label2.Size = new Size(base.Width - 20, 20);
		base.Controls.Add(label2);
		pathLabel = new Label();
		Label label3 = pathLabel;
		label3.Text = ShortPath(game.FilePath);
		label3.Font = Theme.Body(8.2f);
		label3.ForeColor = Theme.Muted;
		label3.BackColor = Color.Transparent;
		label3.AutoEllipsis = true;
		label3.UseMnemonic = false;
		label3.Location = new Point(10, 215);
		label3.Size = new Size(base.Width - 20, 15);
		base.Controls.Add(label3);
		playButton = new GlowButton();
		playButton.Text = "▶  PLAY";
		playButton.Font = Theme.Body(8.2f, FontStyle.Bold);
		playButton.AccentColor = Color.White;
		playButton.Filled = true;
		playButton.Size = new Size(80, 28);
		playButton.Location = new Point(10, 236);
		playButton.AccessibleName = "Launch " + game.Name;
		playButton.Click += delegate
		{
			owner.LaunchGame(game);
		};
		base.Controls.Add(playButton);
		metaLabel = new Label();
		metaLabel.Text = owner.GetMeta(game);
		metaLabel.Font = Theme.Body(8.2f);
		metaLabel.ForeColor = Theme.Muted;
		metaLabel.BackColor = Color.Transparent;
		metaLabel.AutoEllipsis = true;
		metaLabel.UseMnemonic = false;
		metaLabel.Location = new Point(98, 241);
		metaLabel.Size = new Size(base.Width - 142, 18);
		base.Controls.Add(metaLabel);
		menuButton = new GlowButton();
		menuButton.Text = "•••";
		menuButton.Font = Theme.Body(10f, FontStyle.Bold);
		menuButton.AccentColor = Theme.Muted;
		menuButton.Filled = false;
		menuButton.Size = new Size(32, 28);
		menuButton.Location = new Point(base.Width - 42, 236);
		menuButton.Tag = "nolaunch";
		menuButton.AccessibleName = "More actions for " + game.Name;
		menuButton.Click += delegate
		{
			menu.Show(menuButton, new Point(0, menuButton.Height));
		};
		base.Controls.Add(menuButton);
		AttachHover(this);
		AttachEvents(this);
	}

	private static string ShortPath(string path)
	{
		if (path != null && path.StartsWith("https://", StringComparison.OrdinalIgnoreCase)) return "Xbox Cloud Gaming · browser";
		if (path != null && path.StartsWith("shell:", StringComparison.OrdinalIgnoreCase)) return "Xbox app";
		try
		{
			string folder = Path.GetDirectoryName(path);
			string file = Path.GetFileName(path);
			if (string.IsNullOrEmpty(folder))
			{
				return file;
			}
			string parent = Path.GetFileName(folder.TrimEnd(Path.DirectorySeparatorChar, Path.AltDirectorySeparatorChar));
			return string.IsNullOrEmpty(parent) ? file : parent + "  ·  " + file;
		}
		catch
		{
			return path;
		}
	}

	private void LayoutChildren()
	{
		if (favoriteLabel != null) favoriteLabel.Left = Math.Max(70, base.Width - 42);
		if (titleLabel != null) titleLabel.Width = Math.Max(80, base.Width - 20);
		if (pathLabel != null) pathLabel.Width = Math.Max(80, base.Width - 20);
		if (menuButton != null) menuButton.Left = Math.Max(98, base.Width - 42);
		if (metaLabel != null) metaLabel.Width = Math.Max(16, base.Width - 142);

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
			owner.LaunchGame(game);
			e.Handled = true;
			e.SuppressKeyPress = true;
		}
		else if (e.KeyCode == Keys.F && !e.Control && !e.Alt)
		{
			owner.ToggleFavorite(game);
			e.Handled = true;
		}
		base.OnKeyDown(e);
	}

	private void BuildMenu()
	{
		menu = new ContextMenuStrip();
		menu.Font = Theme.Body(9f);
		menu.BackColor = Theme.Panel;
		menu.ForeColor = Theme.Text;
		menu.ShowImageMargin = false;
		menu.Renderer = new ToolStripProfessionalRenderer(new DarkColorTable());
		ToolStripMenuItem toolStripMenuItem = new ToolStripMenuItem("Play");
		toolStripMenuItem.Click += delegate
		{
			owner.LaunchGame(game);
		};
		menu.Items.Add(toolStripMenuItem);
		ToolStripMenuItem toolStripMenuItem2 = new ToolStripMenuItem("Edit game...");
		toolStripMenuItem2.Click += delegate
		{
			owner.EditGame(game);
		};
		menu.Items.Add(toolStripMenuItem2);
		ToolStripMenuItem toolStripMenuItem3 = new ToolStripMenuItem(game.Favorite ? "Remove favorite" : "Add favorite");
		toolStripMenuItem3.Click += delegate
		{
			owner.ToggleFavorite(game);
		};
		menu.Items.Add(toolStripMenuItem3);
		ToolStripMenuItem toolStripMenuItem4 = new ToolStripMenuItem("Open file location");
		toolStripMenuItem4.Click += delegate
		{
			owner.OpenFileLocation(game);
		};
		menu.Items.Add(toolStripMenuItem4);
		menu.Items.Add(new ToolStripSeparator());
		ToolStripMenuItem toolStripMenuItem5 = new ToolStripMenuItem("Remove from library");
		toolStripMenuItem5.ForeColor = Theme.Red;
		toolStripMenuItem5.Click += delegate
		{
			owner.RemoveGame(game);
		};
		menu.Items.Add(toolStripMenuItem5);
		ContextMenuStrip = menu;
	}

	private void AttachEvents(Control parent)
	{
		foreach (Control control in parent.Controls)
		{
			control.ContextMenuStrip = menu;
			if (control != playButton && control != menuButton && (control.Tag == null || !(control.Tag.ToString() == "nolaunch")))
			{
				control.DoubleClick += delegate
				{
					owner.LaunchGame(game);
				};
			}
			if (control != playButton && control != menuButton)
			{
				control.MouseEnter += delegate
				{
					SetHover(value: true);
				};
				control.MouseLeave += delegate
				{
					if (!base.ClientRectangle.Contains(PointToClient(Cursor.Position)))
					{
						SetHover(value: false);
					}
				};
			}
			if (control.HasChildren)
			{
				AttachEvents(control);
			}
		}
	}

	private void AttachHover(Control parent)
	{
		parent.MouseEnter += delegate
		{
			SetHover(value: true);
		};
		parent.MouseLeave += delegate
		{
			if (!base.ClientRectangle.Contains(PointToClient(Cursor.Position)))
			{
				SetHover(value: false);
			}
		};
	}

	private static Image LoadIcon(string path)
	{
		try
		{
			if (File.Exists(path))
			{
				Icon icon = Icon.ExtractAssociatedIcon(path);
				if (icon != null)
				{
					Image result = icon.ToBitmap();
					icon.Dispose();
					return result;
				}
			}
		}
		catch
		{
		}
		return null;
	}

	private void ApplyState()
	{
		bool special = game.FilePath != null && (game.FilePath.StartsWith("https://", StringComparison.OrdinalIgnoreCase) || game.FilePath.StartsWith("shell:", StringComparison.OrdinalIgnoreCase));
		if (owner.IsGameRunning(game))
		{
			playButton.Text = "■  STOP";
			playButton.AccessibleName = "Stop " + game.Name;
			metaLabel.Text = "Running now — click STOP to close";
		}
		else if (!special && !File.Exists(game.FilePath))
		{
			playButton.Text = "MISSING";
			playButton.AccentColor = Theme.Red;
			playButton.Enabled = false;
			metaLabel.Text = "File not found";
			metaLabel.ForeColor = Theme.Red;
		}
	}

	private void SetHover(bool value)
	{
		if (hover != value)
		{
			hover = value;
			BackColor = (hover ? Theme.CardHover : Theme.Card);
			Invalidate();
		}
	}

	protected override void OnResize(EventArgs eventargs)
	{
		base.OnResize(eventargs);
		LayoutChildren();
		if (base.Width > 2 && base.Height > 2)
		{
			using (GraphicsPath path = Theme.Round(new Rectangle(0, 0, base.Width - 1, base.Height - 1), 16))
			{
				Region oldRegion = base.Region;
				base.Region = new Region(path);
				if (oldRegion != null)
				{
					oldRegion.Dispose();
				}
			}
		}
	}

	private Color CoverColor(int seed)
	{
		Color[] palette = new Color[]
		{
			Color.FromArgb(42, 71, 94), Color.FromArgb(26, 80, 120), Color.FromArgb(62, 48, 92),
			Color.FromArgb(24, 92, 84), Color.FromArgb(96, 52, 44), Color.FromArgb(52, 72, 44),
			Color.FromArgb(84, 60, 28), Color.FromArgb(44, 52, 96)
		};
		return palette[Math.Abs(seed) % palette.Length];
	}

	protected override void OnPaint(PaintEventArgs e)
	{
		base.OnPaint(e);
		e.Graphics.SmoothingMode = SmoothingMode.AntiAlias;
		int coverHeight = 184;
		if (coverImage != null)
		{
			e.Graphics.InterpolationMode = InterpolationMode.HighQualityBicubic;
			float scale = Math.Max((float)base.Width / coverImage.Width, (float)coverHeight / coverImage.Height);
			int dw = (int)(coverImage.Width * scale);
			int dh = (int)(coverImage.Height * scale);
			e.Graphics.DrawImage(coverImage, (base.Width - dw) / 2, (coverHeight - dh) / 2, dw, dh);
			using (Pen outline = new Pen(Theme.Alpha(Color.White, 26), 1f)) { e.Graphics.DrawRectangle(outline, 0, 0, base.Width - 1, coverHeight - 1); }
			using (GraphicsPath path = Theme.Round(new Rectangle(0, 0, base.Width - 1, base.Height - 1), 16))
			using (Pen pen = new Pen(focused ? Theme.FocusRing : (hover ? Theme.Alpha(Theme.Cyan, 220) : Theme.Border), focused ? 2f : 1f))
			{
				e.Graphics.DrawPath(pen, path);
			}
			return;
		}
		int seed = 0;
		string name = game.Name ?? "";
		foreach (char c in name) seed = seed * 31 + c;
		Color top = CoverColor(seed);
		Color bottom = Theme.ScaleColor(top, 0.45);
		Rectangle cover = new Rectangle(0, 0, base.Width, coverHeight);
		using (LinearGradientBrush brush = new LinearGradientBrush(cover, top, bottom, LinearGradientMode.Vertical))
		{
			e.Graphics.FillRectangle(brush, cover);
		}
		using (SolidBrush sheen = new SolidBrush(Theme.Alpha(Color.White, hover ? 26 : 14)))
		{
			Point[] points = new Point[] { new Point(0, coverHeight), new Point(base.Width, coverHeight - 70), new Point(base.Width, coverHeight) };
			e.Graphics.FillPolygon(sheen, points);
		}
		if (name.Length > 0)
		{
			using (Font font = Theme.Display(15f))
			{
				TextRenderer.DrawText(e.Graphics, name, font, new Rectangle(14, coverHeight - 62, base.Width - 28, 52), Color.White, TextFormatFlags.Left | TextFormatFlags.Bottom | TextFormatFlags.WordBreak | TextFormatFlags.EndEllipsis | TextFormatFlags.NoPrefix);
			}
		}
		using (GraphicsPath path = Theme.Round(new Rectangle(0, 0, base.Width - 1, base.Height - 1), 16))
		{
			using Pen pen = new Pen(focused ? Theme.FocusRing : (hover ? Theme.Alpha(Theme.Cyan, 220) : Theme.Border), focused ? 2f : 1f);
			e.Graphics.DrawPath(pen, path);
		}
	}

	protected override void OnDoubleClick(EventArgs e)
	{
		owner.LaunchGame(game);
		base.OnDoubleClick(e);
	}

	protected override void Dispose(bool disposing)
	{
		if (disposing)
		{
			if (menu != null)
			{
				menu.Dispose();
			}
			if (coverImage != null) { coverImage.Dispose(); coverImage = null; }
			if (iconImage != null)
			{
				iconImage.Dispose();
				iconImage = null;
			}
		}
		base.Dispose(disposing);
	}
}
