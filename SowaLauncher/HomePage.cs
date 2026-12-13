using System;
using System.Collections.Generic;
using System.Drawing;
using System.Drawing.Drawing2D;
using System.IO;
using System.Windows.Forms;

namespace SowaLauncher;

// Home page in the Figma design's layout: featured hero, "Your Library"
// card row, download bar (only while a real download runs) and a right
// rail. The rail shows real profile / recent games / library stats —
// SOWA has no friends system, so no fake friends are invented.
public partial class LauncherForm
{
	private Panel homeCenter;
	private Panel homeRail;
	private Timer homeResizeTimer;
	private int homeBuiltWidth = -1;

	// Live download state, fed by the Store/SteamCMD download dialog.
	private bool downloadActive;
	private string downloadName = "";
	private int downloadPercent = -1;
	private string downloadSpeed = "";
	private Panel homeDownloadFill;
	private Label homeDownloadTitle;
	private Label homeDownloadMeta;
	private Panel homeDownloadTrack;

	private void BuildHomePanel()
	{
		homePanel = new Panel();
		homePanel.Dock = DockStyle.Fill;
		homePanel.BackColor = Theme.Bg;
		homePanel.Visible = false;
		homeRail = new Panel();
		homeRail.Dock = DockStyle.Right;
		homeRail.Width = 255;
		homeRail.BackColor = Theme.Sidebar;
		homeRail.Paint += delegate(object sender, PaintEventArgs e)
		{
			using (Pen pen = new Pen(Theme.Border, 1f))
			{
				e.Graphics.DrawLine(pen, 0, 0, 0, homeRail.Height);
			}
		};
		homeCenter = new Panel();
		homeCenter.Dock = DockStyle.Fill;
		homeCenter.BackColor = Theme.Bg;
		homeCenter.AutoScroll = true;
		homePanel.Controls.Add(homeCenter);
		homePanel.Controls.Add(homeRail);
		homeResizeTimer = new Timer();
		homeResizeTimer.Interval = 220;
		homeResizeTimer.Tick += delegate
		{
			homeResizeTimer.Stop();
			if (currentView == "home" && homePanel.Visible) RebuildHome();
		};
		homePanel.Resize += delegate
		{
			if (homePanel.Visible && Math.Abs(homeCenter.ClientSize.Width - homeBuiltWidth) > 24)
			{
				homeResizeTimer.Stop();
				homeResizeTimer.Start();
			}
		};
	}

	private bool IsInstalled(GameEntry game)
	{
		if (game.FilePath != null && (game.FilePath.StartsWith("https://", StringComparison.OrdinalIgnoreCase)
			|| game.FilePath.StartsWith("shell:", StringComparison.OrdinalIgnoreCase))) return true;
		return File.Exists(game.FilePath);
	}

	private GameEntry FeaturedGame()
	{
		GameEntry best = null;
		foreach (GameEntry game in games)
		{
			if (best == null || game.LastPlayedTicks > best.LastPlayedTicks) best = game;
		}
		if (best != null && best.LastPlayedTicks > 0) return best;
		foreach (GameEntry game in games) if (game.Favorite) return game;
		return games.Count > 0 ? games[0] : null;
	}

	private List<GameEntry> HomeGames()
	{
		List<GameEntry> list = new List<GameEntry>();
		foreach (GameEntry game in games)
		{
			if (homeFilter == "favorites" && !game.Favorite) continue;
			if (homeFilter == "installed" && !IsInstalled(game)) continue;
			if (searchText.Length > 0
				&& (game.Name ?? "").IndexOf(searchText, StringComparison.OrdinalIgnoreCase) < 0) continue;
			list.Add(game);
		}
		list.Sort(delegate(GameEntry a, GameEntry b)
		{
			int byRecent = b.LastPlayedTicks.CompareTo(a.LastPlayedTicks);
			if (byRecent != 0) return byRecent;
			int byFav = b.Favorite.CompareTo(a.Favorite);
			return byFav != 0 ? byFav : string.Compare(a.Name, b.Name, StringComparison.OrdinalIgnoreCase);
		});
		return list;
	}

