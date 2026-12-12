using System.Drawing;
using System.Windows.Forms;

namespace PulseLauncher;

public class DarkColorTable : ProfessionalColorTable
{
	public override Color ToolStripDropDownBackground => Theme.Panel;

	public override Color MenuBorder => Theme.Border;

	public override Color MenuItemBorder => Theme.Pink;

	public override Color MenuItemSelected => Theme.Panel2;

	public override Color MenuItemSelectedGradientBegin => Theme.Panel2;

	public override Color MenuItemSelectedGradientEnd => Theme.Panel2;

	public override Color ImageMarginGradientBegin => Theme.Panel;

	public override Color ImageMarginGradientMiddle => Theme.Panel;

	public override Color ImageMarginGradientEnd => Theme.Panel;

	public override Color SeparatorDark => Theme.Border;

	public override Color SeparatorLight => Theme.Border;
}
