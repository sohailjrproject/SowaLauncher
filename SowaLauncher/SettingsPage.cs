using System;
using System.Collections.Generic;
using System.Drawing;
using System.Drawing.Drawing2D;
using System.IO;
using System.Windows.Forms;
using Microsoft.Win32;

namespace SowaLauncher;

// Settings page in the Figma design's 3-column layout. Every control here
// is real: accent/presets recolor the app, visibility toggles show/hide
// Home pieces, grid columns and sidebar mode change layout, profile name
// edits the real profile, auto-updates and launch-on-startup do what they
// say. Design controls with no real backing (glass/blur, bandwidth,
// font scale, corner radius) are left out rather than faked.
public partial class LauncherForm
{
	private Panel settingsRoot;
	private HardwareInfo cachedHardware;
	private TextBox settingsProfileBox;
	private int settingsBuiltWidth = -1;

	private void LayoutSettingsPage()
	{
		if (settingsPanel == null || !settingsPanel.Visible) return;
		if (Math.Abs(settingsPanel.ClientSize.Width - settingsBuiltWidth) > 40)
		{
			BuildSettingsPage();
		}
	}

	private void BuildSettingsPage()
	{
		if (settingsPanel == null) return;
		int width = settingsPanel.ClientSize.Width;
		if (width < 400) width = Math.Max(400, content.ClientSize.Width - 48);
		settingsBuiltWidth = settingsPanel.ClientSize.Width;
		int rootWidth = Math.Max(360, width - 8);
		settingsPanel.SuspendLayout();
		Control[] old = new Control[settingsPanel.Controls.Count];
		settingsPanel.Controls.CopyTo(old, 0);
		settingsPanel.Controls.Clear();
		foreach (Control control in old) control.Dispose();
		settingsRoot = new Panel();
		settingsRoot.Size = new Size(rootWidth, 10);
		settingsRoot.BackColor = Theme.Bg;
		settingsRoot.Margin = new Padding(0);
		settingsPanel.Controls.Add(settingsRoot);
		int y = 6;
		Label title = new Label();
		title.Text = "Settings";
		title.Font = Theme.Display(24f);
		title.ForeColor = Theme.Text;
		title.AutoSize = true;
		title.Location = new Point(0, y);
		settingsRoot.Controls.Add(title);
		Label subtitle = new Label();
		subtitle.Text = "Make SOWA look and behave the way you like. Changes apply right away.";
		subtitle.Font = Theme.Body(9.5f);
		subtitle.ForeColor = Theme.Muted;
		subtitle.AutoSize = true;
		subtitle.Location = new Point(2, y + 40);
		settingsRoot.Controls.Add(subtitle);
		GlowButton saveButton = new GlowButton();
		saveButton.Text = "Save Changes";
		saveButton.AccentColor = Theme.Accent;
		saveButton.Filled = true;
		saveButton.ExactColor = true;
		saveButton.CornerRadius = 9;
		saveButton.Font = Theme.Body(9.5f, FontStyle.Bold);
		saveButton.Size = new Size(138, 38);
		saveButton.Location = new Point(rootWidth - 138, y + 8);
		saveButton.Click += delegate
		{
			SaveSettingsProfileName();
			uiSettings.Save();
			ShowToast("SETTINGS SAVED");
		};
		settingsRoot.Controls.Add(saveButton);
		GlowButton resetButton = new GlowButton();
		resetButton.Text = "Reset to Defaults";
		resetButton.Dark = true;
		resetButton.Filled = false;
		resetButton.CornerRadius = 9;
		resetButton.Font = Theme.Body(9.5f, FontStyle.Bold);
		resetButton.Size = new Size(158, 38);
		resetButton.Location = new Point(rootWidth - 306, y + 8);
		resetButton.Click += delegate { ResetUiSettings(); };
		settingsRoot.Controls.Add(resetButton);
		y += 84;
		int gap = 16;
		int columns = rootWidth >= 900 ? 3 : (rootWidth >= 620 ? 2 : 1);
		int colWidth = (rootWidth - (columns - 1) * gap) / columns;
		Panel appearance = BuildAppearanceCard(colWidth);
		Panel layout = BuildLayoutCard(colWidth);
		Panel general = BuildGeneralCard(colWidth);
		Panel[] cards = new Panel[] { appearance, layout, general };
		int rowHeight = 0;
		for (int i = 0; i < cards.Length; i++)
		{
			int col = i % columns;
			int row = i / columns;
			if (col == 0 && i > 0) { y += rowHeight + gap; rowHeight = 0; }
			cards[i].Location = new Point(col * (colWidth + gap), y);
			settingsRoot.Controls.Add(cards[i]);
			rowHeight = Math.Max(rowHeight, cards[i].Height);
		}
		y += rowHeight + 22;
		// Existing settings content stays reachable below the columns.
		y = AddLegacySettingsCards(rootWidth, y);
		settingsRoot.Height = y + 16;
		settingsPanel.ResumeLayout();
	}

