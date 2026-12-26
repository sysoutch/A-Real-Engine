// Something the player collects by touching it.
public class Pickup : Script
{
    public float turnSpeed = 120; // degrees per second
    public string sound = "coin";

    bool taken;

    public override void Update(float dt) => Entity.Turn(new Vector(0, turnSpeed * dt, 0));

    public override void OnTouch(Entity other)
    {
        if (taken || other.Name != "Player")
            return;
        taken = true;
        Audio.Play(sound, variation: 0.05f);
        Particles.Play("glitter", Entity.WorldPosition);
        Entity.Destroy();
    }
}