	private void RebuildHome()
	{
		if (homePanel == null || homeCenter == null) return;
		bool showRail = uiSettings.ShowFriendsRail && homePanel.ClientSize.Width >= 900;
		homeRail.Visible = showRail;
		int centerWidth = homeCenter.ClientSize.Width;
		if (centerWidth < 320) centerWidth = Math.Max(320, homePanel.ClientSize.Width - (showRail ? 255 : 0));
		homeBuiltWidth = centerWidth;
		int contentWidth = Math.Max(320, centerWidth - 48);
		homeCenter.SuspendLayout();
		Control[] old = new Control[homeCenter.Controls.Count];
		homeCenter.Controls.CopyTo(old, 0);
		homeCenter.Controls.Clear();
		foreach (Control control in old) control.Dispose();
		homeDownloadFill = null;
		homeDownloadTitle = null;
		homeDownloadMeta = null;
		homeDownloadTrack = null;
		int y = 16;
		if (uiSettings.ShowHeroBanner)
		{
			Panel hero = BuildHero(contentWidth);
			hero.Location = new Point(24, y);
			homeCenter.Controls.Add(hero);
			y += hero.Height + 26;
		}
		Label heading = new Label();
		heading.Text = "Your Library";
		heading.Font = Theme.Display(16f);
		heading.ForeColor = Theme.Text;
		heading.AutoSize = true;
		heading.Location = new Point(24, y);
		homeCenter.Controls.Add(heading);
		Label viewAll = new Label();
		viewAll.Text = "View All ›";
		viewAll.Font = Theme.Body(9.5f, FontStyle.Bold);
		viewAll.ForeColor = Theme.Lavender;
		viewAll.AutoSize = true;
		viewAll.Cursor = Cursors.Hand;
		viewAll.Location = new Point(24 + contentWidth - 78, y + 6);
		viewAll.Click += delegate { ShowView("library"); };
		homeCenter.Controls.Add(viewAll);
		y += 42;
		List<GameEntry> homeGames = HomeGames();
		if (homeGames.Count == 0)
		{
			Label empty = new Label();
			empty.Text = games.Count == 0
				? "No games yet — scan your PC or add a game to fill your library."
				: (homeFilter == "favorites"
					? "No favorites yet — tap the ☆ on a game card to star it."
					: "Nothing matches this filter.");
			empty.Font = Theme.Body(10f);
			empty.ForeColor = Theme.Muted;
			empty.Location = new Point(24, y);
			empty.Size = new Size(contentWidth, 24);
			homeCenter.Controls.Add(empty);
			y += 40;
		}
		else
		{
			int columns = Math.Max(1, Math.Min(4, (contentWidth + 14) / 210));
			int cardWidth = (contentWidth - (columns - 1) * 14) / columns;
			int shown = Math.Min(columns, homeGames.Count);
			for (int i = 0; i < shown; i++)
			{
				GameCard card = new GameCard(this, homeGames[i]);
				card.Size = new Size(cardWidth, 256);
				card.Margin = new Padding(0);
				card.Location = new Point(24 + i * (cardWidth + 14), y);
				homeCenter.Controls.Add(card);
			}
			y += 256 + 22;
		}
		if (downloadActive && uiSettings.ShowDownloadBar)
		{
			Panel bar = BuildDownloadBar(contentWidth);
			bar.Location = new Point(24, y);
			homeCenter.Controls.Add(bar);
			y += bar.Height + 20;
		}
		// Spacer so AutoScroll knows the full height.
		Panel spacer = new Panel();
		spacer.Size = new Size(1, 1);
		spacer.Location = new Point(0, y);
		spacer.BackColor = Color.Transparent;
		homeCenter.Controls.Add(spacer);
		homeCenter.ResumeLayout();
		if (showRail) RebuildRail();
	}

