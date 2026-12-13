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

	private PillLabel badgeLabel;

	private Label genreLabel;

	private GlowButton menuButton;

	private bool focused;

	public GameCard(LauncherForm ownerForm, GameEntry entry)
	{
		owner = ownerForm;
		game = entry;
		base.Width = 184;
		base.Height = 256;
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

	private int ArtHeight
	{
		get { return Math.Max(90, base.Height - 96); }
	}

	private void BuildChildren()
	{
		int art = ArtHeight;
		IconView iconView = new IconView();
		iconView.Location = new Point(14, 14);
		iconView.Size = new Size(52, 52);
		iconImage = LoadIcon(game.FilePath);
		iconView.IconImage = iconImage;
		iconView.Visible = coverImage == null;
		base.Controls.Add(iconView);
		badgeLabel = new PillLabel();
		bool special = game.FilePath != null && (game.FilePath.StartsWith("https://", StringComparison.OrdinalIgnoreCase) || game.FilePath.StartsWith("shell:", StringComparison.OrdinalIgnoreCase));
		bool missing = !special && !File.Exists(game.FilePath);
		badgeLabel.Text = missing ? "\u25cf Missing" : "\u25cf Installed";
		badgeLabel.TextColor = missing ? Theme.Red : Theme.Green;
		badgeLabel.Location = new Point(10, 10);
		badgeLabel.FitToText(2);
		base.Controls.Add(badgeLabel);
		favoriteLabel = new Label();
		Label label = favoriteLabel;
		label.Text = (game.Favorite ? "\u2605" : "\u2606");
		label.Font = new Font("Segoe UI Symbol", 14f, FontStyle.Regular);
		label.ForeColor = (game.Favorite ? Theme.Gold : Color.White);
		label.BackColor = Color.Transparent;
		label.TextAlign = ContentAlignment.MiddleCenter;
		label.Size = new Size(32, 32);
		label.Location = new Point(base.Width - 42, 6);
		label.Cursor = Cursors.Hand;
		label.Tag = "nolaunch";
		label.AccessibleName = game.Favorite ? "Remove favorite" : "Add favorite";
		label.Click += delegate
		{
			owner.ToggleFavorite(game);
		};
		base.Controls.Add(label);
		titleLabel = new Label();
		titleLabel.Text = game.Name;
		titleLabel.Font = Theme.Display(10.5f);
		titleLabel.ForeColor = Theme.Text;
		titleLabel.BackColor = Color.Transparent;
		titleLabel.AutoEllipsis = true;
		titleLabel.UseMnemonic = false;
		titleLabel.Location = new Point(12, art + 14);
		titleLabel.Size = new Size(base.Width - 24, 20);
		base.Controls.Add(titleLabel);
		genreLabel = new Label();
		genreLabel.Text = GenreText();
		genreLabel.Font = Theme.Body(8.2f);
		genreLabel.ForeColor = Theme.Muted;
		genreLabel.BackColor = Color.Transparent;
		genreLabel.AutoEllipsis = true;
		genreLabel.UseMnemonic = false;
		genreLabel.Location = new Point(12, art + 36);
		genreLabel.Size = new Size(base.Width - 24, 15);
		base.Controls.Add(genreLabel);
		metaLabel = new Label();
		metaLabel.Text = owner.PlaytimeBadgesVisible ? owner.GetMeta(game) : ShortPath(game.FilePath);
		metaLabel.Font = Theme.Body(8.2f);
		metaLabel.ForeColor = Theme.Muted;
		metaLabel.BackColor = Color.Transparent;
		metaLabel.AutoEllipsis = true;
		metaLabel.UseMnemonic = false;
		metaLabel.Location = new Point(12, art + 54);
		metaLabel.Size = new Size(base.Width - 56, 15);
		base.Controls.Add(metaLabel);
		pathLabel = genreLabel;
		playButton = new GlowButton();
		playButton.Text = "\u25b6";
		playButton.Font = Theme.Body(10f, FontStyle.Bold);
		playButton.AccentColor = Theme.Accent;
		playButton.Filled = true;
		playButton.ExactColor = true;
		playButton.Size = new Size(34, 34);
		playButton.Location = new Point(base.Width - 46, art - 17);
		playButton.AccessibleName = "Launch " + game.Name;
		playButton.Click += delegate
		{
			owner.LaunchGame(game);
		};
		base.Controls.Add(playButton);
		playButton.BringToFront();
		menuButton = new GlowButton();
		menuButton.Text = "\u2022\u2022\u2022";
		menuButton.Font = Theme.Body(9f, FontStyle.Bold);
		menuButton.AccentColor = Theme.Muted;
		menuButton.Filled = false;
		menuButton.Dark = true;
		menuButton.CornerRadius = 8;
		menuButton.Size = new Size(34, 24);
		menuButton.Location = new Point(base.Width - 46, art + 50);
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

	private string GenreText()
	{
		if (!string.IsNullOrEmpty(game.Kind)) return game.Kind + " game";
		if (game.FilePath != null && game.FilePath.StartsWith("https://", StringComparison.OrdinalIgnoreCase)) return "Cloud gaming";
		if (game.FilePath != null && game.FilePath.StartsWith("shell:", StringComparison.OrdinalIgnoreCase)) return "Xbox app";
		return "PC game";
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
		int art = ArtHeight;
		if (favoriteLabel != null) favoriteLabel.Left = Math.Max(70, base.Width - 42);
		if (titleLabel != null) { titleLabel.Top = art + 14; titleLabel.Width = Math.Max(80, base.Width - 24); }
		if (genreLabel != null) { genreLabel.Top = art + 36; genreLabel.Width = Math.Max(80, base.Width - 24); }
		if (metaLabel != null) { metaLabel.Top = art + 54; metaLabel.Width = Math.Max(40, base.Width - 56); }
		if (playButton != null) { playButton.Left = Math.Max(60, base.Width - 46); playButton.Top = art - 17; }
		if (menuButton != null) { menuButton.Left = Math.Max(60, base.Width - 46); menuButton.Top = art + 50; }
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
			playButton.Text = "\u25a0";
			playButton.AccessibleName = "Stop " + game.Name;
			metaLabel.Text = "Running now \u2014 tap \u25a0 to stop";
			metaLabel.ForeColor = Theme.Green;
		}
		else if (!special && !File.Exists(game.FilePath))
		{
			playButton.Text = "!";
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
			using (GraphicsPath path = Theme.Round(new Rectangle(0, 0, base.Width - 1, base.Height - 1), 14))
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
		int coverHeight = ArtHeight;
		if (coverImage != null)
		{
			e.Graphics.InterpolationMode = InterpolationMode.HighQualityBicubic;
			float scale = Math.Max((float)base.Width / coverImage.Width, (float)coverHeight / coverImage.Height);
			int dw = (int)(coverImage.Width * scale);
			int dh = (int)(coverImage.Height * scale);
			e.Graphics.DrawImage(coverImage, (base.Width - dw) / 2, (coverHeight - dh) / 2, dw, dh);
			using (Pen outline = new Pen(Theme.Alpha(Color.White, 26), 1f)) { e.Graphics.DrawRectangle(outline, 0, 0, base.Width - 1, coverHeight - 1); }
			using (GraphicsPath path = Theme.Round(new Rectangle(0, 0, base.Width - 1, base.Height - 1), 14))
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
		using (GraphicsPath path = Theme.Round(new Rectangle(0, 0, base.Width - 1, base.Height - 1), 14))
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
