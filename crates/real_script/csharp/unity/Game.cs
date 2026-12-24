// Time, messages, the window, saved values and scenes.
using System;
using System.Collections.Generic;
using System.Globalization;
using System.Linq;
using RealEngine;
using RealEngine.Internal;
using Clock = RealEngine.Time;

namespace UnityEngine
{
    public static class Time
    {
        internal const float Step = 1 / 60f;

        /// <summary>Seconds since the last frame, and in FixedUpdate the length of a step.</summary>
        public static float deltaTime => Host.Now.InFixed ? Step : Clock.Delta();
        /// <summary>Physics always goes 60 steps a second.</summary>
        public static float fixedDeltaTime { get => Step; [Obsolete("The engine always makes 60 steps of physics a second.", true)] set { } }
        public static float time => (float)Clock.Now();
        public static double timeAsDouble => Clock.Now();
        public static float fixedTime => time;
        public static float timeSinceLevelLoad => time - Host.Now.SceneStart;
        /// <summary>Goes on while the game is paused with timeScale = 0.</summary>
        public static float unscaledDeltaTime => Host.Now.RealDelta;
        public static float unscaledTime => Host.Now.RealTime;
        public static float realtimeSinceStartup => Host.Now.RealTime;
        public static float smoothDeltaTime => deltaTime;
        public static float maximumDeltaTime { get => 1 / 3f; set { } }
        public static int frameCount => Host.Now.Frames;
        public static bool inFixedTimeStep => Host.Now.InFixed;
        public static float timeScale
        {
            get => Host.Now.Speed;
            set => Clock.SetSpeed(Host.Now.Speed = MathF.Max(value, 0));
        }
    }

    public enum LogType { Error, Assert, Warning, Log, Exception }

    public static class Debug
    {
        public static bool isDebugBuild => true;

        static string Text(object message) => message switch
        {
            null => "Null",
            IFormattable some => some.ToString(null, CultureInfo.InvariantCulture),
            _ => message.ToString(),
        };

        public static void Log(object message) => Host.Log(Text(message));
        public static void Log(object message, Object context) => Log(message);
        public static void LogFormat(string format, params object[] args) => Log(string.Format(CultureInfo.InvariantCulture, format, args));
        public static void LogWarning(object message) => Host.Log("Warning: " + Text(message));
        public static void LogWarning(object message, Object context) => LogWarning(message);
        public static void LogWarningFormat(string format, params object[] args) => LogWarning(string.Format(CultureInfo.InvariantCulture, format, args));
        public static void LogError(object message) => Host.Now.LogError(Text(message));
        public static void LogError(object message, Object context) => LogError(message);
        public static void LogErrorFormat(string format, params object[] args) => LogError(string.Format(CultureInfo.InvariantCulture, format, args));
        public static void LogException(Exception exception, Object context = null) => LogError($"{exception.GetType().Name}: {exception.Message}");
        public static void Assert(bool condition, object message = null, Object context = null)
        {
            if (!condition)
                LogError(message ?? "Assertion failed");
        }
        public static void LogAssertion(object message) => LogError(message);

        // Lines for the editor's own view, which this engine does not have.
        // They are allowed, since a game looks the same without them.
        public static void DrawLine(Vector3 start, Vector3 end, Color color = default, float duration = 0, bool depthTest = true) { }
        public static void DrawRay(Vector3 start, Vector3 dir, Color color = default, float duration = 0, bool depthTest = true) { }
        /// <summary>Does nothing: the game does not stop.</summary>
        public static void Break() { }
    }

    /// <summary>Nothing is drawn: the engine's editor has no such lines. Scripts can keep their OnDrawGizmos.</summary>
    public static class Gizmos
    {
        public static Color color { get; set; }
        public static void DrawLine(Vector3 from, Vector3 to) { }
        public static void DrawRay(Vector3 from, Vector3 direction) { }
        public static void DrawRay(Ray ray) { }
        public static void DrawSphere(Vector3 center, float radius) { }
        public static void DrawWireSphere(Vector3 center, float radius) { }
        public static void DrawCube(Vector3 center, Vector3 size) { }
        public static void DrawWireCube(Vector3 center, Vector3 size) { }
        public static void DrawIcon(Vector3 center, string name, bool allowScaling = true) { }
    }