	private Panel BuildHero(int width)
	{
		GameEntry featured = FeaturedGame();
		Panel hero = new Panel();
		hero.Size = new Size(width, 300);
		hero.BackColor = Theme.Panel;
		Image cover = null;
		if (featured != null && !string.IsNullOrEmpty(featured.CoverPath) && File.Exists(featured.CoverPath))
		{
			try
			{
				using (FileStream fs = File.OpenRead(featured.CoverPath)) cover = Image.FromStream(fs);
			}
			catch { cover = null; }
		}
		hero.Paint += delegate(object sender, PaintEventArgs e)
		{
			e.Graphics.SmoothingMode = SmoothingMode.AntiAlias;
			Rectangle bounds = new Rectangle(0, 0, hero.Width, hero.Height);
			using (GraphicsPath clip = Theme.Round(new Rectangle(0, 0, hero.Width - 1, hero.Height - 1), 18))
			{
				e.Graphics.SetClip(clip);
				if (cover != null)
				{
					e.Graphics.InterpolationMode = InterpolationMode.HighQualityBicubic;
					float scale = Math.Max((float)hero.Width / cover.Width, (float)hero.Height / cover.Height);
					int dw = (int)(cover.Width * scale);
					int dh = (int)(cover.Height * scale);
					e.Graphics.DrawImage(cover, (hero.Width - dw) / 2, (hero.Height - dh) / 2, dw, dh);
				}
				else
				{
					using (LinearGradientBrush brush = new LinearGradientBrush(bounds,
						Theme.ScaleColor(Theme.Accent, 0.55), Theme.Bg, 25f))
					{
						e.Graphics.FillRectangle(brush, bounds);
					}
				}
				// Dark left scrim so the title stays readable over art.
				Rectangle scrim = new Rectangle(0, 0, (int)(hero.Width * 0.78), hero.Height);
				using (LinearGradientBrush brush = new LinearGradientBrush(scrim,
					Color.FromArgb(225, 8, 10, 20), Color.FromArgb(0, 8, 10, 20), 0f))
				{
					e.Graphics.FillRectangle(brush, scrim);
				}
				e.Graphics.ResetClip();
				using (Pen pen = new Pen(Theme.Border, 1f)) e.Graphics.DrawPath(pen, clip);
			}
		};
		hero.Disposed += delegate { if (cover != null) cover.Dispose(); };
		PillLabel featuredPill = new PillLabel();
		featuredPill.Text = "FEATURED";
		featuredPill.PillColor = Theme.Accent;
		featuredPill.Location = new Point(28, 26);
		featuredPill.FitToText(4);
		hero.Controls.Add(featuredPill);
		Label title = new Label();
		title.Font = Theme.Display(28f);
		title.ForeColor = Color.White;
		title.BackColor = Color.Transparent;
		title.AutoEllipsis = true;
		title.UseMnemonic = false;
		title.Location = new Point(28, 118);
		title.Size = new Size(Math.Max(240, width - 220), 46);
		hero.Controls.Add(title);
		Label desc = new Label();
		desc.Font = Theme.Body(10f);
		desc.ForeColor = Color.FromArgb(205, 210, 230);
		desc.BackColor = Color.Transparent;
		desc.UseMnemonic = false;
		desc.Location = new Point(28, 168);
		desc.Size = new Size(Math.Max(240, Math.Min(520, width - 220)), 42);
		hero.Controls.Add(desc);
		GlowButton primary = new GlowButton();
		primary.AccentColor = Theme.Accent;
		primary.Filled = true;
		primary.ExactColor = true;
		primary.CornerRadius = 9;
		primary.Font = Theme.Body(10.5f, FontStyle.Bold);
		primary.Size = new Size(128, 40);
		primary.Location = new Point(28, 226);
		hero.Controls.Add(primary);
		GlowButton secondary = new GlowButton();
		secondary.Dark = true;
		secondary.Filled = false;
		secondary.CornerRadius = 9;
		secondary.Font = Theme.Body(10f, FontStyle.Bold);
		secondary.Size = new Size(140, 40);
		secondary.Location = new Point(168, 226);
		hero.Controls.Add(secondary);
		if (featured == null)
		{
			title.Text = "Welcome to SOWA";
			desc.Text = "Your games, Xbox, music and store in one place. Scan your PC to find the games you already have installed.";
			primary.Text = "⟳  Scan Games";
			primary.Size = new Size(150, 40);
			primary.Click += delegate { ScanPcGames(); };
			secondary.Text = "+  Add a Game";
			secondary.Location = new Point(190, 226);
			secondary.Click += delegate { AddGame(); };
		}
		else
		{
			GameEntry game = featured;
			title.Text = game.Name;
			string kind = string.IsNullOrEmpty(game.Kind) ? "PC game" : game.Kind + " game";
			desc.Text = kind + "  ·  " + GetMeta(game)
				+ (game.Favorite ? "  ·  ★ Favorite" : "");
			int pillX = 28;
			string[] tags = new string[] { kind, IsInstalled(game) ? "Installed" : "Missing" };
			foreach (string tag in tags)
			{
				PillLabel tagPill = new PillLabel();
				tagPill.Text = tag;
				tagPill.PillColor = Color.FromArgb(150, 10, 12, 22);
				tagPill.Outline = true;
				tagPill.Location = new Point(pillX, 84);
				tagPill.FitToText(2);
				hero.Controls.Add(tagPill);
				pillX += tagPill.Width + 8;
			}
			bool running = IsGameRunning(game);
			primary.Text = running ? "■  STOP" : "▶  PLAY";
			primary.AccessibleName = (running ? "Stop " : "Play ") + game.Name;
			primary.Click += delegate { LaunchGame(game); };
			secondary.Text = "Edit Game";
			secondary.Click += delegate { EditGame(game); };
		}
		return hero;
	}

