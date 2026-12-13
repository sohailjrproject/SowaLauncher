using System;
using System.Collections.Generic;
using System.Diagnostics;
using System.Drawing;
using System.Drawing.Drawing2D;
using System.IO;
using System.Runtime.InteropServices;
using System.Net;
using System.Text;
using System.Text.RegularExpressions;
using System.Windows.Forms;
using System.Xml.Serialization;

namespace SowaLauncher;

public partial class LauncherForm : Form
{
	private static readonly string DataDir = Path.Combine(Environment.GetFolderPath(Environment.SpecialFolder.ApplicationData), "SowaLauncher");

	private static readonly string LibraryFile = Path.Combine(DataDir, "library.xml");

	private List<GameEntry> games = new List<GameEntry>();

	private string currentView = "home";

	private string searchText = "";

	public static bool AutoLaunch;

	public static bool OpenLowEnd;

	private Panel titleBar;

	private Panel sidebar;

	private Panel content;

	private Panel header;

	private FlowLayoutPanel cardsPanel;

	private FlowLayoutPanel settingsPanel;

	private Label titleLabel;

	private Label subtitleLabel;

	private Label statusLabel;

	private Label countLabel;

	private FlowLayoutPanel sidebarGamesPanel;

	private Panel searchHost;

	private TextBox searchBox;

	private GlowButton addButton;

	private GlowButton scanButton;

	private NavButton navHome;

	private NavButton navLibrary;

	internal AppSettings uiSettings = new AppSettings();

	public bool PlaytimeBadgesVisible { get { return uiSettings == null || uiSettings.ShowPlaytimeBadges; } }

	private Panel sidebarUserCard;

	private Label sidebarUserName;

	private Label sidebarUserStatus;

	private AvatarPanel sidebarAvatar;

	private AvatarPanel topAvatar;

	private Label topUserName;

	private Panel logoTextPanel;

	private GlowButton pillAll;

	private GlowButton pillInstalled;

	private GlowButton pillFavorites;

	private string homeFilter = "all";

	private Panel homePanel;

	private NavButton navFavorites;

	private NavButton navSettings;

	private NavButton navStore;

	private NavButton navXbox;

	private NavButton navMusic;

	private NavButton navProfile;

	private FlowLayoutPanel musicPanel;

	private TextBox musicSearchBox;

	private FlowLayoutPanel musicListPanel;

	private Label nowPlayingLabel;

	private string currentSongPath;

	private FlowLayoutPanel xboxPanel;

	private FlowLayoutPanel storePanel;

	private bool storeLoaded;

	private Label xboxStatusLabel;

	private EmptyStatePanel emptyState;

	private Timer toastTimer;

	private Timer searchTimer;

	private GlowButton clearSearchButton;

	private string libraryLoadWarning;

	private bool suppressLowEndEvents;

	private Timer lowEndFolderTimer;

	private GlowButton leApplyButton;

	private GlowButton leRestoreButton;

	private GlowButton leLaunchButton;

	private string cachedProxySource;

	private DateTime cachedProxySourceTime = DateTime.MinValue;

	private readonly Dictionary<string, bool> proxyDllCache = new Dictionary<string, bool>(StringComparer.OrdinalIgnoreCase);

	private DateTime lastGameLaunch = DateTime.MinValue;

	private bool lowEndLaunching;

	private LowEndState lowEndState;

	private HardwareInfo lowEndHardware;

	private FlowLayoutPanel lowEndPanel;

	private NavButton navLowEnd;

	private Label leSpecsLabel;

	private Label leTierSummary;

	private Label leFolderStatus;

	private Label leApplyStatus;

	private Label leLaunchStatus;

	private TextBox leFolderBox;

	private GlowButton leTierPotato;

	private GlowButton leTierLow;

	private GlowButton leTierBalanced;

	private ThemeCheckBox leCloseCheck;

	private ThemeCheckBox leBoostCheck;

	private GlowButton leProxyButton;

	private Label leProxyStatus;

	private Label leRunStatus;

	private Timer leDiagTimer;

	private int leDiagTicks;

	private bool leDiagSettled;

	private Timer leBoostTimer;

	private Timer leCloseTimer;

	private DateTime leLaunchTime;

	private int leBoostTicks;

	private bool leBoostDone;

	private static string LowEndStateFile => Path.Combine(DataDir, "lowend.xml");

	public LauncherForm()
	{
		Text = "SOWA - Game Launcher";
		base.FormBorderStyle = FormBorderStyle.None;
		base.StartPosition = FormStartPosition.CenterScreen;
		BackColor = Theme.Border;
		base.Padding = new Padding(1);
		base.ClientSize = new Size(1440, 900);
		MinimumSize = new Size(900, 600);
		base.AllowDrop = true;
		DoubleBuffered = true;
		base.KeyPreview = true;
		SetStyle(ControlStyles.ResizeRedraw | ControlStyles.AllPaintingInWmPaint | ControlStyles.OptimizedDoubleBuffer, value: true);
		LoadLibrary();
		uiSettings = AppSettings.Load();
		Color savedAccent;
		if (Theme.TryParseHex(uiSettings.AccentHex, out savedAccent)) Theme.SetAccent(savedAccent);
		BuildUi();
		toastTimer = new Timer();
		toastTimer.Interval = 3500;
		Timer timer = toastTimer;
		EventHandler value = delegate
		{
			toastTimer.Stop();
			statusLabel.Text = "READY";
			statusLabel.ForeColor = Theme.Muted;
		};
		timer.Tick += value;
		base.Shown += delegate
		{
			LayoutSidebar();
			LayoutTopBar();
			if (currentView == "home") RebuildHome();
			Win32.SetCue(searchBox, "Search games, friends, store\u2026");
			if (games.Count == 0) ScanPcGames();
			else
			{
				System.Threading.Thread coverThread = new System.Threading.Thread((System.Threading.ThreadStart)delegate
				{
					DownloadCovers();
					SaveLibrary();
					try { BeginInvoke((MethodInvoker)delegate { RebuildLibrary(); if (currentView == "home") RebuildHome(); }); } catch { }
				});
				coverThread.IsBackground = true;
				coverThread.Start();
			}
			if (uiSettings.AutoUpdates) Updater.CheckInBackground(this, false);
			if (!string.IsNullOrEmpty(libraryLoadWarning))
			{
				ShowToast(libraryLoadWarning);
			}
			if (OpenLowEnd)
			{
				ShowView("lowend");
			}
			if (AutoLaunch)
			{
				BeginInvoke((MethodInvoker)delegate
				{
					LaunchLowEnd();
				});
			}
		};
		base.DragEnter += delegate(object sender, DragEventArgs e)
		{
			e.Effect = GetDroppedPrograms(e).Count > 0 ? DragDropEffects.Copy : DragDropEffects.None;
		};
		base.DragDrop += delegate(object sender, DragEventArgs e)
		{
			AddDroppedPrograms(GetDroppedPrograms(e));
		};
		base.KeyDown += LauncherForm_KeyDown;
	}

	protected override void OnLoad(EventArgs e)
	{
		base.OnLoad(e);
		Rectangle rectangle = (base.MaximizedBounds = Screen.FromControl(this).WorkingArea);
		int maxWidth = Math.Max(MinimumSize.Width, rectangle.Width - 20);
		int maxHeight = Math.Max(MinimumSize.Height, rectangle.Height - 20);
		if (base.Width > maxWidth)
		{
			base.Width = maxWidth;
		}
		if (base.Height > maxHeight)
		{
			base.Height = maxHeight;
		}
		if (base.Left < rectangle.Left || base.Top < rectangle.Top || base.Right > rectangle.Right || base.Bottom > rectangle.Bottom)
		{
			base.Location = new Point(rectangle.Left + Math.Max(0, (rectangle.Width - base.Width) / 2), rectangle.Top + Math.Max(0, (rectangle.Height - base.Height) / 2));
		}
	}

	protected override void WndProc(ref Message m)
	{
		const int WM_NCHITTEST = 0x0084;
		if (m.Msg == WM_NCHITTEST && base.WindowState == FormWindowState.Normal)
		{
			base.WndProc(ref m);
			if ((int)m.Result == 1)
			{
				Point point = PointToClient(Cursor.Position);
				const int grip = 7;
				bool left = point.X <= grip;
				bool right = point.X >= base.ClientSize.Width - grip;
				bool top = point.Y <= grip;
				bool bottom = point.Y >= base.ClientSize.Height - grip;
				if (top && left) m.Result = (IntPtr)13;
				else if (top && right) m.Result = (IntPtr)14;
				else if (bottom && left) m.Result = (IntPtr)16;
				else if (bottom && right) m.Result = (IntPtr)17;
				else if (left) m.Result = (IntPtr)10;
				else if (right) m.Result = (IntPtr)11;
				else if (top) m.Result = (IntPtr)12;
				else if (bottom) m.Result = (IntPtr)15;
			}
			return;
		}
		base.WndProc(ref m);
	}

	private void BuildUi()
	{
		BackColor = Theme.Bg;
		titleBar = new Panel();
		titleBar.Dock = DockStyle.Top;
		titleBar.Height = 60;
		titleBar.BackColor = Theme.Bg;
		sidebar = new Panel();
		sidebar.Dock = DockStyle.Left;
		sidebar.Width = uiSettings.SidebarCompact ? 68 : 215;
		sidebar.BackColor = Theme.Sidebar;
		content = new Panel();
		content.Dock = DockStyle.Fill;
		content.BackColor = Theme.Bg;
		content.Padding = new Padding(24, 8, 24, 8);
		// Last added docks first: sidebar takes the full height, the top bar
		// sits over the main area only, content fills what is left.
		base.Controls.Add(content);
		base.Controls.Add(titleBar);
		base.Controls.Add(sidebar);
		BuildSidebar();
		BuildTitleBar();
		BuildContent();
		RefreshIdentity();
		ShowView("home");
	}

	private void BuildTitleBar()
	{
		titleBar.Paint += delegate(object sender, PaintEventArgs e)
		{
			using Pen pen = new Pen(Theme.Border, 1f);
			e.Graphics.DrawLine(pen, 0, titleBar.Height - 1, titleBar.Width, titleBar.Height - 1);
		};
		BuildSearchHost();
		titleBar.Controls.Add(searchHost);
		pillAll = MakeFilterPill("All Games", "all");
		pillInstalled = MakeFilterPill("Installed", "installed");
		pillFavorites = MakeFilterPill("Favorites", "favorites");
		titleBar.Controls.Add(pillAll);
		titleBar.Controls.Add(pillInstalled);
		titleBar.Controls.Add(pillFavorites);
		WindowButton close = new WindowButton();
		close.Kind = "close";
		close.AccessibleName = "Close window";
		close.Danger = true;
		close.Size = new Size(34, 34);
		close.Top = 13;
		close.Click += delegate { Close(); };
		titleBar.Controls.Add(close);
		WindowButton maximize = new WindowButton();
		maximize.Kind = "maximize";
		maximize.AccessibleName = "Maximize or restore window";
		maximize.Size = new Size(34, 34);
		maximize.Top = 13;
		maximize.Click += delegate { ToggleMaximize(); };
		titleBar.Controls.Add(maximize);
		WindowButton minimize = new WindowButton();
		minimize.Kind = "minimize";
		minimize.AccessibleName = "Minimize window";
		minimize.Size = new Size(34, 34);
		minimize.Top = 13;
		minimize.Click += delegate { base.WindowState = FormWindowState.Minimized; };
		titleBar.Controls.Add(minimize);
		Panel bell = BuildNotificationBell();
		titleBar.Controls.Add(bell);
		topAvatar = new AvatarPanel();
		topAvatar.Size = new Size(36, 36);
		topAvatar.Top = 12;
		topAvatar.ShowOnlineDot = true;
		topAvatar.Cursor = Cursors.Hand;
		topAvatar.AccessibleName = "Your profile";
		topAvatar.Click += delegate { ShowView("profile"); };
		titleBar.Controls.Add(topAvatar);
		topUserName = new Label();
		topUserName.Font = Theme.Body(9.5f, FontStyle.Bold);
		topUserName.ForeColor = Theme.Text;
		topUserName.AutoEllipsis = true;
		topUserName.UseMnemonic = false;
		topUserName.Size = new Size(110, 36);
		topUserName.Top = 12;
		topUserName.TextAlign = ContentAlignment.MiddleLeft;
		topUserName.Cursor = Cursors.Hand;
		topUserName.Click += delegate { ShowView("profile"); };
		titleBar.Controls.Add(topUserName);
		titleBar.Resize += delegate { LayoutTopBar(close, maximize, minimize, bell); };
		LayoutTopBar(close, maximize, minimize, bell);
		titleBar.MouseDown += delegate(object sender, MouseEventArgs e)
		{
			if (e.Y < 10) Win32.DragWindow(this);
		};
		titleBar.DoubleClick += delegate { ToggleMaximize(); };
	}

	private GlowButton MakeFilterPill(string text, string filter)
	{
		GlowButton pill = new GlowButton();
		pill.Text = text;
		pill.Font = Theme.Body(9f, FontStyle.Bold);
		pill.AccentColor = Theme.Accent;
		pill.Filled = true;
		pill.ExactColor = true;
		pill.Size = new Size(text.Length > 10 ? 104 : 92, 34);
		pill.Top = 13;
		pill.Click += delegate { SetHomeFilter(filter); };
		return pill;
	}

	private void SetHomeFilter(string filter)
	{
		homeFilter = filter;
		UpdateFilterPills();
		if (currentView == "home")
		{
			RebuildHome();
		}
		else if (filter == "favorites")
		{
			ShowView("favorites");
		}
		else
		{
			ShowView("library");
		}
	}

	private void UpdateFilterPills()
	{
		if (pillAll == null) return;
		string active = currentView == "favorites" ? "favorites" : homeFilter;
		GlowButton[] pills = new GlowButton[] { pillAll, pillInstalled, pillFavorites };
		string[] names = new string[] { "all", "installed", "favorites" };
		for (int i = 0; i < pills.Length; i++)
		{
			bool selected = active == names[i];
			pills[i].Dark = !selected;
			pills[i].ExactColor = selected;
			pills[i].AccentColor = Theme.Accent;
			pills[i].Invalidate();
		}
	}

	private void LayoutTopBar(WindowButton close, WindowButton maximize, WindowButton minimize, Panel bell)
	{
		if (titleBar == null) return;
		int width = titleBar.ClientSize.Width;
		if (width <= 0) width = 900;
		close.Left = width - 46;
		maximize.Left = close.Left - 38;
		minimize.Left = maximize.Left - 38;
		bell.Left = minimize.Left - 46;
		bell.Top = 12;
		if (topUserName != null) topUserName.Left = bell.Left - 118;
		if (topAvatar != null) topAvatar.Left = bell.Left - 162;
		bool showPills = width >= 860;
		if (pillAll != null) pillAll.Visible = showPills && (currentView == "home" || currentView == "library" || currentView == "favorites");
		if (pillInstalled != null) pillInstalled.Visible = pillAll != null && pillAll.Visible;
		if (pillFavorites != null) pillFavorites.Visible = pillAll != null && pillAll.Visible;
		if (topUserName != null) topUserName.Visible = width >= 760;
		if (searchHost != null)
		{
			int pillsWidth = (pillAll != null && pillAll.Visible) ? 316 : 0;
			int rightEdge = (topAvatar != null ? topAvatar.Left : bell.Left) - 16;
			searchHost.Left = 24;
			searchHost.Top = 12;
			searchHost.Width = Math.Max(200, Math.Min(430, rightEdge - pillsWidth - 40));
			if (searchBox != null) searchBox.Width = Math.Max(110, searchHost.Width - 82);
			if (clearSearchButton != null) clearSearchButton.Left = Math.Max(0, searchHost.Width - 38);
			int x = searchHost.Left + searchHost.Width + 14;
			if (pillAll != null) { pillAll.Left = x; x += pillAll.Width + 8; }
			if (pillInstalled != null) { pillInstalled.Left = x; x += pillInstalled.Width + 8; }
			if (pillFavorites != null) { pillFavorites.Left = x; }
		}
	}

	private void LayoutTopBar()
	{
		// Re-run layout with the controls already in the top bar.
		if (titleBar == null) return;
		foreach (Control control in titleBar.Controls)
		{
			if (control is WindowButton && ((WindowButton)control).Kind == "close")
			{
				WindowButton close = (WindowButton)control;
				WindowButton maximize = null;
				WindowButton minimize = null;
				foreach (Control other in titleBar.Controls)
				{
					if (other is WindowButton && ((WindowButton)other).Kind == "maximize") maximize = (WindowButton)other;
					if (other is WindowButton && ((WindowButton)other).Kind == "minimize") minimize = (WindowButton)other;
				}
				if (maximize != null && minimize != null && notificationBell != null)
				{
					LayoutTopBar(close, maximize, minimize, notificationBell);
				}
				return;
			}
		}
	}

	private void BuildSearchHost()
	{
		searchHost = new Panel();
		searchHost.Location = new Point(24, 12);
		searchHost.Size = new Size(400, 36);
		searchHost.BackColor = Theme.Panel2;
		bool searchFocused = false;
		searchHost.Paint += delegate(object sender, PaintEventArgs e)
		{
			e.Graphics.SmoothingMode = SmoothingMode.AntiAlias;
			using GraphicsPath path2 = Theme.Round(new Rectangle(0, 0, searchHost.Width - 1, searchHost.Height - 1), 18);
			using Pen pen3 = new Pen(searchFocused ? Theme.FocusRing : Theme.Border, searchFocused ? 1.6f : 1f);
			e.Graphics.DrawPath(pen3, path2);
		};
		searchHost.Resize += delegate
		{
			using GraphicsPath path = Theme.Round(new Rectangle(0, 0, searchHost.Width, searchHost.Height), 18);
			searchHost.Region = new Region(path);
		};
		Panel icon = new Panel();
		icon.Location = new Point(12, 9);
		icon.Size = new Size(18, 18);
		icon.BackColor = Theme.Panel2;
		icon.Paint += delegate(object sender, PaintEventArgs e)
		{
			e.Graphics.SmoothingMode = SmoothingMode.AntiAlias;
			using Pen pen2 = new Pen(Theme.Muted, 1.7f);
			e.Graphics.DrawEllipse(pen2, 2, 2, 9, 9);
			e.Graphics.DrawLine(pen2, 10, 10, 15, 15);
		};
		searchHost.Controls.Add(icon);
		searchBox = new TextBox();
		searchBox.Location = new Point(38, 9);
		searchBox.Width = 320;
		searchBox.Font = Theme.Body(9.5f);
		searchBox.BackColor = Theme.Panel2;
		searchBox.ForeColor = Theme.Text;
		searchBox.BorderStyle = BorderStyle.None;
		searchBox.GotFocus += delegate { searchFocused = true; searchHost.Invalidate(); };
		searchBox.LostFocus += delegate { searchFocused = false; searchHost.Invalidate(); };
		searchTimer = new Timer();
		searchTimer.Interval = 180;
		searchTimer.Tick += delegate
		{
			searchTimer.Stop();
			if (currentView == "home") RebuildHome();
			else if (currentView == "library" || currentView == "favorites") RebuildLibrary();
		};
		searchBox.TextChanged += delegate
		{
			searchText = searchBox.Text.Trim();
			if (clearSearchButton != null) clearSearchButton.Visible = searchText.Length > 0;
			if (searchTimer != null) { searchTimer.Stop(); searchTimer.Start(); }
		};
		searchBox.KeyDown += delegate(object sender, KeyEventArgs e)
		{
			if (e.KeyCode == Keys.Return && currentView != "home" && currentView != "library" && currentView != "favorites")
			{
				ShowView("library");
				e.SuppressKeyPress = true;
			}
		};
		searchHost.Controls.Add(searchBox);
		clearSearchButton = new GlowButton();
		clearSearchButton.Text = "\u00d7";
		clearSearchButton.Font = Theme.Body(13f, FontStyle.Bold);
		clearSearchButton.AccentColor = Theme.Muted;
		clearSearchButton.Filled = false;
		clearSearchButton.Size = new Size(28, 26);
		clearSearchButton.Location = new Point(364, 5);
		clearSearchButton.Visible = false;
		clearSearchButton.AccessibleName = "Clear search";
		clearSearchButton.Click += delegate { searchBox.Text = ""; searchBox.Focus(); };
		searchHost.Controls.Add(clearSearchButton);
	}

