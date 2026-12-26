// Flies until it touches something. Objects with the right name are removed.
public class Bullet : Script
{
    public string hits = "Target";
    public float life = 2; // seconds

    public override void Start() => After(life, () => Entity.Destroy());

    public override void OnTouch(Entity other)
    {
        if (other.Name == "Player" || other.Name == Entity.Name)
            return;
        if (other.Name == hits)
        {
            Particles.Play("explosion", other.WorldPosition, scale: 0.5f);
            Audio.Play("explosion", variation: 0.2f);
            other.Destroy();
        }
        Entity.Destroy();
    }
}
