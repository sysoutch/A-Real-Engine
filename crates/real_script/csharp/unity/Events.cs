// Buttons, texts and what happens when they are used.
using System;
using System.Collections.Generic;
using System.Linq;
using RealEngine;
using RealEngine.Internal;

namespace UnityEngine.Events
{
    public delegate void UnityAction();
    public delegate void UnityAction<T>(T a);
    public delegate void UnityAction<T, U>(T a, U b);

    /// <summary>Functions that are called together. In the inspector it is not shown: add them in Start.</summary>
    public abstract class UnityEventBase
    {
        readonly List<Delegate> all = [];
        internal bool IsEmpty => all.Count == 0;
        private protected void Add(Delegate call) => all.Add(call);
        private protected void Remove(Delegate call) => all.Remove(call);
        public void RemoveAllListeners() => all.Clear();
        public int GetPersistentEventCount() => 0;
        internal bool Has(object target, Func<string, bool> method) => all.Exists(call => call.Target == target && method(call.Method.Name));

        /// <summary>After the scripts were changed while the game runs. Functions without a name are lost.</summary>
        internal void Renew(Move move)
        {
            var next = all.Select(move.Call).Where(call => call != null).ToList();
            all.Clear();
            all.AddRange(next);
        }

        /// <summary>Functions of objects that are gone are left out.</summary>
        private protected IEnumerable<T> Calls<T>() where T : Delegate
        {
            all.RemoveAll(call => call.Target is Object owner && !owner);
            return all.ToArray().Cast<T>();
        }
    }
    public class UnityEvent : UnityEventBase
    {
        public void AddListener(UnityAction call) => Add(call);
        public void RemoveListener(UnityAction call) => Remove(call);
        public void Invoke()
        {
            foreach (var call in Calls<UnityAction>())
                call();
        }
    }
    public class UnityEvent<T> : UnityEventBase
    {
        public void AddListener(UnityAction<T> call) => Add(call);
        public void RemoveListener(UnityAction<T> call) => Remove(call);
        public void Invoke(T a)
        {
            foreach (var call in Calls<UnityAction<T>>())
                call(a);
        }
    }
    public class UnityEvent<T, U> : UnityEventBase
    {
        public void AddListener(UnityAction<T, U> call) => Add(call);
        public void RemoveListener(UnityAction<T, U> call) => Remove(call);
        public void Invoke(T a, U b)
        {
            foreach (var call in Calls<UnityAction<T, U>>())
                call(a, b);
        }
    }
}

namespace UnityEngine.UI
{
    using UnityEngine.Events;

    /// <summary>Something of the interface that can be used.</summary>
    public abstract class Selectable : Part
    {
        public virtual bool interactable
        {
            get => !Parts.Has(Entity, "UiButton") || Entity.Enabled;
            set
            {
                if (Parts.Has(Entity, "UiButton"))
                    Entity.Enabled = value;
            }
        }
        public void Select() => Ui.Focus(Entity);
        [Obsolete("Colors come from the theme, or from the fields of UiButton: Entity.SetComponent(\"UiButton\", new { hover_color = … }).", true)] public object colors { get; set; }

        /// <summary>One event for each object and name, however often a script asks for the component.</summary>
        internal T Event<T>(string name) where T : UnityEventBase, new() => Host.Now.EventOf<T>(Entity, name);
    }

    /// <summary>The engine's UiButton.</summary>
    public sealed class Button : Selectable
    {
        public sealed class ButtonClickedEvent : UnityEvent;
        public ButtonClickedEvent onClick => Event<ButtonClickedEvent>("on_click");
    }
    /// <summary>The engine's UiToggle.</summary>
    public sealed class Toggle : Selectable
    {
        public bool isOn { get => Entity.On; set => Entity.On = value; }
        public UnityEvent<bool> onValueChanged => Event<UnityEvent<bool>>("on_toggle");
    }
    /// <summary>The engine's UiBar.</summary>
    public sealed class Slider : Selectable
    {
        // The engine's bar goes from 0 to 1, so the ends are kept here.
        (float Low, float High) Ends
        {
            get => Host.Now.Ends.TryGetValue(Entity.Id, out var ends) ? ends : (0, 1);
            set => Host.Now.Ends[Entity.Id] = value;
        }
        internal float From(float part) => Ends.Low + part * (Ends.High - Ends.Low);