	private Panel MakeSettingsColumn(int width, int height, string heading)
	{
		Panel card = new Panel();
		card.Size = new Size(width, height);
		card.BackColor = Theme.Card;
		card.Paint += delegate(object sender, PaintEventArgs e)
		{
			e.Graphics.SmoothingMode = SmoothingMode.AntiAlias;
			using (GraphicsPath path = Theme.Round(new Rectangle(0, 0, card.Width - 1, card.Height - 1), 16))
			using (Pen pen = new Pen(Theme.Border, 1f))
			{
				e.Graphics.DrawPath(pen, path);
			}
		};
		card.Resize += delegate
		{
			using (GraphicsPath path = Theme.Round(new Rectangle(0, 0, card.Width, card.Height), 16))
			{
				card.Region = new Region(path);
			}
		};
		Label label = new Label();
		label.Text = heading;
		label.Font = Theme.Display(12.5f);
		label.ForeColor = Theme.Text;
		label.Location = new Point(20, 18);
		label.Size = new Size(width - 40, 24);
		card.Controls.Add(label);
		return card;
	}

	private Label MicroLabel(Panel parent, string text, int x, int y)
	{
		Label label = new Label();
		label.Text = text;
		label.Font = Theme.Body(7.5f, FontStyle.Bold);
		label.ForeColor = Theme.Muted;
		label.AutoSize = true;
		label.Location = new Point(x, y);
		parent.Controls.Add(label);
		return label;
	}

	private void AddToggleRow(Panel parent, string text, int y, bool value, Action<bool> onChange)
	{
		Label label = new Label();
		label.Text = text;
		label.Font = Theme.Body(9.5f);
		label.ForeColor = Theme.Text;
		label.Location = new Point(20, y + 2);
		label.Size = new Size(parent.Width - 92, 20);
		parent.Controls.Add(label);
		ToggleSwitch toggle = new ToggleSwitch();
		toggle.Location = new Point(parent.Width - 62, y);
		toggle.AccessibleName = text;
		toggle.SetCheckedSilently(value);
		toggle.CheckedChanged += delegate { onChange(toggle.Checked); };
		parent.Controls.Add(toggle);
	}