    public enum RuntimePlatform
    {
        OSXEditor = 0, OSXPlayer = 1, WindowsPlayer = 2, WindowsEditor = 7, IPhonePlayer = 8, Android = 11,
        LinuxPlayer = 13, LinuxEditor = 16, WebGLPlayer = 17,
    }

    public static class Application
    {
        public static void Quit(int exitCode = 0) => Engine.Quit();
        public static bool isPlaying => true;
        public static bool isEditor => false;
        public static bool isFocused => true;
        public static bool isMobilePlatform => Engine.Platform() is "android" or "ios";
        public static RuntimePlatform platform => Engine.Platform() switch
        {
            "windows" => RuntimePlatform.WindowsPlayer,
            "macos" => RuntimePlatform.OSXPlayer,
            "android" => RuntimePlatform.Android,
            "ios" => RuntimePlatform.IPhonePlayer,
            "web" => RuntimePlatform.WebGLPlayer,
            _ => RuntimePlatform.LinuxPlayer,
        };
        /// <summary>The picture is as fast as the screen, so this changes nothing.</summary>
        public static int targetFrameRate { get; set; } = -1;
        public static bool runInBackground { get; set; } = true;
        [Obsolete("Keep values with PlayerPrefs or RealEngine.Save.Write.", true)] public static string persistentDataPath => "";
        [Obsolete("Files of the project belong to its folders, and the engine loads them by name.", true)] public static string dataPath => "";
        [Obsolete("Files of the project belong to its folders, and the engine loads them by name.", true)] public static string streamingAssetsPath => "";
        [Obsolete("Games cannot open web pages.", true)] public static void OpenURL(string url) { }
        [Obsolete("Use SceneManager.LoadScene from UnityEngine.SceneManagement.", true)] public static void LoadLevel(string name) { }
        [Obsolete("Write your own number into a script.", true)] public static string version => "";
    }

    public static class Screen
    {
        static Vector Pixels => RealEngine.Camera.Pixels();
        public static int width => (int)Pixels.X;
        public static int height => (int)Pixels.Y;
        public static float dpi => 96;
        [Obsolete("The project's settings and the player decide about the window.", true)] public static bool fullScreen { get; set; }
        [Obsolete("The project's settings and the player decide about the window.", true)] public static void SetResolution(int width, int height, bool fullscreen) { }
        public static int sleepTimeout { get; set; }
    }

    public static class QualitySettings
    {
        static readonly string[] levels = ["lowest", "low", "medium", "high", "ultra"];
        public static string[] names => [.. levels];
        public static int GetQualityLevel() => Array.IndexOf(levels, Quality.Get());
        public static void SetQualityLevel(int index, bool applyExpensiveChanges = true) => Quality.Set(levels[Math.Clamp(index, 0, 4)]);
        /// <summary>The picture is as fast as the screen, so this changes nothing.</summary>
        public static int vSyncCount { get; set; } = 1;
    }

    /// <summary>Values that are still there the next time the game is played.</summary>
    public static class PlayerPrefs
    {
        // One table for all, since the engine allows few letters in the names
        // of what it keeps.
        const string Place = "player-prefs";

        static Dictionary<string, Data> All => Host.Now.Prefs ??=
            RealEngine.Save.Read(Place) is { Kind: Data.Kinds.Map } kept ? kept.Map : [];

        static void Set(string key, Data value)
        {
            All[key] = value;
            Host.Now.PrefsChanged = true;
        }

        public static void SetInt(string key, int value) => Set(key, value);
        public static void SetFloat(string key, float value) => Set(key, value);
        public static void SetString(string key, string value) => Set(key, value ?? "");
        public static int GetInt(string key, int defaultValue = 0) =>
            All.TryGetValue(key, out var value) && value.Kind == Data.Kinds.Number ? (int)value.Double : defaultValue;
        public static float GetFloat(string key, float defaultValue = 0) =>
            All.TryGetValue(key, out var value) && value.Kind == Data.Kinds.Number ? value.Number : defaultValue;
        public static string GetString(string key, string defaultValue = "") =>
            All.TryGetValue(key, out var value) && value.Kind == Data.Kinds.Text ? value.Text : defaultValue;
        public static bool HasKey(string key) => All.ContainsKey(key);
        public static void DeleteKey(string key) => Host.Now.PrefsChanged |= All.Remove(key);
        public static void DeleteAll()
        {
            All.Clear();
            Host.Now.PrefsChanged = true;
        }