	// Refresh sidebar/top-bar identity (name + avatar) from the profile.
	private void RefreshIdentity()
	{
		string name = ProfileName;
		string initial = name.Length > 0 ? name.Substring(0, 1).ToUpperInvariant() : "S";
		if (sidebarUserName != null) sidebarUserName.Text = name;
		if (topUserName != null) topUserName.Text = name;
		if (sidebarAvatar != null) { sidebarAvatar.Initial = initial; sidebarAvatar.Invalidate(); }
		if (topAvatar != null) { topAvatar.Initial = initial; topAvatar.Invalidate(); }
		UpdateCount();
	}

	private NavButton MakeNav(string text, string icon, string view, int top)
	{
		NavButton nav = new NavButton();
		nav.Text = text;
		nav.IconKind = icon;
		nav.AccessibleName = text;
		nav.Location = new Point(12, top);
		nav.Size = new Size(Math.Max(44, sidebar.Width - 24), 38);
		nav.Click += delegate { ShowView(view); };
		sidebar.Controls.Add(nav);
		return nav;
	}

	private void BuildSidebar()
	{
		sidebar.Paint += delegate(object sender, PaintEventArgs e)
		{
			using Pen pen = new Pen(Theme.Border, 1f);
			e.Graphics.DrawLine(pen, sidebar.Width - 1, 0, sidebar.Width - 1, sidebar.Height);
		};
		LogoMark logoMark = new LogoMark();
		logoMark.Location = new Point(16, 16);
		logoMark.Size = new Size(38, 38);
		logoMark.Cursor = Cursors.Hand;
		logoMark.Click += delegate { ShowView("home"); };
		logoMark.MouseDown += delegate { Win32.DragWindow(this); };
		sidebar.Controls.Add(logoMark);
		logoTextPanel = new Panel();
		logoTextPanel.Location = new Point(64, 14);
		logoTextPanel.Size = new Size(140, 42);
		logoTextPanel.BackColor = Color.Transparent;
		Label brand = new Label();
		brand.Text = "SOWA";
		brand.Font = Theme.Display(16f);
		brand.ForeColor = Theme.Text;
		brand.AutoSize = true;
		brand.Location = new Point(0, 0);
		logoTextPanel.Controls.Add(brand);
		Label brandSub = new Label();
		brandSub.Text = "L A U N C H E R";
		brandSub.Font = Theme.Body(7f, FontStyle.Bold);
		brandSub.ForeColor = Theme.Muted;
		brandSub.AutoSize = true;
		brandSub.Location = new Point(1, 26);
		logoTextPanel.Controls.Add(brandSub);
		sidebar.Controls.Add(logoTextPanel);
		Label menuLabel = new Label();
		menuLabel.Text = "M E N U";
		menuLabel.Font = Theme.Body(7.5f, FontStyle.Bold);
		menuLabel.ForeColor = Theme.Muted;
		menuLabel.AutoSize = true;
		menuLabel.Location = new Point(16, 78);
		menuLabel.Tag = "menuLabel";
		sidebar.Controls.Add(menuLabel);
		int y = 102;
		navHome = MakeNav("Home", "home", "home", y); y += 44;
		navLibrary = MakeNav("Library", "library", "library", y); y += 44;
		navStore = MakeNav("Store", "store", "store", y); y += 44;
		navXbox = MakeNav("Xbox", "xbox", "xbox", y); y += 44;
		navMusic = MakeNav("Music", "music", "music", y); y += 44;
		navProfile = MakeNav("Profile", "profile", "profile", y); y += 44;
		navSettings = MakeNav("Settings", "settings", "settings", y); y += 44;
		navFavorites = MakeNav("Favorites", "favorites", "favorites", y); y += 44;
		// User card pinned to the sidebar bottom.
		sidebarUserCard = new Panel();
		sidebarUserCard.Height = 64;
		sidebarUserCard.BackColor = Theme.Panel;
		sidebarUserCard.Cursor = Cursors.Hand;
		sidebarUserCard.Anchor = AnchorStyles.Left | AnchorStyles.Right | AnchorStyles.Bottom;
		sidebarUserCard.Paint += delegate(object sender, PaintEventArgs e)
		{
			e.Graphics.SmoothingMode = SmoothingMode.AntiAlias;
			using GraphicsPath path = Theme.Round(new Rectangle(0, 0, sidebarUserCard.Width - 1, sidebarUserCard.Height - 1), 12);
			using Pen pen = new Pen(Theme.Border, 1f);
			e.Graphics.DrawPath(pen, path);
		};
		sidebarUserCard.Resize += delegate
		{
			using GraphicsPath path = Theme.Round(new Rectangle(0, 0, sidebarUserCard.Width, sidebarUserCard.Height), 12);
			sidebarUserCard.Region = new Region(path);
		};
		sidebarAvatar = new AvatarPanel();
		sidebarAvatar.Size = new Size(40, 40);
		sidebarAvatar.Location = new Point(12, 12);
		sidebarAvatar.ShowOnlineDot = true;
		sidebarUserCard.Controls.Add(sidebarAvatar);
		sidebarUserName = new Label();
		sidebarUserName.Font = Theme.Body(10f, FontStyle.Bold);
		sidebarUserName.ForeColor = Theme.Text;
		sidebarUserName.AutoEllipsis = true;
		sidebarUserName.UseMnemonic = false;
		sidebarUserName.Location = new Point(62, 12);
		sidebarUserName.Size = new Size(120, 20);
		sidebarUserCard.Controls.Add(sidebarUserName);
		sidebarUserStatus = new Label();
		sidebarUserStatus.Text = "Online";
		sidebarUserStatus.Font = Theme.Body(8.5f);
		sidebarUserStatus.ForeColor = Theme.Green;
		sidebarUserStatus.Location = new Point(62, 34);
		sidebarUserStatus.Size = new Size(120, 16);
		sidebarUserCard.Controls.Add(sidebarUserStatus);
		EventHandler openProfile = delegate { ShowView("profile"); };
		sidebarUserCard.Click += openProfile;
		sidebarAvatar.Click += openProfile;
		sidebarUserName.Click += openProfile;
		sidebarUserStatus.Click += openProfile;
		sidebar.Controls.Add(sidebarUserCard);
		countLabel = new Label();
		countLabel.Visible = false;
		sidebar.Controls.Add(countLabel);
		sidebar.Resize += delegate { LayoutSidebar(); };
		LayoutSidebar();
	}

	private void LayoutSidebar()
	{
		if (sidebar == null) return;
		bool compact = sidebar.Width < 120;
		if (logoTextPanel != null) logoTextPanel.Visible = !compact;
		foreach (Control control in sidebar.Controls)
		{
			if (control is NavButton)
			{
				control.Width = Math.Max(40, sidebar.Width - 24);
			}
			if (control.Tag != null && control.Tag.ToString() == "menuLabel")
			{
				control.Visible = !compact;
			}
		}
		if (sidebarUserCard != null)
		{
			sidebarUserCard.Location = new Point(12, Math.Max(470, sidebar.Height - 80));
			sidebarUserCard.Width = Math.Max(44, sidebar.Width - 24);
			if (sidebarUserName != null) sidebarUserName.Visible = !compact;
			if (sidebarUserStatus != null) sidebarUserStatus.Visible = !compact;
			if (sidebarAvatar != null) sidebarAvatar.Left = compact ? Math.Max(2, (sidebarUserCard.Width - 40) / 2) : 12;
		}
	}

	private void RebuildSidebarGames()
	{
		if (sidebarGamesPanel == null)
		{
			return;
		}
		sidebarGamesPanel.SuspendLayout();
		Control[] old = new Control[sidebarGamesPanel.Controls.Count];
		sidebarGamesPanel.Controls.CopyTo(old, 0);
		sidebarGamesPanel.Controls.Clear();
		foreach (Control control in old) control.Dispose();
		List<GameEntry> sorted = new List<GameEntry>(games);
		sorted.Sort(delegate(GameEntry a, GameEntry b) { return string.Compare(a.Name, b.Name, StringComparison.OrdinalIgnoreCase); });
		if (sorted.Count == 0)
		{
			Label empty = new Label();
			empty.Text = "No games yet.\nDrag .exe files in to add them.";
			empty.Font = Theme.Body(8.5f);
			empty.ForeColor = Theme.Muted;
			empty.Size = new Size(216, 44);
			empty.Location = new Point(8, 4);
			sidebarGamesPanel.Controls.Add(empty);
		}
		foreach (GameEntry game in sorted)
		{
			GameEntry entry = game;
			Panel row = new Panel();
			row.Size = new Size(224, 28);
			row.Margin = new Padding(0, 0, 0, 2);
			row.BackColor = Color.Transparent;
			row.Cursor = Cursors.Hand;
			Label dot = new Label();
			dot.Text = entry.Favorite ? "★" : "▸";
			dot.Font = Theme.Body(8f);
			dot.ForeColor = entry.Favorite ? Theme.Gold : Theme.Cyan;
			dot.TextAlign = ContentAlignment.MiddleCenter;
			dot.Size = new Size(22, 28);
			dot.Location = new Point(4, 0);
			row.Controls.Add(dot);
			Label name = new Label();
			name.Text = entry.Name;
			name.Font = Theme.Body(9f);
			name.ForeColor = Theme.MixColor(Theme.Muted, Theme.Text, 0.35);
			name.AutoEllipsis = true;
			name.UseMnemonic = false;
			name.TextAlign = ContentAlignment.MiddleLeft;
			name.Size = new Size(190, 28);
			name.Location = new Point(28, 0);
			row.Controls.Add(name);
			EventHandler enter = delegate { row.BackColor = Theme.Alpha(Color.White, 14); name.ForeColor = Theme.Text; };
			EventHandler leave = delegate { row.BackColor = Color.Transparent; name.ForeColor = Theme.MixColor(Theme.Muted, Theme.Text, 0.35); };
			row.MouseEnter += enter; dot.MouseEnter += enter; name.MouseEnter += enter;
			row.MouseLeave += leave; dot.MouseLeave += leave; name.MouseLeave += leave;
			EventHandler click = delegate { ShowView(entry.Favorite ? "favorites" : "library"); if (searchBox != null) { searchBox.Text = entry.Name; } };
			row.Click += click; dot.Click += click; name.Click += click;
			EventHandler dbl = delegate { LaunchGame(entry); };
			row.DoubleClick += dbl; dot.DoubleClick += dbl; name.DoubleClick += dbl;
			sidebarGamesPanel.Controls.Add(row);
		}
		sidebarGamesPanel.ResumeLayout();
	}

	private void BuildContent()
	{
		header = new Panel();
		header.Dock = DockStyle.Top;
		header.Height = 78;
		header.BackColor = Theme.Bg;
		header.Resize += delegate
		{
			LayoutHeader();
		};
		titleLabel = new Label();
		titleLabel.Text = "Library";
		titleLabel.Font = Theme.Display(22f);
		titleLabel.ForeColor = Theme.Text;
		titleLabel.AutoSize = true;
		titleLabel.Location = new Point(0, 0);
		header.Controls.Add(titleLabel);
		subtitleLabel = new Label();
		subtitleLabel.Text = "Your PC games, Xbox and music — everything in one place.";
		subtitleLabel.Font = Theme.Body(9f);
		subtitleLabel.ForeColor = Theme.Muted;
		subtitleLabel.AutoSize = true;
		subtitleLabel.Location = new Point(0, 40);
		header.Controls.Add(subtitleLabel);
		addButton = new GlowButton();
		addButton.Text = "+  Add a Game";
		addButton.AccentColor = Theme.Accent;
		addButton.Filled = true;
		addButton.ExactColor = true;
		addButton.CornerRadius = 9;
		addButton.Size = new Size(140, 36);
		addButton.Location = new Point(500, 14);
		addButton.Click += delegate
		{
			AddGame();
		};
		header.Controls.Add(addButton);
		scanButton = new GlowButton();
		scanButton.Text = "⟳  Scan Games";
		scanButton.AccentColor = Theme.Accent;
		scanButton.Filled = false;
		scanButton.Dark = true;
		scanButton.CornerRadius = 9;
		scanButton.Size = new Size(138, 36);
		scanButton.Location = new Point(360, 14);
		scanButton.Click += delegate { ScanPcGames(); };
		header.Controls.Add(scanButton);
		statusLabel = new Label();
		statusLabel.Dock = DockStyle.Bottom;
		statusLabel.Height = 24;
		statusLabel.Text = "READY";
		statusLabel.Font = Theme.Body(7.8f, FontStyle.Bold);
		statusLabel.ForeColor = Theme.Muted;
		statusLabel.TextAlign = ContentAlignment.MiddleLeft;
		statusLabel.Padding = new Padding(2, 0, 0, 0);
		statusLabel.Paint += delegate(object sender, PaintEventArgs e)
		{
			using Pen pen = new Pen(Theme.Border, 1f);
			e.Graphics.DrawLine(pen, 0, 0, statusLabel.Width, 0);
		};
		cardsPanel = new FlowLayoutPanel();
		cardsPanel.Dock = DockStyle.Fill;
		cardsPanel.BackColor = Theme.Bg;
		cardsPanel.AutoScroll = true;
		cardsPanel.WrapContents = true;
		cardsPanel.FlowDirection = FlowDirection.LeftToRight;
		cardsPanel.Padding = new Padding(0, 10, 0, 0);
		cardsPanel.Resize += delegate
		{
			LayoutCards();
		};
		settingsPanel = new FlowLayoutPanel();
		settingsPanel.Resize += delegate { LayoutSettingsPage(); };
		settingsPanel.Dock = DockStyle.Fill;
		settingsPanel.BackColor = Theme.Bg;
		settingsPanel.AutoScroll = true;
		settingsPanel.WrapContents = false;
		settingsPanel.FlowDirection = FlowDirection.TopDown;
		settingsPanel.Padding = new Padding(0, 6, 0, 0);
		settingsPanel.Visible = false;
		content.Controls.Add(cardsPanel);
		content.Controls.Add(settingsPanel);
		BuildLowEndPanel();
		lowEndPanel.Resize += delegate { CenterFlowPanel(lowEndPanel); };
		content.Controls.Add(lowEndPanel);
		BuildStorePanel();
		content.Controls.Add(storePanel);
		BuildXboxPanel();
		xboxPanel.Resize += delegate { CenterFlowPanel(xboxPanel); };
		content.Controls.Add(xboxPanel);
		BuildProfilePanel();
		profilePanel.Resize += delegate { CenterFlowPanel(profilePanel, 760); };
		content.Controls.Add(profilePanel);
		BuildMusicPanel();
		musicPanel.Resize += delegate { CenterFlowPanel(musicPanel, 760); };
		content.Controls.Add(musicPanel);
		BuildHomePanel();
		content.Controls.Add(homePanel);
		content.Controls.Add(statusLabel);
		content.Controls.Add(header);
		BuildSettings();
		LayoutHeader();
	}

	private void LayoutHeader()
	{
		if (header == null) return;
		if (addButton != null)
		{
			addButton.Left = Math.Max(0, header.ClientSize.Width - addButton.Width);
			addButton.Top = 14;
		}
		if (scanButton != null && addButton != null)
		{
			scanButton.Left = Math.Max(0, addButton.Left - scanButton.Width - 10);
			scanButton.Top = 14;
		}
		if (subtitleLabel != null)
		{
			subtitleLabel.MaximumSize = new Size(Math.Max(200, header.ClientSize.Width - 320), 24);
		}
	}

	private void LayoutCards()
	{
		if (cardsPanel == null) return;
		int available = Math.Max(280, cardsPanel.ClientSize.Width - 4);
		if (emptyState != null)
		{
			emptyState.Width = Math.Max(320, available - 8);
		}
		int columns = uiSettings != null && uiSettings.GridColumns >= 3
			? uiSettings.GridColumns
			: Math.Max(1, (available + 14) / 230);
		int cardWidth = Math.Max(164, (available - (columns - 1) * 14) / columns);
		foreach (Control control in cardsPanel.Controls)
		{
			if (control is GameCard)
			{
				control.Width = cardWidth;
				control.Height = 256;
				control.Margin = new Padding(0, 0, 14, 16);
			}
		}
	}

	private static void CenterFlowPanel(FlowLayoutPanel panel)
	{
		CenterFlowPanel(panel, 680);
	}

	private static void CenterFlowPanel(FlowLayoutPanel panel, int cardWidth)
	{
		if (panel == null)
		{
			return;
		}
		int left = Math.Max(0, (panel.ClientSize.Width - cardWidth) / 2);
		if (panel.Padding.Left != left)
		{
			panel.Padding = new Padding(left, 10, 0, 0);
		}
	}

	private void BuildSettings()
	{
		BuildSettingsPage();
	}