	private Panel BuildAppearanceCard(int width)
	{
		Panel card = MakeSettingsColumn(width, 402, "Appearance & Theme");
		MicroLabel(card, "T H E M E   P R E S E T", 20, 56);
		string[][] presets = new string[][]
		{
			new string[] { "Nebula Purple", "#7C5CFF" },
			new string[] { "Cyber Cyan", "#22D3EE" },
			new string[] { "Crimson Esports", "#F43F5E" },
			new string[] { "Stealth Silver", "#CBD5E1" }
		};
		int y = 80;
		int swatchWidth = (width - 52) / 2;
		for (int i = 0; i < presets.Length; i++)
		{
			string presetName = presets[i][0];
			string presetHex = presets[i][1];
			Color presetColor;
			Theme.TryParseHex(presetHex, out presetColor);
			Panel swatch = new Panel();
			swatch.Size = new Size(swatchWidth, 64);
			swatch.Location = new Point(20 + (i % 2) * (swatchWidth + 12), y + (i / 2) * 76);
			swatch.BackColor = Theme.Panel2;
			swatch.Cursor = Cursors.Hand;
			bool selected = uiSettings.ThemePreset == presetName;
			swatch.Paint += delegate(object sender, PaintEventArgs e)
			{
				e.Graphics.SmoothingMode = SmoothingMode.AntiAlias;
				using (GraphicsPath path = Theme.Round(new Rectangle(0, 0, swatch.Width - 1, swatch.Height - 1), 12))
				{
					using (SolidBrush brush = new SolidBrush(Theme.Panel2)) e.Graphics.FillPath(brush, path);
					using (Pen pen = new Pen(selected ? Theme.Accent : Theme.Border, selected ? 2f : 1f)) e.Graphics.DrawPath(pen, path);
				}
				using (SolidBrush dot = new SolidBrush(presetColor))
				{
					e.Graphics.FillEllipse(dot, 12, 12, 20, 20);
				}
				TextRenderer.DrawText(e.Graphics, presetName, Theme.Body(8.5f, FontStyle.Bold),
					new Rectangle(10, 38, swatch.Width - 16, 18),
					selected ? Theme.Lavender : Theme.Text,
					TextFormatFlags.Left | TextFormatFlags.VerticalCenter | TextFormatFlags.EndEllipsis | TextFormatFlags.NoPrefix);
			};
			EventHandler pick = delegate { ApplyAccent(presetHex, presetName); };
			swatch.Click += pick;
			card.Controls.Add(swatch);
		}
		y += 164;
		MicroLabel(card, "C U S T O M   A C C E N T", 20, y);
		Label hexLabel = new Label();
		hexLabel.Text = Theme.AccentHex;
		hexLabel.Font = Theme.Body(9.5f, FontStyle.Bold);
		hexLabel.ForeColor = Theme.Lavender;
		hexLabel.Location = new Point(width - 86, y - 2);
		hexLabel.Size = new Size(66, 18);
		hexLabel.TextAlign = ContentAlignment.MiddleRight;
		card.Controls.Add(hexLabel);
		y += 26;
		string[] circles = new string[] { "#7C5CFF", "#22D3EE", "#F43F5E", "#2FD67B", "#FFB020", "#FF7A59" };
		for (int i = 0; i < circles.Length; i++)
		{
			string hex = circles[i];
			Color circleColor;
			Theme.TryParseHex(hex, out circleColor);
			Panel circle = new Panel();
			circle.Size = new Size(30, 30);
			circle.Location = new Point(20 + i * 42, y);
			circle.BackColor = Color.Transparent;
			circle.Cursor = Cursors.Hand;
			bool isCurrent = string.Equals(Theme.AccentHex, hex, StringComparison.OrdinalIgnoreCase);
			circle.Paint += delegate(object sender, PaintEventArgs e)
			{
				e.Graphics.SmoothingMode = SmoothingMode.AntiAlias;
				using (SolidBrush brush = new SolidBrush(circleColor))
				{
					e.Graphics.FillEllipse(brush, 3, 3, 24, 24);
				}
				if (isCurrent)
				{
					using (Pen pen = new Pen(Color.White, 2f)) e.Graphics.DrawEllipse(pen, 1, 1, 28, 28);
				}
			};
			circle.Click += delegate { ApplyAccent(hex, "Custom"); };
			card.Controls.Add(circle);
		}
		y += 52;
		Label note = new Label();
		note.Text = "The accent recolors buttons, the active menu item, play buttons and highlights across SOWA.";
		note.Font = Theme.Body(8.8f);
		note.ForeColor = Theme.Muted;
		note.Location = new Point(20, y);
		note.Size = new Size(width - 40, 44);
		card.Controls.Add(note);
		return card;
	}

