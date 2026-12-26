// Shows its text while the player stands close. Needs a Collider that is a
// sensor, as large as "close" should be.
public class Sign : Script
{
    public string text = "Hello!";

    public override void OnTouch(Entity other)
    {
        if (other.Name != "Player")
            return;
        var message = Find("Message");
        message.Text = text;
        message.Visible = true;
    }

    public override void OnLeave(Entity other)
    {
        if (other.Name == "Player")
            Find("Message").Visible = false;
    }
}
