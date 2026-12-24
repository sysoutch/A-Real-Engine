// Pictures, sounds, animations and particles.
using System;
using System.Collections.Generic;
using System.Linq;
using RealEngine;
using RealEngine.Internal;
using View = RealEngine.Camera;

namespace UnityEngine;

// --------------------------------------------------------- files of a project

/// <summary>A file of the project, known by its name.</summary>
public abstract class Asset : Object
{
    internal string File;
    /// <summary>"jump" for "sounds/jump.ogg".</summary>
    public override string name { get => System.IO.Path.GetFileName(File ?? "").Split('.')[0]; set { } }
    internal override object Identity => (GetType(), File);
}
public sealed class AudioClip : Asset
{
    [Obsolete("The engine does not say how long a sound is. Ask AudioSource.isPlaying.", true)] public float length => 0;
}
public sealed class Sprite : Asset;
public class Texture : Asset;
public sealed class Texture2D : Texture;
public sealed class Material : Asset
{
    const string Help = "Materials are files that all objects with them share. Give the object another one with renderer.material = otherMaterial, where otherMaterial is a [SerializeField] Material. Materials with a shader file of their own have values: Entity.SetShader(\"tint\", \"#ff0000\").";
    [Obsolete(Help, true)] public Color color { get; set; }
    [Obsolete(Help, true)] public Texture mainTexture { get; set; }
    [Obsolete(Help, true)] public void SetColor(string name, Color value) { }
    [Obsolete(Help, true)] public void SetFloat(string name, float value) { }
    [Obsolete(Help, true)] public void SetTexture(string name, Texture value) { }
    [Obsolete(Help, true)] public void EnableKeyword(string keyword) { }
}
public sealed class Mesh : Asset
{
    const string Help = "Scripts cannot change models. For ground that is built while the game runs, see RealEngine.Terrain.";
    [Obsolete(Help, true)] public Vector3[] vertices { get; set; }
    [Obsolete(Help, true)] public int[] triangles { get; set; }
    [Obsolete(Help, true)] public void RecalculateNormals() { }
}
public sealed class RuntimeAnimatorController : Asset;
public sealed class AnimationClip : Asset;

// ------------------------------------------------------------------ renderers

public abstract class Renderer : Part
{
    static string NameOf(Asset file) => file ? file.File : throw new ScriptException("there is no such file. Write its name into the field in the inspector");
    internal T Get<T>(string field) where T : Asset, new() => Values[field] is { IsNil: false } name ? new T { File = name.Text } : null;
    internal void Set(string field, Asset file) => Change(new Dictionary<string, Data> { [field] = NameOf(file) });

    public Material material { get => Get<Material>("material"); set => Set("material", value); }
    public Material sharedMaterial { get => material; set => material = value; }
    /// <summary>The box that the object takes up, as large as its scale.</summary>
    public virtual Bounds bounds => new(transform.position, transform.lossyScale);

    const string Order = "Move the object along Z instead: what has a smaller z is drawn in front.";
    [Obsolete(Order, true)] public int sortingOrder { get; set; }
    [Obsolete(Order, true)] public string sortingLayerName { get; set; }
    [Obsolete("The engine does not tell what a camera sees. Compare the object's place with Camera.WorldToViewportPoint.", true)] public bool isVisible => true;
}
/// <summary>The engine's MeshRenderer, which also holds the model.</summary>
public sealed class MeshRenderer : Renderer;
[Obsolete("The engine's MeshRenderer holds both the model and the material. Use GetComponent<MeshRenderer>().", true)]
public sealed class MeshFilter : Component { public Mesh mesh, sharedMesh; }
[Obsolete("Animated models are drawn by an AnimationPlayer in this engine. Use GetComponentInChildren<Animator>() for their animations.", true)]
public sealed class SkinnedMeshRenderer : Component;