	private Panel BuildLayoutCard(int width)
	{
		Panel card = MakeSettingsColumn(width, 402, "UI & Layout");
		MicroLabel(card, "S I D E B A R   M O D E", 20, 56);
		AddSegmented(card, 20, 80, width - 40, new string[] { "Expanded", "Compact" },
			uiSettings.SidebarCompact ? 1 : 0,
			delegate(int index)
			{
				uiSettings.SidebarCompact = index == 1;
				uiSettings.Save();
				sidebar.Width = uiSettings.SidebarCompact ? 68 : 215;
				LayoutSidebar();
				LayoutTopBar();
			});
		MicroLabel(card, "L I B R A R Y   G R I D   C O L U M N S", 20, 138);
		int gridIndex = uiSettings.GridColumns == 3 ? 1 : uiSettings.GridColumns == 4 ? 2 : uiSettings.GridColumns == 5 ? 3 : 0;
		AddSegmented(card, 20, 162, width - 40, new string[] { "Auto", "3", "4", "5" }, gridIndex,
			delegate(int index)
			{
				uiSettings.GridColumns = index == 0 ? 0 : index + 2;
				uiSettings.Save();
				LayoutCards();
			});
		MicroLabel(card, "V I S I B I L I T Y", 20, 220);
		AddToggleRow(card, "Friends Rail", 246, uiSettings.ShowFriendsRail, delegate(bool on)
		{
			uiSettings.ShowFriendsRail = on;
			uiSettings.Save();
			if (currentView == "home") RebuildHome();
		});
		AddToggleRow(card, "Download Bar", 284, uiSettings.ShowDownloadBar, delegate(bool on)
		{
			uiSettings.ShowDownloadBar = on;
			uiSettings.Save();
			if (currentView == "home") RebuildHome();
		});
		AddToggleRow(card, "Hero Banner", 322, uiSettings.ShowHeroBanner, delegate(bool on)
		{
			uiSettings.ShowHeroBanner = on;
			uiSettings.Save();
			if (currentView == "home") RebuildHome();
		});
		AddToggleRow(card, "Playtime Badges", 360, uiSettings.ShowPlaytimeBadges, delegate(bool on)
		{
			uiSettings.ShowPlaytimeBadges = on;
			uiSettings.Save();
			RebuildLibrary();
		});
		return card;
	}

