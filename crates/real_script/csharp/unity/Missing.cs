// Names from Unity that this engine has nothing for. They are here so that a
// script that uses them says what to write instead.
using System;

namespace UnityEngine
{
    [Obsolete("Use Entity.WorldPosition, or Transform.TransformPoint and InverseTransformPoint.", true)] public struct Matrix4x4;
    [Obsolete("There is no trail. Use a ParticleSystem.", true)] public sealed class TrailRenderer : Component { public float time; }
    [Obsolete("There are no lines in the world. Use a thin cube that is as long as the way.", true)]
    public sealed class LineRenderer : Component { public int positionCount; public void SetPosition(int index, Vector3 position) { } public void SetPositions(Vector3[] positions) { } }
    [Obsolete("Use the engine's Terrain: RealEngine.Terrain has functions to dig and to build.", true)] public sealed class Terrain : Component;
    [Obsolete("Scripts cannot join bodies (only games in Rust can). Make one object the child of the other.", true)] public class Joint : Component;
    [Obsolete("Scripts cannot join bodies (only games in Rust can). Make one object the child of the other.", true)] public sealed class HingeJoint : Component;
    [Obsolete("Scripts cannot join bodies (only games in Rust can). Make one object the child of the other.", true)] public sealed class FixedJoint : Component;
    [Obsolete("Scripts cannot join bodies (only games in Rust can). Make one object the child of the other.", true)] public sealed class SpringJoint : Component;
    [Obsolete("Scripts cannot join bodies (only games in Rust can). Make one object the child of the other.", true)] public sealed class HingeJoint2D : Component;
    [Obsolete("Scripts cannot join bodies (only games in Rust can). Make one object the child of the other.", true)] public sealed class DistanceJoint2D : Component;
    [Obsolete("Use the engine's Car, which rolls by itself, or move a Rigidbody.", true)] public sealed class WheelCollider : Component;
    [Obsolete("Hold a Rigidbody for all moving things, or use the engine's own CharacterController.", true)] public sealed class ConstantForce : Component;
    [Obsolete("There is no immediate interface. Make elements such as UiText and UiButton in the editor, and use TextMeshProUGUI and Button.", true)] public static class GUI { public static void Label(Rect position, string text) { } public static bool Button(Rect position, string text) => false; public static void Box(Rect position, string text) { } }
    [Obsolete("There is no immediate interface. Make elements such as UiText and UiButton in the editor, and use TextMeshProUGUI and Button.", true)] public static class GUILayout { public static void Label(string text) { } public static bool Button(string text) => false; }
    [Obsolete("Shader values belong to a material's shader file: Entity.SetShader and RealEngine.Material.Set.", true)] public static class Shader { public static int PropertyToID(string name) => 0; }
    [Obsolete("Shader values belong to a material's shader file: Entity.SetShader.", true)] public sealed class MaterialPropertyBlock;
    [Obsolete("The sky and the light belong to the scene. Use RealEngine.Sky.Set(\"Sunset\").", true)] public static class RenderSettings { public static Material skybox; public static Color ambientLight, fogColor; public static bool fog; public static float fogDensity; }
    [Obsolete("Load files by name, for example with RealEngine.Loading.Start.", true)] public sealed class AssetBundle : Object;
    [Obsolete("Phones cannot be shaken by scripts.", true)] public static class Handheld { public static void Vibrate() { } }
}

namespace UnityEngine.AI
{
    [Obsolete("Use the engine's component NavLink on an object at the beginning of the link. Agents take it by themselves.", true)] public sealed class OffMeshLink : Component { public bool activated, biDirectional; public Transform startTransform, endTransform; }
}

namespace Unity.AI.Navigation
{
    using UnityEngine;

    [Obsolete("Where agents can walk is worked out by itself from everything solid, and again wherever something changes. Leave this out.", true)] public sealed class NavMeshSurface : Component { public void BuildNavMesh() { } }
    [Obsolete("The component NavObstacle says how an object is in the way of agents.", true)] public sealed class NavMeshModifier : Component { public bool ignoreFromBuild; }
    [Obsolete("Use the engine's component NavLink on an object at the beginning of the link. Agents take it by themselves.", true)] public sealed class NavMeshLink : Component { public Vector3 startPoint, endPoint; public bool bidirectional; }
}

namespace UnityEngine.InputSystem
{
    [Obsolete(InputSystemHelp.Text, true)] public sealed class PlayerInput : Component;
    [Obsolete(InputSystemHelp.Text, true)] public sealed class InputValue { public T Get<T>() => default; public bool isPressed; }
    [Obsolete(InputSystemHelp.Text, true)] public sealed class InputAction { public struct CallbackContext { public bool performed, started, canceled; public T ReadValue<T>() => default; } public T ReadValue<T>() => default; public void Enable() { } public void Disable() { } }
    [Obsolete(InputSystemHelp.Text, true)] public sealed class InputActionReference { public InputAction action; }
    [Obsolete(InputSystemHelp.Text, true)] public sealed class InputActionAsset;
    [Obsolete(InputSystemHelp.Text, true)] public sealed class Keyboard { public static Keyboard current; }
    [Obsolete(InputSystemHelp.Text, true)] public sealed class Mouse { public static Mouse current; }
    [Obsolete(InputSystemHelp.Text, true)] public sealed class Gamepad { public static Gamepad current; }

    static class InputSystemHelp
    {
        internal const string Text = "There is no Input System. Use Input.GetAxis(\"Horizontal\"), Input.GetButtonDown(\"Jump\") and Input.GetKey(KeyCode.E), which also know gamepads.";
    }
}

namespace UnityEngine.Tilemaps
{
    [Obsolete("There are no tilemaps. Make a prefab of each tile, and place them in the editor or with Instantiate.", true)] public sealed class Tilemap : Component;
}
namespace UnityEngine.Rendering { [Obsolete("The look of the picture is set in the scene and with RealEngine.Quality.", true)] public sealed class Volume : Component; }
namespace UnityEngine.Networking { [Obsolete("Games cannot use the network with these names. .NET's own System.Net.Http works on computers.", true)] public sealed class UnityWebRequest; }
namespace Cinemachine { [Obsolete("There is no Cinemachine. Move the camera in LateUpdate, for example with Vector3.SmoothDamp.", true)] public sealed class CinemachineVirtualCamera : UnityEngine.Component; }
namespace Unity.Cinemachine { [Obsolete("There is no Cinemachine. Move the camera in LateUpdate, for example with Vector3.SmoothDamp.", true)] public sealed class CinemachineCamera : UnityEngine.Component; }
