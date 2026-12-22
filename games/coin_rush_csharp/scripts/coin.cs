public class Coin : Script
{
    public float turnSpeed = 120; // degrees per second

    bool taken;

    public override void Start() => Game.CoinsLeft++;

    public override void Update(float dt) => Entity.Turn(new Vector(0, 0, turnSpeed * dt));

    public override void OnTouch(Entity other)
    {
        // The chaser rolls through coins without taking them.
        if (taken || other.Script<Player>() == null)
            return;
        taken = true;
        Game.CoinsLeft--;
        Audio.Play("coin", variation: 0.05f);
        other.PlayOver("Cheer");
        Particles.Play("sparks", Entity.Position);
        Entity.Destroy();
        if (Game.CoinsLeft == 0)
            Find("Camera").Script<Follow>().Celebrate();
    }
}
