// Where the player points: at the middle of the screen while the mouse turns
// the camera, and at the mouse otherwise.
public static class Aim
{
    public static bool Looks()
    {
        var camera = Find("Camera");
        return camera != null && camera.Scripts<View>().Any(view => view.active && view.Looks);
    }

    public static Ray Ray()
    {
        if (!Looks())
            return Camera.Ray();
        var camera = Find("Camera");
        return new Ray(camera.WorldPosition, camera.Forward);
    }

    // The place on the ground that the player points at. `height` is how high the
    // ground is.
    public static Vector OnGround(float height)
    {
        var (origin, direction) = Ray();
        if (MathF.Abs(direction.Y) < 0.001f)
            return origin + direction * 100;
        return origin + direction * ((height - origin.Y) / direction.Y);
    }
}