        public float minValue { get => Ends.Low; set { var now = this.value; Ends = (value, Ends.High); this.value = now; } }
        public float maxValue { get => Ends.High; set { var now = this.value; Ends = (Ends.Low, value); this.value = now; } }
        public float value
        {
            get => From(Entity.Value);
            set => Entity.Value = Mathf.InverseLerp(Ends.Low, Ends.High, value);
        }
        public float normalizedValue { get => Entity.Value; set => Entity.Value = value; }
        public UnityEvent<float> onValueChanged => Event<UnityEvent<float>>("on_change");
    }
    /// <summary>The engine's UiText.</summary>
    public sealed class Text : TMPro.TMP_Text
    {
        public new int fontSize { get => (int)base.fontSize; set => base.fontSize = value; }
    }
    /// <summary>The engine's UiPanel, or a UiBar for <see cref="fillAmount"/>.</summary>
    public sealed class Image : Part
    {
        public Color color { get => Color.FromEngine(Values["color"]); set => Change(new { color = value.ToEngine() }); }
        public Sprite sprite
        {
            get => Key == "UiPanel" && Values["image"] is { IsNil: false } image ? new Sprite { File = image.Text } : null;
            set => Change(new { image = value ? value.File : null });
        }
        /// <summary>How full the UiBar of the object is, 0 to 1.</summary>
        public float fillAmount
        {
            get => Parts.Has(Entity, "UiBar") ? Entity.Value : 1;
            set
            {
                if (!Parts.Has(Entity, "UiBar"))
                    throw new ScriptException("only a UiBar can be partly full. Add one to the object in the editor");
                Entity.Value = value;
            }
        }
        public override bool enabled { get => Entity.Visible; set => Entity.Visible = value; }
    }
    /// <summary>The engine's UiChoice.</summary>
    public class Dropdown : Selectable
    {
        public int value { get => Entity.Choice; set => Entity.Choice = value; }
        public sealed class OptionData(string text = "")
        {
            public string text { get; set; } = text;
        }
        /// <summary>A copy. Set the list again, or use AddOptions, to change what can be chosen.</summary>
        public List<OptionData> options
        {
            get => Values["options"].List.Select(one => new OptionData(one.Text)).ToList();
            set => Change(new { options = value.Select(one => one.text).ToList() });
        }
        public UnityEvent<int> onValueChanged => Event<UnityEvent<int>>("on_choose");
        public void AddOptions(List<OptionData> options) => AddOptions(options.Select(one => one.text).ToList());
        public void ClearOptions() => Change(new { options = new List<string>() });
        public void AddOptions(List<string> options) =>
            Change(new { options = Values["options"].List.Select(one => one.Text).Concat(options).ToList() });
    }
    /// <summary>The engine's UiField, whose text is in the UiText of the same object.</summary>
    public class InputField : Selectable
    {
        public string text { get => Entity.Text; set => Entity.Text = value; }
        public bool isFocused => Entity.Writing;
        public int characterLimit { get => (int)Values["longest"].Number; set => Change(new { longest = value }); }
        public void ActivateInputField() => Entity.Writing = true;
        public UnityEvent<string> onValueChanged => Event<UnityEvent<string>>("on_type");
        /// <summary>When the player ends writing with Enter.</summary>
        public UnityEvent<string> onEndEdit => Event<UnityEvent<string>>("on_submit");
        public UnityEvent<string> onSubmit => onEndEdit;
    }
    [Obsolete("Use Image, which is the engine's UiPanel.", true)] public sealed class RawImage : Component { public Texture texture; }
    [Obsolete("Use the engine's UiScroll.", true)] public sealed class ScrollRect : Component;
    [Obsolete("Use the engine's UiList.", true)] public sealed class HorizontalLayoutGroup : Component;
    [Obsolete("Use the engine's UiList.", true)] public sealed class VerticalLayoutGroup : Component;
    [Obsolete("Use the engine's UiList.", true)] public sealed class GridLayoutGroup : Component;
    [Obsolete("The interface fits every screen by itself: the shorter side always has 720 units.", true)] public sealed class CanvasScaler : Component;
}