        /// <summary>Happens at the end of each frame by itself, too.</summary>
        public static void Save()
        {
            if (Host.Now.PrefsChanged)
                RealEngine.Save.Write(Place, All.Count == 0 ? default(Data) : new Dictionary<string, Data>(All));
            Host.Now.PrefsChanged = false;
        }
    }

    public static class Resources
    {
        /// <summary>A prefab, a sound, a sprite or a material by its name, from any folder.</summary>
        public static T Load<T>(string path) where T : Object => (T)References.Named(path, typeof(T), null);
        public static Object Load(string path) => Load<GameObject>(path);
        [Obsolete("Give a script a field with a list, and write the names into it in the inspector.", true)]
        public static T[] LoadAll<T>(string path) where T : Object => null;
    }

    /// <summary>Text with fields to objects and back.</summary>
    public static class JsonUtility
    {
        static readonly System.Text.Json.JsonSerializerOptions plain = new() { IncludeFields = true };
        static readonly System.Text.Json.JsonSerializerOptions pretty = new() { IncludeFields = true, WriteIndented = true };
        public static string ToJson(object obj, bool prettyPrint = false) =>
            System.Text.Json.JsonSerializer.Serialize(obj, obj?.GetType() ?? typeof(object), prettyPrint ? pretty : plain);
        public static T FromJson<T>(string json) => System.Text.Json.JsonSerializer.Deserialize<T>(json, plain);
    }
}

namespace UnityEngine.SceneManagement
{
    public enum LoadSceneMode { Single, Additive }

    /// <summary>A scene of the project.</summary>
    public struct Scene
    {
        internal string Path;
        /// <summary>"Level 1" for "scenes/Level 1.scene.ron".</summary>
        public readonly string name => System.IO.Path.GetFileName(Path ?? "").Split('.')[0];
        public readonly string path => Path;
        public readonly bool isLoaded => Path != null;
        public readonly bool IsValid() => Path != null;
        /// <summary>Scenes have no numbers here, so the current one is always 0. LoadScene(0) starts it again.</summary>
        public readonly int buildIndex => 0;
        public static bool operator ==(Scene a, Scene b) => a.Path == b.Path;
        public static bool operator !=(Scene a, Scene b) => !(a == b);
        public override readonly bool Equals(object other) => other is Scene scene && this == scene;
        public override readonly int GetHashCode() => Path?.GetHashCode() ?? 0;
    }

    public static class SceneManager
    {
        const string NoNumbers = "scenes have no numbers here. Load them by name: SceneManager.LoadScene(\"Level 2\")";

        public static Scene GetActiveScene() => new() { Path = RealEngine.Scene.Name() };
        public static void LoadScene(string sceneName, LoadSceneMode mode = LoadSceneMode.Single)
        {
            if (mode == LoadSceneMode.Additive)
                throw new ScriptException("only one scene is shown at a time. Make the other one a prefab, and add it with Instantiate");
            RealEngine.Scene.Load(sceneName);
        }
        /// <summary>Only for <c>LoadScene(SceneManager.GetActiveScene().buildIndex)</c>, which starts the scene again.</summary>
        public static void LoadScene(int sceneBuildIndex, LoadSceneMode mode = LoadSceneMode.Single)
        {
            if (sceneBuildIndex != 0)
                throw new ScriptException(NoNumbers);
            RealEngine.Scene.Restart();
        }
        public static AsyncOperation LoadSceneAsync(string sceneName, LoadSceneMode mode = LoadSceneMode.Single)
        {
            LoadScene(sceneName, mode);
            return new AsyncOperation { Done = () => Loading.IsReady(sceneName), Part = () => Loading.Progress(sceneName) };
        }
        public static AsyncOperation LoadSceneAsync(int sceneBuildIndex, LoadSceneMode mode = LoadSceneMode.Single)
        {
            LoadScene(sceneBuildIndex, mode);
            return new AsyncOperation();
        }
        [Obsolete("Scenes have no numbers here. Load them by name: SceneManager.LoadScene(\"Level 2\").", true)] public static int sceneCountInBuildSettings => 0;
        [Obsolete("Start is called when a scene was loaded. Use it, or Awake, in a script of that scene.", true)] public static event Action<Scene, LoadSceneMode> sceneLoaded { add { } remove { } }
    }
}
