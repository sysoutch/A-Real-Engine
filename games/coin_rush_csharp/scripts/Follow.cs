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
        if (!Game.Started)
        {
            // Behind the first menu, it flies around the island.
            var angle = MathF.Sin((float)Time.Now() * 0.12f) * 0.9f;
            Entity.Position = new Vector(MathF.Sin(angle) * 17, 8.5f, MathF.Cos(angle) * 17);
            Entity.LookAt(new Vector(0, -1, 0));
            return;
        }
        var part = 1 - MathF.Exp(-dt / softness);
        Entity.Position = Entity.Position.Lerp(player.Position + offset, part);
        Entity.LookAt(player.Position);
    }

    // All coins are collected: a party, then the menu.
    public void Celebrate() => Run(Party());

    IEnumerator Party()
    {
        var middle = Find("Player").Position;
        for (var i = 0; i < 6; i++)
        {
            var random = Random.Shared;
            var place = middle + new Vector(random.Next(-5, 6), random.Next(-1, 2), random.Next(-6, 2));
            Particles.Play("confetti", place);
            Audio.Play("coin", pitch: 0.8f, variation: 0.3f);
            yield return 0.35f;
        }
        Find("Interface").Script<Interface>().Win();
    }
}