	private Panel BuildGeneralCard(int width)
	{
		Panel card = MakeSettingsColumn(width, 402, "General & Downloads");
		MicroLabel(card, "P R O F I L E   N A M E", 20, 56);
		settingsProfileBox = new TextBox();
		settingsProfileBox.Text = ProfileName;
		settingsProfileBox.Font = Theme.Body(10f);
		settingsProfileBox.BackColor = Theme.Panel2;
		settingsProfileBox.ForeColor = Theme.Text;
		settingsProfileBox.BorderStyle = BorderStyle.FixedSingle;
		settingsProfileBox.Location = new Point(20, 80);
		settingsProfileBox.Size = new Size(width - 40, 32);
		settingsProfileBox.KeyDown += delegate(object sender, KeyEventArgs e)
		{
			if (e.KeyCode == Keys.Return)
			{
				SaveSettingsProfileName();
				ShowToast("PROFILE SAVED");
				e.SuppressKeyPress = true;
			}
		};
		card.Controls.Add(settingsProfileBox);
		MicroLabel(card, "U P D A T E S   &   S T A R T U P", 20, 136);
		AddToggleRow(card, "Auto-Updates", 162, uiSettings.AutoUpdates, delegate(bool on)
		{
			uiSettings.AutoUpdates = on;
			uiSettings.Save();
			ShowToast(on ? "AUTO-UPDATES ON" : "AUTO-UPDATES OFF");
		});
		AddToggleRow(card, "Launch on Startup", 200, IsLaunchOnStartup(), delegate(bool on)
		{
			SetLaunchOnStartup(on);
			ShowToast(on ? "SOWA WILL START WITH WINDOWS" : "STARTUP LAUNCH OFF");
		});
		GlowButton updateButton = new GlowButton();
		updateButton.Text = "Check for Updates";
		updateButton.AccentColor = Theme.Accent;
		updateButton.Filled = true;
		updateButton.ExactColor = true;
		updateButton.CornerRadius = 9;
		updateButton.Font = Theme.Body(9.5f, FontStyle.Bold);
		updateButton.Size = new Size(width - 40, 38);
		updateButton.Location = new Point(20, 248);
		updateButton.Click += delegate { Updater.CheckInBackground(this, true); };
		card.Controls.Add(updateButton);
		Label version = new Label();
		version.Text = "SOWA 14.0 · checks GitHub for new versions and asks before updating. Tap the bell up top when an update lands.";
		version.Font = Theme.Body(8.8f);
		version.ForeColor = Theme.Muted;
		version.Location = new Point(20, 300);
		version.Size = new Size(width - 40, 52);
		card.Controls.Add(version);
		return card;
	}

	private void AddSegmented(Panel parent, int x, int y, int width, string[] options, int selectedIndex, Action<int> onPick)
	{
		Panel host = new Panel();
		host.Location = new Point(x, y);
		host.Size = new Size(width, 36);
		host.BackColor = Theme.Panel2;
		host.Paint += delegate(object sender, PaintEventArgs e)
		{
			e.Graphics.SmoothingMode = SmoothingMode.AntiAlias;
			using (GraphicsPath path = Theme.Round(new Rectangle(0, 0, host.Width - 1, host.Height - 1), 10))
			using (Pen pen = new Pen(Theme.Border, 1f))
			{
				e.Graphics.DrawPath(pen, path);
			}
		};
		host.Resize += delegate
		{
			using (GraphicsPath path = Theme.Round(new Rectangle(0, 0, host.Width, host.Height), 10))
			{
				host.Region = new Region(path);
			}
		};
		int optionWidth = (width - 8) / options.Length;
		for (int i = 0; i < options.Length; i++)
		{
			int index = i;
			GlowButton option = new GlowButton();
			option.Text = options[i];
			option.Font = Theme.Body(9f, FontStyle.Bold);
			option.AccentColor = Theme.Accent;
			option.Filled = true;
			option.ExactColor = i == selectedIndex;
			option.Dark = i != selectedIndex;
			option.CornerRadius = 8;
			option.Size = new Size(optionWidth, 28);
			option.Location = new Point(4 + i * optionWidth, 4);
			option.Click += delegate
			{
				onPick(index);
				BeginInvoke((MethodInvoker)delegate { if (!IsDisposed) BuildSettingsPage(); });
			};
			host.Controls.Add(option);
		}
		parent.Controls.Add(host);
	}

