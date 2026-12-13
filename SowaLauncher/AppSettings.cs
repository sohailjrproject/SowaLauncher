using System;
using System.IO;
using System.Xml.Serialization;

namespace SowaLauncher;

// Persisted UI settings (Settings page). Stored next to library.xml /
// profile.txt in %AppData%\SowaLauncher, same pattern as the rest of the app.
[Serializable]
public class AppSettings
{
	public string AccentHex = "#7C5CFF";
	public string ThemePreset = "Nebula Purple";
	public bool ShowFriendsRail = true;
	public bool ShowDownloadBar = true;
	public bool ShowHeroBanner = true;
	public bool ShowPlaytimeBadges = true;
	public bool AutoUpdates = true;
	public int GridColumns = 0; // 0 = auto-fit, otherwise 3 / 4 / 5
	public bool SidebarCompact = false;

	private static string FilePath
	{
		get
		{
			return Path.Combine(
				Environment.GetFolderPath(Environment.SpecialFolder.ApplicationData),
				"SowaLauncher", "ui-settings.xml");
		}
	}

	public static AppSettings Load()
	{
		try
		{
			if (File.Exists(FilePath))
			{
				XmlSerializer serializer = new XmlSerializer(typeof(AppSettings));
				using (FileStream stream = File.OpenRead(FilePath))
				{
					AppSettings loaded = serializer.Deserialize(stream) as AppSettings;
					if (loaded != null)
					{
						if (string.IsNullOrEmpty(loaded.AccentHex)) loaded.AccentHex = "#7C5CFF";
						if (string.IsNullOrEmpty(loaded.ThemePreset)) loaded.ThemePreset = "Nebula Purple";
						if (loaded.GridColumns < 0 || loaded.GridColumns > 6) loaded.GridColumns = 0;
						return loaded;
					}
				}
			}
		}
		catch { }
		return new AppSettings();
	}

	public void Save()
	{
		try
		{
			Directory.CreateDirectory(Path.GetDirectoryName(FilePath));
			string temp = FilePath + ".tmp";
			XmlSerializer serializer = new XmlSerializer(typeof(AppSettings));
			using (FileStream stream = new FileStream(temp, FileMode.Create, FileAccess.Write, FileShare.None))
			{
				serializer.Serialize(stream, this);
				stream.Flush(flushToDisk: true);
			}
			if (File.Exists(FilePath)) File.Replace(temp, FilePath, null);
			else File.Move(temp, FilePath);
		}
		catch { }
	}
}
