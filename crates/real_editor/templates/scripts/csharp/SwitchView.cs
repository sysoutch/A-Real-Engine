// Changes between the two camera scripts of this object with a key or a button.
// At the start, one of them has to be active and the other one not.
public class SwitchView : Script
{
    public string key = "v";

    public override void Update(float dt)
    {
        if (!Controls.ChangeView(key))
            return;
        foreach (var view in Entity.Scripts<View>())
            view.active = !view.active;
        // A view that turns with the mouse catches it again by itself.
        Input.LockMouse(false);
    }
}
