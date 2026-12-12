using System;
using System.Drawing;
using System.IO;
using System.Windows.Forms;

namespace PulseLauncher;

public class GameEditorDialog : Form
{
	private readonly GameEntry editing;

	private TextBox nameBox;

	private TextBox pathBox;

	private TextBox argsBox;

	private Label statusLabel;

	public GameEntry Result;

	public GameEditorDialog(GameEntry entry)
	{
		editing = entry;
		base.FormBorderStyle = FormBorderStyle.None;
		base.StartPosition = FormStartPosition.CenterParent;
		base.ShowInTaskbar = false;
		BackColor = Theme.Panel;
		base.ClientSize = new Size(560, 412);
		base.AllowDrop = true;
		base.KeyPreview = true;
		DoubleBuffered = true;
		SetStyle(ControlStyles.ResizeRedraw | ControlStyles.AllPaintingInWmPaint | ControlStyles.OptimizedDoubleBuffer, value: true);
		BuildUi();
		LoadValues();
	}

	private void BuildUi()
	{
		Panel panel = new Panel();
		panel.Dock = DockStyle.Top;
		panel.Height = 52;
		panel.BackColor = Theme.Panel2;
		panel.MouseDown += delegate
		{
			Win32.DragWindow(this);
		};
		base.Controls.Add(panel);
		Label label = new Label();
		label.Text = ((editing == null) ? "ADD GAME" : "EDIT GAME");
		label.Font = Theme.Display(11.5f);
		label.ForeColor = Theme.Text;
		label.AutoSize = true;
		label.Location = new Point(22, 16);
		label.MouseDown += delegate
		{
			Win32.DragWindow(this);
		};
		panel.Controls.Add(label);
		WindowButton windowButton = new WindowButton();
		windowButton.Kind = "close";
		windowButton.AccessibleName = "Close dialog";
		windowButton.Danger = true;
		windowButton.Size = new Size(30, 30);
		windowButton.Location = new Point(panel.Width - 42, 11);
		windowButton.Anchor = AnchorStyles.Top | AnchorStyles.Right;
		windowButton.Click += delegate
		{
			base.DialogResult = DialogResult.Cancel;
			Close();
		};
		panel.Controls.Add(windowButton);
		AddFieldLabel("GAME NAME", 24, 74);
		nameBox = MakeTextBox(24, 96, 512);
		base.Controls.Add(nameBox);
		AddFieldLabel("EXECUTABLE OR SHORTCUT", 24, 142);
		pathBox = MakeTextBox(24, 164, 398);
		base.Controls.Add(pathBox);
		GlowButton glowButton = new GlowButton();
		glowButton.Text = "BROWSE";
		glowButton.AccentColor = Theme.Cyan;
		glowButton.Filled = false;
		glowButton.Size = new Size(100, 32);
		glowButton.Location = new Point(436, 163);
		glowButton.Click += delegate
		{
			BrowseForProgram();
		};
		base.Controls.Add(glowButton);
		AddFieldLabel("LAUNCH ARGUMENTS (OPTIONAL)", 24, 210);
		argsBox = MakeTextBox(24, 232, 512);
		base.Controls.Add(argsBox);
		Label label2 = new Label();
		label2.Text = "Supported: .exe, .lnk, .bat, .cmd";
		label2.Font = Theme.Body(8.2f);
		label2.ForeColor = Theme.Muted;
		label2.AutoSize = true;
		label2.Location = new Point(24, 272);
		base.Controls.Add(label2);
		statusLabel = new Label();
		statusLabel.Font = Theme.Body(8.4f, FontStyle.Bold);
		statusLabel.ForeColor = Theme.Muted;
		statusLabel.AutoEllipsis = true;
		statusLabel.Location = new Point(24, 296);
		statusLabel.Size = new Size(512, 22);
		base.Controls.Add(statusLabel);
		nameBox.TextChanged += delegate { UpdateStatus(); };
		pathBox.TextChanged += delegate { UpdateStatus(); };
		base.DragEnter += delegate(object sender, DragEventArgs e)
		{
			e.Effect = GetDroppedProgram(e) != null ? DragDropEffects.Copy : DragDropEffects.None;
		};
		base.DragDrop += delegate(object sender, DragEventArgs e)
		{
			string dropped = GetDroppedProgram(e);
			if (dropped != null)
			{
				pathBox.Text = dropped;
				if (nameBox.Text.Trim().Length == 0)
				{
					nameBox.Text = Path.GetFileNameWithoutExtension(dropped);
				}
			}
		};
		GlowButton glowButton2 = new GlowButton();
		glowButton2.Text = "CANCEL";
		glowButton2.AccentColor = Theme.Muted;
		glowButton2.Filled = false;
		glowButton2.Size = new Size(104, 38);
		glowButton2.Location = new Point(320, 342);
		glowButton2.Click += delegate
		{
			base.DialogResult = DialogResult.Cancel;
			Close();
		};
		base.Controls.Add(glowButton2);
		GlowButton glowButton3 = new GlowButton();
		glowButton3.Text = "SAVE GAME";
		glowButton3.AccentColor = Theme.Pink;
		glowButton3.Filled = true;
		glowButton3.Size = new Size(112, 38);
		glowButton3.Location = new Point(434, 342);
		glowButton3.Click += delegate
		{
			SaveGame();
		};
		base.Controls.Add(glowButton3);
	}

	private void AddFieldLabel(string text, int x, int y)
	{
		Label label = new Label();
		label.Text = text;
		label.Font = Theme.Body(7.8f, FontStyle.Bold);
		label.ForeColor = Theme.Muted;
		label.AutoSize = true;
		label.Location = new Point(x, y);
		base.Controls.Add(label);
	}