	private int AddLegacySettingsCards(int rootWidth, int y)
	{
		Label heading = new Label();
		heading.Text = "Library & PC";
		heading.Font = Theme.Display(15f);
		heading.ForeColor = Theme.Text;
		heading.AutoSize = true;
		heading.Location = new Point(0, y);
		settingsRoot.Controls.Add(heading);
		y += 38;
		try
		{
			if (cachedHardware == null) cachedHardware = HardwareInfo.Detect();
			HardwareInfo hw = cachedHardware;
			Panel pcCard = WideSettingsCard(rootWidth, "YOUR PC",
				hw.Gpu + "  ·  " + hw.VramText + " VRAM  ·  " + hw.RamText + " RAM  ·  " + hw.Cores + " cores", 84);
			pcCard.Location = new Point(0, y);
			settingsRoot.Controls.Add(pcCard);
			y += pcCard.Height + 14;
		}
		catch { }
		Panel libraryCard = WideSettingsCard(rootWidth, "LIBRARY FILE",
			"Your game list is stored locally on this PC.\n" + LibraryFile, 104);
		GlowButton openFolder = new GlowButton();
		openFolder.Text = "OPEN FOLDER";
		openFolder.Dark = true;
		openFolder.Filled = false;
		openFolder.CornerRadius = 9;
		openFolder.Size = new Size(150, 36);
		openFolder.Location = new Point(rootWidth - 170, 54);
		openFolder.Click += delegate { OpenDataFolder(); };
		libraryCard.Controls.Add(openFolder);
		libraryCard.Location = new Point(0, y);
		settingsRoot.Controls.Add(libraryCard);
		y += libraryCard.Height + 14;
		Panel maintenance = WideSettingsCard(rootWidth, "MAINTENANCE",
			"Clean up entries whose files have moved or been deleted.", 104);
		GlowButton removeMissing = new GlowButton();
		removeMissing.Text = "REMOVE MISSING";
		removeMissing.Dark = true;
		removeMissing.Filled = false;
		removeMissing.CornerRadius = 9;
		removeMissing.Size = new Size(160, 36);
		removeMissing.Location = new Point(rootWidth - 346, 54);
		removeMissing.Click += delegate { RemoveMissingGames(); };
		maintenance.Controls.Add(removeMissing);
		GlowButton clearLibrary = new GlowButton();
		clearLibrary.Text = "CLEAR LIBRARY";
		clearLibrary.AccentColor = Theme.Red;
		clearLibrary.Filled = false;
		clearLibrary.CornerRadius = 9;
		clearLibrary.Size = new Size(160, 36);
		clearLibrary.Location = new Point(rootWidth - 176, 54);
		clearLibrary.Click += delegate { ClearLibrary(); };
		maintenance.Controls.Add(clearLibrary);
		maintenance.Location = new Point(0, y);
		settingsRoot.Controls.Add(maintenance);
		y += maintenance.Height + 14;
		Panel shortcuts = WideSettingsCard(rootWidth, "SHORTCUTS",
			"Ctrl+N  add game     Ctrl+F  search     F5  refresh     Esc  clear search", 84);
		shortcuts.Location = new Point(0, y);
		settingsRoot.Controls.Add(shortcuts);
		y += shortcuts.Height + 14;
		Panel about = WideSettingsCard(rootWidth, "ABOUT",
			"SOWA 14.0 - your PC launcher for games, Xbox and music.\nDrag games in to add them. No accounts, no telemetry.", 96);
		about.Location = new Point(0, y);
		settingsRoot.Controls.Add(about);
		y += about.Height + 14;
		return y;
	}

	private Panel WideSettingsCard(int width, string heading, string body, int height)
	{
		Panel card = new Panel();
		card.Size = new Size(width, height);
		card.BackColor = Theme.Card;
		card.Paint += delegate(object sender, PaintEventArgs e)
		{
			e.Graphics.SmoothingMode = SmoothingMode.AntiAlias;
			using (GraphicsPath path = Theme.Round(new Rectangle(0, 0, card.Width - 1, card.Height - 1), 14))
			using (Pen pen = new Pen(Theme.Border, 1f))
			{
				e.Graphics.DrawPath(pen, path);
			}
		};
		card.Resize += delegate
		{
			using (GraphicsPath path = Theme.Round(new Rectangle(0, 0, card.Width, card.Height), 14))
			{
				card.Region = new Region(path);
			}
		};
		Label title = new Label();
		title.Text = heading;
		title.Font = Theme.Body(8.5f, FontStyle.Bold);
		title.ForeColor = Theme.Text;
		title.Location = new Point(20, 16);
		title.AutoSize = true;
		card.Controls.Add(title);
		Label text = new Label();
		text.Text = body;
		text.Font = Theme.Body(9f);
		text.ForeColor = Theme.Muted;
		text.UseMnemonic = false;
		text.AutoEllipsis = true;
		text.Location = new Point(20, 40);
		text.Size = new Size(Math.Max(200, width - 400), height - 48);
		card.Controls.Add(text);
		return card;
	}