	private Panel BuildDownloadBar(int width)
	{
		Panel bar = new Panel();
		bar.Size = new Size(width, 72);
		bar.BackColor = Theme.Panel;
		bar.Paint += delegate(object sender, PaintEventArgs e)
		{
			e.Graphics.SmoothingMode = SmoothingMode.AntiAlias;
			using (GraphicsPath path = Theme.Round(new Rectangle(0, 0, bar.Width - 1, bar.Height - 1), 12))
			using (Pen pen = new Pen(Theme.Border, 1f))
			{
				e.Graphics.DrawPath(pen, path);
			}
		};
		bar.Resize += delegate
		{
			using (GraphicsPath path = Theme.Round(new Rectangle(0, 0, bar.Width, bar.Height), 12))
			{
				bar.Region = new Region(path);
			}
		};
		Panel tile = new Panel();
		tile.Size = new Size(40, 40);
		tile.Location = new Point(16, 16);
		tile.BackColor = Theme.Accent;
		tile.Paint += delegate(object sender, PaintEventArgs e)
		{
			e.Graphics.SmoothingMode = SmoothingMode.AntiAlias;
			using (GraphicsPath path = Theme.Round(new Rectangle(0, 0, 39, 39), 10))
			using (SolidBrush brush = new SolidBrush(Theme.Accent))
			{
				e.Graphics.FillPath(brush, path);
			}
			TextRenderer.DrawText(e.Graphics, "⬇", Theme.Body(14f, FontStyle.Bold),
				new Rectangle(0, 0, 40, 40), Color.White,
				TextFormatFlags.HorizontalCenter | TextFormatFlags.VerticalCenter);
		};
		bar.Controls.Add(tile);
		homeDownloadTitle = new Label();
		homeDownloadTitle.Font = Theme.Body(10f, FontStyle.Bold);
		homeDownloadTitle.ForeColor = Theme.Text;
		homeDownloadTitle.AutoEllipsis = true;
		homeDownloadTitle.UseMnemonic = false;
		homeDownloadTitle.Location = new Point(70, 14);
		homeDownloadTitle.Size = new Size(Math.Max(160, width - 320), 20);
		bar.Controls.Add(homeDownloadTitle);
		homeDownloadTrack = new Panel();
		homeDownloadTrack.Location = new Point(70, 44);
		homeDownloadTrack.Size = new Size(Math.Max(160, width - 320), 6);
		homeDownloadTrack.BackColor = Theme.Border;
		bar.Controls.Add(homeDownloadTrack);
		homeDownloadFill = new Panel();
		homeDownloadFill.Location = new Point(0, 0);
		homeDownloadFill.Height = 6;
		homeDownloadFill.BackColor = Theme.Accent;
		homeDownloadTrack.Controls.Add(homeDownloadFill);
		homeDownloadMeta = new Label();
		homeDownloadMeta.Font = Theme.Body(9.5f, FontStyle.Bold);
		homeDownloadMeta.ForeColor = Theme.Lavender;
		homeDownloadMeta.TextAlign = ContentAlignment.MiddleRight;
		homeDownloadMeta.Location = new Point(width - 236, 20);
		homeDownloadMeta.Size = new Size(220, 32);
		bar.Controls.Add(homeDownloadMeta);
		UpdateDownloadBarUi();
		return bar;
	}

	private void UpdateDownloadBarUi()
	{
		if (homeDownloadTitle == null) return;
		homeDownloadTitle.Text = "Downloading " + downloadName;
		string meta = (downloadPercent >= 0 ? downloadPercent + "%" : "Working…")
			+ (string.IsNullOrEmpty(downloadSpeed) ? "" : "  •  " + downloadSpeed);
		homeDownloadMeta.Text = meta;
		if (homeDownloadTrack != null && homeDownloadFill != null)
		{
			int pct = downloadPercent < 0 ? 4 : Math.Max(0, Math.Min(100, downloadPercent));
			homeDownloadFill.Width = Math.Max(4, homeDownloadTrack.Width * pct / 100);
		}
	}