	private Panel CreateSettingsCard(string heading, string body, int height)
	{
		Panel card = new Panel();
		card.Width = 680;
		card.Height = height;
		card.BackColor = Theme.Card;
		card.Margin = new Padding(0, 0, 0, 14);
		using (GraphicsPath path = Theme.Round(new Rectangle(0, 0, card.Width - 1, card.Height - 1), 16))
		{
			card.Region = new Region(path);
		}
		card.Paint += delegate(object sender, PaintEventArgs e)
		{
			e.Graphics.SmoothingMode = SmoothingMode.AntiAlias;
			using (GraphicsPath path2 = Theme.Round(new Rectangle(0, 0, card.Width - 1, card.Height - 1), 14))
			{
				using Pen pen = new Pen(Theme.Border, 1f);
				e.Graphics.DrawPath(pen, path2);
			}
		};
		Label label = new Label();
		label.Text = heading;
		label.Font = Theme.Body(8.5f, FontStyle.Bold);
		label.ForeColor = Theme.Text;
		label.BackColor = Color.Transparent;
		label.AutoSize = true;
		label.Location = new Point(18, 16);
		card.Controls.Add(label);
		Label label2 = new Label();
		label2.Text = body;
		label2.Font = Theme.Body(8.6f);
		label2.ForeColor = Theme.Muted;
		label2.BackColor = Color.Transparent;
		label2.UseMnemonic = false;
		label2.Location = new Point(18, 42);
		label2.Size = new Size(440, height - 50);
		card.Controls.Add(label2);
		return card;
	}


	private Panel MakeXboxCard(string heading, string body, string buttonText, EventHandler onClick)
	{
		Panel card = new Panel();
		card.Width = 680;
		card.Height = 118;
		card.BackColor = Theme.Card;
		card.Margin = new Padding(0, 0, 0, 14);
		card.Paint += delegate(object sender, PaintEventArgs e)
		{
			e.Graphics.SmoothingMode = SmoothingMode.AntiAlias;
			using (GraphicsPath path = Theme.Round(new Rectangle(0, 0, card.Width - 1, card.Height - 1), 6))
			using (Pen pen = new Pen(Theme.Alpha(Color.White, 20), 1f))
			{
				e.Graphics.DrawPath(pen, path);
			}
		};
		Label title = new Label();
		title.Text = heading;
		title.Font = Theme.Display(11f);
		title.ForeColor = Theme.Text;
		title.Location = new Point(18, 14);
		title.Size = new Size(460, 22);
		card.Controls.Add(title);
		Label text = new Label();
		text.Text = body;
		text.Font = Theme.Body(9f);
		text.ForeColor = Theme.Muted;
		text.Location = new Point(18, 42);
		text.Size = new Size(460, 58);
		card.Controls.Add(text);
		GlowButton button = new GlowButton();
		button.Text = buttonText;
		button.AccentColor = Theme.Green;
		button.Filled = true;
		button.Size = new Size(168, 36);
		button.Location = new Point(494, 40);
		button.Click += onClick;
		card.Controls.Add(button);
		return card;
	}

	private void BuildXboxPanel()
	{
		xboxPanel = new FlowLayoutPanel();
		xboxPanel.Dock = DockStyle.Fill;
		xboxPanel.BackColor = Theme.Bg;
		xboxPanel.AutoScroll = true;
		xboxPanel.WrapContents = false;
		xboxPanel.FlowDirection = FlowDirection.TopDown;
		xboxPanel.Padding = new Padding(0, 10, 0, 0);
		xboxPanel.Visible = false;
		xboxPanel.Controls.Add(MakeXboxCard("Installed Xbox / Game Pass PC games", "Scan the XboxGames folders on your drives and add the games you already installed with the Xbox app. They launch from SOWA like normal PC games.", "SCAN & ADD GAMES", delegate { ScanXboxGames(); }));
		xboxPanel.Controls.Add(MakeXboxCard("Xbox Cloud Gaming", "Stream Game Pass games from Microsoft's servers in your browser. Works on your RX 580 because the game runs in the cloud. Needs Game Pass Ultimate.", "ADD TO LIBRARY", delegate { AddXboxShortcut("Xbox Cloud Gaming", "https://www.xbox.com/play"); }));
		xboxPanel.Controls.Add(MakeXboxCard("Xbox Remote Play", "Stream from your own Xbox console at home through the Xbox app. Your PC just displays the stream, so the RX 580 handles it easily.", "ADD TO LIBRARY", delegate { AddXboxShortcut("Xbox Remote Play", "shell:AppsFolder\\Microsoft.GamingApp_8wekyb3d8bbwe!Microsoft.Xbox.App"); }));
		xboxPanel.Controls.Add(MakeXboxCard("Open the Xbox app", "Browse Game Pass, install PC games, and manage your account in the official Xbox app.", "OPEN XBOX APP", delegate
		{
			try { Process.Start("explorer.exe", "shell:AppsFolder\\Microsoft.GamingApp_8wekyb3d8bbwe!Microsoft.Xbox.App"); }
			catch (Exception ex) { MessageBox.Show(this, "Could not open the Xbox app. It may not be installed.\\n\\n" + ex.Message, "SOWA", MessageBoxButtons.OK, MessageBoxIcon.Exclamation); }
		}));
		xboxStatusLabel = new Label();
		xboxStatusLabel.Text = "Console-only Xbox games cannot run directly on PC. Use Cloud Gaming or Remote Play for those.";
		xboxStatusLabel.Font = Theme.Body(9f);
		xboxStatusLabel.ForeColor = Theme.Muted;
		xboxStatusLabel.Size = new Size(680, 36);
		xboxPanel.Controls.Add(xboxStatusLabel);
	}

	private void AddXboxShortcut(string name, string target)
	{
		GameEntry entry = new GameEntry();
		entry.Name = name;
		entry.FilePath = target;
		entry.Arguments = "";
		entry.Kind = "Xbox";
		if (IsDuplicate(entry, null))
		{
			ShowToast("ALREADY IN LIBRARY");
			ShowView("library");
			return;
		}
		games.Add(entry);
		SaveLibrary();
		ShowView("library");
		ShowToast("ADDED " + name.ToUpperInvariant());
	}

	private void ScanXboxGames()
	{
		int added = 0;
		int found = 0;
		try
		{
			foreach (DriveInfo drive in DriveInfo.GetDrives())
			{
				if (!drive.IsReady) continue;
				string root = Path.Combine(drive.RootDirectory.FullName, "XboxGames");
				if (!Directory.Exists(root)) continue;
				foreach (string gameDir in Directory.GetDirectories(root))
				{
					string content = Path.Combine(gameDir, "Content");
					string searchDir = Directory.Exists(content) ? content : gameDir;
					string best = null;
					long bestSize = 0;
					try
					{
						foreach (string exe in Directory.GetFiles(searchDir, "*.exe", SearchOption.TopDirectoryOnly))
						{
							string fileName = Path.GetFileName(exe).ToLowerInvariant();
							if (fileName.Contains("uninstall") || fileName.Contains("setup") || fileName.Contains("redist") || fileName.Contains("crashpad") || fileName.Contains("gamelaunchhelper")) continue;
							long size = new FileInfo(exe).Length;
							if (size > bestSize) { bestSize = size; best = exe; }
						}
					}
					catch { }
					if (best == null) continue;
					found++;
					GameEntry entry = new GameEntry();
					entry.Name = Path.GetFileName(gameDir);
					entry.FilePath = best;
					entry.Arguments = "";
					entry.Kind = "Xbox";
					if (!IsDuplicate(entry, null))
					{
						games.Add(entry);
						added++;
					}
				}
			}
		}
		catch (Exception ex)
		{
			MessageBox.Show(this, "Xbox scan failed.\\n\\n" + ex.Message, "SOWA", MessageBoxButtons.OK, MessageBoxIcon.Hand);
			return;
		}
		if (added > 0) SaveLibrary();
		if (xboxStatusLabel != null)
		{
			xboxStatusLabel.Text = found == 0 ? "No installed Xbox PC games found in XboxGames folders. Install one in the Xbox app first, then scan again." : ("Found " + found + " Xbox game" + (found == 1 ? "" : "s") + ", added " + added + " new to your library.");
			xboxStatusLabel.ForeColor = found == 0 ? Theme.Gold : Theme.Cyan;
		}
		UpdateCount();
		ShowToast(added > 0 ? ("ADDED " + added + " XBOX GAME" + (added == 1 ? "" : "S")) : (found > 0 ? "XBOX GAMES ALREADY ADDED" : "NO XBOX GAMES FOUND"));
	}


	[DllImport("winmm.dll", CharSet = CharSet.Auto)]
	private static extern int mciSendString(string command, StringBuilder returnValue, int returnLength, IntPtr callback);

	private void BuildMusicPanel()
	{
		musicPanel = new FlowLayoutPanel();
		musicPanel.Dock = DockStyle.Fill;
		musicPanel.BackColor = Theme.Bg;
		musicPanel.AutoScroll = true;
		musicPanel.WrapContents = false;
		musicPanel.FlowDirection = FlowDirection.TopDown;
		musicPanel.Padding = new Padding(24, 10, 24, 0);
		musicPanel.Visible = false;
		Panel searchCard = new Panel();
		searchCard.Width = 760;
		searchCard.Height = 92;
		searchCard.BackColor = Theme.Card;
		searchCard.Margin = new Padding(0, 0, 0, 14);
		Label searchTitle = new Label();
		searchTitle.Text = "Good vibes only — search, play and save your songs";
		searchTitle.Font = Theme.Display(11f);
		searchTitle.ForeColor = Theme.Text;
		searchTitle.Location = new Point(18, 12);
		searchTitle.Size = new Size(700, 22);
		searchCard.Controls.Add(searchTitle);
		musicSearchBox = new TextBox();
		musicSearchBox.Location = new Point(18, 44);
		musicSearchBox.Size = new Size(470, 30);
		musicSearchBox.Font = Theme.Body(10f);
		musicSearchBox.BackColor = Theme.Panel;
		musicSearchBox.ForeColor = Theme.Text;
		musicSearchBox.BorderStyle = BorderStyle.FixedSingle;
		musicSearchBox.KeyDown += delegate(object sender, KeyEventArgs e)
		{
			if (e.KeyCode == Keys.Return) { e.SuppressKeyPress = true; PlayYouTubeSearch(); }
		};
		searchCard.Controls.Add(musicSearchBox);
		GlowButton playBtn = new GlowButton();
		playBtn.Text = "▶  Play";
		playBtn.AccentColor = Theme.Green;
		playBtn.Filled = true;
		playBtn.Size = new Size(150, 34);
		playBtn.Location = new Point(498, 42);
		playBtn.Click += delegate { PlayYouTubeSearch(); };
		searchCard.Controls.Add(playBtn);
		GlowButton resultsBtn = new GlowButton();
		resultsBtn.Text = "More";
		resultsBtn.AccentColor = Theme.Cyan;
		resultsBtn.Filled = false;
		resultsBtn.Size = new Size(100, 34);
		resultsBtn.Location = new Point(656, 42);
		resultsBtn.Click += delegate { OpenYouTubeResults(); };
		searchCard.Controls.Add(resultsBtn);
		musicPanel.Controls.Add(searchCard);
		Panel playerCard = new Panel();
		playerCard.Width = 760;
		playerCard.Height = 132;
		playerCard.BackColor = Theme.Card;
		playerCard.Margin = new Padding(0, 0, 0, 14);
		nowPlayingLabel = new Label();
		nowPlayingLabel.Text = "Nothing playing. Pick a song below, or search above.";
		nowPlayingLabel.Font = Theme.Body(9.5f, FontStyle.Bold);
		nowPlayingLabel.ForeColor = Theme.Text;
		nowPlayingLabel.Location = new Point(18, 12);
		nowPlayingLabel.Size = new Size(560, 22);
		playerCard.Controls.Add(nowPlayingLabel);
		GlowButton pauseBtn = new GlowButton();
		pauseBtn.Text = "⏯  Play / Pause";
		pauseBtn.AccentColor = Theme.Cyan;
		pauseBtn.Filled = false;
		pauseBtn.Size = new Size(130, 32);
		pauseBtn.Location = new Point(18, 38);
		pauseBtn.Click += delegate { TogglePauseMusic(); };
		playerCard.Controls.Add(pauseBtn);
		GlowButton stopBtn = new GlowButton();
		stopBtn.Text = "STOP";
		stopBtn.AccentColor = Theme.Red;
		stopBtn.Filled = false;
		stopBtn.Size = new Size(80, 32);
		stopBtn.Location = new Point(156, 38);
		stopBtn.Click += delegate { StopMusic(); };
		playerCard.Controls.Add(stopBtn);
		GlowButton refreshBtn = new GlowButton();
		refreshBtn.Text = "More";
		refreshBtn.AccentColor = Theme.Cyan;
		refreshBtn.Filled = false;
		refreshBtn.Size = new Size(140, 32);
		refreshBtn.Location = new Point(602, 38);
		refreshBtn.Click += delegate { RefreshMusicLibrary(); };
		playerCard.Controls.Add(refreshBtn);
		GlowButton albumBtn = new GlowButton();
		albumBtn.Text = "+ Album";
		albumBtn.AccentColor = Theme.Pink;
		albumBtn.Filled = true;
		albumBtn.Size = new Size(150, 32);
		albumBtn.Location = new Point(248, 38);
		albumBtn.Click += delegate { CreateAlbum(); };
		playerCard.Controls.Add(albumBtn);
		BuildMusicPlayerBar(playerCard);
		musicPanel.Controls.Add(playerCard);
		Label libLabel = new Label();
		libLabel.Text = "Listen again";
		libLabel.Font = Theme.Display(15f);
		libLabel.ForeColor = Theme.Text;
		libLabel.Font = Theme.Body(8f, FontStyle.Bold);
		libLabel.ForeColor = Theme.Muted;
		libLabel.Size = new Size(760, 20);
		musicPanel.Controls.Add(libLabel);
		musicListPanel = new FlowLayoutPanel();
		musicListPanel.Width = 760;
		musicListPanel.Height = 340;
		musicListPanel.FlowDirection = FlowDirection.TopDown;
		musicListPanel.WrapContents = false;
		musicListPanel.AutoScroll = true;
		musicListPanel.BackColor = Color.Transparent;
		musicPanel.Controls.Add(musicListPanel);
		musicPanel.Controls.SetChildIndex(playerCard, musicPanel.Controls.Count - 1);
	}

	private string MusicQuery()
	{
		return musicSearchBox == null ? "" : musicSearchBox.Text.Trim();
	}

	private void OpenYouTubeResults()
	{
		SearchMusicInApp();
	}

	private void PlayYouTubeSearch()
	{
		PlayMusicInApp(null);
	}

	private void RefreshMusicLibrary()
	{
		if (musicListPanel == null) return;
		musicListPanel.SuspendLayout();
		Control[] old = new Control[musicListPanel.Controls.Count];
		musicListPanel.Controls.CopyTo(old, 0);
		musicListPanel.Controls.Clear();
		foreach (Control control in old) control.Dispose();
		List<string> songs = new List<string>();
		try
		{
			foreach (string musicDir in new string[] { Path.Combine(DataDir, "Music"), Environment.GetFolderPath(Environment.SpecialFolder.MyMusic) })
			{
				if (!Directory.Exists(musicDir)) continue;
				foreach (string ext in new string[] { "*.mp3", "*.wav", "*.m4a", "*.flac", "*.ogg", "*.wma", "*.opus", "*.webm" })
				{
					try { songs.AddRange(Directory.GetFiles(musicDir, ext, SearchOption.AllDirectories)); } catch { }
				}
			}
		}
		catch { }
		songs.Sort(StringComparer.OrdinalIgnoreCase);
		if (songs.Count == 0)
		{
			Label empty = new Label();
			empty.Text = "No saved songs yet. Search above and hit PLAY IN APP — the song saves here automatically. Create albums to organize them.";
			empty.Font = Theme.Body(9f);
			empty.ForeColor = Theme.Muted;
			empty.Size = new Size(720, 44);
			musicListPanel.Controls.Add(empty);
		}
		foreach (string song in songs)
		{
			string path = song;
			Panel row = new Panel();
			row.Size = new Size(736, 34);
			row.Margin = new Padding(0, 0, 0, 2);
			row.BackColor = Color.Transparent;
			row.Cursor = Cursors.Hand;
			Label note = new Label();
			note.Text = "♪";
			note.Font = Theme.Body(11f);
			note.ForeColor = Theme.Cyan;
			note.TextAlign = ContentAlignment.MiddleCenter;
			note.Size = new Size(34, 34);
			row.Controls.Add(note);
			Label name = new Label();
			name.Text = Path.GetFileNameWithoutExtension(path);
			name.Font = Theme.Body(9.5f);
			name.ForeColor = Theme.MixColor(Theme.Muted, Theme.Text, 0.4);
			name.AutoEllipsis = true;
			name.UseMnemonic = false;
			name.TextAlign = ContentAlignment.MiddleLeft;
			name.Size = new Size(690, 34);
			name.Location = new Point(38, 0);
			row.Controls.Add(name);
			EventHandler enter = delegate { row.BackColor = Theme.Alpha(Color.White, 14); name.ForeColor = Theme.Text; };
			EventHandler leave = delegate { row.BackColor = Color.Transparent; name.ForeColor = Theme.MixColor(Theme.Muted, Theme.Text, 0.4); };
			row.MouseEnter += enter; note.MouseEnter += enter; name.MouseEnter += enter;
			row.MouseLeave += leave; note.MouseLeave += leave; name.MouseLeave += leave;
			EventHandler click = delegate { PlayLocalSong(path); };
			row.Click += click; note.Click += click; name.Click += click;
			musicListPanel.Controls.Add(row);
		}
		musicListPanel.ResumeLayout();
	}

	private void PlayLocalSong(string path)
	{
		try
		{
			mciSendString("close sowaSong", null, 0, IntPtr.Zero);
			int result = mciSendString("open \"" + path + "\" type mpegvideo alias sowaSong", null, 0, IntPtr.Zero);
			if (result != 0) result = mciSendString("open \"" + path + "\" alias sowaSong", null, 0, IntPtr.Zero);
			if (result != 0) throw new Exception("Windows could not play this file type.");
			mciSendString("play sowaSong", null, 0, IntPtr.Zero);
			currentSongPath = path;
			if (nowPlayingLabel != null) nowPlayingLabel.Text = "♪  " + Path.GetFileNameWithoutExtension(path);
			ShowToast("NOW PLAYING");
		}
		catch (Exception ex)
		{
			MessageBox.Show(this, "Could not play that song.\n\n" + ex.Message, "SOWA Music", MessageBoxButtons.OK, MessageBoxIcon.Exclamation);
		}
	}

