// Buttons on the screen for phones and tablets. Belongs to the object that the
// buttons are inside of, and tells Controls.cs which of them are held.
public class Touch : Script
{
    public bool onlyOnPhones = true; // hide the buttons until a finger is used

    public override void Update(float dt)
    {
        var fingers = Input.Touch();
        Entity.Visible = fingers || !onlyOnPhones;
        // The list of keys helps nobody who has none.
        var help = Find("Help");
        if (help != null)
            help.Visible = !fingers;
        foreach (var button in Entity.Children)
            // Nothing at all for a button that is hidden.
            Controls.SetButton(button.Name, Entity.Visible && button.Visible ? button.Held : null);
    }
}
