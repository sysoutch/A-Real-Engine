// What all scripts of the game share.
public static class Game
{
    public static int CoinsLeft;
    public static bool Started; // the first menu was left
    public static bool Playing; // no menu is open, and not all coins are collected
    public static float Volume = 1;
    public static float? Best; // seconds of the fastest round
}