/// <summary>The engine's Sprite.</summary>
public sealed class SpriteRenderer : Renderer
{
    public Sprite sprite { get => Get<Sprite>("image"); set => Set("image", value); }
    public Color color { get => Color.FromEngine(Values["color"]); set => Change(new { color = value.ToEngine() }); }
    public bool flipX { get => Values["flip_x"].Bool; set => Change(new { flip_x = value }); }
    public bool flipY { get => Values["flip_y"].Bool; set => Change(new { flip_y = value }); }
    public Vector2 size { get => Values["size"].Vector.ToUnity(); set => Change(new { size = new Vector(value.x, value.y) }); }
    public override Bounds bounds => new(transform.position, Vector3.Scale(size, transform.lossyScale));
}

public enum LightType { Spot, Directional, Point }

/// <summary>The engine's PointLight, DirectionalLight or Light2d. Give new objects one of them with Entity.SetComponent.</summary>
public sealed class Light : Part
{
    public Color color { get => Color.FromEngine(Values["color"]); set => Change(new { color = value.ToEngine(false) }); }
    /// <summary>In the engine's own measure, which is not Unity's: compare with the number in the inspector.</summary>
    public float intensity { get => Values["intensity"].Number; set => Change(new { intensity = value }); }
    public float range { get => Key == "DirectionalLight" ? 0 : Values["range"].Number; set => Change(new { range = value }); }
    public LightType type => Key == "DirectionalLight" ? LightType.Directional : LightType.Point;
}

// --------------------------------------------------------------------- camera

public sealed class Camera : Part
{
    /// <summary>The camera that the game is seen through.</summary>
    public static Camera main => Parts.Everywhere(typeof(Camera)).OfType<Camera>().OrderBy(camera => camera.Values["order"].Number).FirstOrDefault();
    public static Camera[] allCameras => Parts.Everywhere(typeof(Camera)).OfType<Camera>().ToArray();

    Data View => Values["projection"];
    public bool orthographic => View["type"].Text == "Orthographic";
    /// <summary>In degrees, from top to bottom.</summary>
    public float fieldOfView
    {
        get => orthographic ? 60 : View["fov_y"].Number * Mathf.Rad2Deg;
        set => Change(new { projection = new { fov_y = value * Mathf.Deg2Rad } });
    }
    /// <summary>Half of the height that is seen in 2D.</summary>
    public float orthographicSize
    {
        get => orthographic ? View["height"].Number / 2 : 5;
        set => Change(new { projection = new { height = value * 2 } });
    }
    public float nearClipPlane { get => View["near"].Number; set => Change(new { projection = new { near = value } }); }
    public float farClipPlane { get => View["far"].Number; set => Change(new { projection = new { far = value } }); }
    public float depth { get => Values["order"].Number; set => Change(new { order = (int)value }); }
    public Color backgroundColor { get => Color.FromEngine(Values["clear"]); set => Change(new { clear = value.ToEngine() }); }
    public int pixelWidth => Screen.width;
    public int pixelHeight => Screen.height;
    public float aspect => Screen.width / (float)Math.Max(Screen.height, 1);

    /// <summary>From 0 to 1 over the screen, and in Z how far in front of the camera.</summary>
    public Vector3 WorldToViewportPoint(Vector3 place)
    {
        var way = Quaternion.Inverse(transform.rotation) * (place - transform.position);
        var half = Half(way.z);
        return new Vector3(way.x / (half * aspect) / 2 + 0.5f, way.y / half / 2 + 0.5f, way.z);
    }
    public Vector3 ViewportToWorldPoint(Vector3 place)
    {
        var half = Half(place.z);
        return transform.position + transform.rotation * new Vector3((place.x * 2 - 1) * half * aspect, (place.y * 2 - 1) * half, place.z);
    }
    float Half(float distance) => orthographic ? orthographicSize
        : MathF.Tan(fieldOfView * Mathf.Deg2Rad / 2) * (distance == 0 ? 1e-6f : distance);