	private void TogglePauseMusic()
	{
		if (currentSongPath == null) { ShowToast("NO LOCAL SONG PLAYING"); return; }
		StringBuilder sb = new StringBuilder(64);
		mciSendString("status sowaSong mode", sb, sb.Capacity, IntPtr.Zero);
		if (sb.ToString().IndexOf("playing", StringComparison.OrdinalIgnoreCase) >= 0)
			mciSendString("pause sowaSong", null, 0, IntPtr.Zero);
		else
			mciSendString("resume sowaSong", null, 0, IntPtr.Zero);
	}

	private void StopMusic()
	{
		mciSendString("stop sowaSong", null, 0, IntPtr.Zero);
		mciSendString("close sowaSong", null, 0, IntPtr.Zero);
		currentSongPath = null;
		if (nowPlayingLabel != null) nowPlayingLabel.Text = "Stopped.";
	}


	private static string FindMainExe(string dir)
	{
		string best = null;
		long bestSize = 0;
		try
		{
			foreach (string exe in Directory.GetFiles(dir, "*.exe", SearchOption.TopDirectoryOnly))
			{
				string n = Path.GetFileName(exe).ToLowerInvariant();
				if (n.Contains("uninstall") || n.Contains("setup") || n.Contains("redist") || n.Contains("crashpad") || n.Contains("gamelaunchhelper") || n.Contains("easyanticheat") || n.Contains("battleye")) continue;
				long size = new FileInfo(exe).Length;
				if (size > bestSize) { bestSize = size; best = exe; }
			}
			if (best == null)
			{
				foreach (string sub in Directory.GetDirectories(dir))
				{
					string candidate = FindMainExe(sub);
					if (candidate != null)
					{
						long size = new FileInfo(candidate).Length;
						if (size > bestSize) { bestSize = size; best = candidate; }
					}
				}
			}
		}
		catch { }
		return best;
	}

	private int AddDetectedGame(string name, string exe, string kind, string sourceId)
	{
		if (string.IsNullOrEmpty(name) || string.IsNullOrEmpty(exe) || !File.Exists(exe)) return 0;
		GameEntry entry = new GameEntry();
		entry.Name = name;
		entry.FilePath = exe;
		entry.Arguments = "";
		entry.Kind = kind;
		entry.SourceId = sourceId ?? "";
		if (IsDuplicate(entry, null))
		{
			foreach (GameEntry existing in games)
			{
				if (string.Equals(existing.FilePath, exe, StringComparison.OrdinalIgnoreCase) && string.IsNullOrEmpty(existing.SourceId))
				{
					existing.SourceId = entry.SourceId;
					existing.Kind = kind;
				}
			}
			return 0;
		}
		games.Add(entry);
		return 1;
	}

	private void ScanPcGames()
	{
		ShowToast("SCANNING YOUR PC FOR GAMES…");
		System.Threading.Thread thread = new System.Threading.Thread((System.Threading.ThreadStart)delegate
		{
			int added = 0;
			int found = 0;
			try
			{
				// Steam
				List<string> steamLibs = new List<string>();
				try
				{
					using (Microsoft.Win32.RegistryKey key = Microsoft.Win32.Registry.CurrentUser.OpenSubKey(@"Software\Valve\Steam"))
					{
						string steamPath = key == null ? null : key.GetValue("SteamPath") as string;
						if (!string.IsNullOrEmpty(steamPath)) steamLibs.Add(Path.Combine(steamPath.Replace('/', '\\'), "steamapps"));
					}
				}
				catch { }
				foreach (string common in new string[] { @"C:\Program Files (x86)\Steam\steamapps", @"C:\Program Files\Steam\steamapps" })
				{
					if (Directory.Exists(common) && !steamLibs.Contains(common)) steamLibs.Add(common);
				}
				List<string> allLibs = new List<string>(steamLibs);
				foreach (string lib in steamLibs)
				{
					try
					{
						string vdf = Path.Combine(lib, "libraryfolders.vdf");
						if (File.Exists(vdf))
						{
							foreach (Match m in Regex.Matches(File.ReadAllText(vdf), "\"path\"\\s+\"([^\"]+)\""))
							{
								string p = Path.Combine(m.Groups[1].Value.Replace("\\\\", "\\"), "steamapps");
								if (!allLibs.Contains(p)) allLibs.Add(p);
							}
						}
					}
					catch { }
				}
				foreach (string lib in allLibs)
				{
					try
					{
						if (!Directory.Exists(lib)) continue;
						foreach (string manifest in Directory.GetFiles(lib, "appmanifest_*.acf"))
						{
							try
							{
								string text = File.ReadAllText(manifest);
								string appid = Regex.Match(text, "\"appid\"\\s+\"(\\d+)\"").Groups[1].Value;
								string name = Regex.Match(text, "\"name\"\\s+\"([^\"]+)\"").Groups[1].Value;
								string installDir = Regex.Match(text, "\"installdir\"\\s+\"([^\"]+)\"").Groups[1].Value;
								if (appid == "228980" || name.Length == 0 || installDir.Length == 0) continue;
								string exe = FindMainExe(Path.Combine(lib, "common", installDir));
								if (exe == null) continue;
								found++;
								added += AddDetectedGame(name, exe, "Steam", "steam:" + appid);
							}
							catch { }
						}
					}
					catch { }
				}
				// Epic Games
				try
				{
					string manifests = @"C:\ProgramData\Epic\EpicGamesLauncher\Data\Manifests";
					if (Directory.Exists(manifests))
					{
						foreach (string file in Directory.GetFiles(manifests, "*.item"))
						{
							try
							{
								string json = File.ReadAllText(file);
								string name = Regex.Match(json, "\"DisplayName\"\\s*:\\s*\"([^\"]+)\"").Groups[1].Value;
								string install = Regex.Match(json, "\"InstallLocation\"\\s*:\\s*\"([^\"]+)\"").Groups[1].Value.Replace("\\\\", "\\");
								string launch = Regex.Match(json, "\"LaunchExecutable\"\\s*:\\s*\"([^\"]+)\"").Groups[1].Value.Replace("\\\\", "\\");
								string exe = launch.Length > 0 ? Path.Combine(install, launch) : FindMainExe(install);
								if (exe == null || !File.Exists(exe)) exe = FindMainExe(install);
								if (name.Length == 0 || exe == null) continue;
								found++;
								added += AddDetectedGame(name, exe, "Epic", "epic:" + name);
							}
							catch { }
						}
					}
				}
				catch { }
				// Xbox / Game Pass folders
				foreach (DriveInfo drive in DriveInfo.GetDrives())
				{
					try
					{
						if (!drive.IsReady) continue;
						string root = Path.Combine(drive.RootDirectory.FullName, "XboxGames");
						if (!Directory.Exists(root)) continue;
						foreach (string gameDir in Directory.GetDirectories(root))
						{
							string content = Path.Combine(gameDir, "Content");
							string exe = FindMainExe(Directory.Exists(content) ? content : gameDir);
							if (exe == null) continue;
							found++;
							added += AddDetectedGame(Path.GetFileName(gameDir), exe, "Xbox", "xbox:" + Path.GetFileName(gameDir));
						}
					}
					catch { }
				}
			}
			catch { }
			try { int[] extra = ScanMoreGames(); found += extra[0]; added += extra[1]; } catch { }
			DownloadCovers();
			try
			{
				BeginInvoke((MethodInvoker)delegate
				{
					SaveLibrary();
					RebuildLibrary();
					UpdateCount();
					ShowToast(found == 0 ? "NO GAMES FOUND — ADD ONE MANUALLY" : ("FOUND " + found + " GAMES · ADDED " + added + " NEW"));
				});
			}
			catch { }
		});
		thread.IsBackground = true;
		thread.Start();
	}

	private void DownloadCovers()
	{
		try
		{
			string coverDir = Path.Combine(DataDir, "covers");
			Directory.CreateDirectory(coverDir);
			ServicePointManager.SecurityProtocol = SecurityProtocolType.Tls12;
			foreach (GameEntry game in games)
			{
				try
				{
					string appid = null;
					if (game.SourceId != null && game.SourceId.StartsWith("steam:")) appid = game.SourceId.Substring(6);
					else
					{
						try
						{
							using (WebClient search = new WebClient())
							{
								search.Headers[HttpRequestHeader.UserAgent] = "Mozilla/5.0 (Windows NT 10.0; Win64; x64)";
								string json = search.DownloadString("https://store.steampowered.com/api/storesearch/?term=" + Uri.EscapeDataString(game.Name) + "&l=english&cc=US");
								Match m = Regex.Match(json, "\"id\":(\\d+)");
								if (m.Success) appid = m.Groups[1].Value;
							}
						}
						catch { }
					}
					if (appid == null) continue;
					string coverPath = Path.Combine(coverDir, appid + ".jpg");
					if (!File.Exists(coverPath))
					{
						using (WebClient client = new WebClient())
						{
							client.Headers[HttpRequestHeader.UserAgent] = "Mozilla/5.0 (Windows NT 10.0; Win64; x64)";
							try { client.DownloadFile("https://cdn.cloudflare.steamstatic.com/steam/apps/" + appid + "/library_600x900.jpg", coverPath); }
							catch
							{
								try { client.DownloadFile("https://cdn.cloudflare.steamstatic.com/steam/apps/" + appid + "/header.jpg", coverPath); }
								catch { }
							}
						}
					}
					if (File.Exists(coverPath) && new FileInfo(coverPath).Length > 2000) game.CoverPath = coverPath;
				}
				catch { }
			}
		}
		catch { }
	}


	private void BuildStorePanel()
	{
		storePanel = new FlowLayoutPanel();
		storePanel.Dock = DockStyle.Fill;
		storePanel.BackColor = Theme.Bg;
		storePanel.AutoScroll = true;
		storePanel.WrapContents = true;
		storePanel.FlowDirection = FlowDirection.LeftToRight;
		storePanel.Padding = new Padding(24, 10, 24, 24);
		storePanel.Visible = false;
		Label loading = new Label();
		loading.Text = "Loading top games…";
		loading.Font = Theme.Body(11f);
		loading.ForeColor = Theme.Muted;
		loading.AutoSize = true;
		loading.Margin = new Padding(0, 20, 0, 0);
		storePanel.Controls.Add(loading);
	}

	private static string JsonString(string json, string key)
	{
		Match m = Regex.Match(json, "\"" + key + "\"\\s*:\\s*\"((?:[^\"\\\\]|\\\\.)*)\"");
		if (!m.Success) return "";
		return m.Groups[1].Value.Replace("\\/", "/").Replace("\\\"", "\"").Replace("\\u0026", "&");
	}

	private void LoadStore()
	{
		storeLoaded = true;
		System.Threading.Thread thread = new System.Threading.Thread((System.Threading.ThreadStart)delegate
		{
			List<string[]> items = new List<string[]>();
			try
			{
				ServicePointManager.SecurityProtocol = SecurityProtocolType.Tls12;
				string json;
				using (WebClient client = new WebClient())
				{
					client.Headers[HttpRequestHeader.UserAgent] = "Mozilla/5.0 (Windows NT 10.0; Win64; x64)";
					json = client.DownloadString("https://store.steampowered.com/api/featuredcategories/?cc=US&l=en");
				}
				// all categories: top sellers, new releases, specials, coming soon
				foreach (Match block in Regex.Matches(json, "\\{\"id\":(\\d+),\"type\":0,\"name\":\"((?:[^\"\\\\]|\\\\.)*)\".*?\"final_price\":(\\d+).*?\"header_image\":\"([^\"]+)\"", RegexOptions.Singleline))
				{
					string gameName = block.Groups[2].Value;
					if (gameName.StartsWith("Steam Deck") || gameName.StartsWith("Steam Frame") || gameName.StartsWith("Steam Machine") || gameName.StartsWith("Steam Controller")) continue;
					bool dupe = false;
					foreach (string[] existing in items) { if (existing[0] == block.Groups[1].Value) dupe = true; }
					if (dupe) continue;
					string price = block.Groups[3].Value == "0" ? "Free" : "$" + (int.Parse(block.Groups[3].Value) / 100.0).ToString("0.00");
					items.Add(new string[] { block.Groups[1].Value, block.Groups[2].Value, price, block.Groups[4].Value.Replace("\\/", "/") });
					if (items.Count >= 60) break;
				}
			}
			catch { }
			try
			{
				BeginInvoke((MethodInvoker)delegate { FillStore(items); });
			}
			catch { }
		});
		thread.IsBackground = true;
		thread.Start();
	}

	private void FillStore(List<string[]> items)
	{
		storePanel.SuspendLayout();
		storePanel.Controls.Clear();
		Panel accounts = new Panel();
		int storeWidth = Math.Max(620, storePanel.ClientSize.Width - 52);
		accounts.Size = new Size(storeWidth, 92);
		accounts.BackColor = Theme.Card;
		accounts.Margin = new Padding(0, 0, 0, 18);
		using (GraphicsPath path = Theme.Round(new Rectangle(0, 0, accounts.Width - 1, accounts.Height - 1), 16))
		{
			accounts.Region = new Region(path);
		}
		Label accountTitle = new Label();
		accountTitle.Text = "Your accounts";
		accountTitle.Font = Theme.Display(13f);
		accountTitle.ForeColor = Theme.Text;
		accountTitle.AutoSize = true;
		accountTitle.Location = new Point(20, 14);
		accounts.Controls.Add(accountTitle);
		Label accountBody = new Label();
		accountBody.Text = "Link Steam and Epic once — downloads use your own library and licenses.";
		accountBody.Font = Theme.Body(9.5f);
		accountBody.ForeColor = Theme.Muted;
		accountBody.AutoSize = true;
		accountBody.Location = new Point(20, 40);
		accounts.Controls.Add(accountBody);
		GlowButton steamBtn = new GlowButton();
		steamBtn.Text = "LINK STEAM";
		steamBtn.AccentColor = Theme.Pink;
		steamBtn.Filled = true;
		steamBtn.Size = new Size(140, 34);
		steamBtn.Location = new Point(storeWidth - 300, 30);
		steamBtn.Click += delegate { OpenUrl("https://store.steampowered.com/login/"); };
		accounts.Controls.Add(steamBtn);
		GlowButton epicBtn = new GlowButton();
		epicBtn.Text = "LINK EPIC";
		epicBtn.AccentColor = Color.White;
		epicBtn.Filled = true;
		epicBtn.Size = new Size(140, 34);
		epicBtn.Location = new Point(storeWidth - 148, 30);
		epicBtn.Click += delegate { OpenUrl("https://www.epicgames.com/id/login"); };
		accounts.Controls.Add(epicBtn);
		storePanel.Controls.Add(accounts);
		if (items.Count == 0)
		{
			Label empty = new Label();
			empty.Text = "Couldn't load the store. Check your internet and reopen the Store tab.";
			empty.Font = Theme.Body(11f);
			empty.ForeColor = Theme.Muted;
			empty.AutoSize = true;
			storePanel.Controls.Add(empty);
			storeLoaded = false;
		}
		foreach (string[] item in items)
		{
			string appid = item[0];
			string name = item[1];
			string price = item[2];
			string image = item[3];
			Panel card = new Panel();
			int storeCols = Math.Max(2, (storeWidth + 16) / 312);
			int storeCardW = (storeWidth - (storeCols - 1) * 16) / storeCols;
			card.Size = new Size(storeCardW, 252);
			card.BackColor = Theme.Card;
			card.Margin = new Padding(0, 0, 16, 16);
			card.Cursor = Cursors.Hand;
			using (GraphicsPath path = Theme.Round(new Rectangle(0, 0, card.Width - 1, card.Height - 1), 16))
			{
				card.Region = new Region(path);
			}
			PictureBox pic = new PictureBox();
			pic.Size = new Size(storeCardW, 138);
			pic.Location = new Point(0, 0);
			pic.SizeMode = PictureBoxSizeMode.Zoom;
			pic.BackColor = Theme.Panel;
			pic.Cursor = Cursors.Hand;
			try { pic.LoadAsync(image); } catch { }
			card.Controls.Add(pic);
			Label nameLabel = new Label();
			nameLabel.Text = name;
			nameLabel.Font = Theme.Display(12f);
			nameLabel.ForeColor = Theme.Text;
			nameLabel.AutoEllipsis = true;
			nameLabel.Size = new Size(storeCardW - 32, 24);
			nameLabel.Location = new Point(16, 150);
			card.Controls.Add(nameLabel);
			Label priceLabel = new Label();
			priceLabel.Text = price;
			priceLabel.Font = Theme.Body(10f, FontStyle.Bold);
			priceLabel.ForeColor = Theme.Green;
			priceLabel.AutoSize = true;
			priceLabel.Location = new Point(16, 178);
			card.Controls.Add(priceLabel);
			GlowButton viewBtn = new GlowButton();
			viewBtn.Text = "VIEW  ›";
			viewBtn.AccentColor = Theme.Pink;
			viewBtn.Filled = true;
			viewBtn.Size = new Size(110, 34);
			viewBtn.Location = new Point(16, 204);
			viewBtn.Click += delegate { ShowStoreGame(appid, name, price, image); };
			card.Controls.Add(viewBtn);
			GlowButton dlBtn = new GlowButton();
			dlBtn.Text = "⬇ DOWNLOAD";
			dlBtn.AccentColor = Color.White;
			dlBtn.Filled = true;
			dlBtn.Size = new Size(130, 34);
			dlBtn.Location = new Point(138, 204);
			dlBtn.Click += delegate { DownloadStoreGame(appid, name); };
			card.Controls.Add(dlBtn);
			pic.Click += delegate { ShowStoreGame(appid, name, price, image); };
			nameLabel.Click += delegate { ShowStoreGame(appid, name, price, image); };
			storePanel.Controls.Add(card);
		}
		storePanel.ResumeLayout();
	}

	private void OpenUrl(string url)
	{
		try { Process.Start(new ProcessStartInfo(url) { UseShellExecute = true }); }
		catch { ShowToast("COULDN'T OPEN THAT LINK"); }
	}

	private void DownloadStoreGame(string appid, string name)
	{
		DownloadGameInApp(appid, name);
	}