namespace TMPro
{
    using UnityEngine;

    /// <summary>A text of the interface or in the world.</summary>
    public abstract class TMP_Text : Part
    {
        public string text { get => Entity.Text; set => Entity.Text = value; }
        public Color color { get => Color.FromEngine(Values["color"]); set => Change(new { color = value.ToEngine() }); }
        public float alpha { get => color.a; set { var now = color; now.a = value; color = now; } }
        /// <summary>In units of the engine, of which the shorter side of the screen has 720.</summary>
        public float fontSize { get => Values["size"].Number; set => Change(new { size = value }); }
        public void SetText(string text) => this.text = text;
    }
    /// <summary>The engine's UiText.</summary>
    public sealed class TextMeshProUGUI : TMP_Text
    {
        public override bool enabled { get => Entity.Visible; set => Entity.Visible = value; }
    }
    /// <summary>The engine's Text2d.</summary>
    public sealed class TextMeshPro : TMP_Text;
    /// <summary>The engine's UiField.</summary>
    public sealed class TMP_InputField : UnityEngine.UI.InputField;
    /// <summary>The engine's UiChoice.</summary>
    public sealed class TMP_Dropdown : UnityEngine.UI.Dropdown;
}

namespace UnityEngine.EventSystems
{
    /// <summary>What a click tells.</summary>
    public class PointerEventData
    {
        public enum InputButton { Left, Right, Middle }
        public InputButton button => InputButton.Left;
        public GameObject pointerPress { get; internal set; }
        public Vector2 position => Input.mousePosition;
    }
    public class BaseEventData;
    public interface IEventSystemHandler;
    /// <summary>Works on a UiButton.</summary>
    public interface IPointerClickHandler : IEventSystemHandler { void OnPointerClick(PointerEventData eventData); }

}

namespace UnityEngine.EventSystems
{
    public sealed class EventSystem
    {
        public static EventSystem current { get; } = new();
        /// <summary>Whether the mouse is over the interface.</summary>
        public bool IsPointerOverGameObject() => Ui.Hovered();
        public bool IsPointerOverGameObject(int pointerId) => Ui.Hovered();
        public void SetSelectedGameObject(GameObject selected) => Ui.Focus(selected ? selected.Entity : null);
    }

    [Obsolete("Ask Entity.Hovered of a UiButton in Update.", true)] public interface IPointerEnterHandler : IEventSystemHandler { void OnPointerEnter(PointerEventData eventData); }
    [Obsolete("Ask Entity.Hovered of a UiButton in Update.", true)] public interface IPointerExitHandler : IEventSystemHandler { void OnPointerExit(PointerEventData eventData); }
    [Obsolete("Ask Entity.Held of a UiButton in Update.", true)] public interface IPointerDownHandler : IEventSystemHandler { void OnPointerDown(PointerEventData eventData); }
    [Obsolete("Ask Entity.Held of a UiButton in Update.", true)] public interface IPointerUpHandler : IEventSystemHandler { void OnPointerUp(PointerEventData eventData); }
    [Obsolete("Ask Entity.HeldAt of a UiButton in Update.", true)] public interface IDragHandler : IEventSystemHandler { void OnDrag(PointerEventData eventData); }
    [Obsolete("Ask Entity.HeldAt of a UiButton in Update.", true)] public interface IBeginDragHandler : IEventSystemHandler { void OnBeginDrag(PointerEventData eventData); }
    [Obsolete("Ask Entity.HeldAt of a UiButton in Update.", true)] public interface IEndDragHandler : IEventSystemHandler { void OnEndDrag(PointerEventData eventData); }
}
