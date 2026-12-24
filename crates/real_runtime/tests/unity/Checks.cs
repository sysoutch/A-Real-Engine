using System.Collections;
using System.Collections.Generic;
using TMPro;
using UnityEngine;
using UnityEngine.Events;
using UnityEngine.SceneManagement;
using UnityEngine.UI;

// Asks for most of what scripts from Unity use, and says what is wrong.
public class Checks : MonoBehaviour
{
    [System.Serializable]
    public class Stats { public int health = 7; public string title; }
    public enum Mood { Calm, Angry }

    [SerializeField] Mood mood = Mood.Calm;
    [SerializeField] Color tint = Color.white;
    [SerializeField] Stats stats;
    [SerializeField] List<int> numbers;
    [SerializeField] string[] words;
    [SerializeField] KeyCode key = KeyCode.E;
    [SerializeField] Vector3 place;
    [SerializeField] Quaternion turned;
    [SerializeField, Range(0, 10)] float limited = 3;
    [SerializeField] GameObject child;
    [SerializeField] AudioClip clip;
    public UnityEvent onDone;

    static int wrong, right;
    static void Check(bool good, string what)
    {
        if (good) right++;
        else { wrong++; Debug.LogError("wrong: " + what); }
    }
    static bool Near(Vector3 a, Vector3 b) => Vector3.Distance(a, b) < 0.001f;
    static bool Near(float a, float b) => Mathf.Abs(a - b) < 0.001f;

    void Awake()
    {
        Check(mood == Mood.Angry && key == KeyCode.Q, "choices from the inspector");
        Check(tint == new Color32(255, 136, 0, 255), "a color from the inspector: " + tint);
        Check(stats.health == 9 && stats.title == "", "fields inside of fields");
        Check(numbers.Count == 3 && numbers[2] == 5 && words.Length == 2 && words[1] == "b c", "lists");
        Check(place == new Vector3(1, 2, 3), "a place from the inspector is as written");
        Check(Near(turned * Vector3.forward, Vector3.right), "a rotation from the inspector");
        Check(limited == 10, "Range");
        Check(child != null && child.name == "Child" && child.transform.parent == transform, "a child from the inspector");
        Check(clip != null && clip.name == "coin", "a sound from the inspector");
        Directions();
        Objects();
        Maths();
        Saved();
        View();
        StartCoroutine(Waits());
    }

    void Directions()
    {
        Check(Near(transform.position, new Vector3(1, 0, 3)), "3 ahead is 3 ahead: " + transform.position);
        Check(Near(transform.forward, Vector3.forward), "forward");
        transform.Rotate(0, 90, 0);
        Check(Near(transform.forward, Vector3.right), "a turn by 90 goes to the right: " + transform.forward);
        Check(Near(transform.right, Vector3.back), "right goes back: " + transform.right);
        Check(Near(transform.eulerAngles, new Vector3(0, 90, 0)), "eulerAngles: " + transform.eulerAngles);
        transform.Translate(Vector3.forward * 2);
        Check(Near(transform.position, new Vector3(3, 0, 3)), "Translate");
        transform.rotation = Quaternion.Euler(20, 30, 40);
        Check(Near(transform.forward, Quaternion.Euler(20, 30, 40) * Vector3.forward), "forward with all angles: " + transform.forward);
        Check(Near(transform.up, Quaternion.Euler(20, 30, 40) * Vector3.up), "up with all angles");
        Check(Quaternion.Angle(transform.rotation, Quaternion.Euler(20, 30, 40)) < 0.1f, "rotation comes back");
        transform.LookAt(new Vector3(3, 5, 3));
        Check(Near(transform.forward, Vector3.up), "LookAt up: " + transform.forward);
        transform.LookAt(new Vector3(8, 0, 8));
        Check(Near(transform.forward, new Vector3(1, 0, 1).normalized), "LookAt: " + transform.forward);
        Check(Near(child.transform.position, transform.TransformPoint(child.transform.localPosition)), "TransformPoint: " + child.transform.position);
        Check(Near(transform.InverseTransformPoint(child.transform.position), child.transform.localPosition), "InverseTransformPoint");
        Check(Near(child.transform.forward, transform.forward), "a child looks where its parent looks");
        var before = child.transform.position;
        child.transform.SetParent(null);
        Check(Near(child.transform.position, before) && Near(child.transform.forward, transform.forward), "SetParent keeps the place");
        child.transform.parent = transform;
        Check(Near(child.transform.position, before), "back again");
        transform.rotation = Quaternion.identity;
        transform.RotateAround(Vector3.zero, Vector3.up, 90);
        Check(Near(transform.position, new Vector3(3, 0, -3)), "RotateAround: " + transform.position);
        transform.SetPositionAndRotation(new Vector3(1, 0, 3), Quaternion.identity);
    }

