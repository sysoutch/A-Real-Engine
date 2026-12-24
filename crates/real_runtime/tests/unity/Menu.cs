using System.Collections;
using System.Collections.Generic;
using TMPro;
using UnityEngine;
using UnityEngine.EventSystems;
using UnityEngine.UI;

// The parts of an interface, sounds, particles and animations.
public class Menu : MonoBehaviour, IPointerClickHandler
{
    [SerializeField] Toggle toggle;
    [SerializeField] TMP_Dropdown dropdown;
    [SerializeField] TMP_InputField field;
    [SerializeField] Image bar;
    [SerializeField] Image panel;
    [SerializeField] AudioClip clip;
    [SerializeField] Animator animator;
    [SerializeField] ParticleSystem smoke;

    static readonly int Speed = Animator.StringToHash("speed");
    int wrong;
    void Check(bool good, string what)
    {
        if (good) return;
        wrong++;
        Debug.LogError("wrong: " + what);
    }

    IEnumerator Start()
    {
        Check(toggle && dropdown && field && bar && panel && animator && smoke, "the fields");
        toggle.isOn = true;
        Check(toggle.isOn, "Toggle");
        toggle.onValueChanged.AddListener(on => Debug.Log("toggle " + on));
        dropdown.ClearOptions();
        dropdown.AddOptions(new List<string> { "Low", "High" });
        dropdown.AddOptions(new List<TMP_Dropdown.OptionData> { new TMP_Dropdown.OptionData("Best") });
        dropdown.value = 2;
        Check(dropdown.value == 2 && dropdown.options.Count == 3 && dropdown.options[1].text == "High", "Dropdown");
        dropdown.onValueChanged.AddListener(chosen => Debug.Log("choice " + chosen));
        field.text = "Robin";
        field.characterLimit = 8;
        Check(field.text == "Robin" && field.characterLimit == 8, "InputField");
        field.onEndEdit.AddListener(text => Debug.Log("text " + text));
        bar.fillAmount = 0.25f;
        Check(Mathf.Approximately(bar.fillAmount, 0.25f), "fillAmount: " + bar.fillAmount);
        panel.color = new Color(1f, 0.5f, 0f, 0.5f);
        Check(panel.color == new Color(1f, 0.5f, 0f, 0.5f), "Image.color: " + panel.color);
        panel.enabled = false;
        Check(!panel.enabled, "Image.enabled");

        AudioSource source = gameObject.AddComponent<AudioSource>();
        source.volume = 0.5f;
        source.loop = true;
        Check(!source.isPlaying && source.volume == 0.5f && source.clip == null, "an AudioSource without a clip");
        source.clip = clip;
        Check(!source.isPlaying && source.volume == 0.5f && source.loop, "a clip waits for Play");
        source.Play();
        Check(source.isPlaying, "Play");
        source.Pause();
        Check(!source.isPlaying, "Pause");
        AudioSource.PlayClipAtPoint(clip, Vector3.up);

        smoke.Play();
        smoke.Stop();

        animator.SetFloat(Speed, 2f);
        animator.SetBool("grounded", true);
        animator.SetTrigger("jump");
        Check(animator.GetFloat("speed") == 2f && animator.GetBool("grounded"), "Animator");

        var walker = new GameObject("Walker").AddComponent<CharacterController>();
        walker.height = 1.5f;
        Check(walker.height == 1.5f && walker.radius == 0.5f, "a new CharacterController");
        yield return null;
        Check(walker.Move(Vector3.down) == CollisionFlags.None, "Move");
        yield return new WaitForSecondsRealtime(0.01f);
        if (wrong == 0) Debug.Log("all is right");
    }

    public void OnPointerClick(PointerEventData data) { Debug.Log("clicked"); }
}
