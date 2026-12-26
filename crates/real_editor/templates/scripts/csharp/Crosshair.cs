// For what is only of use while the player turns the camera, such as the mark
// in the middle of the screen: shown then, and hidden otherwise.
public class Crosshair : Script
{
    public override void Update(float dt) => Entity.Visible = Aim.Looks();
}
