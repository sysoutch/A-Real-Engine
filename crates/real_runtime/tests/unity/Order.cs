using System;
using System.Collections;
using System.Collections.Generic;
using System.Linq;
using UnityEngine;
using UnityEngine.SceneManagement;

// Whether everything is called when Unity would call it, and the questions of physics.
public class Order : MonoBehaviour
{
    public static Order Instance { get; private set; }

    [SerializeField] Rigidbody bulletPrefab;
    [SerializeField] Target template;
    [SerializeField] GameObject door;

    readonly List<string> calls = new List<string>();
    static int wrong, loads;
    static void Check(bool good, string what)
    {
        if (good) return;
        wrong++;
        Debug.LogError("wrong: " + what);
    }

    void Awake()
    {
        if (Instance != null && Instance != this)
        {
            Destroy(gameObject);
            return;
        }
        Instance = this;
        DontDestroyOnLoad(gameObject);
        calls.Add("awake");
        Check(Target.AwakeCount == 0 || Target.StartCount == 0, "no Start before every Awake");
    }
    void OnEnable() { calls.Add("enable"); }
    void OnDisable() { calls.Add("disable"); }
    IEnumerator Start()
    {
        calls.Add("start");
        Check(Target.AwakeCount == 2, "Awake runs for everything first: " + Target.AwakeCount);
        yield return null;
        yield return null;
        string order = string.Join(" ", calls.Take(5));
        Check(order == "awake enable start fixed update" || order == "awake enable start update late", "order: " + order);
        int update = calls.IndexOf("update");
        Check(calls[update + 1] == "late", "LateUpdate comes after Update");
        yield return Queries();
        yield return Clones();
        yield return Resting();
        Debug.Log(wrong == 0 ? "all is right" : wrong + " are wrong");
        SceneManager.LoadScene("Test");
    }
    void FixedUpdate() { calls.Add("fixed"); }
    void Update() { calls.Add("update"); }
    void LateUpdate() { calls.Add("late"); }

    IEnumerator Queries()
    {
        yield return new WaitForFixedUpdate();
        var from = new Vector3(0, 0.5f, 0);
        RaycastHit[] hits = Physics.RaycastAll(from, Vector3.forward, 100f);
        Check(hits.Length == 2 && hits[0].transform.name == "Wall 1" && hits[1].transform.name == "Wall 2", "RaycastAll: " + string.Join(", ", hits.Select(one => one.transform.name)));
        Check(Mathf.Abs(hits[0].distance - 4.5f) < 0.01f && hits[0].normal == Vector3.back && Mathf.Abs(hits[0].point.z - 4.5f) < 0.01f, "RaycastHit: " + hits[0].normal + hits[0].point);
        Check(!Physics.Raycast(from, Vector3.back, 100f), "nothing behind");
        Check(!Physics.Raycast(from, Vector3.forward, 4f), "a short ray");
        Check(Physics.Raycast(new Ray(from, Vector3.forward), out RaycastHit hit) && hit.collider.gameObject == hits[0].collider.gameObject, "a Ray");
        Check(Physics.SphereCast(from, 0.25f, Vector3.forward, out hit, 10f) && Mathf.Abs(hit.distance - 4.25f) < 0.05f, "SphereCast: " + hit.distance);
        Check(Physics.CheckSphere(new Vector3(0, 0.5f, 5), 0.2f) && !Physics.CheckSphere(new Vector3(0, 0.5f, 2), 0.2f), "CheckSphere");
        Collider[] near = Physics.OverlapSphere(new Vector3(0, 0.5f, 5), 0.6f);
        Check(near.Length == 1 && near[0].name == "Wall 1", "OverlapSphere: " + near.Length);
        Check(Physics.OverlapBox(new Vector3(0, 0.5f, 7), new Vector3(0.4f, 0.4f, 5f)).Length == 2, "OverlapBox");
        Check(Physics.Linecast(from, new Vector3(0, 0.5f, 20)), "Linecast");
        hits[1].collider.gameObject.layer = 3;
        yield return new WaitForFixedUpdate();
        Check(Physics.Raycast(from, Vector3.forward, out hit, 100f, 1 << 3) && hit.transform.name == "Wall 2", "a layer: " + hit.transform);
        Check(Physics.Raycast(from, Vector3.forward, out hit, 100f, ~(1 << 3)) && hit.transform.name == "Wall 1", "all layers but one");
    }

