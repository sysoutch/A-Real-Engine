using System.Collections;
using System.Collections.Generic;
using UnityEngine;

public class Target : MonoBehaviour
{
    public static int AwakeCount, StartCount;
    public int points = 10;
    public List<int> marks;
    public Transform self;
    [System.NonSerialized] public int updates, turns;
    [System.NonSerialized] public string reached;
    public bool Awoken { get; private set; }

    void Awake() { AwakeCount++; Awoken = true; if (self == null) self = transform; }
    void Start() { StartCount++; }
    void Update() { updates++; }
    void Reach(string what) { reached = what; }
    public IEnumerator Count() { while (true) { turns++; yield return null; } }
}