    void Objects()
    {
        Check(gameObject.tag == "Checks" && CompareTag("Checks"), "tag");
        Check(GameObject.Find("Checks/Child") == child && transform.Find("Child") == child.transform, "Find");
        Check(transform.childCount == 1 && transform.GetChild(0) == child.transform, "GetChild");
        foreach (Transform one in transform) Check(one == child.transform, "foreach");
        Check(GetComponent<Rigidbody>() == null && !TryGetComponent(out Rigidbody _), "no Rigidbody");
        var body = child.AddComponent<Rigidbody>();
        body.useGravity = false;
        body.isKinematic = true;
        Check(child.GetComponent<Rigidbody>() == body && body.isKinematic && !body.useGravity, "AddComponent");
        body.constraints = RigidbodyConstraints.FreezePositionY | RigidbodyConstraints.FreezeRotationX;
        Check(body.constraints == (RigidbodyConstraints.FreezePositionY | RigidbodyConstraints.FreezeRotationX), "constraints: " + body.constraints);
        var box = child.AddComponent<BoxCollider>();
        box.size = new Vector3(2, 1, 4);
        box.center = new Vector3(0, 0, 1);
        box.isTrigger = true;
        Check(box.size == new Vector3(2, 1, 4) && box.center == new Vector3(0, 0, 1) && box.isTrigger, "BoxCollider");
        Check(Near(box.bounds.center, child.transform.position + Vector3.forward) && Near(box.bounds.size, box.size), "bounds: " + box.bounds);
        box.enabled = false;
        Check(!box.enabled && child.GetComponent<BoxCollider>() == box, "a collider that is off");
        box.enabled = true;
        Check(box.enabled && box.size.z == 4, "a collider that is on again");
        Check(GetComponentInChildren<Collider>() == box && child.GetComponentInParent<Checks>() == this, "in children and parents");
        var helper = child.AddComponent<Helper>();
        Check(helper.log == "awake enable ", "Awake and OnEnable at once: " + helper.log);
        helper.enabled = false;
        helper.enabled = true;
        child.SetActive(false);
        Check(!child.activeSelf && !helper.isActiveAndEnabled && gameObject.activeInHierarchy, "SetActive(false)");
        child.SetActive(true);
        Check(helper.log == "awake enable disable enable disable enable ", "OnEnable and OnDisable: " + helper.log);
        child.SendMessage("Secret", 5);
        Check(helper.log.EndsWith("secret 5"), "SendMessage finds private functions: " + helper.log);
        Check(FindObjectOfType<Helper>() == helper && FindObjectsOfType<Checks>().Length == 1, "FindObjectOfType");
        IHurt hurt = child.GetComponent<IHurt>();
        Check(hurt != null, "GetComponent of an interface");
        var cube = GameObject.CreatePrimitive(PrimitiveType.Cube);
        Check(cube.GetComponent<BoxCollider>() != null && cube.GetComponent<MeshRenderer>() != null, "CreatePrimitive");
        cube.name = "Old cube";
        Destroy(cube);
        var made = new GameObject("Made", typeof(Helper));
        Check(made.GetComponent<Helper>().log == "awake enable ", "new GameObject");
        Destroy(made.GetComponent<Helper>());
        onDone.AddListener(() => right += 1000);
        onDone.Invoke();
        Check(right > 1000, "UnityEvent");
    }