	private void ShowStoreGame(string appid, string name, string price, string image)
	{
		Form dialog = new Form();
		dialog.Text = name;
		dialog.Size = new Size(760, 640);
		dialog.StartPosition = FormStartPosition.CenterParent;
		dialog.BackColor = Theme.Bg;
		dialog.ForeColor = Theme.Text;
		dialog.FormBorderStyle = FormBorderStyle.FixedDialog;
		dialog.MaximizeBox = false;
		dialog.MinimizeBox = false;
		PictureBox hero = new PictureBox();
		hero.Size = new Size(724, 338);
		hero.Location = new Point(18, 18);
		hero.SizeMode = PictureBoxSizeMode.Zoom;
		hero.BackColor = Theme.Panel;
		try { hero.LoadAsync(image); } catch { }
		dialog.Controls.Add(hero);
		Label title = new Label();
		title.Text = name + "   ·   " + price;
		title.Font = Theme.Display(17f);
		title.ForeColor = Theme.Text;
		title.AutoEllipsis = true;
		title.Size = new Size(724, 34);
		title.Location = new Point(18, 366);
		dialog.Controls.Add(title);
		Label desc = new Label();
		desc.Text = "Loading description…";
		desc.Font = Theme.Body(10.5f);
		desc.ForeColor = Theme.Muted;
		desc.Size = new Size(724, 110);
		desc.Location = new Point(18, 404);
		dialog.Controls.Add(desc);
		string trailerUrl = "";
		GlowButton trailerBtn = new GlowButton();
		trailerBtn.Text = "▶  WATCH TRAILER";
		trailerBtn.AccentColor = Theme.Pink;
		trailerBtn.Filled = false;
		trailerBtn.Size = new Size(190, 38);
		trailerBtn.Location = new Point(18, 530);
		trailerBtn.Click += delegate
		{
			if (trailerUrl.Length > 0) OpenUrl(trailerUrl);
			else OpenUrl("https://www.youtube.com/results?search_query=" + Uri.EscapeDataString(name + " trailer"));
		};
		dialog.Controls.Add(trailerBtn);
		GlowButton epicBtn = new GlowButton();
		epicBtn.Text = "GET ON EPIC";
		epicBtn.AccentColor = Color.White;
		epicBtn.Filled = false;
		epicBtn.Size = new Size(170, 38);
		epicBtn.Location = new Point(220, 530);
		epicBtn.Click += delegate { OpenUrl("https://store.epicgames.com/en-US/browse?q=" + Uri.EscapeDataString(name)); };
		dialog.Controls.Add(epicBtn);
		GlowButton dlBtn = new GlowButton();
		dlBtn.Text = "⬇  DOWNLOAD";
		dlBtn.AccentColor = Theme.Green;
		dlBtn.Filled = true;
		dlBtn.Size = new Size(210, 38);
		dlBtn.Location = new Point(532, 530);
		dlBtn.Click += delegate { DownloadStoreGame(appid, name); };
		dialog.Controls.Add(dlBtn);
		System.Threading.Thread thread = new System.Threading.Thread((System.Threading.ThreadStart)delegate
		{
			try
			{
				ServicePointManager.SecurityProtocol = SecurityProtocolType.Tls12;
				string json;
				using (WebClient client = new WebClient())
				{
					client.Headers[HttpRequestHeader.UserAgent] = "Mozilla/5.0 (Windows NT 10.0; Win64; x64)";
					json = client.DownloadString("https://store.steampowered.com/api/appdetails?appids=" + appid + "&cc=US&l=en");
				}
				string description = JsonString(json, "short_description");
				string movie = Regex.Match(json, "\"mp4\"\\s*:\\s*\\{\"max\"\\s*:\\s*\"([^\"]+)\"").Groups[1].Value.Replace("\\/", "/");
				if (movie.Length == 0) movie = Regex.Match(json, "\"webm\"\\s*:\\s*\\{\"max\"\\s*:\\s*\"([^\"]+)\"").Groups[1].Value.Replace("\\/", "/");
				string shot = Regex.Match(json, "\"path_full\"\\s*:\\s*\"([^\"]+)\"").Groups[1].Value.Replace("\\/", "/");
				dialog.BeginInvoke((MethodInvoker)delegate
				{
					if (description.Length > 0) desc.Text = description;
					trailerUrl = movie;
					if (shot.Length > 0)
					{
						try { hero.LoadAsync(shot); } catch { }
					}
				});
			}
			catch { }
		});
		thread.IsBackground = true;
		thread.Start();
		dialog.ShowDialog(this);
	}

	private void ShowView(string view)
	{
		if (view == "lowend") view = "library"; // Low-End page stays hidden for now
		currentView = view;
		if (navHome != null) navHome.Selected = view == "home";
		navLibrary.Selected = view == "library";
		navFavorites.Selected = view == "favorites";
		if (navLowEnd != null) navLowEnd.Selected = false;
		navSettings.Selected = view == "settings";
		if (navStore != null) navStore.Selected = view == "store";
		if (navXbox != null) navXbox.Selected = view == "xbox";
		if (navMusic != null) navMusic.Selected = view == "music";
		if (navProfile != null) navProfile.Selected = view == "profile";
		bool isHome = view == "home";
		bool isSettings = view == "settings";
		bool isLibrary = view == "library" || view == "favorites";
		if (header != null) header.Visible = !isHome && !isSettings;
		if (addButton != null) addButton.Visible = isLibrary;
		if (scanButton != null) scanButton.Visible = isLibrary;
		if (homePanel != null) homePanel.Visible = isHome;
		cardsPanel.Visible = isLibrary;
		settingsPanel.Visible = isSettings;
		lowEndPanel.Visible = false;
		if (xboxPanel != null) xboxPanel.Visible = view == "xbox";
		if (musicPanel != null) musicPanel.Visible = view == "music";
		if (storePanel != null) storePanel.Visible = view == "store";
		if (profilePanel != null) profilePanel.Visible = view == "profile";
		UpdateFilterPills();
		LayoutTopBar();
		if (isHome)
		{
			RebuildHome();
		}
		else if (isSettings)
		{
			BuildSettings();
			UpdateCount();
		}
		else if (view == "profile")
		{
			titleLabel.Text = "Profile";
			subtitleLabel.Text = "Your SOWA profile and linked accounts.";
			RefreshProfile();
		}
		else if (view == "store")
		{
			titleLabel.Text = "Store";
			subtitleLabel.Text = "Browse games, watch trailers and download — all inside SOWA.";
			if (!storeLoaded) LoadStore();
		}
		else if (view == "xbox")
		{
			titleLabel.Text = "Xbox";
			subtitleLabel.Text = "Game Pass PC games, Cloud Gaming and Remote Play.";
			UpdateCount();
		}
		else if (view == "music")
		{
			titleLabel.Text = "Music";
			subtitleLabel.Text = "Search YouTube free, or play songs from your Music folder.";
			RefreshMusicLibrary();
		}
		else if (view == "favorites")
		{
			titleLabel.Text = "Favorites";
			subtitleLabel.Text = "The games you starred, sorted and ready.";
			RebuildLibrary();
		}
		else
		{
			titleLabel.Text = "Library";
			subtitleLabel.Text = "Your PC games, Xbox and music — everything in one place.";
			RebuildLibrary();
		}
		LayoutHeader();
	}

	private void RebuildLater()
	{
		if (base.IsHandleCreated)
		{
			BeginInvoke((MethodInvoker)delegate
			{
				if (!base.IsDisposed)
				{
					RebuildLibrary();
					if (currentView == "home") RebuildHome();
				}
			});
		}
		else
		{
			RebuildLibrary();
			if (currentView == "home") RebuildHome();
		}
	}

	private void ShowViewLater(string view)
	{
		if (base.IsHandleCreated)
		{
			BeginInvoke((MethodInvoker)delegate
			{
				if (!base.IsDisposed)
				{
					ShowView(view);
				}
			});
		}
		else
		{
			ShowView(view);
		}
	}

	private void RebuildLibrary()
	{
		if (cardsPanel == null)
		{
			return;
		}
		Point scroll = cardsPanel.AutoScrollPosition;
		cardsPanel.SuspendLayout();
		emptyState = null;
		Control[] oldControls = new Control[cardsPanel.Controls.Count];
		cardsPanel.Controls.CopyTo(oldControls, 0);
		cardsPanel.Controls.Clear();
		foreach (Control control in oldControls)
		{
			control.Dispose();
		}
		List<GameEntry> list = new List<GameEntry>();
		foreach (GameEntry game in games)
		{
			if (currentView == "favorites" && !game.Favorite)
			{
				continue;
			}
			if (searchText.Length > 0)
			{
				bool flag = (game.Name ?? "").IndexOf(searchText, StringComparison.OrdinalIgnoreCase) >= 0;
				bool flag2 = (game.FilePath ?? "").IndexOf(searchText, StringComparison.OrdinalIgnoreCase) >= 0;
				if (!flag && !flag2)
				{
					continue;
				}
			}
			list.Add(game);
		}
		list.Sort(delegate(GameEntry a, GameEntry b)
		{
			int num = b.Favorite.CompareTo(a.Favorite);
			return (num != 0) ? num : string.Compare(a.Name, b.Name, StringComparison.OrdinalIgnoreCase);
		});
		foreach (GameEntry item in list)
		{
			cardsPanel.Controls.Add(new GameCard(this, item));
		}
		if (list.Count == 0)
		{
			emptyState = new EmptyStatePanel();
			emptyState.Width = Math.Max(320, cardsPanel.ClientSize.Width - 24);
			emptyState.Margin = new Padding(0);
			if (searchText.Length > 0)
			{
				emptyState.SetContent("NO MATCHES", "No game matches \"" + searchText + "\". Try another search.", "CLEAR SEARCH");
				emptyState.Action += delegate
				{
					BeginInvoke((MethodInvoker)delegate
					{
						searchBox.Text = "";
						searchBox.Focus();
					});
				};
			}
			else if (currentView == "favorites")
			{
				emptyState.SetContent("NO FAVORITES YET", "Open a game card menu and choose Add favorite.", "BROWSE LIBRARY");
				emptyState.Action += delegate
				{
					ShowViewLater("library");
				};
			}
			else
			{
				emptyState.SetContent("YOUR LIBRARY IS EMPTY", "Add a Windows executable or shortcut to get started.", "ADD GAME");
				emptyState.Action += delegate
				{
					AddGame();
				};
			}
			cardsPanel.Controls.Add(emptyState);
		}
		cardsPanel.ResumeLayout();
		LayoutCards();
		try { cardsPanel.AutoScrollPosition = new Point(Math.Abs(scroll.X), Math.Abs(scroll.Y)); } catch { }
		UpdateCount();
	}

	private void UpdateCount()
	{
		if (countLabel != null)
		{
			int count = games.Count;
			countLabel.Text = (count == 1 ? "1 game" : count + " games");
		}
		if (sidebarUserStatus != null)
		{
			sidebarUserStatus.Text = "● Online · " + games.Count + (games.Count == 1 ? " game" : " games");
		}
	}

	private bool IsDuplicate(GameEntry candidate, GameEntry ignore)
	{
		foreach (GameEntry game in games)
		{
			if (game == ignore)
			{
				continue;
			}
			if (string.Equals(game.FilePath, candidate.FilePath, StringComparison.OrdinalIgnoreCase) && string.Equals(game.Arguments ?? "", candidate.Arguments ?? "", StringComparison.Ordinal))
			{
				return true;
			}
		}
		return false;
	}

	private static List<string> GetDroppedPrograms(DragEventArgs e)
	{
		List<string> result = new List<string>();
		try
		{
			if (e.Data.GetDataPresent(DataFormats.FileDrop))
			{
				string[] files = e.Data.GetData(DataFormats.FileDrop) as string[];
				if (files != null)
				{
					foreach (string file in files)
					{
						string ext = Path.GetExtension(file).ToLowerInvariant();
						if (File.Exists(file) && (ext == ".exe" || ext == ".lnk" || ext == ".bat" || ext == ".cmd"))
						{
							result.Add(file);
						}
					}
				}
			}
		}
		catch
		{
		}
		return result;
	}

	private void AddDroppedPrograms(List<string> files)
	{
		int added = 0;
		int skipped = 0;
		foreach (string file in files)
		{
			GameEntry entry = new GameEntry();
			entry.Name = Path.GetFileNameWithoutExtension(file);
			entry.FilePath = file;
			entry.Arguments = "";
			if (IsDuplicate(entry, null))
			{
				skipped++;
				continue;
			}
			games.Add(entry);
			added++;
		}
		if (added > 0)
		{
			SaveLibrary();
			ShowViewLater("library");
		}
		ShowToast(added > 0 ? ("ADDED " + added + (added == 1 ? " GAME" : " GAMES") + (skipped > 0 ? " · " + skipped + " DUPLICATE SKIPPED" : "")) : "ALREADY IN LIBRARY");
	}

	private void AddGame()
	{
		using GameEditorDialog gameEditorDialog = new GameEditorDialog(null);
		if (gameEditorDialog.ShowDialog(this) == DialogResult.OK && gameEditorDialog.Result != null)
		{
			if (IsDuplicate(gameEditorDialog.Result, null))
			{
				ShowToast("ALREADY IN LIBRARY");
				return;
			}
			games.Add(gameEditorDialog.Result);
			SaveLibrary();
			ShowViewLater("library");
			ShowToast("ADDED " + gameEditorDialog.Result.Name.ToUpperInvariant());
		}
	}

	public void EditGame(GameEntry game)
	{
		string oldName = game.Name;
		string oldPath = game.FilePath;
		string oldArgs = game.Arguments;
		using GameEditorDialog gameEditorDialog = new GameEditorDialog(game);
		if (gameEditorDialog.ShowDialog(this) == DialogResult.OK && gameEditorDialog.Result != null)
		{
			if (IsDuplicate(game, game))
			{
				game.Name = oldName;
				game.FilePath = oldPath;
				game.Arguments = oldArgs;
				ShowToast("ALREADY IN LIBRARY");
				RebuildLater();
				return;
			}
			SaveLibrary();
			RebuildLater();
			ShowToast("SAVED " + gameEditorDialog.Result.Name.ToUpperInvariant());
		}
		else
		{
			game.Name = oldName;
			game.FilePath = oldPath;
			game.Arguments = oldArgs;
		}
	}

	public void ToggleFavorite(GameEntry game)
	{
		game.Favorite = !game.Favorite;
		SaveLibrary();
		RebuildLater();
		ShowToast(game.Favorite ? ("FAVORITED " + game.Name.ToUpperInvariant()) : ("UNFAVORITED " + game.Name.ToUpperInvariant()));
	}

	public void RemoveGame(GameEntry game)
	{
		DialogResult dialogResult = MessageBox.Show(this, "Remove \"" + game.Name + "\" from SOWA?\n\nThe game files will not be deleted.", "Remove game", MessageBoxButtons.YesNo, MessageBoxIcon.Question);
		if (dialogResult == DialogResult.Yes)
		{
			games.Remove(game);
			SaveLibrary();
			RebuildLater();
			ShowToast("REMOVED " + game.Name.ToUpperInvariant());
		}
	}

	public void LaunchGame(GameEntry game)
	{
		if (IsGameRunning(game))
		{
			StopGame(game);
			return;
		}
		if ((DateTime.Now - lastGameLaunch).TotalMilliseconds < 1200)
		{
			return;
		}
		bool special = game.FilePath != null && (game.FilePath.StartsWith("https://", StringComparison.OrdinalIgnoreCase) || game.FilePath.StartsWith("shell:", StringComparison.OrdinalIgnoreCase));
		if (!special && !File.Exists(game.FilePath))
		{
			MessageBox.Show(this, "The game file could not be found:\n\n" + game.FilePath, "SOWA", MessageBoxButtons.OK, MessageBoxIcon.Exclamation);
			return;
		}
		try
		{
			ProcessStartInfo processStartInfo = new ProcessStartInfo();
			if (game.FilePath != null && game.FilePath.StartsWith("shell:", StringComparison.OrdinalIgnoreCase))
			{
				processStartInfo.FileName = "explorer.exe";
				processStartInfo.Arguments = game.FilePath;
			}
			else
			{
				processStartInfo.FileName = game.FilePath;
				processStartInfo.Arguments = ((game.Arguments == null) ? "" : game.Arguments);
			}
			processStartInfo.UseShellExecute = true;
			string directoryName = special ? null : Path.GetDirectoryName(game.FilePath);
			if (!string.IsNullOrEmpty(directoryName))
			{
				processStartInfo.WorkingDirectory = directoryName;
			}
			Process process = Process.Start(processStartInfo);
			if (process != null)
			{
				runningGames[game.Name] = process;
				process.EnableRaisingEvents = true;
				process.Exited += delegate
				{
					runningGames.Remove(game.Name);
					try { BeginInvoke((MethodInvoker)delegate { RebuildLater(); }); } catch { }
				};
			}
			lastGameLaunch = DateTime.Now;
			game.PlayCount++;
			game.LastPlayedTicks = DateTime.Now.Ticks;
			SaveLibrary();
			RebuildLater();
			ShowToast("LAUNCHING " + game.Name.ToUpperInvariant());
		}
		catch (Exception ex)
		{
			MessageBox.Show(this, "SOWA could not launch this game.\n\n" + ex.Message, "Launch failed", MessageBoxButtons.OK, MessageBoxIcon.Hand);
		}
	}

	public void OpenFileLocation(GameEntry game)
	{
		if (!File.Exists(game.FilePath))
		{
			MessageBox.Show(this, "The game file could not be found:\n\n" + game.FilePath, "SOWA", MessageBoxButtons.OK, MessageBoxIcon.Exclamation);
			return;
		}
		try
		{
			ProcessStartInfo processStartInfo = new ProcessStartInfo();
			processStartInfo.FileName = "explorer.exe";
			processStartInfo.Arguments = "/select,\"" + game.FilePath + "\"";
			processStartInfo.UseShellExecute = true;
			Process.Start(processStartInfo);
		}
		catch (Exception ex)
		{
			MessageBox.Show(this, ex.Message, "SOWA", MessageBoxButtons.OK, MessageBoxIcon.Hand);
		}
	}

	private void OpenDataFolder()
	{
		try
		{
			Directory.CreateDirectory(DataDir);
			try
			{
				string oldDir = Path.Combine(Environment.GetFolderPath(Environment.SpecialFolder.ApplicationData), "Pulse" + "Launcher");
				string oldLibrary = Path.Combine(oldDir, "library.xml");
				if (File.Exists(oldLibrary) && !File.Exists(Path.Combine(DataDir, "library.xml")))
				{
					File.Copy(oldLibrary, Path.Combine(DataDir, "library.xml"));
				}
			}
			catch { }
			Process.Start("explorer.exe", DataDir);
		}
		catch (Exception ex)
		{
			MessageBox.Show(this, ex.Message, "SOWA", MessageBoxButtons.OK, MessageBoxIcon.Hand);
		}
	}

	private void RemoveMissingGames()
	{
		int num = 0;
		for (int num2 = games.Count - 1; num2 >= 0; num2--)
		{
			if (!File.Exists(games[num2].FilePath))
			{
				games.RemoveAt(num2);
				num++;
			}
		}
		if (num == 0)
		{
			ShowToast("NO MISSING GAMES FOUND");
			return;
		}
		SaveLibrary();
		RebuildLibrary();
		ShowToast("REMOVED " + num + ((num == 1) ? " MISSING GAME" : " MISSING GAMES"));
	}

