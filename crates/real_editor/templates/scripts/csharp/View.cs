// What all camera scripts have in common, so that other scripts can turn them
// on and off without knowing which one it is.
public abstract class View : Script
{
    public bool active = true;

    // Whether the mouse turns it. The player then aims at the middle of the screen.
    public virtual bool Looks => false;

    // Whether it looks out of the player's car.
    public virtual bool Inside => false;

    // The player got another car or plane. The eyes are where one looks out of it, seen
    // from its middle, and the distance is how far behind it one sees all of it.
    public virtual void Fit(Vector eyes, float distance) { }
}