    void Maths()
    {
        Check(Near(Vector3.Cross(Vector3.right, Vector3.up), Vector3.forward), "Cross");
        Check(Near(Vector3.SignedAngle(Vector3.forward, Vector3.right, Vector3.up), 90), "SignedAngle");
        Check(Near(Vector2.SignedAngle(Vector2.right, Vector2.up), 90), "SignedAngle in 2D");
        Check(Near(Quaternion.LookRotation(Vector3.left).eulerAngles, new Vector3(0, 270, 0)), "LookRotation");
        Check(Near(Quaternion.AngleAxis(90, Vector3.right) * Vector3.forward, Vector3.down), "AngleAxis");
        Check(Mathf.Repeat(-1, 3) == 2 && Mathf.PingPong(4, 3) == 2 && Mathf.RoundToInt(2.6f) == 3, "Mathf");
        Check(Near(Mathf.DeltaAngle(350, 10), 20) && Near(Mathf.InverseLerp(2, 4, 3), 0.5f), "angles");
        Check(new Vector3(1, 2.5f, 3).ToString() == "(1.00, 2.50, 3.00)", "ToString");
        for (int i = 0; i < 50; i++)
        {
            int dice = Random.Range(1, 7);
            Check(dice >= 1 && dice <= 6 && Random.insideUnitCircle.magnitude <= 1 && Random.value <= 1, "Random");
        }
        Color.RGBToHSV(Color.green, out float hue, out _, out _);
        Check(Near(hue, 1 / 3f) && Color.HSVToRGB(hue, 1, 1) == Color.green, "HSV");
        Vector2 flat = new Vector3(1, 2, 3);
        Check(flat == new Vector2(1, 2), "Vector3 to Vector2");
    }

    void Saved()
    {
        PlayerPrefs.DeleteAll();
        Check(PlayerPrefs.GetInt("High Score", 5) == 5 && !PlayerPrefs.HasKey("High Score"), "PlayerPrefs are empty");
        PlayerPrefs.SetInt("High Score", 12);
        PlayerPrefs.SetString("name/of player", "Robin");
        PlayerPrefs.Save();
        Check(PlayerPrefs.GetInt("High Score") == 12 && PlayerPrefs.GetString("name/of player") == "Robin", "PlayerPrefs");
        PlayerPrefs.DeleteKey("High Score");
        Check(!PlayerPrefs.HasKey("High Score"), "DeleteKey");
        string json = JsonUtility.ToJson(stats);
        Check(JsonUtility.FromJson<Stats>(json).health == 9, "JsonUtility: " + json);
    }

    void View()
    {
        Camera cam = Camera.main;
        Check(cam != null && !cam.orthographic, "Camera.main");
        cam.transform.position = new Vector3(0, 0, -10);
        cam.transform.rotation = Quaternion.identity;
        cam.fieldOfView = 90;
        Check(Near(cam.fieldOfView, 90), "fieldOfView");
        Vector3 middle = cam.WorldToViewportPoint(new Vector3(0, 0, 0));
        Check(Near(middle, new Vector3(0.5f, 0.5f, 10)), "WorldToViewportPoint: " + middle);
        Vector3 top = cam.WorldToScreenPoint(new Vector3(0, 10, 0));
        Check(Near(top.y / Screen.height, 1), "WorldToScreenPoint: " + top);
        Check(Near(cam.ScreenToWorldPoint(top), new Vector3(0, 10, 0)), "ScreenToWorldPoint: " + cam.ScreenToWorldPoint(top));
        Ray ray = cam.ScreenPointToRay(top);
        Check(Near(ray.direction, new Vector3(0, 1, 1).normalized), "ScreenPointToRay: " + ray);
        var light = new GameObject("Lamp");
        light.GetComponent<Transform>().position = Vector3.up;
        light.transform.localScale = Vector3.one * 2;
        light.AddComponent<Light>().color = Color.red;
        Check(light.GetComponent<Light>().color == Color.red && light.GetComponent<Light>().type == LightType.Point, "Light: " + light.GetComponent<Light>().color + light.GetComponent<Light>().type);
        // The engine's own functions are there as well.
        light.GetComponent<Light>().Entity.SetComponent("PointLight", new { intensity = 4f });
        Check(light.GetComponent<Light>().intensity == 4, "Entity");
    }