    IEnumerator Clones()
    {
        Rigidbody bullet = Instantiate(bulletPrefab, new Vector3(20, 5, 0), Quaternion.Euler(0, 90, 0));
        bullet.velocity = bullet.transform.forward * 10;
        Check(bullet.name == "Bullet(Clone)" || bullet.name == "Bullet", "the name of a clone: " + bullet.name);
        Check(template.points == 25, "a value from the inspector: " + template.points);
        template.points = 31;
        template.marks.Add(7);
        Target copy = Instantiate(template);
        copy.marks.Add(8);
        Check(copy != template && copy.Awoken && copy.points == template.points && copy.transform.position == template.transform.position, "a copy of an object in the scene");
        Check(copy.points == 31 && copy.marks.Count == 2 && template.marks.Count == 1, "its values: " + copy.points);
        Check(copy.self == copy.transform && template.self == template.transform, "what named the object names its copy");
        Target child = Instantiate(template, transform);
        Check(child.transform.parent == transform, "a copy inside of another");
        yield return new WaitForSeconds(0.2f);
        Check(bullet.transform.position.x > 21.5f && bullet.position.x < 22.5f, "a bullet flies to the right: " + bullet.position);
        Destroy(copy.gameObject);
        Check(copy != null, "Destroy waits for the end of the frame");
        yield return null;
        Check(copy == null && !copy, "a destroyed script equals null");
        Destroy(child.gameObject, 0.1f);
        yield return null;
        Check(child != null, "Destroy with a delay");
        yield return new WaitForSeconds(0.15f);
        Check(child == null, "after the delay");
        var data = ScriptableObject.CreateInstance<Data>();
        Check(data.speed == 3, "ScriptableObject");
        Destroy(bullet);
        yield return null;
        Check(GameObject.Find(bulletPrefab.name) != null || GameObject.Find("Bullet(Clone)") != null, "Destroy of a component keeps the object");
    }

    IEnumerator Resting()
    {
        Target inside = door.GetComponentInChildren<Target>(true);
        int before = inside.updates;
        yield return null;
        Check(inside.updates == before + 1, "it runs");
        inside.StartCoroutine(inside.Count());
        door.SetActive(false);
        Check(!inside.gameObject.activeInHierarchy && inside.gameObject.activeSelf && !inside.isActiveAndEnabled, "inside of something inactive");
        int then = inside.updates, turns = inside.turns;
        yield return null;
        yield return null;
        Check(inside.updates == then && inside.turns == turns, "it rests");
        Check(GameObject.Find("Inside") == null, "Find does not find it");
        Check(!FindObjectsOfType<Target>().Contains(inside), "FindObjectsOfType neither");
        yield return new WaitForFixedUpdate();
        Check(!Physics.CheckSphere(door.transform.position, 0.2f), "nothing touches it");
        Target.AwakeCount = 0;
        GameObject second = Instantiate(door, new Vector3(-9, 0, 20), Quaternion.identity);
        Check(!second.activeSelf && Target.AwakeCount == 0, "a copy of something inactive is inactive");
        second.SetActive(true);
        Target within = second.GetComponentInChildren<Target>();
        Check(within != inside && within.Awoken && within.transform.parent == second.transform && Target.AwakeCount == 1, "a copy with another inside: " + Target.AwakeCount);
        yield return new WaitForFixedUpdate();
        yield return new WaitForFixedUpdate();
        Check(Physics.CheckSphere(second.transform.position, 0.2f), "its collider works");
        Destroy(second);
        door.SetActive(true);
        yield return null;
        yield return null;
        Check(inside.updates > then && inside.turns == turns, "it runs again, but not its coroutines");
        inside.enabled = false;
        then = inside.updates;
        yield return null;
        Check(inside.updates == then, "a script that is off");
        inside.gameObject.SendMessage("Reach", "x", SendMessageOptions.DontRequireReceiver);
        Check(inside.reached == "x", "SendMessage reaches scripts that are off");
        door.BroadcastMessage("Reach", "y");
        Check(inside.reached == "y", "BroadcastMessage");
        inside.gameObject.SendMessage("Nothing", SendMessageOptions.DontRequireReceiver);
    }

    [Serializable] public class Data : ScriptableObject { public float speed = 3; }
}
