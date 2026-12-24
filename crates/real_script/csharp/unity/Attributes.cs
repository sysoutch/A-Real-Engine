// What scripts write in [brackets]. The inspector of the engine shows fields by
// their names, so most of these change nothing, and are only here to be allowed.
using System;

namespace UnityEngine
{
    [AttributeUsage(AttributeTargets.Field)]
    public class PropertyAttribute : Attribute { public int order { get; set; } }

    /// <summary>Shows a private field in the inspector.</summary>
    [AttributeUsage(AttributeTargets.Field)]
    public sealed class SerializeField : Attribute;
    /// <summary>Hides a public field.</summary>
    [AttributeUsage(AttributeTargets.Field)]
    public sealed class HideInInspector : Attribute;
    /// <summary>Values from the inspector are kept between these two.</summary>
    [AttributeUsage(AttributeTargets.Field)]
    public sealed class RangeAttribute(float min, float max) : PropertyAttribute
    {
        public readonly float min = min, max = max;
    }
    /// <summary>Values from the inspector are never below this one.</summary>
    [AttributeUsage(AttributeTargets.Field)]
    public sealed class MinAttribute(float min) : PropertyAttribute
    {
        public readonly float min = min;
    }
    /// <summary>Adds these when they are missing.</summary>
    [AttributeUsage(AttributeTargets.Class, AllowMultiple = true)]
    public sealed class RequireComponent(Type type, Type second = null, Type third = null) : Attribute
    {
        internal readonly Type[] Types = [type, second, third];
    }

    [AttributeUsage(AttributeTargets.Field, AllowMultiple = true)]
    public sealed class HeaderAttribute(string header) : PropertyAttribute { public readonly string header = header; }
    [AttributeUsage(AttributeTargets.Field)]
    public sealed class TooltipAttribute(string tooltip) : PropertyAttribute { public readonly string tooltip = tooltip; }
    [AttributeUsage(AttributeTargets.Field, AllowMultiple = true)]
    public sealed class SpaceAttribute(float height = 8) : PropertyAttribute { public readonly float height = height; }
    [AttributeUsage(AttributeTargets.Field)]
    public sealed class TextAreaAttribute(int minLines = 3, int maxLines = 3) : PropertyAttribute { public readonly int minLines = minLines, maxLines = maxLines; }
    [AttributeUsage(AttributeTargets.Field)]
    public sealed class MultilineAttribute(int lines = 3) : PropertyAttribute { public readonly int lines = lines; }
    [AttributeUsage(AttributeTargets.Field)]
    public sealed class ColorUsageAttribute(bool showAlpha, bool hdr = false) : PropertyAttribute { public readonly bool showAlpha = showAlpha, hdr = hdr; }
    [AttributeUsage(AttributeTargets.Field)]
    public sealed class SerializeReference : Attribute;
    [AttributeUsage(AttributeTargets.Class)]
    public sealed class DisallowMultipleComponent : Attribute;
    [AttributeUsage(AttributeTargets.Class)]
    public sealed class SelectionBaseAttribute : Attribute;
    [AttributeUsage(AttributeTargets.Class)]
    public sealed class AddComponentMenu(string menuName, int order = 0) : Attribute { public string componentMenu { get; } = menuName; public int componentOrder { get; } = order; }
    [AttributeUsage(AttributeTargets.Class)]
    public sealed class HelpURLAttribute(string url) : Attribute { public string URL { get; } = url; }
    [AttributeUsage(AttributeTargets.Method, AllowMultiple = true)]
    public sealed class ContextMenu(string itemName) : Attribute { public readonly string menuItem = itemName; }
    [AttributeUsage(AttributeTargets.Field)]
    public sealed class ContextMenuItemAttribute(string name, string function) : PropertyAttribute { public readonly string name = name, function = function; }
    /// <summary>Scripts run in the game only, never while a scene is edited.</summary>
    [AttributeUsage(AttributeTargets.Class)]
    public sealed class ExecuteInEditMode : Attribute;
    [AttributeUsage(AttributeTargets.Class)]
    public sealed class ExecuteAlways : Attribute;

    [Obsolete("The order of scripts cannot be chosen. Prepare things in Awake, and use them in Start.", true)]
    [AttributeUsage(AttributeTargets.Class)]
    public sealed class DefaultExecutionOrder(int order) : Attribute { public int order { get; } = order; }
    [Obsolete("There are no asset files made from scripts. Give the fields to a script on an object or prefab, or make one with ScriptableObject.CreateInstance.", true)]
    [AttributeUsage(AttributeTargets.Class)]
    public sealed class CreateAssetMenuAttribute : Attribute { public string menuName { get; set; } public string fileName { get; set; } public int order { get; set; } }
    [Obsolete("Call it from Awake of a script in the scene.", true)]
    [AttributeUsage(AttributeTargets.Method)]
    public sealed class RuntimeInitializeOnLoadMethodAttribute(RuntimeInitializeLoadType type = default) : Attribute { public RuntimeInitializeLoadType loadType { get; } = type; }
    public enum RuntimeInitializeLoadType { AfterSceneLoad, BeforeSceneLoad, AfterAssembliesLoaded, BeforeSplashScreen, SubsystemRegistration }
}

namespace UnityEngine.Serialization
{
    [AttributeUsage(AttributeTargets.Field, AllowMultiple = true)]
    public sealed class FormerlySerializedAsAttribute(string oldName) : Attribute { public string oldName { get; } = oldName; }
}