    static Vector3 Pixels => new(Math.Max(Screen.width, 1), Math.Max(Screen.height, 1), 1);
    /// <summary>In pixels from the bottom left, such as <see cref="Input.mousePosition"/>.</summary>
    public Vector3 WorldToScreenPoint(Vector3 place) => Vector3.Scale(WorldToViewportPoint(place), Pixels);
    public Vector3 ScreenToWorldPoint(Vector3 place) => ViewportToWorldPoint(ScreenToViewportPoint(place));
    public Vector3 ScreenToViewportPoint(Vector3 place) => new(place.x / Pixels.x, place.y / Pixels.y, place.z);
    public Vector3 ViewportToScreenPoint(Vector3 place) => Vector3.Scale(place, Pixels);
    public Ray ScreenPointToRay(Vector3 place) => ViewportPointToRay(ScreenToViewportPoint(place));
    public Ray ViewportPointToRay(Vector3 place) => orthographic
        ? new Ray(ViewportToWorldPoint(new Vector3(place.x, place.y, 0)), transform.forward)
        : new Ray(transform.position, ViewportToWorldPoint(new Vector3(place.x, place.y, 1)) - transform.position);

    [Obsolete("Layers have no part in what a camera sees. Switch objects off with SetActive.", true)] public int cullingMask { get; set; }
    [Obsolete("Cameras draw to the screen only.", true)] public Texture targetTexture { get; set; }
}

// ---------------------------------------------------------------------- sound

public sealed class AudioListener : Part
{
    static float loudness = 1;
    public static float volume
    {
        get => loudness;
        set
        {
            loudness = value;
            foreach (var group in new[] { "music", "effects", "voice", "interface" })
                Audio.SetVolume(group, value);
        }
    }
    [Obsolete("Set AudioListener.volume to 0, or pause every AudioSource.", true)] public static bool pause { get; set; }
}

public sealed class AudioSource : Part
{
    AudioClip chosen;
    public AudioClip clip
    {
        get => chosen ?? (Values["sound"] is { IsNil: false } sound ? new AudioClip { File = sound.Text } : null);
        set
        {
            chosen = value;
            if (!value)
                return;
            // It waits for Play.
            var place = (Entity.Id, Key);
            if (Host.Now.Off.Remove(place, out var kept))
                Entity.SetComponent(Key, kept);
            Change(new { sound = value.File, paused = true });
        }
    }

    // A change of the whole component would start the sound again.
    void Tune(string name, float value)
    {
        if (!enabled)
            Change(new Dictionary<string, Data> { [name] = value });
        else
            Entity.Tune(name == "volume" ? value : null, name == "pitch" ? value : null, name == "pan" ? value : null);
    }
    public float volume { get => Values["volume"].Number; set => Tune("volume", value); }
    public float pitch { get => Values["pitch"].Number; set => Tune("pitch", value); }
    public float panStereo { get => Values["pan"].Number; set => Tune("pan", value); }
    public bool loop
    {
        get => Values["looping"].Bool;
        set
        {
            if (value != loop)
                Change(new { looping = value });
        }
    }
    [Obsolete("Set volume to 0.", true)] public bool mute { get; set; }
    /// <summary>In the engine, a source plays from the start unless it is paused in the inspector.</summary>
    public bool playOnAwake { get => !Values["paused"].Bool; set { if (!value) Stop(); } }
    /// <summary>0 for everywhere, 1 for a place in the world.</summary>
    public float spatialBlend
    {
        get => Values["falloff"].IsNil ? 0 : 1;
        set => Change(new { falloff = value > 0 ? new { } : null });
    }
    public bool isPlaying => enabled && Entity.Playing;

    public void Play()
    {
        if (!enabled)
            throw new ScriptException("this AudioSource has no clip. Set `clip` first, or choose a sound in the inspector");
        Entity.Tune(paused: false, restart: true);
    }
    public void PlayDelayed(float delay) => Host.Now.Later(delay, () => { if (this) Play(); });
    public void Pause() => Entity.Tune(paused: true);
    public void UnPause() => Entity.Tune(paused: false);
    public void Stop()
    {
        if (enabled)
            Entity.Tune(paused: true, restart: true);
    }
    /// <summary>A sound from the place of the object, on top of what it plays.</summary>
    public void PlayOneShot(AudioClip clip, float volumeScale = 1)
    {
        if (clip)
            Audio.Play(clip.File, volumeScale * volume, pitch, position: spatialBlend > 0 ? Entity.WorldPosition : null);
    }
    public static void PlayClipAtPoint(AudioClip clip, Vector3 position, float volume = 1)
    {
        if (clip)
            Audio.Play(clip.File, volume, position: position.ToEngine());
    }
    [Obsolete("The engine does not tell how far a sound is.", true)] public float time { get; set; }
}