	private TextBox MakeTextBox(int x, int y, int width)
	{
		TextBox textBox = new TextBox();
		textBox.Location = new Point(x, y);
		textBox.Width = width;
		textBox.Font = Theme.Body(10f);
		textBox.BackColor = Theme.Bg;
		textBox.ForeColor = Theme.Text;
		textBox.BorderStyle = BorderStyle.FixedSingle;
		return textBox;
	}

	private void LoadValues()
	{
		UpdateStatus();
		if (editing != null)
		{
			nameBox.Text = editing.Name;
			pathBox.Text = editing.FilePath;
			argsBox.Text = editing.Arguments;
		}
		UpdateStatus();
	}

	private static bool IsSupportedProgram(string path)
	{
		string ext = Path.GetExtension(path ?? "").ToLowerInvariant();
		return ext == ".exe" || ext == ".lnk" || ext == ".bat" || ext == ".cmd";
	}

	private static string GetDroppedProgram(DragEventArgs e)
	{
		try
		{
			if (!e.Data.GetDataPresent(DataFormats.FileDrop))
			{
				return null;
			}
			string[] files = e.Data.GetData(DataFormats.FileDrop) as string[];
			if (files != null)
			{
				foreach (string file in files)
				{
					if (File.Exists(file) && IsSupportedProgram(file))
					{
						return file;
					}
				}
			}
		}
		catch
		{
		}
		return null;
	}

	private void UpdateStatus()
	{
		if (statusLabel == null || nameBox == null || pathBox == null)
		{
			return;
		}
		string path = pathBox.Text.Trim().Trim('"');
		if (path.Length == 0)
		{
			statusLabel.Text = "Tip: you can drag an .exe, .lnk, .bat or .cmd file into this window.";
			statusLabel.ForeColor = Theme.Muted;
		}
		else if (!File.Exists(path))
		{
			statusLabel.Text = "That file was not found.";
			statusLabel.ForeColor = Theme.Red;
		}
		else if (!IsSupportedProgram(path))
		{
			statusLabel.Text = "Unsupported file type — choose .exe, .lnk, .bat or .cmd.";
			statusLabel.ForeColor = Theme.Red;
		}
		else if (nameBox.Text.Trim().Length == 0)
		{
			statusLabel.Text = "Ready — just give it a name.";
			statusLabel.ForeColor = Theme.Gold;
		}
		else
		{
			statusLabel.Text = "Ready to save.";
			statusLabel.ForeColor = Theme.Cyan;
		}
	}

	private void BrowseForProgram()
	{
		using OpenFileDialog openFileDialog = new OpenFileDialog();
		openFileDialog.Title = "Choose a Windows program";
		openFileDialog.Filter = "Windows programs|*.exe;*.lnk;*.bat;*.cmd|Executables (*.exe)|*.exe|Shortcuts (*.lnk)|*.lnk|Scripts (*.bat;*.cmd)|*.bat;*.cmd|All files (*.*)|*.*";
		openFileDialog.CheckFileExists = true;
		openFileDialog.Multiselect = false;
		string text = pathBox.Text.Trim().Trim('"');
		if (text.Length > 0 && File.Exists(text))
		{
			openFileDialog.InitialDirectory = Path.GetDirectoryName(text);
		}
		else
		{
			openFileDialog.InitialDirectory = Environment.GetFolderPath(Environment.SpecialFolder.ProgramFiles);
		}
		if (openFileDialog.ShowDialog(this) == DialogResult.OK)
		{
			pathBox.Text = openFileDialog.FileName;
			if (nameBox.Text.Trim().Length == 0)
			{
				nameBox.Text = Path.GetFileNameWithoutExtension(openFileDialog.FileName);
			}
		}
	}

	private void SaveGame()
	{
		string text = nameBox.Text.Trim();
		string text2 = pathBox.Text.Trim().Trim('"');
		if (text.Length == 0)
		{
			MessageBox.Show(this, "Give the game a name.", "PULSE", MessageBoxButtons.OK, MessageBoxIcon.Exclamation);
			nameBox.Focus();
			return;
		}
		if (!File.Exists(text2))
		{
			MessageBox.Show(this, "Choose an existing Windows executable or shortcut.", "PULSE", MessageBoxButtons.OK, MessageBoxIcon.Exclamation);
			pathBox.Focus();
			return;
		}
		string text3 = Path.GetExtension(text2).ToLowerInvariant();
		if (text3 != ".exe" && text3 != ".lnk" && text3 != ".bat" && text3 != ".cmd")
		{
			MessageBox.Show(this, "PULSE launches Windows programs, shortcuts, and scripts only.\n\nChoose a .exe, .lnk, .bat, or .cmd file.", "PULSE", MessageBoxButtons.OK, MessageBoxIcon.Exclamation);
			return;
		}
		GameEntry gameEntry = editing;
		if (gameEntry == null)
		{
			gameEntry = new GameEntry();
		}
		gameEntry.Name = text;
		gameEntry.FilePath = text2;
		gameEntry.Arguments = argsBox.Text.Trim();
		Result = gameEntry;
		base.DialogResult = DialogResult.OK;
		Close();
	}

	protected override void OnPaint(PaintEventArgs e)
	{
		base.OnPaint(e);
		using Pen pen = new Pen(Theme.Border, 1f);
		e.Graphics.DrawRectangle(pen, 0, 0, base.Width - 1, base.Height - 1);
	}

	protected override void OnKeyDown(KeyEventArgs e)
	{
		if (e.KeyCode == Keys.Escape)
		{
			base.DialogResult = DialogResult.Cancel;
			Close();
			e.Handled = true;
		}
		else if (e.KeyCode == Keys.Return)
		{
			SaveGame();
			e.Handled = true;
			e.SuppressKeyPress = true;
		}
		base.OnKeyDown(e);
	}
}