	private void SaveSettingsProfileName()
	{
		if (settingsProfileBox == null) return;
		string name = settingsProfileBox.Text.Trim();
		if (name.Length == 0) return;
		try
		{
			Directory.CreateDirectory(DataDir);
			File.WriteAllText(Path.Combine(DataDir, "profile.txt"), name);
		}
		catch { }
		RefreshIdentity();
		RefreshProfile();
	}

	private void ApplyAccent(string hex, string presetName)
	{
		Color oldAccent = Theme.Accent;
		Color newAccent;
		if (!Theme.TryParseHex(hex, out newAccent)) return;
		Theme.SetAccent(newAccent);
		uiSettings.AccentHex = Theme.AccentHex;
		uiSettings.ThemePreset = presetName;
		uiSettings.Save();
		RecolorAccentControls(this, oldAccent);
		UpdateFilterPills();
		BeginInvoke((MethodInvoker)delegate
		{
			if (IsDisposed) return;
			RebuildLibrary();
			if (currentView == "settings") BuildSettingsPage();
			if (currentView == "home") RebuildHome();
			Invalidate(true);
		});
	}

	// Buttons/labels captured the old accent value when built; walk the
	// tree and swap anything accent-colored to the new accent.
	private void RecolorAccentControls(Control parent, Color oldAccent)
	{
		foreach (Control control in parent.Controls)
		{
			GlowButton button = control as GlowButton;
			if (button != null && !button.Dark
				&& button.AccentColor != Color.White
				&& button.AccentColor != Theme.Muted
				&& button.AccentColor != Theme.Red
				&& button.AccentColor != Theme.Green
				&& button.AccentColor != Theme.Gold)
			{
				button.AccentColor = Theme.Accent;
			}
			Label label = control as Label;
			if (label != null && (label.ForeColor == oldAccent
				|| label.ForeColor == Theme.MixColor(oldAccent, Color.White, 0.38)))
			{
				label.ForeColor = Theme.Lavender;
			}
			if (control.HasChildren) RecolorAccentControls(control, oldAccent);
			control.Invalidate();
		}
	}

	private void ResetUiSettings()
	{
		Color oldAccent = Theme.Accent;
		uiSettings = new AppSettings();
		uiSettings.Save();
		Color accent;
		if (Theme.TryParseHex(uiSettings.AccentHex, out accent)) Theme.SetAccent(accent);
		sidebar.Width = 215;
		LayoutSidebar();
		RecolorAccentControls(this, oldAccent);
		UpdateFilterPills();
		LayoutCards();
		BeginInvoke((MethodInvoker)delegate { if (!IsDisposed) BuildSettingsPage(); });
		ShowToast("SETTINGS RESET");
	}

	private bool IsLaunchOnStartup()
	{
		try
		{
			using (RegistryKey key = Registry.CurrentUser.OpenSubKey(@"Software\Microsoft\Windows\CurrentVersion\Run", false))
			{
				return key != null && key.GetValue("SOWA") != null;
			}
		}
		catch { return false; }
	}

	private void SetLaunchOnStartup(bool on)
	{
		try
		{
			using (RegistryKey key = Registry.CurrentUser.OpenSubKey(@"Software\Microsoft\Windows\CurrentVersion\Run", true))
			{
				if (key == null) return;
				if (on) key.SetValue("SOWA", "\"" + Application.ExecutablePath + "\"");
				else key.DeleteValue("SOWA", false);
			}
		}
		catch { }
	}
}
