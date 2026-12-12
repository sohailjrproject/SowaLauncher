using System;

namespace PulseLauncher;

[Serializable]
public class LowEndState
{
	public string Folder = "";

	public int Tier = -1;

	public bool CloseAfterLaunch = true;

	public bool BoostPriority = true;

	public string BackupOptions = "";

	public string BackupSettings = "";
}