	private void ClearLibrary()
	{
		if (games.Count == 0)
		{
			ShowToast("LIBRARY IS ALREADY EMPTY");
			return;
		}
		DialogResult dialogResult = MessageBox.Show(this, "Remove all " + games.Count + " game entries from SOWA?\n\nNo game files will be deleted.", "Clear library", MessageBoxButtons.YesNo, MessageBoxIcon.Exclamation);
		if (dialogResult == DialogResult.Yes)
		{
			games.Clear();
			SaveLibrary();
			RebuildLibrary();
			ShowToast("LIBRARY CLEARED");
		}
	}

	private void LoadLibrary()
	{
		games = new List<GameEntry>();
		libraryLoadWarning = null;
		try
		{
			Directory.CreateDirectory(DataDir);
			string oldLibrary = Path.Combine(Environment.GetFolderPath(Environment.SpecialFolder.ApplicationData), "Pulse" + "Launcher", "library.xml");
			if (!File.Exists(LibraryFile) && File.Exists(oldLibrary)) File.Copy(oldLibrary, LibraryFile);
		}
		catch { }
		if (!File.Exists(LibraryFile))
		{
			return;
		}
		try
		{
			XmlSerializer xmlSerializer = new XmlSerializer(typeof(List<GameEntry>));
			using (FileStream stream = File.OpenRead(LibraryFile))
			{
				object obj = xmlSerializer.Deserialize(stream);
				if (obj is List<GameEntry> list)
				{
					games = list;
				}
			}
			List<GameEntry> clean = new List<GameEntry>();
			foreach (GameEntry game in games)
			{
				if (game == null)
				{
					continue;
				}
				if (game.Name == null) game.Name = "";
				if (game.FilePath == null) game.FilePath = "";
				if (game.Arguments == null) game.Arguments = "";
				if (game.PlayCount < 0) game.PlayCount = 0;
				if (game.LastPlayedTicks < 0 || game.LastPlayedTicks > DateTime.MaxValue.Ticks) game.LastPlayedTicks = 0;
				if (string.IsNullOrEmpty(game.Id))
				{
					game.Id = Guid.NewGuid().ToString("N");
				}
				bool duplicate = false;
				foreach (GameEntry existing in clean)
				{
					if (string.Equals(existing.FilePath, game.FilePath, StringComparison.OrdinalIgnoreCase) && string.Equals(existing.Arguments, game.Arguments, StringComparison.Ordinal))
					{
						duplicate = true;
						break;
					}
				}
				if (!duplicate)
				{
					clean.Add(game);
				}
			}
			games = clean;
		}
		catch
		{
			games = new List<GameEntry>();
			try
			{
				string backup = LibraryFile + ".corrupt-" + DateTime.Now.ToString("yyyyMMdd-HHmmss");
				File.Copy(LibraryFile, backup, overwrite: false);
				libraryLoadWarning = "LIBRARY FILE WAS DAMAGED — BACKUP SAVED";
			}
			catch
			{
				libraryLoadWarning = "LIBRARY FILE COULD NOT BE READ";
			}
		}
	}

	private static void AtomicWriteXml(string path, object value, Type type)
	{
		Directory.CreateDirectory(Path.GetDirectoryName(path));
		string temp = path + ".tmp";
		XmlSerializer xmlSerializer = new XmlSerializer(type);
		using (FileStream stream = new FileStream(temp, FileMode.Create, FileAccess.Write, FileShare.None))
		{
			xmlSerializer.Serialize(stream, value);
			stream.Flush(flushToDisk: true);
		}
		if (File.Exists(path))
		{
			File.Replace(temp, path, null);
		}
		else
		{
			File.Move(temp, path);
		}
	}

	private void SaveLibrary()
	{
		try
		{
			AtomicWriteXml(LibraryFile, games, typeof(List<GameEntry>));
		}
		catch (Exception ex)
		{
			MessageBox.Show(this, "SOWA could not save the library.\n\n" + ex.Message, "Save failed", MessageBoxButtons.OK, MessageBoxIcon.Hand);
		}
	}

	public string GetMeta(GameEntry game)
	{
		bool special = game.FilePath != null && (game.FilePath.StartsWith("https://", StringComparison.OrdinalIgnoreCase) || game.FilePath.StartsWith("shell:", StringComparison.OrdinalIgnoreCase));
		if (!special && !File.Exists(game.FilePath))
		{
			return "File not found";
		}
		if (game.PlayCount <= 0 || game.LastPlayedTicks <= 0)
		{
			return "Never played";
		}
		DateTime dateTime = new DateTime(game.LastPlayedTicks);
		TimeSpan timeSpan = DateTime.Now - dateTime;
		if (timeSpan.TotalMinutes < 0) timeSpan = TimeSpan.Zero;
		string text = ((timeSpan.TotalMinutes < 1.0) ? "just now" : ((timeSpan.TotalHours < 1.0) ? ((int)timeSpan.TotalMinutes + "m ago") : ((timeSpan.TotalDays < 1.0) ? ((int)timeSpan.TotalHours + "h ago") : ((!(timeSpan.TotalDays < 7.0)) ? dateTime.ToString("MMM d") : ((int)timeSpan.TotalDays + "d ago")))));
		return "Played " + game.PlayCount + "x  •  " + text;
	}

	private void ShowToast(string text)
	{
		if (statusLabel != null)
		{
			statusLabel.Text = text;
			statusLabel.ForeColor = Theme.Cyan;
			toastTimer.Stop();
			toastTimer.Start();
		}
	}

	private void ToggleMaximize()
	{
		if (base.WindowState == FormWindowState.Maximized)
		{
			base.WindowState = FormWindowState.Normal;
			return;
		}
		base.MaximizedBounds = Screen.FromControl(this).WorkingArea;
		base.WindowState = FormWindowState.Maximized;
	}

	private void LauncherForm_KeyDown(object sender, KeyEventArgs e)
	{
		if (e.Control && e.KeyCode == Keys.N)
		{
			AddGame();
			e.SuppressKeyPress = true;
		}
		else if (e.Control && e.KeyCode == Keys.F)
		{
			ShowView("library");
			searchBox.Focus();
			searchBox.SelectAll();
			e.SuppressKeyPress = true;
		}
		else if (e.Control && e.KeyCode == Keys.L)
		{
			ShowView("lowend");
			e.SuppressKeyPress = true;
		}
		else if (e.KeyCode == Keys.Escape && searchText.Length > 0 && (currentView == "home" || currentView == "library" || currentView == "favorites"))
		{
			searchBox.Text = "";
			searchBox.Focus();
			e.SuppressKeyPress = true;
		}
		else if (e.KeyCode == Keys.F5)
		{
			LoadLibrary();
			RebuildLibrary();
			if (currentView == "home") RebuildHome();
			ShowToast("LIBRARY REFRESHED");
			e.SuppressKeyPress = true;
		}
	}

	protected override void OnFormClosing(FormClosingEventArgs e)
	{
		try
		{
			if (lowEndState != null && leFolderBox != null)
			{
				lowEndState.Folder = leFolderBox.Text.Trim();
				SaveLowEndState();
			}
		}
		catch
		{
		}
		base.OnFormClosing(e);
	}

	private void BuildLowEndPanel()
	{
		LoadLowEndState();
		lowEndPanel = new FlowLayoutPanel();
		lowEndPanel.Dock = DockStyle.Fill;
		lowEndPanel.BackColor = Theme.Bg;
		lowEndPanel.AutoScroll = true;
		lowEndPanel.WrapContents = false;
		lowEndPanel.FlowDirection = FlowDirection.TopDown;
		lowEndPanel.Padding = new Padding(0, 10, 0, 0);
		lowEndPanel.Visible = false;
		Panel panel = CreateSettingsCard("THIS PC", "", 120);
		panel.Controls[1].Visible = false;
		leSpecsLabel = MakeLeLabel(panel, 18, 42, 644, 60);
		leSpecsLabel.Font = Theme.Body(8.8f);
		leSpecsLabel.ForeColor = Theme.Text;
		GlowButton glowButton = new GlowButton();
		glowButton.Text = "RESCAN";
		glowButton.AccentColor = Theme.Cyan;
		glowButton.Filled = false;
		glowButton.Size = new Size(104, 30);
		glowButton.Location = new Point(554, 12);
		glowButton.Click += delegate
		{
			lowEndHardware = HardwareInfo.Detect();
			lowEndState.Tier = -1;
			SaveLowEndState();
			UpdateLowEndUi();
			ShowToast("HARDWARE RESCANNED");
		};
		panel.Controls.Add(glowButton);
		lowEndPanel.Controls.Add(panel);
		Panel panel2 = CreateSettingsCard("PROFILE", "", 156);
		panel2.Controls[1].Visible = false;
		leTierPotato = MakeTierButton(panel2, "POTATO", 18, LowEndTier.Potato, Theme.Red);
		leTierLow = MakeTierButton(panel2, "LOW", 244, LowEndTier.Low, Theme.Gold);
		leTierBalanced = MakeTierButton(panel2, "BALANCED", 452, LowEndTier.Balanced, Theme.Cyan);
		leTierSummary = MakeLeLabel(panel2, 18, 98, 644, 54);
		leTierSummary.Font = Theme.Body(8.6f);
		leTierSummary.ForeColor = Theme.Muted;
		lowEndPanel.Controls.Add(panel2);
		Panel panel3 = CreateSettingsCard("GAME FOLDER", "The larp-amd package folder: the one with options.ini and bin\\larp.exe. Your saves and cache stay there.", 136);
		panel3.Controls[1].Height = 34;
		leFolderBox = new TextBox();
		leFolderBox.Location = new Point(18, 78);
		leFolderBox.Width = 390;
		leFolderBox.Font = Theme.Body(8.6f);
		leFolderBox.BackColor = Theme.Panel;
		leFolderBox.ForeColor = Theme.Text;
		leFolderBox.BorderStyle = BorderStyle.None;
		leFolderBox.GotFocus += delegate
		{
			leFolderBox.BackColor = Theme.Panel2;
		};
		leFolderBox.LostFocus += delegate
		{
			leFolderBox.BackColor = Theme.Panel;
		};
		lowEndFolderTimer = new Timer();
		lowEndFolderTimer.Interval = 350;
		lowEndFolderTimer.Tick += delegate
		{
			lowEndFolderTimer.Stop();
			lowEndState.Folder = leFolderBox.Text.Trim();
			SaveLowEndState();
			UpdateLowEndUi();
		};
		leFolderBox.TextChanged += delegate
		{
			if (suppressLowEndEvents)
			{
				return;
			}
			lowEndFolderTimer.Stop();
			lowEndFolderTimer.Start();
		};
		panel3.Controls.Add(leFolderBox);
		GlowButton glowButton2 = new GlowButton();
		glowButton2.Text = "BROWSE";
		glowButton2.AccentColor = Theme.Cyan;
		glowButton2.Filled = false;
		glowButton2.Size = new Size(108, 30);
		glowButton2.Location = new Point(418, 76);
		glowButton2.Click += delegate
		{
			BrowseLowEndFolder();
		};
		panel3.Controls.Add(glowButton2);
		GlowButton glowButton3 = new GlowButton();
		glowButton3.Text = "FIND";
		glowButton3.AccentColor = Theme.Cyan;
		glowButton3.Filled = false;
		glowButton3.Size = new Size(108, 30);
		glowButton3.Location = new Point(534, 76);
		glowButton3.Click += delegate
		{
			string text = FindLarpFolder();
			if (text == null)
			{
				ShowToast("NO LARP-AMD FOLDER FOUND");
			}
			else
			{
				lowEndState.Folder = text;
				leFolderBox.Text = text;
				SaveLowEndState();
				UpdateLowEndUi();
				ShowToast("FOUND " + Path.GetFileName(text).ToUpperInvariant());
			}
		};
		panel3.Controls.Add(glowButton3);
		leFolderStatus = MakeLeLabel(panel3, 18, 110, 644, 22);
		leFolderStatus.Font = Theme.Body(8.2f, FontStyle.Bold);
		lowEndPanel.Controls.Add(panel3);
		Panel panel4 = CreateSettingsCard("APPLY", "The first apply keeps both originals as .sowa-backup; Restore puts them back.", 176);
		panel4.Controls[1].Height = 18;
		leApplyButton = new GlowButton();
		GlowButton glowButton4 = leApplyButton;
		glowButton4.Text = "APPLY PROFILE";
		glowButton4.AccentColor = Theme.Pink;
		glowButton4.Filled = true;
		glowButton4.Size = new Size(176, 38);
		glowButton4.Location = new Point(18, 68);
		glowButton4.Click += delegate
		{
			ApplyLowEndProfile();
		};
		panel4.Controls.Add(glowButton4);
		leRestoreButton = new GlowButton();
		GlowButton glowButton5 = leRestoreButton;
		glowButton5.Text = "RESTORE BACKUP";
		glowButton5.AccentColor = Theme.Muted;
		glowButton5.Filled = false;
		glowButton5.Size = new Size(176, 38);
		glowButton5.Location = new Point(202, 68);
		glowButton5.Click += delegate
		{
			RestoreLowEndBackup();
		};
		panel4.Controls.Add(glowButton5);
		GlowButton glowButton6 = new GlowButton();
		glowButton6.Text = "OPEN FOLDER";
		glowButton6.AccentColor = Theme.Cyan;
		glowButton6.Filled = false;
		glowButton6.Size = new Size(150, 38);
		glowButton6.Location = new Point(386, 68);
		glowButton6.Click += delegate
		{
			OpenLowEndFolder();
		};
		panel4.Controls.Add(glowButton6);
		leApplyStatus = MakeLeLabel(panel4, 18, 116, 644, 50);
		leApplyStatus.Font = Theme.Body(8.2f);
		leApplyStatus.ForeColor = Theme.Muted;
		lowEndPanel.Controls.Add(panel4);
		Panel panel5 = CreateSettingsCard("LAUNCH", "Starts the package as the right console. The RX 500 proxy gives this card the D3D12 feature its driver lacks.", 316);
		panel5.Controls[1].Height = 34;
		leLaunchButton = new GlowButton();
		GlowButton glowButton7 = leLaunchButton;
		glowButton7.Text = "LAUNCH LOW END";
		glowButton7.AccentColor = Theme.Pink;
		glowButton7.Filled = true;
		glowButton7.Size = new Size(200, 42);
		glowButton7.Location = new Point(18, 84);
		glowButton7.Click += delegate
		{
			LaunchLowEnd();
		};
		panel5.Controls.Add(glowButton7);
		leCloseCheck = MakeLeCheck(panel5, "Close SOWA after launch (frees its RAM)", 238, 86, value: true);
		leCloseCheck.CheckedChanged += delegate
		{
			if (suppressLowEndEvents) return;
			lowEndState.CloseAfterLaunch = leCloseCheck.Checked;
			SaveLowEndState();
		};
		leBoostCheck = MakeLeCheck(panel5, "Raise the game's process priority (Above Normal)", 238, 112, value: true);
		leBoostCheck.CheckedChanged += delegate
		{
			if (suppressLowEndEvents) return;
			lowEndState.BoostPriority = leBoostCheck.Checked;
			SaveLowEndState();
		};
		leProxyButton = new GlowButton();
		leProxyButton.Text = "RX 500 PROXY: OFF";
		leProxyButton.AccentColor = Theme.Gold;
		leProxyButton.Filled = false;
		leProxyButton.Size = new Size(228, 34);
		leProxyButton.Location = new Point(18, 140);
		leProxyButton.Click += delegate
		{
			ToggleProxy();
		};
		panel5.Controls.Add(leProxyButton);
		GlowButton glowButton8 = new GlowButton();
		glowButton8.Text = "CHECK LAST RUN";
		glowButton8.AccentColor = Theme.Cyan;
		glowButton8.Filled = false;
		glowButton8.Size = new Size(150, 32);
		glowButton8.Location = new Point(254, 141);
		glowButton8.Click += delegate
		{
			UpdateLastRunStatus(announce: true);
			ShowToast("LAST RUN CHECKED");
		};
		panel5.Controls.Add(glowButton8);
		leProxyStatus = MakeLeLabel(panel5, 18, 178, 644, 34);
		leProxyStatus.Font = Theme.Body(8.2f);
		leRunStatus = MakeLeLabel(panel5, 18, 214, 644, 58);
		leRunStatus.Font = Theme.Body(8.4f);
		leRunStatus.ForeColor = Theme.Muted;
		leLaunchStatus = MakeLeLabel(panel5, 18, 274, 644, 34);
		leLaunchStatus.Font = Theme.Body(8.2f);
		leLaunchStatus.ForeColor = Theme.Muted;
		lowEndPanel.Controls.Add(panel5);
		Panel panel6 = CreateSettingsCard("LOW-END TIPS", "• Apply while the game is closed — it rewrites settings.ini when it exits.\n• RX 470/480/570/580/590: turn on the RX 500 PROXY. Their last driver has no D3D12 Enhanced Barriers and larp stops without it.\n• FSR in this build only accepts a 1920x1080 output, so the profile uses 1080p on every monitor (even ultrawide).\n• Close the browser while playing: larp needs about 11 GB of RAM with the game loaded.\n• Keep the package and the game on an SSD; a slow hard disk gives cutscenes that never render.\n• The first start after an update compiles shaders: leave it alone, it is not frozen.\n• In the game, F9 shows the real frame rate and VRAM use; F10 changes any of these settings again.", 224);
		panel6.Controls[1].Size = new Size(644, 174);
		lowEndPanel.Controls.Add(panel6);
		lowEndPanel.Controls.SetChildIndex(panel5, 0);
		UpdateLowEndUi();
	}

	private Label MakeLeLabel(Control parent, int x, int y, int width, int height)
	{
		Label label = new Label();
		label.BackColor = Color.Transparent;
		label.ForeColor = Theme.Muted;
		label.Font = Theme.Body(8.4f);
		label.UseMnemonic = false;
		label.AutoEllipsis = false;
		label.Location = new Point(x, y);
		label.Size = new Size(width, height);
		parent.Controls.Add(label);
		return label;
	}

	private GlowButton MakeTierButton(Control parent, string text, int x, LowEndTier tier, Color accent)
	{
		GlowButton glowButton = new GlowButton();
		glowButton.Text = text;
		glowButton.AccentColor = accent;
		glowButton.Filled = false;
		glowButton.Size = new Size(196, 40);
		glowButton.Location = new Point(x, 44);
		glowButton.Click += delegate
		{
			lowEndState.Tier = (int)tier;
			SaveLowEndState();
			UpdateLowEndUi();
			ShowToast(text + " PROFILE SELECTED");
		};
		parent.Controls.Add(glowButton);
		return glowButton;
	}