// ------------------------------------------------------------------ particles

/// <summary>The engine's ParticleEmitter. What it looks like is chosen in the inspector.</summary>
public sealed class ParticleSystem : Part
{
    public void Play(bool withChildren = true) => Emit(true, withChildren);
    public void Stop(bool withChildren = true, ParticleSystemStopBehavior stopBehavior = ParticleSystemStopBehavior.StopEmitting) => Emit(false, withChildren);
    void Emit(bool on, bool withChildren)
    {
        foreach (var one in withChildren ? GetComponentsInChildren<ParticleSystem>() : [this])
            one.Entity.Emit(on);
    }
    const string Help = "Change the settings of the engine's ParticleEmitter instead: Entity.SetComponent(\"ParticleEmitter\", new { settings = new { rate = 50 } }).";
    [Obsolete(Help, true)] public object main => null;
    [Obsolete(Help, true)] public object emission => null;
    [Obsolete(Help, true)] public object shape => null;
    [Obsolete("Use Play. For a single cloud, set bursts in the inspector.", true)] public void Emit(int count) { }
    [Obsolete("Keep it in a field of your own when you call Play and Stop.", true)] public bool isPlaying => false;
}
public enum ParticleSystemStopBehavior { StopEmittingAndClear, StopEmitting }

// ----------------------------------------------------------------- animations

/// <summary>
/// The engine's AnimationStates, AnimationPlayer or SpriteAnimation, also when
/// it belongs to the model inside of the object. States, transitions and their
/// values are set up in the inspector.
/// </summary>
public sealed class Animator : Part
{
    static readonly Dictionary<int, string> names = [];
    /// <summary>A number for a name, for the functions that take numbers.</summary>
    public static int StringToHash(string name)
    {
        // The same in every run, since scripts keep it in constants.
        var hash = 17;
        foreach (var letter in name)
            hash = hash * 31 + letter;
        lock (names)
            names[hash] = name;
        return hash;
    }
    static string NameOf(int hash)
    {
        lock (names)
            return names.TryGetValue(hash, out var name) ? name : throw new ScriptException("use Animator.StringToHash to make this number");
    }

    void Give(string name, float value)
    {
        Entity.Animate(name, value);
        Host.Now.Animated[(Entity.Id, name)] = value;
    }
    float Given(string name) => Host.Now.Animated.GetValueOrDefault((Entity.Id, name));

    public void SetFloat(string name, float value) => Give(name, value);
    public void SetFloat(string name, float value, float dampTime, float deltaTime) =>
        Give(name, dampTime <= 0 ? value : Mathf.Lerp(Given(name), value, 1 - MathF.Exp(-deltaTime * 4 / dampTime)));
    public void SetInteger(string name, int value) => Give(name, value);
    public void SetBool(string name, bool value) => Give(name, value ? 1 : 0);
    public void SetTrigger(string name) => Entity.Trigger(name);
    /// <summary>A trigger lasts one frame here, so there is nothing to take back.</summary>
    public void ResetTrigger(string name) { }
    public float GetFloat(string name) => Given(name);
    public int GetInteger(string name) => (int)Given(name);
    public bool GetBool(string name) => Given(name) != 0;

    public void SetFloat(int id, float value) => SetFloat(NameOf(id), value);
    public void SetFloat(int id, float value, float dampTime, float deltaTime) => SetFloat(NameOf(id), value, dampTime, deltaTime);
    public void SetInteger(int id, int value) => SetInteger(NameOf(id), value);
    public void SetBool(int id, bool value) => SetBool(NameOf(id), value);
    public void SetTrigger(int id) => SetTrigger(NameOf(id));
    public void ResetTrigger(int id) { }
    public float GetFloat(int id) => Given(NameOf(id));
    public int GetInteger(int id) => (int)Given(NameOf(id));
    public bool GetBool(int id) => Given(NameOf(id)) != 0;