	// Called from the download dialog's progress updates (UI thread).
	private void SetDownloadState(string name, int percent, string speed, bool active)
	{
		bool wasActive = downloadActive;
		downloadActive = active;
		if (name != null) downloadName = name;
		if (percent >= 0) downloadPercent = percent;
		if (speed != null) downloadSpeed = speed;
		if (currentView != "home" || homePanel == null || !homePanel.Visible) return;
		if (active && !wasActive && uiSettings.ShowDownloadBar && homeDownloadTitle == null)
		{
			RebuildHome();
		}
		else if (!active && wasActive)
		{
			RebuildHome();
		}
		else
		{
			UpdateDownloadBarUi();
		}
	}

	private void RebuildRail()
	{
		if (homeRail == null) return;
		homeRail.SuspendLayout();
		Control[] old = new Control[homeRail.Controls.Count];
		homeRail.Controls.CopyTo(old, 0);
		homeRail.Controls.Clear();
		foreach (Control control in old) control.Dispose();
		int y = 20;
		// Profile summary
		AvatarPanel avatar = new AvatarPanel();
		avatar.Size = new Size(44, 44);
		avatar.Location = new Point(20, y);
		avatar.Initial = ProfileName.Length > 0 ? ProfileName.Substring(0, 1) : "S";
		avatar.ShowOnlineDot = true;
		avatar.Cursor = Cursors.Hand;
		avatar.Click += delegate { ShowView("profile"); };
		homeRail.Controls.Add(avatar);
		Label name = new Label();
		name.Text = ProfileName;
		name.Font = Theme.Display(12f);
		name.ForeColor = Theme.Text;
		name.AutoEllipsis = true;
		name.UseMnemonic = false;
		name.Location = new Point(76, y + 2);
		name.Size = new Size(160, 22);
		homeRail.Controls.Add(name);
		int favorites = 0;
		int launches = 0;
		foreach (GameEntry g in games) { if (g.Favorite) favorites++; launches += g.PlayCount; }
		Label stats = new Label();
		stats.Text = games.Count + " games · " + favorites + " favorites";
		stats.Font = Theme.Body(8.5f);
		stats.ForeColor = Theme.Muted;
		stats.Location = new Point(76, y + 26);
		stats.Size = new Size(165, 16);
		homeRail.Controls.Add(stats);
		y += 72;
		Label recentHeading = new Label();
		recentHeading.Text = "R E C E N T   A C T I V I T Y";
		recentHeading.Font = Theme.Body(7.5f, FontStyle.Bold);
		recentHeading.ForeColor = Theme.Muted;
		recentHeading.AutoSize = true;
		recentHeading.Location = new Point(20, y);
		homeRail.Controls.Add(recentHeading);
		y += 26;
		List<GameEntry> recent = new List<GameEntry>();
		foreach (GameEntry g in games) if (g.LastPlayedTicks > 0) recent.Add(g);
		recent.Sort(delegate(GameEntry a, GameEntry b) { return b.LastPlayedTicks.CompareTo(a.LastPlayedTicks); });
		if (recent.Count == 0)
		{
			Label none = new Label();
			none.Text = "Nothing played yet.\nLaunch a game and it will\nshow up here.";
			none.Font = Theme.Body(9f);
			none.ForeColor = Theme.Muted;
			none.Location = new Point(20, y);
			none.Size = new Size(215, 52);
			homeRail.Controls.Add(none);
			y += 60;
		}
		else
		{
			int shown = Math.Min(5, recent.Count);
			for (int i = 0; i < shown; i++)
			{
				GameEntry game = recent[i];
				Panel row = new Panel();
				row.Size = new Size(215, 48);
				row.Location = new Point(20, y);
				row.BackColor = Color.Transparent;
				row.Cursor = Cursors.Hand;
				AvatarPanel gameAvatar = new AvatarPanel();
				gameAvatar.Size = new Size(36, 36);
				gameAvatar.Location = new Point(0, 6);
				gameAvatar.Initial = game.Name.Length > 0 ? game.Name.Substring(0, 1) : "?";
				gameAvatar.FillColor = RailColor(game.Name);
				row.Controls.Add(gameAvatar);
				Label gameName = new Label();
				gameName.Text = game.Name;
				gameName.Font = Theme.Body(9.5f, FontStyle.Bold);
				gameName.ForeColor = Theme.Text;
				gameName.AutoEllipsis = true;
				gameName.UseMnemonic = false;
				gameName.Location = new Point(46, 5);
				gameName.Size = new Size(169, 18);
				row.Controls.Add(gameName);
				Label gameMeta = new Label();
				gameMeta.Text = GetMeta(game);
				gameMeta.Font = Theme.Body(8.2f);
				gameMeta.ForeColor = Theme.Muted;
				gameMeta.AutoEllipsis = true;
				gameMeta.Location = new Point(46, 25);
				gameMeta.Size = new Size(169, 15);
				row.Controls.Add(gameMeta);
				EventHandler open = delegate
				{
					ShowView("library");
					if (searchBox != null) searchBox.Text = game.Name;
				};
				row.Click += open;
				gameAvatar.Click += open;
				gameName.Click += open;
				gameMeta.Click += open;
				homeRail.Controls.Add(row);
				y += 52;
			}
		}
		y += 10;
		Panel statsCard = new Panel();
		statsCard.Size = new Size(215, 92);
		statsCard.Location = new Point(20, y);
		statsCard.BackColor = Theme.Panel;
		statsCard.Paint += delegate(object sender, PaintEventArgs e)
		{
			e.Graphics.SmoothingMode = SmoothingMode.AntiAlias;
			using (GraphicsPath path = Theme.Round(new Rectangle(0, 0, statsCard.Width - 1, statsCard.Height - 1), 12))
			using (Pen pen = new Pen(Theme.Border, 1f))
			{
				e.Graphics.DrawPath(pen, path);
			}
		};
		Label statsTitle = new Label();
		statsTitle.Text = "LIBRARY";
		statsTitle.Font = Theme.Body(7.5f, FontStyle.Bold);
		statsTitle.ForeColor = Theme.Muted;
		statsTitle.Location = new Point(14, 12);
		statsTitle.AutoSize = true;
		statsCard.Controls.Add(statsTitle);
		Label statsBody = new Label();
		statsBody.Text = games.Count + " games installed\n" + favorites + " favorites · " + launches + " launches";
		statsBody.Font = Theme.Body(9.5f);
		statsBody.ForeColor = Theme.Text;
		statsBody.Location = new Point(14, 34);
		statsBody.Size = new Size(190, 44);
		statsCard.Controls.Add(statsBody);
		homeRail.Controls.Add(statsCard);
		y += 108;
		Label friendsNote = new Label();
		friendsNote.Text = "Friends aren't in SOWA yet —\nyour linked Steam / Epic / Xbox\naccounts live in Profile.";
		friendsNote.Font = Theme.Body(8.5f);
		friendsNote.ForeColor = Theme.Muted;
		friendsNote.Location = new Point(20, y);
		friendsNote.Size = new Size(215, 48);
		homeRail.Controls.Add(friendsNote);
		GlowButton profileButton = new GlowButton();
		profileButton.Text = "+  View Profile";
		profileButton.Dark = true;
		profileButton.Filled = false;
		profileButton.CornerRadius = 9;
		profileButton.Font = Theme.Body(9.5f, FontStyle.Bold);
		profileButton.Size = new Size(215, 38);
		profileButton.Anchor = AnchorStyles.Left | AnchorStyles.Bottom;
		profileButton.Location = new Point(20, Math.Max(y + 56, homeRail.Height - 58));
		profileButton.Click += delegate { ShowView("profile"); };
		homeRail.Controls.Add(profileButton);
		homeRail.ResumeLayout();
	}

	private static Color RailColor(string name)
	{
		Color[] palette = new Color[]
		{
			Color.FromArgb(124, 92, 255), Color.FromArgb(34, 211, 238),
			Color.FromArgb(244, 63, 94), Color.FromArgb(47, 214, 123),
			Color.FromArgb(255, 176, 32), Color.FromArgb(96, 140, 255)
		};
		int seed = 0;
		foreach (char c in name ?? "") seed = seed * 31 + c;
		return palette[Math.Abs(seed) % palette.Length];
	}
}
