using System;

namespace PulseLauncher;

[Serializable]
public class GameEntry
{
	public string Id = Guid.NewGuid().ToString("N");

	public string Name = "";

	public string FilePath = "";

	public string Arguments = "";

	public string Kind = "";

	public string CoverPath = "";

	public string SourceId = "";

	public bool Favorite;

	public int PlayCount;

	public long LastPlayedTicks;

	public long AddedTicks = DateTime.Now.Ticks;
}