	private ThemeCheckBox MakeLeCheck(Control parent, string text, int x, int y, bool value)
	{
		ThemeCheckBox themeCheckBox = new ThemeCheckBox();
		themeCheckBox.Text = text;
		themeCheckBox.Font = Theme.Body(8.6f);
		themeCheckBox.ForeColor = Theme.Text;
		themeCheckBox.BackColor = Color.Transparent;
		themeCheckBox.AutoSize = false;
		themeCheckBox.Location = new Point(x, y);
		Size size = TextRenderer.MeasureText(text, themeCheckBox.Font);
		themeCheckBox.Size = new Size(size.Width + 32, Math.Max(20, size.Height + 2));
		themeCheckBox.Checked = value;
		parent.Controls.Add(themeCheckBox);
		return themeCheckBox;
	}

	private void RefreshLowEnd()
	{
		if (lowEndHardware == null)
		{
			lowEndHardware = HardwareInfo.Detect();
		}
		if (lowEndState == null)
		{
			LoadLowEndState();
		}
		if ((lowEndState.Folder == null || lowEndState.Folder.Trim().Length == 0) && leFolderBox != null)
		{
			string text = FindLarpFolder();
			if (text != null)
			{
				lowEndState.Folder = text;
				SaveLowEndState();
			}
		}
		string text2 = ((lowEndState.Folder == null) ? "" : lowEndState.Folder.Trim());
		if (IsLarpFolder(text2))
		{
			UnblockPackage(text2);
		}
		UpdateLowEndUi();
	}

	private void UpdateLowEndUi()
	{
		if (leSpecsLabel != null && lowEndHardware != null)
		{
			LowEndTier lowEndTier = lowEndHardware.RecommendTier();
			LowEndTier lowEndTier2 = ((lowEndState.Tier >= 0) ? ((LowEndTier)lowEndState.Tier) : lowEndTier);
			leSpecsLabel.Text = lowEndHardware.Gpu + "  ·  " + lowEndHardware.VramText + " video memory  ·  " + lowEndHardware.RamText + " RAM  ·  " + lowEndHardware.Cores + " threads\r\nRecommended: " + TierName(lowEndTier) + "  ·  console: " + (lowEndHardware.UseSeriesS ? "Xbox Series S" : "Xbox Series X") + (lowEndHardware.WeakGpu ? "  ·  older card: the balanced profile is above it" : "");
			leTierPotato.Filled = lowEndTier2 == LowEndTier.Potato;
			leTierLow.Filled = lowEndTier2 == LowEndTier.Low;
			leTierBalanced.Filled = lowEndTier2 == LowEndTier.Balanced;
			LowEndProfile lowEndProfile = LowEndProfile.Build(lowEndTier2, lowEndHardware, PrimaryScreenSize());
			leTierSummary.Text = "One click writes options.ini and the game's settings.ini (" + TierName(lowEndTier2) + ((lowEndState.Tier < 0) ? ", recommended" : ", chosen") + ").\r\n" + lowEndProfile.Summary + "\r\nstream budget " + lowEndProfile.StreamBudget + " MB  ·  pipeline wait " + lowEndProfile.PipelineWait + " ms  ·  audio reverb " + lowEndProfile.AudioReverb;
			string text = ((lowEndState.Folder == null) ? "" : lowEndState.Folder.Trim());
			if (leFolderBox != null && leFolderBox.Text != text && !leFolderBox.Focused)
			{
				suppressLowEndEvents = true;
				leFolderBox.Text = text;
				suppressLowEndEvents = false;
			}
			if (text.Length == 0)
			{
				leFolderStatus.Text = "NO FOLDER YET — press FIND or BROWSE";
				leFolderStatus.ForeColor = Theme.Gold;
			}
			else if (!Directory.Exists(text))
			{
				leFolderStatus.Text = "FOLDER NOT FOUND";
				leFolderStatus.ForeColor = Theme.Red;
			}
			else if (!IsLarpFolder(text))
			{
				leFolderStatus.Text = "NOT A LARP PACKAGE — options.ini + bin\\larp.exe are missing";
				leFolderStatus.ForeColor = Theme.Red;
			}
			else
			{
				leFolderStatus.Text = "READY — " + text;
				leFolderStatus.ForeColor = Theme.Cyan;
			}
			if (leApplyStatus != null && string.IsNullOrEmpty(leApplyStatus.Text))
			{
				leApplyStatus.Text = "Nothing applied yet from SOWA.";
			}
			if (leLaunchStatus != null && string.IsNullOrEmpty(leLaunchStatus.Text))
			{
				leLaunchStatus.Text = "Not launched yet.";
			}
			suppressLowEndEvents = true;
			if (leCloseCheck != null)
			{
				leCloseCheck.Checked = lowEndState.CloseAfterLaunch;
			}
			if (leBoostCheck != null)
			{
				leBoostCheck.Checked = lowEndState.BoostPriority;
			}
			suppressLowEndEvents = false;
			bool folderReady = IsLarpFolder(text);
			if (leApplyButton != null) leApplyButton.Enabled = folderReady;
			if (leLaunchButton != null) leLaunchButton.Enabled = folderReady && !lowEndLaunching;
			if (leRestoreButton != null) leRestoreButton.Enabled = folderReady && (File.Exists(Path.Combine(text, "options.ini.sowa-backup")) || File.Exists(FindSettingsFile(text) + ".sowa-backup"));
			UpdateProxyUi(text);
			UpdateLastRunStatus(announce: false);
		}
	}

	private static string TierName(LowEndTier tier)
	{
		return tier switch
		{
			LowEndTier.Potato => "POTATO", 
			LowEndTier.Low => "LOW", 
			_ => "BALANCED", 
		};
	}

	private static Size PrimaryScreenSize()
	{
		try
		{
			return SystemInformation.PrimaryMonitorSize;
		}
		catch
		{
			return new Size(1920, 1080);
		}
	}

	private void BrowseLowEndFolder()
	{
		using FolderBrowserDialog folderBrowserDialog = new FolderBrowserDialog();
		folderBrowserDialog.Description = "Choose the larp-amd folder (the one with options.ini and bin\\larp.exe)";
		folderBrowserDialog.ShowNewFolderButton = false;
		string text = ((lowEndState.Folder == null) ? "" : lowEndState.Folder.Trim());
		if (text.Length > 0 && Directory.Exists(text))
		{
			folderBrowserDialog.SelectedPath = text;
		}
		else
		{
			string text2 = FindLarpFolder();
			if (text2 != null)
			{
				folderBrowserDialog.SelectedPath = text2;
			}
		}
		if (folderBrowserDialog.ShowDialog(this) == DialogResult.OK)
		{
			lowEndState.Folder = folderBrowserDialog.SelectedPath;
			leFolderBox.Text = folderBrowserDialog.SelectedPath;
			SaveLowEndState();
			UpdateLowEndUi();
		}
	}

	private void OpenLowEndFolder()
	{
		string text = ((lowEndState.Folder == null) ? "" : lowEndState.Folder.Trim());
		if (text.Length == 0 || !Directory.Exists(text))
		{
			ShowToast("PICK THE GAME FOLDER FIRST");
			return;
		}
		try
		{
			Process.Start("explorer.exe", text);
		}
		catch (Exception ex)
		{
			MessageBox.Show(this, ex.Message, "SOWA", MessageBoxButtons.OK, MessageBoxIcon.Hand);
		}
	}

	private static bool IsLarpFolder(string folder)
	{
		if (string.IsNullOrEmpty(folder))
		{
			return false;
		}
		if (File.Exists(Path.Combine(folder, "options.ini")))
		{
			return File.Exists(Path.Combine(folder, "bin", "larp.exe"));
		}
		return false;
	}

	private static string FindLarpFolder()
	{
		List<string> list = new List<string>();
		try
		{
			string folderPath = Environment.GetFolderPath(Environment.SpecialFolder.UserProfile);
			if (folderPath.Length > 0)
			{
				list.Add(Path.Combine(folderPath, "Downloads"));
				list.Add(Path.Combine(folderPath, "Desktop"));
				list.Add(Path.Combine(folderPath, "Documents"));
			}
		}
		catch
		{
		}
		list.Add(Application.StartupPath);
		int num = 0;
		foreach (string item in list)
		{
			if (num > 600)
			{
				break;
			}
			if (!Directory.Exists(item))
			{
				continue;
			}
			if (IsLarpFolder(item))
			{
				return item;
			}
			string[] directories;
			try
			{
				directories = Directory.GetDirectories(item);
			}
			catch
			{
				continue;
			}
			string[] array = directories;
			foreach (string text in array)
			{
				num++;
				if (num > 600)
				{
					break;
				}
				if (IsLarpFolder(text))
				{
					return text;
				}
				string fileName = Path.GetFileName(text);
				if (fileName.Length < 3 || fileName.IndexOf("larp", StringComparison.OrdinalIgnoreCase) < 0)
				{
					continue;
				}
				string[] directories2;
				try
				{
					directories2 = Directory.GetDirectories(text);
				}
				catch
				{
					continue;
				}
				string[] array2 = directories2;
				foreach (string text2 in array2)
				{
					if (IsLarpFolder(text2))
					{
						return text2;
					}
				}
			}
		}
		return null;
	}

	private static string FindSettingsFile(string package)
	{
		string text = Path.Combine(package, "data");
		try
		{
			if (Directory.Exists(text))
			{
				string[] directories = Directory.GetDirectories(text);
				string best = null;
				DateTime bestTime = DateTime.MinValue;
				foreach (string path in directories)
				{
					string text2 = Path.Combine(path, "settings.ini");
					if (File.Exists(text2))
					{
						DateTime written = File.GetLastWriteTime(text2);
						if (best == null || written > bestTime)
						{
							best = text2;
							bestTime = written;
						}
					}
				}
				if (best != null)
				{
					return best;
				}
			}
		}
		catch
		{
		}
		return Path.Combine(text, "7952987A", "settings.ini");
	}

	private void ApplyLowEndProfile()
	{
		if (ApplyProfileCore())
		{
			ShowToast("LOW-END PROFILE APPLIED");
		}
	}

	private bool ApplyProfileCore()
	{
		string text = ((lowEndState.Folder == null) ? "" : lowEndState.Folder.Trim());
		if (!IsLarpFolder(text))
		{
			MessageBox.Show(this, "Pick the larp-amd package folder first.\n\nIt is the folder that holds options.ini and bin\\larp.exe (for example Downloads\\larp-amd-4.6.1).", "SOWA", MessageBoxButtons.OK, MessageBoxIcon.Exclamation);
			return false;
		}
		if (lowEndHardware == null)
		{
			lowEndHardware = HardwareInfo.Detect();
		}
		LowEndTier tier = ((lowEndState.Tier >= 0) ? ((LowEndTier)lowEndState.Tier) : lowEndHardware.RecommendTier());
		LowEndProfile lowEndProfile = LowEndProfile.Build(tier, lowEndHardware, PrimaryScreenSize());
		string text2 = Path.Combine(text, "options.ini");
		string text3 = FindSettingsFile(text);
		string originalOptions = File.Exists(text2) ? File.ReadAllText(text2) : null;
		string originalSettings = File.Exists(text3) ? File.ReadAllText(text3) : null;
		try
		{
			lowEndState.BackupOptions = BackupFile(text2, lowEndState.BackupOptions);
			lowEndState.BackupSettings = BackupFile(text3, lowEndState.BackupSettings);
			WriteKeyValues(text2, lowEndProfile.OptionsValues(), null);
			WriteKeyValues(text3, lowEndProfile.SettingsValues(), "[picture]");
			WriteMarkerFile(text, lowEndProfile);
			SaveLowEndState();
			leApplyStatus.Text = "Applied " + TierName(tier) + " to " + text + "\r\noptions.ini and " + text3 + " written. Original files kept as .sowa-backup.";
			leApplyStatus.ForeColor = Theme.Cyan;
			return true;
		}
		catch (Exception ex)
		{
			try
			{
				if (originalOptions != null) File.WriteAllText(text2, originalOptions);
				if (originalSettings != null) File.WriteAllText(text3, originalSettings);
				else if (File.Exists(text3)) File.Delete(text3);
			}
			catch { }
			leApplyStatus.Text = "Could not write the settings: " + ex.Message;
			leApplyStatus.ForeColor = Theme.Red;
			MessageBox.Show(this, "SOWA could not write the profile.\n\n" + ex.Message + "\n\nIf the game sits in Program Files, move the larp folder somewhere writable (such as Downloads) or run SOWA as administrator.", "SOWA", MessageBoxButtons.OK, MessageBoxIcon.Hand);
			return false;
		}
	}

	private void RestoreLowEndBackup()
	{
		string text = ((lowEndState.Folder == null) ? "" : lowEndState.Folder.Trim());
		if (!IsLarpFolder(text))
		{
			ShowToast("PICK THE GAME FOLDER FIRST");
			return;
		}
		int num = 0;
		try
		{
			string optionsBackup = Path.Combine(text, "options.ini.sowa-backup");
			string settingsBackup = FindSettingsFile(text) + ".sowa-backup";
			num += RestoreFile(optionsBackup);
			num += RestoreFile(settingsBackup);
			if (num == 0)
			{
				leApplyStatus.Text = "No .sowa-backup files found — nothing to restore.";
				leApplyStatus.ForeColor = Theme.Gold;
				ShowToast("NO BACKUP FOUND");
				return;
			}
			string path = Path.Combine(text, "sowa-lowend.txt");
			if (File.Exists(path))
			{
				File.Delete(path);
			}
			lowEndState.BackupOptions = optionsBackup;
			lowEndState.BackupSettings = settingsBackup;
			leApplyStatus.Text = "Restored " + num + " file" + ((num == 1) ? "" : "s") + " to the state before SOWA first applied a profile.";
			leApplyStatus.ForeColor = Theme.Cyan;
			SaveLowEndState();
			UpdateLowEndUi();
			ShowToast("BACKUP RESTORED");
		}
		catch (Exception ex)
		{
			MessageBox.Show(this, "SOWA could not restore the backup.\n\n" + ex.Message, "SOWA", MessageBoxButtons.OK, MessageBoxIcon.Hand);
		}
	}

	private static string BackupFile(string file, string known)
	{
		if (!File.Exists(file))
		{
			return "";
		}
		string text = file + ".sowa-backup";
		if (!File.Exists(text))
		{
			File.Copy(file, text, overwrite: false);
		}
		return text;
	}

	private static int RestoreFile(string backup)
	{
		if (string.IsNullOrEmpty(backup) || !File.Exists(backup))
		{
			return 0;
		}
		string text = backup;
		if (text.EndsWith(".sowa-backup", StringComparison.OrdinalIgnoreCase))
		{
			text = text.Substring(0, text.Length - ".sowa-backup".Length);
		}
		File.Copy(backup, text, overwrite: true);
		return 1;
	}

	private static void WriteKeyValues(string path, IDictionary<string, string> values, string section)
	{
		List<string> list = new List<string>();
		bool encoderShouldEmitUTF8Identifier = false;
		if (File.Exists(path))
		{
			byte[] array = new byte[3];
			using (FileStream fileStream = File.OpenRead(path))
			{
				int num = fileStream.Read(array, 0, 3);
				encoderShouldEmitUTF8Identifier = num == 3 && array[0] == 239 && array[1] == 187 && array[2] == 191;
			}
			list.AddRange(File.ReadAllLines(path));
		}
		Func<int> findSection = delegate
		{
			if (string.IsNullOrEmpty(section)) return -1;
			for (int i = 0; i < list.Count; i++)
			{
				if (list[i].Trim().Equals(section, StringComparison.OrdinalIgnoreCase)) return i;
			}
			return -1;
		};
		if (!string.IsNullOrEmpty(section) && findSection() < 0)
		{
			if (list.Count > 0 && list[list.Count - 1].Trim().Length > 0) list.Add("");
			list.Add(section);
		}
		foreach (KeyValuePair<string, string> value in values)
		{
			string text = value.Key + " = " + value.Value;
			int sectionIndex = findSection();
			int sectionEnd = list.Count;
			if (sectionIndex >= 0)
			{
				for (int i = sectionIndex + 1; i < list.Count; i++)
				{
					string trimmed = list[i].Trim();
					if (trimmed.StartsWith("[") && trimmed.EndsWith("]")) { sectionEnd = i; break; }
				}
			}
			int start = sectionIndex >= 0 ? sectionIndex + 1 : 0;
			int end = sectionIndex >= 0 ? sectionEnd : list.Count;
			int found = -1;
			for (int i = end - 1; i >= start; i--)
			{
				string text2 = list[i].Trim();
				if (text2.Length == 0 || text2.StartsWith(";") || text2.StartsWith("#") || text2.StartsWith("[")) continue;
				int eq = text2.IndexOf('=');
				if (eq > 0 && text2.Substring(0, eq).Trim().Equals(value.Key, StringComparison.OrdinalIgnoreCase))
				{
					if (found < 0) found = i;
					else { list.RemoveAt(i); found--; }
				}
			}
			if (found >= 0)
			{
				list[found] = text;
			}
			else if (sectionIndex >= 0)
			{
				list.Insert(sectionEnd, text);
			}
			else
			{
				list.Add(text);
			}
		}
		string directoryName = Path.GetDirectoryName(path);
		if (!string.IsNullOrEmpty(directoryName))
		{
			Directory.CreateDirectory(directoryName);
		}
		string temp = path + ".sowa-tmp";
		File.WriteAllLines(temp, list.ToArray(), new UTF8Encoding(encoderShouldEmitUTF8Identifier));
		if (File.Exists(path)) File.Replace(temp, path, null);
		else File.Move(temp, path);
	}

	private void WriteMarkerFile(string package, LowEndProfile profile)
	{
		StringBuilder stringBuilder = new StringBuilder();
		stringBuilder.AppendLine("SOWA low-end profile");
		stringBuilder.AppendLine("applied: " + DateTime.Now.ToString("yyyy-MM-dd HH:mm:ss"));
		stringBuilder.AppendLine("tier: " + TierName(profile.Tier));
		stringBuilder.AppendLine("graphics: " + lowEndHardware.Gpu + ", " + lowEndHardware.VramText + " video memory, driver " + lowEndHardware.Driver);
		stringBuilder.AppendLine("memory: " + lowEndHardware.RamText + " RAM, " + lowEndHardware.Cores + " threads");
		stringBuilder.AppendLine();
		stringBuilder.AppendLine("settings.ini");
		foreach (KeyValuePair<string, string> item in profile.SettingsValues())
		{
			stringBuilder.AppendLine("  " + item.Key + " = " + item.Value);
		}
		stringBuilder.AppendLine("options.ini");
		foreach (KeyValuePair<string, string> item2 in profile.OptionsValues())
		{
			stringBuilder.AppendLine("  " + item2.Key + " = " + item2.Value);
		}
		stringBuilder.AppendLine();
		stringBuilder.AppendLine("Restore with SOWA (LOW END, RESTORE BACKUP) or delete the .sowa-backup files.");
		File.WriteAllText(Path.Combine(package, "sowa-lowend.txt"), stringBuilder.ToString(), new UTF8Encoding(encoderShouldEmitUTF8Identifier: false));
	}

