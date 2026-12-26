// Gets on the animal that stands close, and off again. What another script sets as
// the velocity then moves the animal. Animals need a Mount.
public class Rider : Script
{
    public string animal = "Horse";
    public float reach = 3; // meters

    Entity Nearest()
    {
        Entity nearest = null;
        var closest = reach;
        foreach (var other in FindAll(animal))
        {
            var far = (other.Position - Entity.Position).Length;
            if (far < closest)
                (nearest, closest) = (other, far);
        }
        return nearest;
    }

    public override void Update(float dt)
    {
        if (!Controls.Ride())
            return;
        if (Entity.Riding != null)
        {
            Entity.GetOff();
            return;
        }
        var nearest = Nearest();
        if (nearest != null)
            Entity.Ride(nearest);
    }
}
