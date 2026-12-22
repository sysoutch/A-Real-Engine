// The camera.
public class Follow : Script
{
    public Vector offset = new(0, 8, 9);
    public float softness = 0.15f; // seconds to catch up

    public override void Update(float dt)
    {
        var player = Find("Player");
        if (player == null)
            return;
        var part = 1 - MathF.Exp(-dt / softness);
        Entity.Position = Entity.Position.Lerp(player.Position + offset, part);
        Entity.LookAt(player.Position);
    }

    // All coins are collected: fireworks, then the menu.
    public void Celebrate() => Run(Fireworks());

    IEnumerator Fireworks()
    {
        for (var i = 0; i < 6; i++)
        {
            var random = Random.Shared;
            var place = new Vector(random.Next(-6, 7), random.Next(3, 7), random.Next(-6, 3));
            Particles.Play("explosion", place);
            Audio.Play("explosion", position: place, variation: 0.3f);
            yield return 0.4f;
        }
        Find("Interface").Script<Interface>().Win();
    }
}