	private void LaunchLowEnd()
	{
		if (lowEndLaunching)
		{
			return;
		}
		string text = ((lowEndState.Folder == null) ? "" : lowEndState.Folder.Trim());
		if (!IsLarpFolder(text))
		{
			MessageBox.Show(this, "Pick the larp-amd package folder first.", "SOWA", MessageBoxButtons.OK, MessageBoxIcon.Exclamation);
			return;
		}
		if (lowEndHardware == null)
		{
			lowEndHardware = HardwareInfo.Detect();
		}
		string path = Path.Combine(text, lowEndHardware.UseSeriesS ? "series-s.cmd" : "series-x.cmd");
		if (!File.Exists(path))
		{
			ShowToast("SERIES CMD MISSING — PICK THE FULL PACKAGE FOLDER");
			return;
		}
		string path2 = Path.Combine(text, "game-dir.txt");
		string text2 = "";
		try
		{
			if (File.Exists(path2))
			{
				text2 = File.ReadAllText(path2).Trim();
			}
		}
		catch
		{
		}
		if (text2.Length == 0 || !File.Exists(Path.Combine(text2, "game_scarlett_master.exe")))
		{
			MessageBox.Show(this, "SOWA does not know where the game files are.\n\nRun configure.cmd in the larp folder once (it asks for the folder with game_scarlett_master.exe), then press Launch again.\n\n" + ((text2.Length > 0) ? ("Currently: " + text2) : ""), "Game folder not set", MessageBoxButtons.OK, MessageBoxIcon.Exclamation);
		}
		else
		{
			if (!PreflightLowEnd(text) || !ApplyProfileCore())
			{
				return;
			}
			try
			{
				LowEndTier tier = ((lowEndState.Tier >= 0) ? ((LowEndTier)lowEndState.Tier) : lowEndHardware.RecommendTier());
				leLaunchStatus.Text = "Launching " + Path.GetFileName(path) + " with the " + TierName(tier) + " profile…";
				leLaunchStatus.ForeColor = Theme.Cyan;
				UnblockPackage(text);
				ProcessStartInfo processStartInfo = new ProcessStartInfo();
				string environmentVariable = Environment.GetEnvironmentVariable("ComSpec");
				processStartInfo.FileName = (string.IsNullOrEmpty(environmentVariable) ? "cmd.exe" : environmentVariable);
				processStartInfo.Arguments = "/c \"" + Path.GetFileName(path) + "\"";
				processStartInfo.WorkingDirectory = text;
				processStartInfo.UseShellExecute = false;
				processStartInfo.CreateNoWindow = false;
				lowEndLaunching = true;
				if (leLaunchButton != null) leLaunchButton.Enabled = false;
				using (Process process = Process.Start(processStartInfo)) { }
				ShowToast("LAUNCHING WITH " + TierName(tier) + " PROFILE");
				leLaunchTime = DateTime.Now;
				leBoostTicks = 0;
				leBoostDone = false;
				StartDiagnosisWatcher();
				if (lowEndState.BoostPriority)
				{
					StartBoostWatcher();
				}
				if (lowEndState.CloseAfterLaunch)
				{
					StartCloseTimer();
					return;
				}
				lowEndLaunching = false;
				base.WindowState = FormWindowState.Minimized;
				TrimWorkingSet();
			}
			catch (Exception ex)
			{
				lowEndLaunching = false;
				if (leLaunchButton != null) leLaunchButton.Enabled = true;
				leLaunchStatus.Text = "Launch failed: " + ex.Message;
				leLaunchStatus.ForeColor = Theme.Red;
				MessageBox.Show(this, "SOWA could not start the game.\n\n" + ex.Message, "Launch failed", MessageBoxButtons.OK, MessageBoxIcon.Hand);
			}
		}
	}

	private static void UnblockPackage(string package)
	{
		try
		{
			string[] array = new string[7] { "series-s.cmd", "series-x.cmd", "bin\\launch.ps1", "bin\\larp.exe", "bin\\d3d12.dll", "bin\\D3D12\\D3D12Core.dll", "bin\\D3D12\\d3d12SDKLayers.dll" };
			string[] array2 = array;
			foreach (string path in array2)
			{
				UnblockFile(Path.Combine(package, path));
			}
			string[] files = Directory.GetFiles(package, "*.cmd");
			foreach (string path2 in files)
			{
				UnblockFile(path2);
			}
			string[] files2 = Directory.GetFiles(Path.Combine(package, "bin"), "*.ps1");
			foreach (string path3 in files2)
			{
				UnblockFile(path3);
			}
		}
		catch
		{
		}
	}

	[DllImport("kernel32.dll", CharSet = CharSet.Unicode, SetLastError = true)]
	private static extern bool DeleteFileW(string path);

	private static void UnblockFile(string path)
	{
		try
		{
			DeleteFileW(path + ":Zone.Identifier");
		}
		catch
		{
		}
	}

	private void UpdateLastRunStatus(bool announce)
	{
		if (leRunStatus == null)
		{
			return;
		}
		string text = ((lowEndState.Folder == null) ? "" : lowEndState.Folder.Trim());
		if (!IsLarpFolder(text))
		{
			leRunStatus.Text = "Pick the larp-amd folder to see what the last run said.";
			leRunStatus.ForeColor = Theme.Muted;
			return;
		}
		LowEndDiagnosis lowEndDiagnosis = LowEndDiagnosis.Read(text);
		leRunStatus.Text = lowEndDiagnosis.Headline;
		leRunStatus.ForeColor = (lowEndDiagnosis.Blocked ? Theme.Red : (lowEndDiagnosis.DeviceMade ? Theme.Cyan : Theme.Gold));
		if (announce && lowEndDiagnosis.Blocked)
		{
			MessageBox.Show(this, lowEndDiagnosis.Headline, "SOWA — last run", MessageBoxButtons.OK, MessageBoxIcon.Exclamation);
		}
	}

	private void UpdateProxyUi(string folder)
	{
		if (leProxyButton == null)
		{
			return;
		}
		bool flag = IsLarpFolder(folder);
		bool flag2 = flag && ProxyInstalled(folder);
		string text = FindProxySource();
		leProxyButton.Text = (flag2 ? "RX 500 PROXY: ON" : "RX 500 PROXY: OFF");
		leProxyButton.AccentColor = (flag2 ? Theme.Cyan : Theme.Gold);
		leProxyButton.Filled = flag2;
		leProxyButton.Enabled = flag && (flag2 || text != null);
		if (leProxyStatus != null)
		{
			if (!flag)
			{
				leProxyStatus.Text = "";
			}
			else if (flag2)
			{
				leProxyStatus.Text = "Installed as bin\\d3d12.dll — larp now sees D3D12 Enhanced Barriers. Press again to remove it; no game file is changed.";
				leProxyStatus.ForeColor = Theme.Cyan;
			}
			else if (text != null)
			{
				leProxyStatus.Text = "Ready to install from " + Path.GetFileName(text) + " — the software fix for \"skipping adapter without enhanced barriers\" on RX 400/500.";
				leProxyStatus.ForeColor = Theme.Gold;
			}
			else
			{
				leProxyStatus.Text = "The bundled proxy could not be unpacked to %APPDATA%\\SowaLauncher\\proxy — re-download SOWA, or put the fz6-proxy d3d12.dll next to SowaLauncher.exe.";
				leProxyStatus.ForeColor = Theme.Muted;
			}
		}
	}

	private string FindProxySource()
	{
		if (cachedProxySource != null && (DateTime.Now - cachedProxySourceTime).TotalSeconds < 30 && File.Exists(cachedProxySource))
		{
			return cachedProxySource;
		}
		try
		{
			string startupPath = Application.StartupPath;
			string[] array = new string[3] { "d3d12-proxy.dll", "d3d12.dll", "fz6-d3d12.dll" };
			string[] array2 = array;
			foreach (string path in array2)
			{
				string text = Path.Combine(startupPath, path);
				if (IsProxyDll(text))
				{
					cachedProxySource = text;
					cachedProxySourceTime = DateTime.Now;
					return text;
				}
			}
		}
		catch
		{
		}
		cachedProxySource = ExtractEmbeddedProxy();
		cachedProxySourceTime = DateTime.Now;
		return cachedProxySource;
	}

	private string ExtractEmbeddedProxy()
	{
		try
		{
			string text = Path.Combine(DataDir, "proxy", "d3d12.dll");
			if (IsProxyDll(text))
			{
				return text;
			}
			using (Stream stream = typeof(LauncherForm).Assembly.GetManifestResourceStream("D3D12Proxy.dll"))
			{
				if (stream == null)
				{
					return null;
				}
				Directory.CreateDirectory(Path.GetDirectoryName(text));
				string text2 = text + ".new";
				using (FileStream fileStream = File.Create(text2))
				{
					byte[] array = new byte[65536];
					int count;
					while ((count = stream.Read(array, 0, array.Length)) > 0)
					{
						fileStream.Write(array, 0, count);
					}
				}
				if (File.Exists(text))
				{
					File.Delete(text);
				}
				File.Move(text2, text);
			}
			return IsProxyDll(text) ? text : null;
		}
		catch
		{
			return null;
		}
	}

	private bool IsProxyDll(string path)
	{
		try
		{
			FileInfo fileInfo = new FileInfo(path);
			if (!fileInfo.Exists || fileInfo.Length < 8192 || fileInfo.Length > 4194304)
			{
				return false;
			}
			string key = path + "|" + fileInfo.Length + "|" + fileInfo.LastWriteTimeUtc.Ticks;
			bool cached;
			if (proxyDllCache.TryGetValue(key, out cached))
			{
				return cached;
			}
			byte[] bytes = File.ReadAllBytes(path);
			string text = Encoding.ASCII.GetString(bytes);
			bool result = text.IndexOf("FZ6_ENHANCED_BARRIERS", StringComparison.Ordinal) >= 0 || text.IndexOf("EB: emulation installed", StringComparison.Ordinal) >= 0;
			if (proxyDllCache.Count > 32) proxyDllCache.Clear();
			proxyDllCache[key] = result;
			return result;
		}
		catch
		{
			return false;
		}
	}

	private bool ProxyInstalled(string package)
	{
		if (string.IsNullOrEmpty(package))
		{
			return false;
		}
		return IsProxyDll(Path.Combine(package, "bin", "d3d12.dll"));
	}

	private bool InstallProxyCore(string package, out string message)
	{
		message = "";
		string text = FindProxySource();
		if (text == null)
		{
			message = "The bundled RX 500 proxy is missing from this build.\n\nDownload the fz6-proxy release and put its d3d12.dll next to SowaLauncher.exe as d3d12-proxy.dll, then press again.";
			return false;
		}
		string text2 = Path.Combine(package, "bin");
		string text3 = Path.Combine(text2, "d3d12.dll");
		string text4 = text3 + ".sowa-orig";
		try
		{
			Directory.CreateDirectory(text2);
			if (File.Exists(text3) && !IsProxyDll(text3) && !File.Exists(text4))
			{
				File.Move(text3, text4);
			}
			File.Copy(text, text3, overwrite: true);
			message = "RX 500 proxy installed: " + text3;
			return true;
		}
		catch (Exception ex)
		{
			message = "Could not write " + text3 + "\n\n" + ex.Message;
			return false;
		}
	}

	private bool UninstallProxyCore(string package, out string message)
	{
		message = "";
		string text = Path.Combine(package, "bin", "d3d12.dll");
		string text2 = text + ".sowa-orig";
		try
		{
			if (File.Exists(text) && IsProxyDll(text))
			{
				File.Delete(text);
			}
			if (File.Exists(text2))
			{
				File.Move(text2, text);
			}
			message = "RX 500 proxy removed.";
			return true;
		}
		catch (Exception ex)
		{
			message = "Could not remove " + text + "\n\n" + ex.Message;
			return false;
		}
	}

	private void ToggleProxy()
	{
		string text = ((lowEndState.Folder == null) ? "" : lowEndState.Folder.Trim());
		if (!IsLarpFolder(text))
		{
			ShowToast("PICK THE GAME FOLDER FIRST");
			return;
		}
		bool flag = ProxyInstalled(text);
		if (!(flag ? UninstallProxyCore(text, out var message) : InstallProxyCore(text, out message)))
		{
			MessageBox.Show(this, message, "RX 500 proxy", MessageBoxButtons.OK, MessageBoxIcon.Exclamation);
			return;
		}
		ShowToast(flag ? "PROXY REMOVED" : "PROXY INSTALLED");
		UpdateLowEndUi();
	}

	private bool PreflightLowEnd(string package)
	{
		LowEndDiagnosis lowEndDiagnosis = LowEndDiagnosis.Read(package);
		bool flag = ProxyInstalled(package);
		bool flag2 = lowEndHardware.NoEnhancedBarriers || lowEndDiagnosis.EnhancedBarriersMissing;
		if (!flag && flag2)
		{
			switch (MessageBox.Show(this, lowEndHardware.Gpu + " has no D3D12 Enhanced Barriers.\n\nlarp-amd requires it, so it stops before the game appears: the console shows exit -1073740791 and the log says \"skipping adapter without enhanced barriers\".\n\nSOWA can install the experimental RX 500 proxy as bin\\d3d12.dll. It reports the feature and translates the calls; it is the only software fix for this card, and it may still glitch. Nothing else in the game folder is touched.\n\nInstall the proxy and launch?", "Enhanced Barriers missing", MessageBoxButtons.YesNoCancel, MessageBoxIcon.Exclamation))
			{
			case DialogResult.Cancel:
				return false;
			case DialogResult.Yes:
			{
				if (!InstallProxyCore(package, out var message))
				{
					DialogResult dialogResult = MessageBox.Show(this, message + "\n\nLaunch without the proxy anyway?", "RX 500 proxy", MessageBoxButtons.YesNo, MessageBoxIcon.Exclamation);
					if (dialogResult != DialogResult.Yes)
					{
						return false;
					}
				}
				UpdateLowEndUi();
				break;
			}
			}
		}
		return true;
	}

	private void StartDiagnosisWatcher()
	{
		if (leDiagTimer == null)
		{
			leDiagTimer = new Timer();
			leDiagTimer.Interval = 2000;
			leDiagTimer.Tick += delegate
			{
				leDiagTicks++;
				string text = ((lowEndState.Folder == null) ? "" : lowEndState.Folder.Trim());
				if (IsLarpFolder(text))
				{
					LowEndDiagnosis lowEndDiagnosis = LowEndDiagnosis.Read(text);
					if (leRunStatus != null)
					{
						leRunStatus.Text = lowEndDiagnosis.Headline;
						leRunStatus.ForeColor = (lowEndDiagnosis.Blocked ? Theme.Red : (lowEndDiagnosis.DeviceMade ? Theme.Cyan : Theme.Gold));
					}
					if (lowEndDiagnosis.Fatal || lowEndDiagnosis.DeviceMade)
					{
						leDiagSettled = true;
						leDiagTimer.Stop();
						return;
					}
				}
				if (leDiagTicks >= 22)
				{
					leDiagSettled = true;
					leDiagTimer.Stop();
				}
			};
		}
		leDiagTicks = 0;
		leDiagSettled = false;
		leDiagTimer.Start();
	}

	private void StartCloseTimer()
	{
		if (leCloseTimer == null)
		{
			leCloseTimer = new Timer();
			leCloseTimer.Interval = 4000;
			leCloseTimer.Tick += delegate
			{
				if ((!lowEndState.BoostPriority || leBoostDone || leBoostTicks >= 40) && (leDiagSettled || leDiagTicks >= 22))
				{
					leCloseTimer.Stop();
					Close();
				}
			};
		}
		leCloseTimer.Start();
	}

	private void StartBoostWatcher()
	{
		if (leBoostTimer == null)
		{
			leBoostTimer = new Timer();
			leBoostTimer.Interval = 500;
			leBoostTimer.Tick += delegate
			{
				leBoostTicks++;
				bool flag = false;
				try
				{
					Process[] processesByName = Process.GetProcessesByName("larp");
					foreach (Process process in processesByName)
					{
						try
						{
							if (!(process.StartTime < leLaunchTime.AddSeconds(-10.0)))
							{
								if (process.PriorityClass != ProcessPriorityClass.AboveNormal)
								{
									process.PriorityClass = ProcessPriorityClass.AboveNormal;
								}
								flag = true;
							}
						}
						catch
						{
						}
						finally
						{
							process.Dispose();
						}
					}
				}
				catch
				{
				}
				if (flag || leBoostTicks > 180)
				{
					leBoostDone = flag;
					leBoostTimer.Stop();
				}
			};
		}
		leBoostTimer.Start();
	}

	[DllImport("kernel32.dll")]
	private static extern bool SetProcessWorkingSetSize(IntPtr process, IntPtr minimum, IntPtr maximum);

	private static void TrimWorkingSet()
	{
		try
		{
			SetProcessWorkingSetSize(Process.GetCurrentProcess().Handle, new IntPtr(-1), new IntPtr(-1));
		}
		catch
		{
		}
	}

	private void LoadLowEndState()
	{
		this.lowEndState = new LowEndState();
		try
		{
			if (File.Exists(LowEndStateFile))
			{
				XmlSerializer xmlSerializer = new XmlSerializer(typeof(LowEndState));
				using FileStream stream = File.OpenRead(LowEndStateFile);
				if (xmlSerializer.Deserialize(stream) is LowEndState lowEndState)
				{
					this.lowEndState = lowEndState;
				}
			}
		}
		catch
		{
			try
			{
				if (File.Exists(LowEndStateFile))
				{
					File.Copy(LowEndStateFile, LowEndStateFile + ".corrupt-" + DateTime.Now.ToString("yyyyMMdd-HHmmss"), overwrite: false);
				}
			}
			catch { }
			this.lowEndState = new LowEndState();
		}
		if (this.lowEndState.Folder == null)
		{
			this.lowEndState.Folder = "";
		}
		if (this.lowEndState.BackupOptions == null)
		{
			this.lowEndState.BackupOptions = "";
		}
		if (this.lowEndState.Tier < -1 || this.lowEndState.Tier > 2) this.lowEndState.Tier = -1;
		if (this.lowEndState.BackupSettings == null)
		{
			this.lowEndState.BackupSettings = "";
		}
	}

	private void SaveLowEndState()
	{
		try
		{
			AtomicWriteXml(LowEndStateFile, lowEndState, typeof(LowEndState));
		}
		catch
		{
		}
	}
}