    /// <summary>Shows a state or an animation at once. "Base Layer.Run" is the same as "Run".</summary>
    public void Play(string stateName, int layer = -1, float normalizedTime = 0) => Entity.Play(Last(stateName), fade: 0);
    public void Play(int stateNameHash, int layer = -1, float normalizedTime = 0) => Play(NameOf(stateNameHash));
    public void CrossFade(string stateName, float fadeDuration, int layer = -1) => Entity.Play(Last(stateName), fade: fadeDuration);
    public void CrossFadeInFixedTime(string stateName, float fadeDuration, int layer = -1) => CrossFade(stateName, fadeDuration);
    static string Last(string name) => name.StartsWith("Base Layer.") ? name[11..] : name;

    public float speed
    {
        get => Entity.GetComponent(Key == "SpriteAnimation" ? Key : "AnimationPlayer") is { IsNil: false } values ? values["speed"].Number : 1;
        set => Entity.SetComponent(Key == "SpriteAnimation" ? Key : "AnimationPlayer", new { speed = value });
    }
    public AnimatorStateInfo GetCurrentAnimatorStateInfo(int layerIndex) => new() { Name = Entity.Animation };

    [Obsolete("Movement in animations does not move the object. Move it in the script.", true)] public bool applyRootMotion { get; set; }
    [Obsolete("Choose the model and its states in the inspector.", true)] public RuntimeAnimatorController runtimeAnimatorController { get; set; }
    [Obsolete("Use Entity.PlayOver(\"wave\", part: \"arm\") to play an animation on a part of the model.", true)] public void SetLayerWeight(int layerIndex, float weight) { }
    [Obsolete("There is no inverse kinematics.", true)] public void SetIKPosition(int goal, Vector3 goalPosition) { }
}

public struct AnimatorStateInfo
{
    internal string Name;
    public readonly bool IsName(string name) => Name != null && (name == Name || name.EndsWith("." + Name));
    const string Help = "The engine does not tell how far an animation is. Write a function OnAnimationEnd(string name), which it calls at the end.";
    [Obsolete(Help, true)] public float normalizedTime => 0;
    [Obsolete(Help, true)] public float length => 0;
}

/// <summary>The engine's AnimationPlayer or SpriteAnimation, without states.</summary>
public sealed class Animation : Part
{
    public bool Play(string animation)
    {
        Entity.Play(animation, fade: 0);
        return true;
    }
    public void CrossFade(string animation, float fadeLength = 0.3f) => Entity.Play(animation, fade: fadeLength);
    public bool IsPlaying(string name) => Entity.Animation == name;
}

// ----------------------------------------------------------------------- text

public enum TextAnchor { UpperLeft, UpperCenter, UpperRight, MiddleLeft, MiddleCenter, MiddleRight, LowerLeft, LowerCenter, LowerRight }

/// <summary>The engine's Text2d.</summary>
public sealed class TextMesh : Part
{
    public string text { get => Entity.Text; set => Entity.Text = value; }
    public Color color { get => Color.FromEngine(Values["color"]); set => Change(new { color = value.ToEngine() }); }
    public float characterSize { get => Values["size"].Number; set => Change(new { size = value }); }
}

public sealed class CanvasGroup : Part
{
    public float alpha { get => Entity.Opacity; set => Entity.Opacity = value; }
    /// <summary>Whether every button inside can be pressed.</summary>
    public bool interactable
    {
        get => GameObject.Below(Entity, true).Where(one => Parts.Has(one, "UiButton")).All(one => one.Enabled);
        set
        {
            foreach (var one in GameObject.Below(Entity, true).Where(one => Parts.Has(one, "UiButton")))
                one.Enabled = value;
        }
    }
    [Obsolete("Hide the element with alpha = 0 or SetActive(false), and it lets clicks through.", true)] public bool blocksRaycasts { get; set; }
}

/// <summary>There is no canvas here: every element of the interface belongs to the screen. This is any UiElement.</summary>
public sealed class Canvas : Part
{
    public override bool enabled { get => Entity.Visible; set => Entity.Visible = value; }
}