    IEnumerator Waits()
    {
        int frame = Time.frameCount;
        yield return null;
        Check(Time.frameCount == frame + 1, "null waits for the next frame, not for " + (Time.frameCount - frame));
        float before = Time.time;
        yield return new WaitForSeconds(0.25f);
        Check(Mathf.Abs(Time.time - before - 0.25f) < 0.03f, "WaitForSeconds: " + (Time.time - before));
        Check(GameObject.Find("Old cube") == null && GameObject.Find("Made") != null, "Destroy");
        Check(GameObject.Find("Made").GetComponent<Helper>() == null, "Destroy of a script");
        yield return new WaitForFixedUpdate();
        Check(Time.deltaTime == Time.fixedDeltaTime, "WaitForFixedUpdate");
        yield return new WaitForEndOfFrame();
        yield return Inner();
        Coroutine endless = StartCoroutine(Endless());
        yield return null;
        StopCoroutine(endless);
        int count = turns;
        yield return null;
        yield return null;
        Check(turns == count && count > 0, "StopCoroutine");
        Invoke(nameof(Finish), 0.1f);
    }
    int inner, turns;
    IEnumerator Inner() { yield return null; inner = 1; }
    IEnumerator Endless() { while (true) { turns++; yield return null; } }

    void Start()
    {
        Button button = GameObject.Find("Start button").GetComponent<Button>();
        button.onClick.AddListener(() => Clicked("start"));
        Slider slider = FindObjectOfType<Slider>();
        slider.maxValue = 10;
        slider.value = 4;
        Check(Near(slider.value, 4) && Near(slider.normalizedValue, 0.4f), "Slider");
        slider.onValueChanged.AddListener(value => Clicked("slider " + value.ToString("0.0")));
        var title = GameObject.Find("Title").GetComponent<TextMeshProUGUI>();
        title.text = "Score: " + 5;
        title.color = Color.yellow;
        Check(title.text == "Score: 5" && title.color == Color.yellow, "TextMeshProUGUI: " + title.color);
        Check(GameObject.Find("Title").GetComponent<Text>().text == "Score: 5", "Text");
        GameObject.Find("Title").GetComponent<CanvasGroup>().alpha = 0.5f;
        Check(SceneManager.GetActiveScene().name == "Test", "the scene's name: " + SceneManager.GetActiveScene().name);
        AudioSource source = gameObject.AddComponent<AudioSource>();
        source.clip = clip;
        source.volume = 0.5f;
        source.Play();
        source.volume = 0.25f;
        Check(source.isPlaying && Near(source.volume, 0.25f) && source.clip == clip, "AudioSource");
        source.PlayOneShot(clip);
        source.Stop();
        Check(!source.isPlaying, "Stop");
    }

    void Clicked(string what) => Debug.Log("used " + what);

    void Finish()
    {
        Check(inner == 1, "a coroutine inside of a coroutine");
        Time.timeScale = 0.5f;
        Check(Time.timeScale == 0.5f, "timeScale");
        Time.timeScale = 1;
        Debug.Log(wrong == 0 && right > 1100 ? "all is right" : wrong + " are wrong, " + right + " are right");
    }
}

public interface IHurt { void Hurt(int damage); }

public class Helper : MonoBehaviour, IHurt
{
    public string log = "";
    void Awake() => log += "awake ";
    void OnEnable() => log += "enable ";
    void OnDisable() => log += "disable ";
    void Secret(int number) => log += "secret " + number;
    public void Hurt(int damage) { }
}
